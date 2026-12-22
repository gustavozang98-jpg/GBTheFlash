//! Frame-generation camera captured at the title's resolve, paired with its
//! depth texture and command-list recording. The title can record ahead, so a
//! global "last camera" is insufficient.
use std::sync::Mutex;

use windows::core::Interface;
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use crate::host::HostList;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    pub rotation: [[f32; 4]; 4],
    pub inverse: [[f32; 4]; 4],
    pub projection: [[f32; 4]; 4],
    pub position: [f32; 3],
    pub jitter: [f32; 2],
}

impl Pose {
    pub(crate) fn of_words(words: &[u32]) -> Option<Self> {
        // The existing decoder validates the rotation, its inverse and eye.
        crate::rr::View::of_constants(words)?;
        let w = |i| f32::from_bits(words[i]);
        let matrix = |start| std::array::from_fn(|r| std::array::from_fn(|c| w(start + 4 * r + c)));
        let rotation: [[f32; 4]; 4] = matrix(0);
        let inverse: [[f32; 4]; 4] = matrix(32);
        let mut projection: [[f32; 4]; 4] = matrix(16);
        if !rotation.iter().flatten().chain(inverse.iter().flatten()).all(|x| x.is_finite())
            || (0..3).any(|r| inverse[r][3] != 0.0)
            || !projection.iter().flatten().all(|x| x.is_finite())
            || projection[0][0] <= 0.0 || projection[1][1] <= 0.0
            || projection[2][3] != -1.0 || projection[3][3] != 0.0
            || projection[3][2] == 0.0
        {
            return None;
        }
        let jitter = [projection[2][0], projection[2][1]];
        projection[2][0] = 0.0;
        projection[2][1] = 0.0;
        Some(Self {
            rotation,
            inverse,
            // Resolve stores the world-origin offset, opposite the eye.
            position: [w(48), w(49), w(50)].map(|x| -x),
            projection,
            jitter,
        })
    }

    pub(crate) fn jitter_pixels(&self, render: [u32; 2]) -> [f32; 2] {
        [self.jitter[0] * render[0] as f32 * -0.5, self.jitter[1] * render[1] as f32 * 0.5]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    recording: u64,
    tick: u64,
    depth: usize,
}

#[derive(Clone, Copy)]
struct Capture {
    key: Key,
    pose: Pose,
}

const SLOTS: usize = 4;
struct CaptureRing<const N: usize> {
    entries: [Option<Capture>; N],
    next: usize,
    evicted_through: u64,
}

type Ring = CaptureRing<SLOTS>;

impl<const N: usize> CaptureRing<N> {
    const fn new() -> Self {
        Self { entries: [None; N], next: 0, evicted_through: 0 }
    }

    fn note(&mut self, capture: Capture) {
        if let Some(old) = self.entries[self.next].replace(capture) {
            self.evicted_through = self.evicted_through.max(old.key.recording);
        }
        self.next = (self.next + 1) % N;
    }

    fn note_native(&mut self, capture: Capture) {
        if !self.entries.iter().flatten().any(|c| c.key == capture.key && c.pose == capture.pose) {
            self.note(capture);
        }
    }

    // Native TAAU may resolve into a depth surface of a different size than
    // the one bound to the camera's resolve. Match the recording and tick,
    // accepting only an unambiguous pose that passes the caller's checks.
    fn take_native<T>(&mut self, key: Key, validate: impl Fn(&Pose) -> Option<T>) -> Option<T> {
        let mut selected: Option<(Pose, T)> = None;
        let mut ambiguous = false;
        for entry in &mut self.entries {
            if entry.is_some_and(|c| c.key.recording == key.recording) {
                let c = entry.take().unwrap();
                if c.key.tick != key.tick { continue; }
                if let Some(view) = validate(&c.pose) {
                    if let Some((previous, _)) = &selected {
                        if *previous != c.pose { ambiguous = true; }
                    } else {
                        selected = Some((c.pose, view));
                    }
                }
            }
        }
        if ambiguous || key.recording <= self.evicted_through { None } else { selected.map(|(_, view)| view) }
    }

    fn take<T>(&mut self, key: Key, validate: impl Fn(&Pose) -> Option<T>) -> Option<T> {
        let mut matches = 0;
        let mut result = None;
        for entry in &mut self.entries {
            if entry.is_some_and(|c| c.key.recording == key.recording) {
                let c = entry.take().unwrap();
                if c.key == key && let Some(view) = validate(&c.pose) {
                    matches += 1;
                    result = Some(view);
                }
            }
        }
        (matches == 1 && key.recording > self.evicted_through).then_some(result).flatten()
    }
}

static CAPTURES: Mutex<Ring> = Mutex::new(Ring::new());
// Native TAAU can draw the same camera many times with different depth views
// before its executor runs. Keep those observations separate from the
// depth-keyed external-upscaler ring and coalesce identical poses.
static NATIVE_CAPTURES: Mutex<CaptureRing<32>> = Mutex::new(CaptureRing::new());

pub(crate) fn clear() {
    *CAPTURES.lock().unwrap_or_else(|e| e.into_inner()) = Ring::new();
    *NATIVE_CAPTURES.lock().unwrap_or_else(|e| e.into_inner()) = CaptureRing::new();
}

pub(crate) fn note(list: &HostList, depth: &ID3D12Resource, words: &[u32]) {
    let Some(pose) = Pose::of_words(words) else { return };
    let key = Key { recording: list.id(), tick: crate::frame::current(), depth: depth.as_raw() as usize };
    CAPTURES.lock().unwrap_or_else(|e| e.into_inner()).note(Capture { key, pose });
    if crate::dlssfg::native_capture_wanted() {
        let key = Key { depth: 0, ..key };
        let mut native = NATIVE_CAPTURES.lock().unwrap_or_else(|e| e.into_inner());
        native.note_native(Capture { key, pose });
    }
}

pub(crate) fn take<T>(list: &HostList, depth: Option<&ID3D12Resource>, validate: impl Fn(&Pose) -> Option<T>) -> Option<T> {
    let key = Key {
        recording: list.id(),
        tick: crate::frame::current(),
        depth: depth.map_or(0, |r| r.as_raw() as usize),
    };
    CAPTURES.lock().unwrap_or_else(|e| e.into_inner()).take(key, validate)
}

pub(crate) fn take_native<T>(list: &HostList, validate: impl Fn(&Pose) -> Option<T>) -> Option<T> {
    let key = Key { recording: list.id(), tick: crate::frame::current(), depth: 0 };
    NATIVE_CAPTURES.lock().unwrap_or_else(|e| e.into_inner()).take_native(key, validate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose() -> Pose {
        let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        Pose { rotation: identity, inverse: identity, projection: identity, position: [0.0; 3], jitter: [0.0; 2] }
    }

    #[test]
    fn synced_resolve_decodes_eye_projection_and_jitter() {
        let mut words = [0u32; 51];
        for offset in [0, 32] {
            for i in 0..4 { words[offset + 5 * i] = 1.0f32.to_bits(); }
        }
        let projection = [[1.0f32, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0],
            [0.001, -0.002, 0.0, -1.0], [0.0, 0.0, 0.1, 0.0]];
        for (i, x) in projection.iter().flatten().enumerate() { words[16 + i] = x.to_bits(); }
        words[48] = 10.0f32.to_bits();
        words[49] = (-20.0f32).to_bits();
        let p = Pose::of_words(&words).unwrap();
        assert_eq!(p.position, [-10.0, 20.0, -0.0]);
        assert_eq!(p.projection[2][..2], [0.0, 0.0]);
        let jitter = p.jitter_pixels([2000, 1000]);
        assert!((jitter[0] + 1.0).abs() < 1e-5 && (jitter[1] + 1.0).abs() < 1e-5);
        words[0] = f32::NAN.to_bits();
        assert!(Pose::of_words(&words).is_none());
    }

    #[test]
    fn synced_view_requires_matching_dispatch_and_preserves_relative_motion() {
        use super::super::{Dispatched, View};
        let fov = 1.0f32;
        let sy = 1.0 / (fov * 0.5).tan();
        let sx = sy / (16.0 / 9.0);
        let near = 0.1f32;
        let far = 100.0f32;
        let a = near / (far - near);
        let b = near * far / (far - near);
        let mut p = pose();
        p.projection = [[sx, 0.0, 0.0, 0.0], [0.0, sy, 0.0, 0.0],
            [0.0, 0.0, a, -1.0], [0.0, 0.0, b, 0.0]];
        let mut d = Dispatched {
            depth: std::ptr::null_mut(), vectors: std::ptr::null_mut(),
            render: [1920, 1080], upscale: [3840, 2160], vectors_scale: [1.0; 2],
            jitter: [0.0; 2], reset: false, planes: [near, far], fov,
            depth_inverted: true, vectors_jittered: false, vectors_at_output: false,
        };
        p.position = [5000.0, 0.0, 0.0];
        let previous = View::synced(&p, &d).unwrap();
        p.position[0] += 1.0;
        let current = View::synced(&p, &d).unwrap();
        let motion = current.clip_to_clip_of(&previous);
        // Clip-space depth carries the homogeneous position through 1 / b.
        assert!((motion[2][0] - f64::from(sx) / f64::from(b)).abs() < 1e-6);
        d.jitter[0] = 0.25;
        assert!(View::synced(&p, &d).is_none());
        d.jitter[0] = 0.0;
        d.render = [1000, 1000];
        assert!(View::synced(&p, &d).is_none());
    }

    #[test]
    fn synced_ring_rejects_ambiguous_and_wrong_depth() {
        let key = Key { recording: 5, tick: 7, depth: 9 };
        let mut ring = Ring::new();
        ring.note(Capture { key, pose: pose() });
        ring.note(Capture { key, pose: pose() });
        assert!(ring.take(key, |_| Some(())).is_none());
        ring.note(Capture { key, pose: pose() });
        assert!(ring.take(Key { depth: 10, ..key }, |_| Some(())).is_none());
        assert!(ring.take(key, |_| Some(())).is_none());
    }

    #[test]
    fn synced_ring_rejects_eviction_and_stale_tick() {
        let key = Key { recording: 5, tick: 7, depth: 9 };
        let mut ring = Ring::new();
        for _ in 0..=SLOTS { ring.note(Capture { key, pose: pose() }); }
        assert!(ring.take(key, |_| Some(())).is_none());
        let fresh = Key { recording: 6, ..key };
        ring.note(Capture { key: fresh, pose: pose() });
        assert!(ring.take(Key { tick: 8, ..fresh }, |_| Some(())).is_none());
    }

    #[test]
    fn repeated_native_resolves_do_not_evict_the_camera() {
        let key = Key { recording: 5, tick: 7, depth: 0 };
        let mut ring = CaptureRing::<32>::new();
        for _ in 0..100 { ring.note_native(Capture { key, pose: pose() }); }
        assert!(ring.take_native(key, |_| Some(())).is_some());
    }

    #[test]
    fn native_resolves_still_reject_distinct_valid_cameras() {
        let key = Key { recording: 5, tick: 7, depth: 0 };
        let mut ring = CaptureRing::<32>::new();
        let first = pose();
        let mut second = first;
        second.position[0] = 1.0;
        ring.note_native(Capture { key, pose: first });
        ring.note_native(Capture { key, pose: second });
        assert!(ring.take_native(key, |_| Some(())).is_none());
    }
}
