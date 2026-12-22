//! Field of view for the four gameplay camera views on build 1.0.2.1.
//!
//! View selection uses the title's actual camera selector and ECS seat state.
//! The caller adjusts a private viewport-frame copy, so the title's camera and
//! its zoom history remain untouched. Adapted from LarpCity PR #3929
//! (PsyX84, GPL-3.0-or-later, commit 4f0b724d297be49fc3e581a52ee7771ea082a8ea).

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use gbtheflash_game::settings::FovView;

use crate::vehicle;

const UNKNOWN: u32 = u32::MAX;
const FIRST_PERSON_MODE: u32 = 2;
const ZOOM_VERTICAL: f32 = 20.0;
const MAX_VERTICAL: f32 = 130.0;
const EASE_SECONDS: f32 = 0.15;
static VIEW_MODE: AtomicU32 = AtomicU32::new(UNKNOWN);
static AVAILABLE: AtomicBool = AtomicBool::new(false);

/// Whether the build-specific viewport hook was installed successfully.
pub fn available() -> bool {
    AVAILABLE.load(Ordering::Acquire)
}

/// Called only after the viewport hook was installed on the verified image.
pub fn set_available() {
    AVAILABLE.store(true, Ordering::Release);
}

/// Observe the real mode after the camera selector applies any forced view.
/// The selector is called on the camera thread, which owns this field.
pub fn observe_view_mode(mode: u32) {
    VIEW_MODE.store(if mode <= 3 { mode } else { UNKNOWN }, Ordering::Release);
}

fn view_of(mode: u32, in_vehicle: bool) -> Option<FovView> {
    if mode > 3 {
        return None;
    }
    Some(match (mode == FIRST_PERSON_MODE, in_vehicle) {
        (false, false) => FovView::ThirdOnFoot,
        (false, true) => FovView::ThirdVehicle,
        (true, false) => FovView::FirstOnFoot,
        (true, true) => FovView::FirstVehicle,
    })
}

// Vertical reference angles of the normal gameplay views, in degrees. The
// third-person vehicle reference is an estimate. Actual camera zoom is kept.
fn reference(view: FovView) -> f32 {
    match view {
        FovView::ThirdOnFoot => 49.6,
        FovView::ThirdVehicle => 50.0,
        FovView::FirstOnFoot => 54.0,
        FovView::FirstVehicle => 43.0,
    }
}

fn factor_of(horizontal: f32, vertical_reference: f32) -> f32 {
    if !(70.0..=120.0).contains(&horizontal) {
        return 1.0;
    }
    let wanted = (horizontal.to_radians() * 0.5).tan() * (9.0 / 16.0);
    let original = (vertical_reference.to_radians() * 0.5).tan();
    (wanted / original).clamp(0.5, 3.0)
}

fn adjusted(native: f32, factor: f32, reference: f32) -> f32 {
    if !(1.0..MAX_VERTICAL).contains(&native) || !factor.is_finite() {
        return native;
    }
    // Scope views retain the title's FOV. A partial zoom gets a smaller
    // adjustment, and the normal view gets the full selected factor.
    let weight = ((native - ZOOM_VERTICAL) / (reference - ZOOM_VERTICAL)).clamp(0.0, 1.0);
    if weight == 0.0 || factor == 1.0 {
        return native;
    }
    let scale = 1.0 + (factor - 1.0) * weight;
    (2.0 * ((native.to_radians() * 0.5).tan() * scale).atan()).to_degrees().min(MAX_VERTICAL)
}

#[derive(Clone, Copy)]
struct Eased {
    view: Option<FovView>,
    factor: f32,
    at: Option<Instant>,
}

impl Eased {
    const fn new() -> Self {
        Self { view: None, factor: 1.0, at: None }
    }

    fn step(&mut self, view: Option<FovView>, wanted: f32, now: Instant) -> f32 {
        let cut = self.view.is_none() || view.is_none();
        let seconds = self.at.replace(now).map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f32());
        self.view = view;
        let part = if cut { 1.0 } else { 1.0 - (-seconds / EASE_SECONDS).exp() };
        self.factor += (wanted - self.factor) * part;
        if (self.factor - wanted).abs() < 0.001 {
            self.factor = wanted;
        }
        self.factor
    }
}

thread_local! {
    // Viewport calls may run on different render threads. Never share their
    // easing clocks or retain any pointer into the title's camera data.
    static EASED: Cell<Eased> = const { Cell::new(Eased::new()) };
}

/// Computes the viewport-copy FOV for the current gameplay view.
pub fn adjust(native: f32) -> f32 {
    let mode = VIEW_MODE.load(Ordering::Acquire);
    let any = FovView::ALL.into_iter().any(|view| crate::settings::fov(view).is_some());
    if !any {
        EASED.with(|state| state.set(Eased::new()));
        return native;
    }
    let view = vehicle::camera_in_vehicle().and_then(|in_vehicle| view_of(mode, in_vehicle));
    let wanted = view.map_or(1.0, |v| crate::settings::fov(v).map_or(1.0, |h| factor_of(h, reference(v))));
    let factor = EASED.with(|state| {
        let mut eased = state.get();
        let factor = eased.step(view, wanted, Instant::now());
        state.set(eased);
        factor
    });
    view.map_or(native, |v| adjusted(native, factor, reference(v)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn four_views_follow_mode_and_seat() {
        assert_eq!(view_of(0, false), Some(FovView::ThirdOnFoot));
        assert_eq!(view_of(1, true), Some(FovView::ThirdVehicle));
        assert_eq!(view_of(2, false), Some(FovView::FirstOnFoot));
        assert_eq!(view_of(2, true), Some(FovView::FirstVehicle));
        assert_eq!(view_of(UNKNOWN, false), None);
    }

    #[test]
    fn nominal_views_match_horizontal_selection_and_preserve_scopes() {
        for view in FovView::ALL {
            let reference = reference(view);
            for horizontal in 70..=120 {
                let factor = factor_of(horizontal as f32, reference);
                let vertical = adjusted(reference, factor, reference);
                let actual = (2.0 * ((vertical.to_radians() * 0.5).tan() * (16.0 / 9.0)).atan()).to_degrees();
                assert!((actual - horizontal as f32).abs() < 0.001, "{view:?} {horizontal}: {actual}");
                assert_eq!(adjusted(15.0, factor, reference), 15.0);
                assert_eq!(adjusted(20.0, factor, reference), 20.0);
            }
        }
        assert!(adjusted(140.0, 2.0, 50.0) == 140.0);
        assert!(adjusted(f32::NAN, 2.0, 50.0).is_nan());
        assert_eq!(factor_of(f32::NAN, 50.0), 1.0);
    }

    #[test]
    fn easing_cuts_to_cinematics_and_smooths_between_gameplay_views() {
        let mut eased = Eased::new();
        let now = Instant::now();
        assert_eq!(eased.step(Some(FovView::ThirdOnFoot), 1.5, now), 1.5);
        let next = eased.step(Some(FovView::FirstVehicle), 2.0, now + Duration::from_millis(16));
        assert!(next > 1.5 && next < 2.0);
        assert_eq!(eased.step(None, 1.0, now + Duration::from_millis(32)), 1.0);
    }
}
