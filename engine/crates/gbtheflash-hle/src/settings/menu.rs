//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). The menu takes the input
//! while open and through release of the closing press. Other held inputs
//! can delay handoff only briefly. Drawn by `gbtheflash_gpu::overlay`.

mod fov;

use std::time::{Duration, Instant};

use gbtheflash_game::settings::{Page, Target, When};
use gbtheflash_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::{Pick, QUEUED, State, save_choice, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// Keep each host slot and the selected HID input distinct from Escape
/// until we compute navigation edges. Only the closing sources get a hold.
pub(crate) const PAD_BACK: u32 = 0x400;
pub(crate) const BACK_PADS: usize = 5;
pub(crate) const SCRIPT_BACK: u32 = PAD_BACK << BACK_PADS;
const BACK_SOURCES: u32 = BACK | SCRIPT_BACK | (((1 << BACK_PADS) - 1) * PAD_BACK);

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BackPads {
    pub held: u32,
    pub ids: [u64; BACK_PADS],
}

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// Bound the wait for neutral input after closing (#1078, @oVolkra's #1118).
const SWALLOW_MAX: Duration = Duration::from_secs(2);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 12;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 8;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

// These tabs are views of the existing settings and preserve their INI keys.
const UPSCALING_PAGE: usize = 2;
const NVIDIA_PAGE: usize = 3;
const NEURAL_PAGE: usize = 4;
const CAMERA_PAGE: usize = 5;
const WORLD_PAGE: usize = 6;
const CONTROLS_PAGE: usize = 7;
const PAGE_COUNT: usize = 8;
#[cfg(test)]
const TEST_PAGE: usize = PAGE_COUNT;

fn upscaling_group(key: &str) -> Option<u8> {
    if key.starts_with("taau_") {
        Some(3)
    } else if key.starts_with("dlss_")
        || matches!(
            key,
            "upscaler" | "upscaler_mode" | "upscaler_sharpening" | "upscaler_sharpener"
        )
    {
        Some(0)
    } else if key.starts_with("xess_") {
        Some(1)
    } else if key.starts_with("fsr_") {
        Some(2)
    } else {
        None
    }
}

fn in_nvidia_tab(key: &str) -> bool {
    key.starts_with("dlss_")
        || key.starts_with("fsr_")
        || key.starts_with("xess_")
        || key.starts_with("taau_")
        || matches!(
            key,
            "mfg_unlocker"
                | "upscaler"
                | "upscaler_mode"
                | "upscaler_sharpening"
                | "xess_sharpening"
                | "ray_reconstruction"
                | "rr_preset"
                | "upscaler_sharpener"
                | "frame_generation"
                | "frame_generator"
                | "frame_camera"
                | "reflex"
                | "frame_warp"
                | "frame_warp_reach"
        )
}

fn setting_on_tab(page: usize, def: &gbtheflash_game::settings::Setting) -> bool {
    // Existing tests can exercise stored game options without exposing a tab.
    #[cfg(test)]
    if page == TEST_PAGE {
        return def.page == Page::Untested && !def.at_launch() && !def.ini_only();
    }
    if page >= CONTROLS_PAGE || def.at_launch() || def.ini_only() {
        return false;
    }
    if matches!(def.target, Target::PortMod(_)) {
        return false;
    }
    if matches!(def.target, Target::Fov(_) | Target::FirstPerson) {
        return page == CAMERA_PAGE;
    }
    if def.page != Page::Picture {
        return false;
    }
    let category = if upscaling_group(def.key).is_some() {
        UPSCALING_PAGE
    } else if def.key.starts_with("neural_") {
        NEURAL_PAGE
    } else if in_nvidia_tab(def.key) {
        NVIDIA_PAGE
    } else if matches!(
        def.key,
        "resolution"
            | "display_mode"
            | "hdr"
            | "hdr_paper_white"
            | "hdr_peak_nits"
            | "frame_rate"
            | "sync_interval"
            | "panel_scale"
    ) {
        0
    } else if matches!(
        def.key,
        "texture_detail"
            | "vehicle_max_texture_quality"
            | "vehicle_lod_bias"
            | "vehicle_hd_count"
            | "draw_scale"
            | "crowd_density"
            | "interior_scenario_ped_density"
            | "traffic_density"
            | "parked_vehicle_density"
            | "random_weather"
    ) {
        WORLD_PAGE
    } else {
        1
    };
    page == category
}

const AIM_SENS_STEPS: &[f32] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

const STICK_SENS_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug)]
enum ControlRow {
    PerformancePanel,
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    AutoPadLayout,
    PromptStyle,
    Bind(usize),
    ResetDefaults,
}

fn control_rows() -> Vec<ControlRow> {
    let mut rows = vec![
        ControlRow::PerformancePanel,
        ControlRow::AimSensitivity,
        ControlRow::StickSensitivity,
        ControlRow::InvertY,
        ControlRow::SprintMode,
        ControlRow::KeyboardDriving,
        ControlRow::VehicleAutoCenter,
        ControlRow::NativeActions,
        ControlRow::WheelWeaponSwitch,
        ControlRow::AutoPadLayout,
        ControlRow::PromptStyle,
    ];
    for i in 0..mnk::CONTROLS.len() {
        rows.push(ControlRow::Bind(i));
    }
    rows.push(ControlRow::ResetDefaults);
    rows
}

fn nearest_idx(steps: &[f32], cur: f32) -> usize {
    steps
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
        .map_or(0, |(i, _)| i)
}

#[derive(Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
    /// A key already down when capture starts is not the player's next press.
    ignored: Vec<u8>,
}

impl Rebind {
    fn next_key(&mut self, raw_vks: &[u8]) -> Option<u8> {
        self.ignored.retain(|key| raw_vks.contains(key));
        let mut fresh = raw_vks
            .iter()
            .copied()
            .filter(|vk| *vk != 0 && !self.ignored.contains(vk));
        fresh
            .clone()
            .find(|&vk| !matches!(vk, 0x10..=0x12 | 0xA0..=0xA5))
            .or_else(|| fresh.next())
    }
}

struct CloseHold {
    /// Only closing buttons held continuously since close can outlast the deadline.
    sources: u32,
    deadline: Instant,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT + 1],
    top: [usize; PAGE_COUNT + 1],
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default on settings pages).
    edit: Option<usize>,
    /// Present only while the FOV row is visible in the Picture panel.
    slider: Option<fov::Slider>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// What was held at the last poll.
    held: u32,
    back_ids: [u64; BACK_PADS],
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    swallow: Option<CloseHold>,
    /// A line for the next panel (status / feedback note).
    note: Option<String>,
}

/// The options of settings page `page`, by index into the state's: not one given
/// at the launch alone.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    let mut options: Vec<_> = (0..s.opts.len())
        .filter(|&i| setting_on_tab(page, &s.opts[i].def))
        .collect();
    if page == UPSCALING_PAGE {
        options.sort_by_key(|&i| upscaling_group(s.opts[i].def.key));
    }
    options
}

#[cfg(test)]
pub(super) fn test_row(s: &State, page: usize, target: Target) -> Option<usize> {
    on_page(s, page)
        .iter()
        .position(|&i| s.opts[i].def.target == target)
}

#[cfg(test)]
pub(super) fn test_select(s: &mut State, page: usize, target: Target) {
    s.menu.page = page;
    s.menu.cursor[page] = test_row(s, page, target).unwrap();
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Hide Native when the active profile, output or backend cannot use it.
/// Recheck on confirmation too, in case the backend changed while editing.
fn hidden(def: &gbtheflash_game::settings::Setting, index: usize) -> bool {
    // O índice zero representa o valor herdado. Quando existe uma escolha
    // concreta, ela permanece na posição original da lista.
    if index == 0 {
        return super::display_preferred(def).is_some()
            || matches!(def.target, Target::RainFix | Target::RandomWeather);
    }
    let native = pick(index).is_some_and(|i| def.choices[i].value == 1.0);
    native
        && match def.target {
            Target::UpscalerScale => !gbtheflash_gpu::dlss::native_available(),
            Target::BackendScale(backend) => !gbtheflash_gpu::dlss::native_available_for(backend),
            _ => false,
        }
}

/// The next choice from `from` by `step` (1 or `n - 1`) of `n`, past those
/// the menu leaves out.
fn step_choice(
    def: &gbtheflash_game::settings::Setting,
    from: usize,
    step: usize,
    n: usize,
) -> usize {
    let mut at = from;
    for _ in 0..n {
        at = (at + step) % n;
        if !hidden(def, at) {
            break;
        }
    }
    at
}

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    input_with_pad_ids(held, anything, raw_vks, [0; BACK_PADS]).0
}

/// The camera shortcut uses the same setting and save path as the F10 row.
pub(crate) fn first_person_hotkey(keys: &[u8], captured: bool) -> Option<u8> {
    let (consumed, pressed) = crate::firstperson::key_edge(keys, captured);
    if pressed {
        let mut guard = super::state();
        if let Some(s) = guard.as_mut() {
            if let Some(i) = s
                .opts
                .iter()
                .position(|o| o.def.target == Target::FirstPerson)
            {
                let value = if crate::firstperson::on() {
                    "off"
                } else {
                    "on"
                };
                if let Some(to) = super::parse(s.opts[i].def, value) {
                    change(s, i, to);
                }
            }
        }
    }
    consumed
}

/// Return full capture and the individual closing presses still hidden
/// from gameplay together, using the same poll and connection identities.
pub(crate) fn input_with_pad_ids(
    held: u32,
    anything: bool,
    raw_vks: &[u8],
    ids: [u64; BACK_PADS],
) -> (bool, u32) {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return (false, 0);
    };
    let taken = poll_with_pad_ids(s, held, anything, raw_vks, ids);
    (
        taken,
        s.menu.swallow.as_ref().map_or(0, |hold| hold.sources),
    )
}

fn poll_with_pad_ids(
    s: &mut State,
    held: u32,
    anything: bool,
    raw_vks: &[u8],
    ids: [u64; BACK_PADS],
) -> bool {
    // Retire a replaced connection permanently, even if it returns during grace.
    // Leave the navigation mask alone so uninterrupted B is still one Back edge.
    if let Some(hold) = &mut s.menu.swallow {
        for (slot, (&old, &new)) in s.menu.back_ids.iter().zip(&ids).enumerate() {
            if old != new {
                hold.sources &= !(PAD_BACK << slot);
            }
        }
    }
    s.menu.back_ids = ids;
    poll(s, held, anything, raw_vks)
}

fn poll(s: &mut State, held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    // Switching between Escape and B without releasing both is still one
    // Back action, but a different button must not prolong the closing press.
    let escape_pressed = held & BACK != 0 && s.menu.held & BACK == 0;
    let mut pressed = held & !s.menu.held & !BACK_SOURCES;
    if held & BACK_SOURCES != 0 && s.menu.held & BACK_SOURCES == 0 {
        pressed |= BACK;
    }
    s.menu.held = held;

    // F10 is reserved even while waiting for Enter/A to go up or capturing
    // a new binding. Neither a stuck key nor a simultaneous click can trap it.
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close_with(s, TOGGLE);
        } else {
            s.menu.open = true;
            s.menu.swallow = None;
            show(s);
        }
        return true;
    }

    // While listening for a rebind, capture the next keyboard key or Mouse1..Mouse5 click.
    if s.menu.open
        && let Some(rb) = &mut s.menu.rebind
    {
        // A fresh Escape cancels even on the exact poll that releases
        // Enter/A. Otherwise it becomes an ignored key and a later click
        // or keystroke can silently save a binding.
        if rb.wait_release && !escape_pressed {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if held & CONFIRM == 0 {
                rb.wait_release = false;
                rb.ignored.extend_from_slice(raw_vks);
                mnk::set_capturing_rebind(true);
            }
            return true;
        }
        let mouse = mnk::take_rebind_mouse_vk();
        let key_vk = if escape_pressed {
            Some(0x1b)
        } else {
            mouse.or_else(|| rb.next_key(raw_vks))
        };
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            let meta = mnk::CONTROLS[rb.control_idx];
            // The next poll uses rising edges against this poll's held mask.
            // The captured key cannot navigate or repeat until pressed again.
            s.menu.rebind = None;
            s.menu.repeat = None;
            if vk == 0x1B
            /* Esc */
            {
                s.menu.note = Some("Atribuição cancelada.".to_owned());
            } else if vk == 0x2E
            /* Delete */
            {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => format!(
                        "{} removido. Salvo em {}.",
                        meta.label,
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!(
                        "{} removido, mas não foi possível salvar ({e}).",
                        meta.label
                    ),
                });
            } else {
                let name = mnk::vk_name(vk);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => format!(
                        "{} atribuído a {name}. Salvo em {}.",
                        meta.label,
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Não foi possível atribuir {} a {name} ({e}).", meta.label),
                });
            }
            show(s);
        }
        return true;
    }

    if !s.menu.open {
        if let Some(hold) = &mut s.menu.swallow {
            hold.sources &= held;
            if anything && Instant::now() < hold.deadline {
                return true;
            }
            // The grace period is bounded even if Escape, F10 or a single
            // pad's B never comes up. GameInput filters just those sources.
            if hold.sources == 0 {
                s.menu.swallow = None;
            }
        }
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    } else if fov::mouse(s) {
        show(s);
    }
    true
}

fn close(s: &mut State) {
    close_with(s, BACK_SOURCES);
}

fn close_with(s: &mut State, sources: u32) {
    fov::cancel(s);
    s.menu.slider = None;
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.rebind = None;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = Some(CloseHold {
        sources: s.menu.held & sources,
        deadline: Instant::now() + SWALLOW_MAX,
    });
    overlay::hide();
}

fn control_choice_count(row: ControlRow) -> usize {
    match row {
        ControlRow::PerformancePanel => 4,
        ControlRow::AimSensitivity => AIM_SENS_STEPS.len(),
        ControlRow::StickSensitivity => STICK_SENS_STEPS.len(),
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::AutoPadLayout
        | ControlRow::WheelWeaponSwitch => 2,
        ControlRow::SprintMode => mnk::SprintMode::ALL.len(),
        ControlRow::VehicleAutoCenter => 3,
        ControlRow::PromptStyle => mnk::PromptMode::ALL.len(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_current_idx(row: ControlRow) -> usize {
    match row {
        ControlRow::PerformancePanel => gbtheflash_gpu::overlay::perf::current_size() as usize,
        ControlRow::AimSensitivity => nearest_idx(AIM_SENS_STEPS, mnk::aim_sensitivity()),
        ControlRow::StickSensitivity => nearest_idx(STICK_SENS_STEPS, mnk::stick_sensitivity()),
        ControlRow::InvertY => usize::from(mnk::invert_y()),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .iter()
            .position(|&m| m == mnk::sprint_mode())
            .unwrap_or(0),
        ControlRow::KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
        ControlRow::VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
            AutoCenterMode::Off => 0,
            AutoCenterMode::Auto => 1,
            AutoCenterMode::On => 2,
        },
        ControlRow::NativeActions => usize::from(mnk::native_actions_enabled()),
        ControlRow::WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
        ControlRow::AutoPadLayout => usize::from(mnk::auto_pad_layout_enabled()),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .iter()
            .position(|&m| m == mnk::prompt_mode())
            .unwrap_or(0),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_choice_text(row: ControlRow, idx: usize) -> String {
    match row {
        ControlRow::PerformancePanel => {
            ["oculto", "simples", "normal", "completo"][idx.min(3)].to_owned()
        }
        ControlRow::AimSensitivity => {
            format!("{:.4}", AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)])
        }
        ControlRow::StickSensitivity => {
            format!(
                "{:.3}",
                STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)]
            )
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::AutoPadLayout
        | ControlRow::WheelWeaponSwitch => if idx != 0 { "on" } else { "off" }.to_owned(),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::VehicleAutoCenter => match idx {
            0 => "off",
            1 => "auto (1.5s)",
            _ => "on",
        }
        .to_owned(),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    let file_label = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bindings.ini")
            .to_owned()
    };
    let res = match row {
        ControlRow::PerformancePanel => {
            use gbtheflash_gpu::overlay::perf::{self, Size};
            perf::set_size(Size::of(idx as u32));
            s.menu.note = Some("Painel de desempenho atualizado.".to_owned());
            return;
        }
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v)
                .map(|p| format!("Sensibilidade da mira {v:.4} ({})", file_label(&p)))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v)
                .map(|p| format!("Sensibilidade do direcional {v:.3} ({})", file_label(&p)))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| {
                format!(
                    "Inversão vertical {} ({})",
                    if on { "ligada" } else { "desligada" },
                    file_label(&p)
                )
            })
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode).map(|p| {
                format!(
                    "Modo de corrida {} ({})",
                    display_value(mode.as_str().to_owned()),
                    file_label(&p)
                )
            })
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| {
                format!(
                    "Direção pelo teclado {} ({})",
                    if on { "ligada" } else { "desligada" },
                    file_label(&p)
                )
            })
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode).map(|p| {
                format!(
                    "Centralização da câmera {} ({})",
                    display_value(mode.as_str().to_owned()),
                    file_label(&p)
                )
            })
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| {
                format!(
                    "Ações nativas {} ({})",
                    if on { "ligadas" } else { "desligadas" },
                    file_label(&p)
                )
            })
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| {
                format!(
                    "Troca pela roda {} ({})",
                    if on { "ligada" } else { "desligada" },
                    file_label(&p)
                )
            })
        }
        ControlRow::AutoPadLayout => {
            let on = idx != 0;
            mnk::set_auto_pad_layout(on).map(|p| {
                format!(
                    "Layout automático {} ({})",
                    if on { "ligado" } else { "desligado" },
                    file_label(&p)
                )
            })
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                format!(
                    "Ícones {} na próxima abertura ({})",
                    display_value(mode.as_str().to_owned()),
                    file_label(&p)
                )
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => format!("Não foi possível salvar bindings.ini ({e})."),
    });
}

fn act_on_controls(s: &mut State, act: u32) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let Some(&row) = list.get(at) else { return };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        let n = control_choice_count(row).max(1);
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            apply_control_choice(s, row, e);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[CONTROLS_PAGE] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() && !matches!(row, ControlRow::PerformancePanel) {
            s.menu.note = Some(
                "Mouse e teclado inativos. Confira Enabled=1 e a sintaxe de bindings.ini."
                    .to_owned(),
            );
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind {
                    control_idx: i,
                    wait_release: true,
                    ignored: Vec::new(),
                });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Controles restaurados. Arquivo {}.",
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Não foi possível restaurar bindings.ini ({e})."),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }

    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE {
        act_on_controls(s, act);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let def = s.opts[o].def;
        if matches!(def.target, Target::Fov(_)) {
            fov::adjust(s, o, e, act);
            return;
        }
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if !hidden(def, e) {
                change(s, o, pick(e));
            }
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(format!(
                    "Definido por {var} no ambiente. Altere o valor antes de iniciar."
                ))
            }
            None => {
                let opt = &s.opts[o];
                let current = index(opt.wanted.or_else(|| super::display_preferred(opt.def)));
                // A saved Native may have come from a different profile.
                // Open on the effective choice without overwriting the file.
                s.menu.edit = Some(if opt.def.target == Target::RandomWeather && current == 0 {
                    if super::RANDOM_WEATHER_STATE.load(std::sync::atomic::Ordering::Relaxed) == 2 {
                        2
                    } else {
                        1
                    }
                } else if opt.def.target == Target::RainFix && current == 0 {
                    2
                } else if hidden(opt.def, current) {
                    step_choice(opt.def, current, 1, opt.def.choices.len() + 1)
                } else {
                    current
                });
            }
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

/// XeSS-FG owns a swap chain created at startup. Switching to or from it,
/// or changing its multiplier, requires a new chain on the next launch.
fn effective_when(s: &State, opt: &super::Opt) -> When {
    let generator = s
        .opts
        .iter()
        .find(|o| o.def.target == Target::FrameGenerator);
    let is_xess = generator.is_some_and(|o| {
        let value = |pick: Pick| pick.map(|i| o.def.choices[i].value);
        value(o.wanted) == Some(3.0)
            || value(o.running) == Some(3.0)
            || o.env.as_ref().is_some_and(|(_, v)| *v == 3.0)
    });
    if is_xess
        && matches!(
            opt.def.target,
            Target::FrameGeneration | Target::FrameGenerator
        )
    {
        When::Start("XeSS-FG creates its swap chain at startup")
    } else {
        opt.when(s.live)
    }
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    // A opção Padrão restaura a escolha PortGB quando há um valor distribuído.
    let to = to.or_else(|| super::preferred(s.opts[o].def));
    let target = s.opts[o].def.target;
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    let text = to.map_or("default", |i| def.choices[i].text);
    if let Err(e) = save_choice(&s.path, &mut s.file, def, text) {
        // The FOV slider previews before confirmation. All other choices
        // remain unapplied until the save succeeds, so retry stays possible.
        if matches!(def.target, Target::Fov(_)) {
            super::ours(def.target, opt.written());
        }
        s.menu.note = Some(
            "Não foi possível salvar settings.ini. Confira o acesso ao arquivo e tente novamente."
                .into(),
        );
        tracing::warn!(path = %s.path.display(), %e, "settings: menu choice not saved");
        return;
    }
    if def.target == Target::RandomWeather {
        if let Some(pick) = to {
            if let Err(error) = super::set_random_weather(pick == 1) {
                let previous = opt.wanted.map_or("default", |i| def.choices[i].text);
                let _ = save_choice(&s.path, &mut s.file, def, previous);
                s.menu.note = Some(format!("Clima aleatório: {error}"));
                return;
            }
        }
    }
    // A deliberate in-game choice supersedes the value inherited at launch.
    opt.env = None;
    opt.wanted = to;
    let saved = format!("written to {}", s.path.display());
    let when = effective_when(s, &s.opts[o]);
    let opt = &mut s.opts[o];
    let when = match when {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, opt.written());
            if w == When::Now {
                "at once, by the layer"
            } else {
                "at the title's frame reset, which the layer asks for"
            }
            .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now {
                "at once"
            } else {
                "at once, by the title's frame reset"
            }
            .to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
    // A separate skin strength needs the runtime's automatic mask.
    // Enable it when the user explicitly selects a skin strength.
    if target == Target::NeuralTuning(4) && to.is_some_and(|i| def.choices[i].value >= 0.0) {
        if let Some(mask) = s
            .opts
            .iter()
            .position(|o| o.def.target == Target::NeuralTuning(5))
        {
            let opt = &s.opts[mask];
            if let Some(on) = opt.def.choices.iter().position(|c| c.value == 1.0) {
                if opt.written() != Some(1.0) {
                    change(s, mask, Some(on));
                    s.menu.note =
                        Some("Máscara automática ligada para aplicar a estrutura de pele.".into());
                }
            }
        }
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let count = word.chars().count();
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.chars().count() + 1 + count > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    // An unbroken path or identifier may exceed the panel width. Split it
    // on character boundaries so the renderer never loses its tail.
    lines
        .into_iter()
        .flat_map(|line| {
            let chars: Vec<char> = line.chars().collect();
            if chars.is_empty() {
                return vec![String::new()];
            }
            chars
                .chunks(width)
                .map(|part| part.iter().collect())
                .collect::<Vec<String>>()
        })
        .collect()
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    let text = text.into();
    let max = match column {
        LABEL_AT => Some((VALUE_AT - LABEL_AT - 1) as usize),
        VALUE_AT => Some((WHEN_AT - VALUE_AT - 1) as usize),
        WHEN_AT => Some((COLUMNS - WHEN_AT - 1) as usize),
        _ => None,
    };
    let text = if let Some(max) = max.filter(|&n| text.chars().count() > n) {
        format!(
            "{}...",
            text.chars().take(max.saturating_sub(3)).collect::<String>()
        )
    } else {
        text
    };
    Span { column, text, tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("agora", Tone::Now),
        When::Reset => ("agora, reinicia", Tone::Now),
        When::Start(_) => ("próxima vez", Tone::Later),
    }
}

// Keep the stored values unchanged. Only localize their presentation.
fn picture_value(target: Target, text: String) -> String {
    let n = text.trim_end_matches('%').parse::<f32>().ok();
    let experimental = match (target, n) {
        (Target::NeuralRenderingScale, Some(v)) => v > 100.0,
        (Target::NeuralTuning(1), Some(v)) => v > 3.0,
        (Target::NeuralTuning(2), Some(v)) => v > 4.0,
        (Target::NeuralTuning(4), Some(v)) => v > 2.0,
        (Target::NeuralTuning(3), Some(v)) => !(-1.0..=2.0).contains(&v),
        (Target::NeuralTuning(10), Some(v)) => v > 1.0,
        _ => false,
    };
    let value = display_value(text);
    if experimental {
        format!("{value} (experimental)")
    } else {
        value
    }
}

fn display_value(text: String) -> String {
    match text.as_str() {
        "on" => "ligado".into(),
        "off" => "desligado".into(),
        "default" => "padrão".into(),
        "auto" => "automático".into(),
        "low" => "baixo".into(),
        "medium" => "médio".into(),
        "high" => "alto".into(),
        "ultra" => "ultra".into(),
        "quality" => "qualidade".into(),
        "balanced" => "equilibrado".into(),
        "native" => "nativo".into(),
        "performance" => "desempenho".into(),
        "ultra quality" => "ultra qualidade".into(),
        "ultra performance" => "ultra desempenho".into(),
        "inherit" => "herdar".into(),
        "yes" => "sim".into(),
        "no" => "não".into(),
        "none" => "nenhum".into(),
        "keys" => "teclado".into(),
        "xbox" => "Xbox".into(),
        "playstation" => "PlayStation".into(),
        "click" => "clicar".into(),
        "hold" => "segurar direcional".into(),
        "holda" => "segurar A".into(),
        "tap" => "toque em A".into(),
        "auto (1.5s)" => "automático (1,5 s)".into(),
        "Game Default (TAAU)" => "Padrão do jogo (TAAU)".into(),
        "DLSS where the card has it, else FSR" => "DLSS ou FSR".into(),
        "full" => "completo".into(),
        "original" => "original".into(),
        "boost" => "reforçado".into(),
        "borderless" | "borderless fullscreen" => "sem bordas".into(),
        "windowed" => "janela".into(),
        "nvidia ngx" => "NVIDIA NGX".into(),
        "opennr" => "openNR".into(),
        "A legacy" | "A Legacy" | "A: Legacy" => "A Legado".into(),
        "B small fp8" | "B Small FP8" | "B: Small FP8" => "B Small FP8".into(),
        "1 level down" => "1 nível abaixo".into(),
        "2 levels down" => "2 níveis abaixo".into(),
        "Quality (67 %)" => "Qualidade (67%)".into(),
        "Balanced (58 %)" => "Equilibrado (58%)".into(),
        "Performance (50 %)" => "Desempenho (50%)".into(),
        "Style A" => "Estilo A".into(),
        "Style B" => "Estilo B".into(),
        "Style C" => "Estilo C".into(),
        "Always" => "Sempre".into(),
        "Before Framegen" => "Antes da geração".into(),
        "Blend" => "Mistura".into(),
        "Bounded ratio" => "Razão limitada".into(),
        "Careful" => "Cauteloso".into(),
        "Choose" => "Escolher".into(),
        "Classic" => "Clássico".into(),
        "Consistent" => "Consistente".into(),
        "Debug" => "Depuração".into(),
        "Edge-aware" => "Guiado por bordas".into(),
        "Error" => "Erro".into(),
        "Helper" => "Auxiliar".into(),
        "Info" => "Informação".into(),
        "Launchpad" => "Launchpad".into(),
        "Lumenite" => "Lumenite".into(),
        "Minimal" => "Mínimo".into(),
        "Native" => "Nativo".into(),
        "Off (safe mode)" => "Desligado (seguro)".into(),
        "On Present" => "Na apresentação".into(),
        "Relaxed" => "Flexível".into(),
        "Switch" => "Alternar".into(),
        "Warning" => "Aviso".into(),
        _ => {
            if let Some(inner) = text
                .strip_prefix("default (")
                .and_then(|v| v.strip_suffix(')'))
            {
                format!("Padrão ({})", display_value(inner.to_owned()))
            } else if text == "title" {
                "Jogo".into()
            } else if let Some(inner) = text
                .strip_prefix("title (")
                .and_then(|v| v.strip_suffix(')'))
            {
                format!("Jogo ({inner})")
            } else {
                text
            }
        }
    }
}

fn effect_text(when: When) -> String {
    match when {
        When::Now => "Aplica imediatamente.".into(),
        When::Reset => "Aplica imediatamente e recria os recursos do renderizador.".into(),
        When::Start(_) => "Aplica na próxima inicialização.".into(),
    }
}

fn title_bar(page: usize) -> Row {
    // Show two groups of tabs so the full launcher names fit on narrow overlays.
    let names = [
        "Tela",
        "Imagem",
        "Reconstrução",
        "NVIDIA e quadros",
        "Neural",
        "Câmera",
        "Mundo",
        "Controles",
    ];
    let range = if page < CAMERA_PAGE {
        0..CAMERA_PAGE
    } else {
        CAMERA_PAGE..PAGE_COUNT
    };
    let mut title = Vec::new();
    let mut column = 1;
    for i in range {
        let name = names[i];
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        let text = if i == page {
            format!("[{name}]")
        } else {
            name.to_owned()
        };
        let width = text.chars().count() as u16 + 1;
        title.push(span(column, text, tone));
        column += width;
    }
    row(Band::Title, title)
}

fn control_row_view(r: ControlRow) -> (&'static str, String, &'static str, &'static str) {
    match r {
        ControlRow::PerformancePanel => (
            "Painel de desempenho",
            control_choice_text(r, control_current_idx(r)),
            "agora",
            "Escolhe o painel oculto, simples, normal ou completo. O modo completo coleta tempos adicionais.",
        ),
        ControlRow::AimSensitivity => (
            "Sensibilidade da mira",
            format!("{:.4}", mnk::aim_sensitivity()),
            "agora",
            "Sensibilidade direta do mouse. Ajuste ao vivo com [ e ].",
        ),
        ControlRow::StickSensitivity => (
            "Sensibilidade do direcional",
            format!("{:.3}", mnk::stick_sensitivity()),
            "agora",
            "Velocidade do direcional direito ao mover o mouse na roda de armas.",
        ),
        ControlRow::InvertY => (
            "Inverter eixo Y",
            if mnk::invert_y() { "on" } else { "off" }.to_owned(),
            "agora",
            "Inverte a mira vertical do mouse.",
        ),
        ControlRow::SprintMode => (
            "Modo de corrida",
            mnk::sprint_mode().as_str().to_owned(),
            "agora",
            "Corrida automática por toque, segurar A ou clique no direcional.",
        ),
        ControlRow::KeyboardDriving => (
            "Direção pelo teclado",
            if mnk::keyboard_driving_setting() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "agora",
            "W/S acelera/freia, Shift/Ctrl inclina, Espaço freio, Q/E gira, G marcha. Altere aqui.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Centralização da câmera",
            match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }
            .to_owned(),
            if crate::vehicle::auto_center_hook_active() {
                "agora"
            } else {
                "próximo início"
            },
            "Câmera do veículo: automático após 1,5 s, desligado ou padrão ligado.",
        ),
        ControlRow::NativeActions => (
            "Ações nativas do PC",
            if mnk::native_actions_enabled() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "agora",
            "Roda troca armas, H faróis, G arremessa, X ombro, Ctrl mergulho, botão direito mira no carro.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Troca de armas pela roda",
            if mnk::wheel_weapon_switch_enabled() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "agora",
            "A roda alterna armas e itens. Mapas e menus continuam iguais.",
        ),
        ControlRow::AutoPadLayout => (
            "Layout automático",
            if mnk::auto_pad_layout_enabled() {
                "on"
            } else {
                "off"
            }
            .to_owned(),
            "agora",
            "Adapta teclas a pé ao controle. Desligado usa os botões mapeados.",
        ),
        ControlRow::PromptStyle => (
            "Ícones dos botões",
            mnk::prompt_mode().as_str().to_owned(),
            "próximo início",
            "Ícones na tela: automático, teclado, Xbox ou PlayStation.",
        ),
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            (m.label, mnk::format_binding(m.key), "remapear", m.about)
        }
        ControlRow::ResetDefaults => (
            "Restaurar controles",
            "pressione Enter".to_owned(),
            "agora",
            "Restaura os controles de mouse e teclado em bindings.ini.",
        ),
    }
}

fn control_display(row: ControlRow, value: String) -> String {
    let preferred = match row {
        ControlRow::AimSensitivity => mnk::preferred_control_text("AimSensitivity"),
        ControlRow::StickSensitivity => mnk::preferred_control_text("Sensitivity"),
        ControlRow::InvertY => mnk::preferred_control_text("InvertY"),
        ControlRow::SprintMode => mnk::preferred_control_text("SprintMode"),
        ControlRow::KeyboardDriving => mnk::preferred_control_text("KeyboardDriving"),
        ControlRow::VehicleAutoCenter => mnk::preferred_control_text("VehicleAutoCenter"),
        ControlRow::NativeActions => mnk::preferred_control_text("NativeActions"),
        ControlRow::WheelWeaponSwitch => mnk::preferred_control_text("WheelWeaponSwitch"),
        ControlRow::AutoPadLayout => mnk::preferred_control_text("AutoPadLayout"),
        ControlRow::PromptStyle => mnk::preferred_control_text("Prompts"),
        ControlRow::Bind(i) => Some(mnk::preferred_binding_text(mnk::CONTROLS[i].key)),
        ControlRow::PerformancePanel | ControlRow::ResetDefaults => None,
    };
    let label = display_value(value.clone());
    if preferred.as_deref() == Some(value.as_str()) {
        format!("Padrão ({label})")
    } else {
        label
    }
}

fn show_controls(s: &State) {
    let list = control_rows();
    let at = s.menu.cursor[CONTROLS_PAGE].min(list.len().saturating_sub(1));
    let top = s.menu.top[CONTROLS_PAGE];
    let mut rows = Vec::new();
    rows.push(title_bar(CONTROLS_PAGE));
    rows.push(row(
        Band::Plain,
        vec![
            span(
                1,
                "Mouse e teclado ao vivo. No jogo, selecione o esquema Clássico.",
                Tone::Dim,
            ),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());

    for slot in 0..VISIBLE {
        let Some(&item) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = top + slot == at;
        let (label, value, when, _) = control_row_view(item);
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let when_tone = match when {
            "próximo início" => Tone::Later,
            "remapear" => Tone::Dim,
            _ => Tone::Now,
        };
        let mut spans = vec![span(LABEL_AT, label, label_tone)];
        if selected && s.menu.rebind.is_some() {
            spans.push(span(VALUE_AT, "[ Pressione uma tecla ]", Tone::Later));
            spans.push(span(WHEN_AT, "aguardando", Tone::Later));
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            spans.push(span(
                VALUE_AT,
                format!(
                    "< {} >",
                    control_display(item, control_choice_text(item, e))
                ),
                Tone::Value,
            ));
            spans.push(span(WHEN_AT, when, when_tone));
        } else {
            spans.push(span(VALUE_AT, control_display(item, value), Tone::Value));
            spans.push(span(WHEN_AT, when, when_tone));
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }

    rows.push(rule());
    let about_text = list.get(at).map_or("", |&item| control_row_view(item).3);
    let mut about = wrap(about_text, (COLUMNS - 2) as usize);
    if about.len() < ABOUT_ROWS {
        about.resize(ABOUT_ROWS, String::new());
    }
    for line in about {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }

    let effect_text = if s.menu.rebind.is_some() {
        "Pressione uma tecla ou botão do mouse para atribuir. Esc cancela. Delete limpa.".to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        format!(
            "Padrão {}. Aplica imediatamente e salva em bindings.ini.",
            display_value(mnk::preferred_binding_text(mnk::CONTROLS[i].key))
        )
    } else {
        "As alterações de controles são salvas em bindings.ini. Confira acima quando cada opção se aplica.".to_owned()
    };
    let mut effect = wrap(&effect_text, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(
            Band::Plain,
            vec![span(
                1,
                line,
                if s.menu.rebind.is_some() {
                    Tone::Later
                } else {
                    Tone::Now
                },
            )],
        ));
    }

    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => format!("Arquivo {}", p.display()),
        None => "Inativo. Mouse e teclado desativados por GBTHEFLASH_MNK=0, Enabled=0 ou bindings.ini inválido.".to_owned(),
    });
    let max_status = (COLUMNS - 2) as usize;
    let status = if status.chars().count() > max_status {
        let tail: String = status
            .chars()
            .rev()
            .take(max_status - 3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("...{tail}")
    } else {
        status
    };
    rows.push(row(Band::Plain, vec![span(1, status, Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.rebind.is_some() {
        "Pressione tecla ou botão   Esc cancelar   Delete limpar"
    } else if s.menu.edit.is_some() {
        "Esq./Dir. escolher   A/Enter aplicar   B/Esc cancelar"
    } else {
        "Cima/Baixo mover  Esq./Dir. aba  Enter editar  Esc fechar  F10 ocultar"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &mut State) {
    let page = s.menu.page;
    let previous = s.menu.slider.take();
    if page == CONTROLS_PAGE {
        show_controls(s);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let mut rows = Vec::new();
    let mut sliders = Vec::new();
    rows.push(title_bar(page));
    let about_page = match page {
        CAMERA_PAGE => {
            "FOV por visão. Ajuste em graus horizontais a 16:9. Padrão usa a câmera do jogo."
                .to_owned()
        }
        UPSCALING_PAGE => "Escala, perfil e nitidez de DLSS, XeSS e FSR, nessa ordem.".to_owned(),
        NEURAL_PAGE => {
            let status = gbtheflash_gpu::dlss::nr::status();
            if status.is_empty() {
                "Reconstrução, nitidez, raios e geração de quadros.".to_owned()
            } else {
                // Leave the rightmost columns free for the option counter.
                let limit = usize::from(WHEN_AT + 5 - 1);
                if status.chars().count() > limit {
                    format!("{}...", status.chars().take(limit - 3).collect::<String>())
                } else {
                    status
                }
            }
        }
        NVIDIA_PAGE => "Raios, reflexos e geração de quadros.".to_owned(),
        0 => "Tela, HDR, limite de quadros e sincronização.".to_owned(),
        WORLD_PAGE => "Densidade, distância e detalhe dos recursos do mundo.".to_owned(),
        _ => {
            "Exposição, nitidez e efeitos de imagem. Veja a ajuda da opção selecionada.".to_owned()
        }
    };
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        if matches!(opt.def.target, Target::Fov(_)) {
            let edit = s.menu.edit.filter(|_| selected);
            sliders.push((rows.len(), top + slot, o));
            rows.push(fov::row(opt, selected, edit));
            continue;
        }
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, opt.def.label, label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "ambiente", Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", picture_value(opt.def.target, opt.text(pick(e)))),
                    Tone::Value,
                ));
                let (w, t) = when_text(effective_when(s, opt));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(
                    VALUE_AT,
                    picture_value(opt.def.target, opt.text(opt.wanted)),
                    Tone::Value,
                ));
                let (w, t) = when_text(effective_when(s, opt));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    s.menu.slider = fov::Slider::visible(previous, &sliders, at, s.menu.edit.is_some());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    rows.push(row(
        Band::Plain,
        vec![span(
            1,
            selected.map_or_else(|| "Ajuda".to_owned(), |o| format!("Ajuda: {}", o.def.label)),
            Tone::Heading,
        )],
    ));
    let mut about = selected.map_or_else(Vec::new, |o| {
        let detail = super::context_help::description(o.def.key)
            .or_else(|| super::nvidia_help::detail(o.def.key))
            .unwrap_or(o.def.about);
        let width = (COLUMNS - 2) as usize;
        let mut lines = wrap(detail, width);
        let impact = super::context_help::impact(o.def.key);
        if !impact.is_empty() {
            lines.extend(wrap(impact, width));
        }
        let pick = s.menu.edit.map_or(o.wanted, pick);
        let value = pick.map(|i| o.def.choices[i].value);
        let consequence = super::context_help::choice(o.def.key, value);
        if !consequence.is_empty() {
            lines.extend(wrap(consequence, width));
        }
        if matches!(
            o.def.target,
            Target::UpscalerScale | Target::BackendScale(_)
        ) && let Some(i) = pick
            && let Some((input, output)) =
                gbtheflash_gpu::dlss::preview_size(o.def.choices[i].value)
        {
            lines.push(format!(
                "Estimativa {}x{} > {}x{} (alinhada).",
                input[0], input[1], output[0], output[1]
            ));
        }
        lines
    });
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                format!("Definido por {var}={text} no ambiente. O valor do arquivo fica inativo."),
                Tone::Fixed,
                if o.def.target == Target::UpscalerScale {
                    super::ours_status(o.def.target)
                } else {
                    String::new()
                },
            ),
            _ => {
                let when = effective_when(s, o);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted.is_none() && o.profile.is_some() {
                    format!(
                        "Perfil PS5 Pro nesta sessão: {}.",
                        display_value(o.text(o.profile))
                    )
                } else if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    format!("Nesta sessão: {}.", display_value(o.text(o.running)))
                } else {
                    super::ours_status(o.def.target)
                };
                (effect_text(when), tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.menu.note.is_none()
        && s.manager.is_none()
        && selected.is_some_and(|o| o.def.target.in_block())
    {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                "Sem suporte nesta versão. As opções do jogo permanecem inalteradas.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some()
        && selected.is_some_and(|o| matches!(o.def.target, Target::Fov(_)))
    {
        "Esq./Dir. ajustar   Baixo restaurar   Enter salvar   Esc cancelar"
    } else if s.menu.edit.is_some() {
        "Esq./Dir. escolher   Enter aplicar   Esc cancelar"
    } else {
        "Cima/Baixo mover   Esq./Dir. aba   Enter alterar   Esc fechar   F10 ocultar"
    };
    rows.push(row(Band::Plain, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

#[cfg(test)]
mod tests {
    use super::super::file;
    use super::*;

    #[test]
    fn every_setting_fits_the_panel_and_has_one_page() {
        use gbtheflash_game::settings::SETTINGS;
        for def in SETTINGS.iter() {
            if matches!(def.target, Target::PortMod(_)) {
                continue;
            }
            assert!(
                def.label.chars().count() <= usize::from(VALUE_AT - LABEL_AT - 1),
                "{}: {}",
                def.key,
                def.label
            );
            let expected = usize::from(
                def.page == Page::Picture
                    && !def.at_launch()
                    && !def.ini_only()
                    && !matches!(def.target, Target::PortMod(_)),
            );
            assert_eq!(
                (0..CONTROLS_PAGE)
                    .filter(|&page| setting_on_tab(page, def))
                    .count(),
                expected,
                "{}",
                def.key
            );
            let detail = super::super::nvidia_help::detail(def.key).unwrap_or(def.about);
            let lines = wrap(detail, usize::from(COLUMNS - 2));
            assert!(
                lines.len() <= ABOUT_ROWS,
                "{}: {} lines",
                def.key,
                lines.len()
            );
            assert!(
                lines
                    .iter()
                    .all(|line| line.chars().count() <= usize::from(COLUMNS - 2))
            );
            for choice in def.choices {
                let value = display_value(choice.text.to_owned());
                assert!(
                    value.chars().count() + 4 <= usize::from(WHEN_AT - VALUE_AT - 1),
                    "{}: {value}",
                    def.key
                );
            }
        }
        for page in 0..PAGE_COUNT {
            let title = title_bar(page);
            for pair in title.spans.windows(2) {
                assert!(
                    usize::from(pair[0].column) + pair[0].text.chars().count()
                        < usize::from(pair[1].column)
                );
            }
            let last = title.spans.last().unwrap();
            assert!(usize::from(last.column) + last.text.chars().count() <= usize::from(COLUMNS));
        }
    }

    #[test]
    fn contextual_help_covers_every_visible_setting_without_truncation() {
        use gbtheflash_game::settings::SETTINGS;
        for def in SETTINGS
            .iter()
            .filter(|d| d.page == Page::Picture && !d.at_launch() && !d.ini_only())
        {
            let detail = super::super::context_help::description(def.key)
                .or_else(|| super::super::nvidia_help::detail(def.key))
                .unwrap_or(def.about);
            for value in std::iter::once(None).chain(def.choices.iter().map(|c| Some(c.value))) {
                let mut lines = wrap(detail, usize::from(COLUMNS - 2));
                let impact = super::super::context_help::impact(def.key);
                if !impact.is_empty() {
                    lines.extend(wrap(impact, usize::from(COLUMNS - 2)));
                }
                let consequence = super::super::context_help::choice(def.key, value);
                if !consequence.is_empty() {
                    lines.extend(wrap(consequence, usize::from(COLUMNS - 2)));
                }
                assert!(lines.len() <= ABOUT_ROWS, "{}: {lines:?}", def.key);
            }
        }
    }

    #[test]
    fn wrapping_and_display_preserve_portuguese_and_long_identifiers() {
        assert_eq!(wrap("Câmera em veículo", 9), ["Câmera em", "veículo"]);
        assert_eq!(wrap("áéíóúçãõ", 3), ["áéí", "óúç", "ãõ"]);
        assert_eq!(display_value("Quality (67 %)".into()), "Qualidade (67%)");
        assert_eq!(display_value("default (full)".into()), "Padrão (completo)");
        assert_eq!(span(1, "Câmera", Tone::Text).text, "Câmera");
    }

    #[test]
    fn control_labels_fit_and_values_are_localized() {
        for control in mnk::CONTROLS {
            assert!(
                control.label.chars().count() <= usize::from(VALUE_AT - LABEL_AT - 1),
                "{}",
                control.key
            );
        }
        assert_eq!(display_value("on".into()), "ligado");
        assert_eq!(display_value("off".into()), "desligado");
        assert_eq!(display_value("holda".into()), "segurar A");
        assert_eq!(display_value("keys".into()), "teclado");
    }

    #[test]
    fn every_neural_option_is_in_the_neural_tab_only() {
        use gbtheflash_game::settings::SETTINGS;
        let neural: Vec<_> = SETTINGS
            .iter()
            .filter(|s| s.key.starts_with("neural_"))
            .collect();
        assert!(!neural.is_empty());
        for def in neural {
            assert_eq!(def.page, Page::Picture, "{}", def.key);
            assert!(setting_on_tab(NEURAL_PAGE, def), "{}", def.key);
            assert!(!setting_on_tab(NVIDIA_PAGE, def), "{}", def.key);
            assert_eq!(
                (0..PAGE_COUNT)
                    .filter(|&page| setting_on_tab(page, def))
                    .count(),
                1,
                "{}",
                def.key
            );
        }
    }

    #[test]
    fn nvidia_tab_partitions_picture_settings_without_changing_ini_keys() {
        use gbtheflash_game::settings::SETTINGS;
        for def in SETTINGS.iter().filter(|s| {
            s.page == Page::Picture
                && !s.at_launch()
                && !s.ini_only()
                && !matches!(s.target, Target::PortMod(_))
        }) {
            assert_eq!(
                (0..CONTROLS_PAGE)
                    .filter(|&page| setting_on_tab(page, def))
                    .count(),
                1,
                "{}",
                def.key
            );
        }
        for key in [
            "neural_rendering",
            "neural_rendering_backend",
            "neural_rendering_model",
            "neural_rendering_scale",
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert!(setting_on_tab(NEURAL_PAGE, def), "{key}");
            assert_eq!(def.page, Page::Picture);
        }
        for key in [
            "dlss_preset",
            "upscaler_sharpening",
            "fsr_sharpening",
            "xess_sharpening",
            "xess_preset",
            "xess_sharpener",
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert!(setting_on_tab(UPSCALING_PAGE, def), "{key}");
        }
        for key in [
            "ray_reconstruction",
            "rr_preset",
            "frame_generation",
            "frame_generator",
            "reflex",
        ] {
            let def = SETTINGS.iter().find(|s| s.key == key).unwrap();
            assert!(setting_on_tab(NVIDIA_PAGE, def), "{key}");
        }
        assert_eq!(
            [
                upscaling_group("dlss_preset"),
                upscaling_group("xess_preset"),
                upscaling_group("fsr_sharpening")
            ],
            [Some(0), Some(1), Some(2)]
        );
        assert_eq!(PAGE_COUNT, CONTROLS_PAGE + 1);
    }

    fn open_menu() -> State {
        State {
            path: Default::default(),
            file: file::File::parse(""),
            opts: Vec::new(),
            menu: Menu {
                open: true,
                ..Menu::default()
            },
            manager: None,
            live: false,
            applied: false,
        }
    }

    #[test]
    fn automatic_pad_layout_is_one_switch_outside_the_action_list() {
        let rows = control_rows();
        assert_eq!(
            rows.iter()
                .filter(|r| matches!(r, ControlRow::AutoPadLayout))
                .count(),
            1
        );
        assert_eq!(control_choice_count(ControlRow::AutoPadLayout), 2);
        assert_eq!(control_choice_text(ControlRow::AutoPadLayout, 0), "off");
        assert_eq!(control_choice_text(ControlRow::AutoPadLayout, 1), "on");
        assert!(!mnk::CONTROLS.iter().any(|m| m.key == "AutoPadLayout"));
    }

    #[test]
    fn close_returns_gameplay_at_the_deadline_and_tracks_only_the_original_press() {
        for (action, keys) in [
            (TOGGLE, &[0x79][..]),
            (BACK, &[0x1b][..]),
            (PAD_BACK, &[][..]),
        ] {
            let mut s = open_menu();
            // Controls accepts Back without a settings file or picture rows.
            s.menu.page = CONTROLS_PAGE;
            assert!(poll(&mut s, action, true, keys));
            assert!(!s.menu.open);
            assert!(poll(&mut s, action, true, keys));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            let mut moving = keys.to_vec();
            moving.push(b'W');
            assert!(!poll(&mut s, action | UP, true, &moving));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, action);
            assert!(!poll(&mut s, UP, true, b"W"));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, 0, false, &[]));
            assert!(!poll(&mut s, BACK, true, &[0x1b]));
        }
    }

    #[test]
    fn closing_back_follows_only_continuous_visible_connections() {
        use crate::modules::gameinput::back_sample;
        let sample = |reports: &[(u64, bool)]| back_sample(true, Some((1, true)), true, reports);
        let hid = sample(&[(8, true)]);
        let replaced = sample(&[(7, true), (8, false)]);
        let disconnected = sample(&[(7, true)]);
        let overlap = back_sample(false, Some((1, true)), false, &[(8, true)]);
        let host = back_sample(false, Some((1, true)), false, &[]);
        let script = back_sample(false, None, true, &[]);
        let script_on_idle_pad = back_sample(false, Some((1, false)), true, &[]);
        assert_eq!(script_on_idle_pad.held, SCRIPT_BACK);
        let both = back_sample(false, Some((1, true)), true, &[]);
        assert_eq!(hid.held, PAD_BACK << 4);
        assert_eq!(sample(&[(7, false), (8, true)]).held, 0);
        assert_eq!(both.held, PAD_BACK | SCRIPT_BACK);
        assert_eq!(overlap.held, PAD_BACK | (PAD_BACK << 4));
        let read =
            |s: &mut State, b: BackPads| poll_with_pad_ids(s, b.held, b.held != 0, &[], b.ids);
        for (first, next, last, taken) in [
            (hid, hid, hid, true),
            (hid, replaced, replaced, false),
            (hid, replaced, hid, false),
            (hid, disconnected, disconnected, false),
            (overlap, host, host, true),
            (overlap, hid, hid, true),
            (host, both, script, false),
            (script, both, host, false),
            (script_on_idle_pad, both, host, false),
            (both, script, script, true),
            (
                host,
                host,
                back_sample(false, Some((2, true)), false, &[]),
                false,
            ),
            (both, hid, hid, false),
        ] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(read(&mut s, first));
            assert!(!s.menu.open);
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now() + Duration::from_secs(3600);
            assert!(read(&mut s, next));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!read(&mut s, last));
            assert_eq!(
                s.menu.swallow.is_some(),
                taken,
                "{first:?} -> {next:?} -> {last:?}"
            );
        }
    }

    fn poll_back(s: &mut State, sources: u32) -> bool {
        let keys: &[u8] = if sources & BACK != 0 { &[0x1b] } else { &[] };
        poll(s, sources, sources != 0, keys)
    }

    #[test]
    fn back_handoff_without_a_neutral_poll_keeps_only_the_grace_period() {
        for (first, second) in [
            (BACK, PAD_BACK),
            (PAD_BACK, BACK),
            (PAD_BACK, PAD_BACK << 1),
        ] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first));
            assert!(!s.menu.open);
            assert!(poll_back(&mut s, second));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn back_handoff_during_overlap_waits_only_for_continuous_closing_presses() {
        for (first, second) in [
            (BACK, PAD_BACK),
            (PAD_BACK, BACK),
            (PAD_BACK << 4, PAD_BACK << 1),
        ] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, first);
            assert!(!poll_back(&mut s, second));
            assert!(s.menu.swallow.is_none());

            // Both closed together. Once released, the first button cannot
            // take over again when the second is finally released.
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            assert!(poll_back(&mut s, first | second));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll_back(&mut s, second));
            assert!(!poll_back(&mut s, first | second));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, second);
            assert!(!poll_back(&mut s, first));
            assert!(s.menu.swallow.is_none());
        }
    }

    #[test]
    fn back_handoff_does_not_turn_edit_cancel_into_a_second_navigation_press() {
        let mut s = open_menu();
        // Redraw an in-memory settings row without loading live bindings.
        s.opts = crate::settings::options(&s.path, &s.file);
        s.opts.retain(|o| o.def.key == "reflection_quality");
        s.menu.page = TEST_PAGE;
        s.menu.edit = Some(0);
        assert!(poll_back(&mut s, PAD_BACK));
        assert!(s.menu.open && s.menu.edit.is_none());
        let mut ids = [0; BACK_PADS];
        ids[0] = 7;
        assert!(poll_with_pad_ids(&mut s, PAD_BACK, true, &[], ids));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, PAD_BACK | BACK));
        assert!(poll_back(&mut s, BACK));
        assert!(s.menu.open);
        assert!(poll_back(&mut s, 0));
        assert!(poll_back(&mut s, BACK));
        assert!(!s.menu.open);
    }

    #[test]
    fn a_neutral_poll_releases_immediately_but_drift_and_unrelated_holds_are_bounded() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(!poll(&mut s, 0, false, &[]));
        assert!(!poll(&mut s, 0, true, b"W"));

        // A trigger or mild drift contributes only to "anything". Larger
        // left-stick drift also contributes a menu direction.
        for (held, keys) in [
            (0, &[][..]),
            (UP, &[][..]),
            (0, &b"W"[..]),
            (BACK, &[0x1b][..]),
        ] {
            let mut s = open_menu();
            assert!(poll(&mut s, TOGGLE | held, true, &[0x79]));
            assert!(poll(&mut s, held, true, keys));
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll(&mut s, held, true, keys));
            assert!(s.menu.swallow.is_none());
            assert!(!poll(&mut s, held, true, keys));
        }
    }

    #[test]
    fn reopening_cancels_the_previous_hold_and_a_new_back_press_is_not_the_old_one() {
        let mut s = open_menu();
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(poll(&mut s, 0, true, &[]));
        assert!(poll(&mut s, TOGGLE, true, &[0x79]));
        assert!(s.menu.open && s.menu.swallow.is_none());
        assert!(poll(&mut s, 0, false, &[]));
        s.menu.page = CONTROLS_PAGE;
        assert!(poll(&mut s, PAD_BACK, true, &[]));
        assert!(poll(&mut s, 0, true, &[]));
        s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
        assert!(!poll(&mut s, PAD_BACK, true, &[]));
    }

    #[test]
    fn escape_cancels_even_when_confirm_releases_in_the_same_poll() {
        for confirm in [0, CONFIRM] {
            let mut s = open_menu();
            s.menu.rebind = Some(Rebind {
                control_idx: 0,
                wait_release: true,
                ignored: Vec::new(),
            });
            assert!(poll(&mut s, CONFIRM, true, &[0x0d]));
            assert!(poll(&mut s, confirm | BACK, true, &[0x1b]));
            assert!(s.menu.open && s.menu.rebind.is_none());
            assert_eq!(s.menu.note.as_deref(), Some("Atribuição cancelada."));
            assert!(poll(&mut s, BACK, true, &[0x1b, b'K']));
            assert!(s.menu.open && s.menu.rebind.is_none());
        }
    }

    #[test]
    fn escape_beats_a_fresh_key_and_click_on_release_or_during_rebind() {
        use windows_sys::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN;

        // The bindings store and mouse queue are process-wide. An empty file
        // loads built-in defaults. Block the atomic writer even on regression.
        const CHILD: &str = "GBTHEFLASH_TEST_REBIND_ESCAPE";
        let Some(root) = std::env::var_os(CHILD) else {
            let root =
                std::env::temp_dir().join(format!("gbtheflash-rebind-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let path = root.join("bindings.ini");
            std::fs::File::create_new(&path).unwrap();
            let blocker = path.with_extension("ini.new");
            std::fs::create_dir(&blocker).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    std::thread::current().name().unwrap(),
                    "--nocapture",
                ])
                .env(CHILD, &root)
                .env("GBTHEFLASH_MNK", "1")
                .env("GBTHEFLASH_MNK_BINDINGS", &path)
                .env("GBTHEFLASH_DATA_DIR", &path)
                .output();
            std::fs::remove_dir(blocker).unwrap();
            std::fs::remove_file(path).unwrap();
            std::fs::remove_dir(root).unwrap();
            let output = output.unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        };
        let root = std::path::PathBuf::from(root);
        let path = root.join("bindings.ini");
        assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
        assert_eq!(
            std::env::var_os("GBTHEFLASH_MNK_BINDINGS").as_deref(),
            Some(path.as_os_str())
        );
        assert!(path.is_file() && path.with_extension("ini.new").is_dir());
        assert_eq!(mnk::bindings_path(), Some(path));

        for (capturing, click) in [(false, false), (true, false), (true, true)] {
            let mut s = open_menu();
            s.menu.page = CONTROLS_PAGE;
            s.menu.cursor[CONTROLS_PAGE] = control_rows()
                .iter()
                .position(|r| matches!(r, ControlRow::Bind(0)))
                .unwrap();
            assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W']));
            assert!(s.menu.rebind.as_ref().unwrap().wait_release);
            if capturing {
                assert!(poll(&mut s, 0, true, b"W"));
                assert!(!s.menu.rebind.as_ref().unwrap().wait_release);
            }
            if click {
                assert_eq!(
                    mnk::window_message(std::ptr::null_mut(), WM_LBUTTONDOWN, 0, 0),
                    Some(0)
                );
            }
            // K precedes Escape so ordinary first-key selection would try to save.
            assert!(poll(&mut s, BACK, true, &[b'W', b'K', 0x1b]));
            assert!(s.menu.open && s.menu.rebind.is_none());
            // A save attempt, including a failed one, reports a different note.
            assert_eq!(s.menu.note.as_deref(), Some("Atribuição cancelada."));
            assert_eq!(mnk::take_rebind_mouse_vk(), None);
            assert!(poll(&mut s, BACK, true, &[b'W', b'K', 0x1b]));
            assert!(s.menu.open);

            // Start another edit without releasing W or K. Neither key nor
            // the cancelled click may complete it, even after both keys lift.
            assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W', b'K']));
            assert!(poll(&mut s, 0, true, b"WK"));
            assert!(poll(&mut s, 0, true, b"WK"));
            assert!(poll(&mut s, 0, false, &[]));
            let rb = s.menu.rebind.as_mut().unwrap();
            assert!(!rb.wait_release);
            assert_eq!(rb.next_key(b"K"), Some(b'K'));
            assert!(poll(&mut s, BACK, true, &[0x1b]));
            assert_eq!(s.menu.note.as_deref(), Some("Atribuição cancelada."));
        }
    }

    #[test]
    fn rebind_ignores_preexisting_keys_and_f10_can_always_close() {
        let mut s = open_menu();
        s.menu.rebind = Some(Rebind {
            control_idx: 0,
            wait_release: true,
            ignored: Vec::new(),
        });
        assert!(poll(&mut s, CONFIRM, true, &[0x0d, b'W']));
        assert!(poll(&mut s, 0, true, b"W"));
        let rb = s.menu.rebind.as_mut().unwrap();
        assert!(!rb.wait_release);
        assert_eq!(rb.next_key(b"W"), None);
        assert_eq!(rb.next_key(&[b'W', 0x10, b'K']), Some(b'K'));
        assert_eq!(rb.next_key(&[]), None);
        assert_eq!(rb.next_key(b"W"), Some(b'W'));
        // Escape cancels the rebind. A held Escape must not close the menu too.
        assert!(poll(&mut s, BACK, true, &[0x1b]));
        assert!(s.menu.open && s.menu.rebind.is_none());
        assert!(poll(&mut s, BACK, true, &[0x1b]));
        assert!(s.menu.open);
        assert!(poll(&mut s, BACK | TOGGLE, true, &[0x1b, 0x79]));
        assert!(!s.menu.open);
        for wait_release in [false, true] {
            let mut s = open_menu();
            s.menu.rebind = Some(Rebind {
                control_idx: 0,
                wait_release,
                ignored: Vec::new(),
            });
            assert!(poll(&mut s, CONFIRM | TOGGLE, true, &[0x0d, 0x79]));
            assert!(!s.menu.open && s.menu.rebind.is_none());
            s.menu.swallow.as_mut().unwrap().deadline = Instant::now();
            assert!(!poll(&mut s, TOGGLE, true, &[0x79]));
            assert_eq!(s.menu.swallow.as_ref().unwrap().sources, TOGGLE);
            assert!(!poll(&mut s, CONFIRM, true, &[0x0d]));
        }
    }

    #[test]
    fn reflection_quality_waits_for_restart_in_both_directions() {
        use crate::settings::{BLOCK_SIZE, applying, load};
        use gbtheflash_game::settings::SETTINGS;
        use std::sync::atomic::Ordering;

        // load and applying touch process-wide settings shared with other tests.
        const CHILD: &str = "GBTHEFLASH_TEST_REFLECTION_RESTART";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    std::thread::current().name().unwrap(),
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        let root =
            std::env::temp_dir().join(format!("gbtheflash-reflections-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        std::fs::write(&path, "[untested]\nreflection_quality = low\n").unwrap();
        let apply = |title: i32| {
            let mut block = [0u8; BLOCK_SIZE];
            block[0x4c4..0x4c8].copy_from_slice(&title.to_le_bytes());
            // SAFETY: this test owns a complete, writable settings block.
            unsafe { applying(block.as_mut_ptr()) };
            i32::from_le_bytes(block[0x4c4..0x4c8].try_into().unwrap())
        };
        load(path.clone());
        assert_eq!(apply(0), 0);
        let def = SETTINGS
            .iter()
            .find(|o| o.key == "reflection_quality")
            .unwrap();
        let pick = |value: &str| Some(def.choices.iter().position(|c| c.text == value).unwrap());
        let save_for_next_start = |value: &str| {
            let mut guard = state();
            let s = guard.as_mut().unwrap();
            s.live = true;
            let row = s
                .opts
                .iter()
                .position(|o| o.def.key == "reflection_quality")
                .unwrap();
            change(s, row, pick(value));
            let opt = &s.opts[row];
            assert_eq!(when_text(opt.when(s.live)).0, "próxima vez");
            assert_ne!(opt.wanted, opt.running);
            assert_eq!(opt.queued, None);
            assert!(!QUEUED.load(Ordering::Acquire));
        };

        // Raising and lowering the setting writes its saved choice without
        // changing the running frame. The following load applies each value.
        save_for_next_start("ultra");
        assert_eq!(apply(0), 0);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[untested]\nreflection_quality = ultra\n"
        );
        load(path.clone());
        assert_eq!(apply(1), 3);

        save_for_next_start("low");
        assert_eq!(apply(1), 3);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[untested]\nreflection_quality = low\n"
        );
        load(path.clone());
        assert_eq!(apply(1), 0);

        let mut guard = state();
        let s = guard.as_mut().unwrap();
        s.live = true;
        for (key, when) in [
            ("mirror_quality", When::Reset),
            ("particle_quality", When::Now),
        ] {
            let i = s.opts.iter().position(|o| o.def.key == key).unwrap();
            assert_eq!(s.opts[i].when(s.live), when);
            change(s, i, Some(1));
            assert_eq!(s.opts[i].queued, Some(Some(1)));
            assert!(QUEUED.swap(false, Ordering::AcqRel));
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn rain_fix_has_two_states_and_defaults_to_on() {
        let mut s = open_menu();
        s.path =
            std::env::temp_dir().join(format!("gbtheflash-rain-menu-{}.ini", std::process::id()));
        let contents = "[picture]\nrain_fix = default\n; keep\n";
        std::fs::write(&s.path, contents).unwrap();
        s.file = file::File::parse(contents);
        s.opts = crate::settings::options(&s.path, &s.file);
        let i = s
            .opts
            .iter()
            .position(|o| o.def.target == Target::RainFix)
            .unwrap();
        assert!(on_page(&s, 1).contains(&i));
        assert_eq!(s.opts[i].when(false), When::Now);
        assert_eq!(s.opts[i].written(), Some(1.0));
        assert!(hidden(s.opts[i].def, 0));
        assert!(!hidden(s.opts[i].def, 1) && !hidden(s.opts[i].def, 2));
        for (pick, expected) in [(Some(0), Some(false)), (Some(1), Some(true))] {
            change(&mut s, i, pick);
            assert_eq!(crate::settings::rain_fix(), expected);
            let saved = std::fs::read_to_string(&s.path).unwrap();
            assert!(saved.contains("; keep"));
            let reread = crate::settings::options(&s.path, &file::File::parse(&saved));
            assert_eq!(reread[i].running, pick);
        }
        std::fs::remove_file(s.path).unwrap();
    }

    #[test]
    fn neural_rendering_round_trips_launcher_and_f10_choices() {
        use crate::settings::options;
        use gbtheflash_gpu::dlss::nr;

        let mut s = open_menu();
        s.path =
            std::env::temp_dir().join(format!("gbtheflash-nr-menu-{}.ini", std::process::id()));
        let launcher = "[picture]\nneural_rendering = off\nneural_rendering_scale = 75%\n; keep\n";
        std::fs::write(&s.path, launcher).unwrap();
        s.file = file::File::parse(launcher);
        s.opts = options(&s.path, &s.file);
        let find = |target| s.opts.iter().position(|o| o.def.target == target).unwrap();
        let on = find(Target::NeuralRendering);
        let scale = find(Target::NeuralRenderingScale);
        for index in [on, scale] {
            let opt = &s.opts[index];
            assert!(on_page(&s, NEURAL_PAGE).contains(&index));
            assert!(wrap(opt.def.about, (COLUMNS - 2) as usize).len() <= ABOUT_ROWS);
            assert!(opt.def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT));
            assert_eq!(opt.when(false), When::Now);
            crate::settings::ours(opt.def.target, opt.written());
        }
        assert!(!nr::asked());
        assert_eq!(nr::scale(), 0.75);
        change(&mut s, on, Some(1));
        let half = s.opts[scale]
            .def
            .choices
            .iter()
            .position(|c| c.text == "50%")
            .unwrap();
        change(&mut s, scale, Some(half));
        assert!(nr::asked());
        assert_eq!(nr::scale(), 0.5);
        assert!(nr::status().chars().count() <= usize::from(COLUMNS - 2));
        let saved = std::fs::read_to_string(&s.path).unwrap();
        assert!(saved.contains("; keep"));
        let reread = options(&s.path, &file::File::parse(&saved));
        assert_eq!(reread[on].written(), Some(1.0));
        assert_eq!(reread[scale].written(), Some(0.5));
        change(&mut s, on, None);
        change(&mut s, scale, None);
        // Padrão restaura a preferência distribuída pelo PortGB, quando definida.
        let preferred_on =
            super::super::preferred(s.opts[on].def).map(|i| s.opts[on].def.choices[i].value);
        let preferred_scale = super::super::preferred(s.opts[scale].def)
            .map(|i| s.opts[scale].def.choices[i].value as f32)
            .unwrap_or(1.0);
        assert_eq!(nr::asked(), preferred_on == Some(1.0));
        assert_eq!(nr::scale(), preferred_scale);
        std::fs::remove_file(s.path).unwrap();
    }

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in [
            "depth_of_field",
            "vignette",
            "aim_vignette",
            "dark_edges",
            "heat_haze",
        ] {
            let def = gbtheflash_game::settings::SETTINGS
                .iter()
                .find(|s| s.key == key)
                .expect(key);
            let about = wrap(def.about, (COLUMNS - 2) as usize);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(
                def.about.to_ascii_lowercase().contains("experimental"),
                "{key}"
            );
            assert!(
                def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT),
                "{key}"
            );
        }
    }
}
