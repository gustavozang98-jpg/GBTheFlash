//! The layer's settings for the title (`gbtheflash_game::settings`): the
//! settings file beside the saves, the values it gives put into the
//! title's settings blocks at the title's own points, and the menu over
//! the game that changes them (F10, [`input`]).
//!
//! How a value reaches the title: at the entry of every
//! `frame_settings_mgr_apply` ([`applying`]), the block the title is about
//! to make current gets every value of ours, so the boot apply has them
//! before anything reads them. What this run puts in is fixed at the start
//! for an option that takes effect at the next start. An option that takes
//! effect while the title runs is changed the way the title's menu pages
//! change a setting: at the entry of the condition of the settings
//! manager's update ([`asking`]), which the title asks every frame, a copy
//! of the current block with the new value goes to the manager's set. The set keeps it as
//! pending, which the update then commits through the apply, or, for a
//! field of the title's restart list, as restart-pending with a frame
//! reset asked for, which the render thread commits at its next frame
//! boundary before it makes the renderer's resources again
//! (`gbtheflash_game::settings::When::Reset`).
//!
//! An option the title takes only at its start (the output size) is given
//! at the launch by its environment variable and is in neither the file nor
//! the menu (`gbtheflash_game::settings::Setting::at_launch`).

mod fidelity;
mod file;
mod menu;
mod status_pt;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use gbtheflash_game::hooks::SettingsManager;
use gbtheflash_game::settings::{
    BLOCK_SIZE, FovView, Kind, SETTINGS, ScreenEffect, Setting, Target, When, size, size_of,
};

pub(crate) use menu::first_person_hotkey;
pub use menu::{
    BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RIGHT, TOGGLE, UP, input, input_with_keys,
};
pub(crate) use menu::{BACK_PADS, BackPads, PAD_BACK, SCRIPT_BACK, input_with_pad_ids};

/// An option's value: one of its choices, or `None`, the title's own (the
/// layer's, for one of the layer's options).
type Pick = Option<usize>;

struct Opt {
    def: &'static Setting,
    /// The file's value.
    wanted: Pick,
    /// What this run puts into the title: the file's value at the start for
    /// an option that takes effect at the next start, the last one given to
    /// the title for one that takes effect at once.
    running: Pick,
    /// Fallback provided by the active startup profile.
    profile: Pick,
    /// A change of an option that takes effect at once, waiting for the
    /// manager's next update.
    queued: Option<Pick>,
    /// The title's own value as its blocks carry it where ours is not in
    /// them (read at its first apply for every option).
    title: Option<f64>,
    /// The environment's value, when a variable fixes the option: its text
    /// and the number.
    env: Option<(String, f64)>,
}

impl Opt {
    /// The number this run writes, if any.
    fn written(&self) -> Option<f64> {
        self.env.as_ref().map(|e| e.1).or_else(|| {
            self.running
                .or(self.profile)
                .map(|i| self.def.choices[i].value)
        })
    }

    /// When a change takes effect in this run. One of the layer's own
    /// options does not go through the title's settings manager.
    fn when(&self, live: bool) -> When {
        match self.def.when {
            When::Now | When::Reset if !live && self.def.target.in_block() => {
                When::Start("no hook of the condition of the settings manager's update")
            }
            When::Reset
                if matches!(
                    self.def.target,
                    Target::Upscaler
                        | Target::UpscalerScale
                        | Target::BackendScale(_)
                        | Target::XessPreset
                ) && !gbtheflash_gpu::dlss::live() =>
            {
                When::Start(
                    "none of DLSS, FSR and XeSS is there, or no hook of the title's frame reset",
                )
            }
            w => w,
        }
    }

    fn text(&self, pick: Pick) -> String {
        if pick.is_none() && matches!(self.def.target, Target::OutputSize { .. }) {
            return "Padrão do jogo".to_owned();
        }
        match pick {
            Some(i)
                if display_preferred(self.def) == Some(i)
                    && matches!(self.def.target, Target::Fov(_)) =>
            {
                format!("default ({}°)", self.def.choices[i].text)
            }
            Some(i) if display_preferred(self.def) == Some(i) => {
                format!("default ({})", self.def.choices[i].text)
            }
            None if let Some(i) = display_preferred(self.def) => {
                format!("default ({})", self.def.choices[i].text)
            }
            None if self.def.target == Target::RandomWeather => {
                match RANDOM_WEATHER_STATE.load(Ordering::Relaxed) {
                    2 => "default (on)".to_owned(),
                    1 => "default (off)".to_owned(),
                    _ => "default".to_owned(),
                }
            }
            None if matches!(self.def.target, Target::Fov(_)) => "Padrão".to_owned(),
            Some(i) if matches!(self.def.target, Target::Fov(_)) => {
                format!("{}°", self.def.choices[i].text)
            }
            Some(i)
                if matches!(self.def.target, Target::Upscaler)
                    && self.def.choices[i].text == "off" =>
            {
                "Game Default (TAAU)".to_owned()
            }
            Some(i) => self.def.choices[i].text.to_owned(),
            None if let Some(ours) = self.def.target.layer_default() => format!("default ({ours})"),
            None => match self.title {
                Some(v) => format!("title ({})", self.number(v)),
                None => "title".to_owned(),
            },
        }
    }

    /// A number as its choice's text if one has it.
    fn number(&self, v: f64) -> String {
        if let Some(c) = self.def.choices.iter().find(|c| (c.value - v).abs() < 1e-4) {
            return c.text.to_owned();
        }
        if let Target::OutputSize { .. } = self.def.target {
            let (w, h) = size_of(v);
            return format!("{w}x{h}");
        }
        let t = format!("{v:.3}");
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

struct State {
    path: PathBuf,
    file: file::File,
    opts: Vec<Opt>,
    menu: menu::Menu,
    /// The title's settings manager as the hooks found it, and whether its
    /// update is hooked (changes at once).
    manager: Option<&'static SettingsManager>,
    live: bool,
    /// The title's first apply was seen.
    applied: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// A change waits for the manager's update: the one thing the update's
/// hook reads while none does.
static QUEUED: AtomicBool = AtomicBool::new(false);
static APPLIED: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicBool = AtomicBool::new(false);
static RAW_BOOT_WANTED: AtomicBool = AtomicBool::new(false);
static RAW_REFUSAL: Mutex<Option<String>> = Mutex::new(None);

fn ask_raw_live(value: Option<f64>) {
    if !gbtheflash_gpu::rrraw::armed() {
        if value.is_some() {
            *RAW_REFUSAL.lock().unwrap_or_else(|e| e.into_inner()) =
                Some("Reinicie com reflexos brutos armados.".into());
        }
        return;
    }
    let wanted = value.map_or_else(|| RAW_BOOT_WANTED.load(Ordering::Relaxed), |v| v >= 0.5);
    let result = gbtheflash_gpu::rrraw::state::ask(Some(wanted));
    *RAW_REFUSAL.lock().unwrap_or_else(|e| e.into_inner()) =
        result.err().map(|e| format!("Troca recusada: {e}"));
}

pub fn raw_boot_ready() {
    RAW_BOOT_WANTED.store(gbtheflash_gpu::rrraw::wanted(), Ordering::Relaxed);
    let value = {
        let guard = state();
        guard
            .as_ref()
            .and_then(|s| s.opts.iter().find(|o| o.def.target == Target::RawRrLive))
            .and_then(Opt::written)
    };
    if value.is_some() {
        ask_raw_live(value);
    }
}

pub fn live() -> bool {
    LIVE.load(Ordering::Relaxed)
}
pub fn applied() -> bool {
    APPLIED.load(Ordering::Relaxed)
}

pub(crate) fn boot_upscaler() -> Option<u32> {
    let guard = state();
    guard
        .as_ref()?
        .opts
        .iter()
        .find(|o| o.def.target == Target::Upscaler)?
        .written()
        .map(|v| v as u32)
}

fn gi_ultra_allowed(opt_in: Option<&str>) -> bool {
    opt_in.is_some_and(|v| v.trim() == "1")
}

pub(crate) fn gi_ultra_requested() -> bool {
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REQUESTED
        .get_or_init(|| gi_ultra_allowed(std::env::var("GBTHEFLASH_RT_GI_ULTRA").ok().as_deref()))
}

fn clamp_gi_ultra(
    written: Option<f64>,
    title: Option<f64>,
    requested: bool,
    ready: bool,
) -> Option<f64> {
    if !(requested && ready) && written.or(title).is_some_and(|v| v >= 3.0) {
        return Some(2.0);
    }
    written
}

fn rt_setting_for(
    key: &str,
    written: Option<f64>,
    title: Option<f64>,
    raw: bool,
    gi_requested: bool,
    q3_ready: bool,
) -> Option<f64> {
    if key == "global_illumination_quality" && gi_requested {
        clamp_gi_ultra(written, title, true, q3_ready)
    } else if key == "reflection_quality" && raw && written.is_none() {
        Some(3.0)
    } else {
        written
    }
}

fn rt_setting(key: &str, written: Option<f64>, title: Option<f64>) -> Option<f64> {
    rt_setting_for(
        key,
        written,
        title,
        crate::rrtitle::armed(),
        gi_ultra_requested() || crate::rtultra::experimental(),
        crate::rtultra::q3_ready(),
    )
}

// Whole degrees, with zero reserved for the game's own camera. The camera
// reads this on its hot path, including during an uncommitted F10 preview.
static FOV: [AtomicU8; 4] = [const { AtomicU8::new(0) }; 4];

/// Horizontal FOV at 16:9 for a gameplay view, or None for the game's own.
pub fn fov(view: FovView) -> Option<f32> {
    let degrees = FOV[view.index()].load(Ordering::Relaxed);
    (degrees != 0).then_some(f32::from(degrees))
}

// The menu writes only the choice. The weather thread owns all game memory changes.
// Moving the entry lets the VISE watcher load or unload the script.
fn weather_paths() -> std::io::Result<(PathBuf, PathBuf, PathBuf)> {
    let exe = std::env::current_exe()?;
    let bin = exe
        .parent()
        .ok_or_else(|| std::io::Error::other("Pasta do runtime ausente"))?;
    Ok((
        bin.join("scripts/portgb_random_weather.luau"),
        bin.join("scripts/.disabled/portgb_random_weather.luau"),
        bin.join("mods-portgb.json"),
    ))
}

fn weather_choice(text: &str) -> std::io::Result<(usize, usize, bool)> {
    let bad = || std::io::Error::other("Seleção de clima inválida no launcher");
    let key = "\"weather\"";
    let start = text.find(key).ok_or_else(bad)?;
    if text[start + key.len()..].contains(key) {
        return Err(bad());
    }
    let rest = &text[start + key.len()..];
    let colon = rest.find(':').ok_or_else(bad)?;
    let trimmed = rest[colon + 1..].trim_start();
    let at = text.len() - trimmed.len();
    let (len, value) = if trimmed.starts_with("true") {
        (4, true)
    } else if trimmed.starts_with("false") {
        (5, false)
    } else {
        return Err(bad());
    };
    if !trimmed[len..].trim_start().starts_with([',', '}']) {
        return Err(bad());
    }
    Ok((at, at + len, value))
}

fn write_weather_choice(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let temp = path.with_extension("weather.tmp");
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

static RANDOM_WEATHER_STATE: AtomicU8 = AtomicU8::new(0);

fn refresh_random_weather_status() {
    let state = match weather_paths().and_then(|(_, _, config)| {
        let text = std::fs::read_to_string(config)?;
        weather_choice(&text).map(|(_, _, enabled)| enabled)
    }) {
        Ok(true) => 2,
        Ok(false) => 1,
        Err(_) => 0,
    };
    RANDOM_WEATHER_STATE.store(state, Ordering::Relaxed);
}

fn random_weather_status() -> String {
    match RANDOM_WEATHER_STATE.load(Ordering::Relaxed) {
        2 => "Seleção do launcher: ligado.".into(),
        1 => "Seleção do launcher: desligado.".into(),
        _ => "Seleção do launcher indisponível.".into(),
    }
}

fn set_random_weather(enabled: bool) -> std::io::Result<()> {
    let (_, _, config) = weather_paths()?;
    let old = std::fs::read_to_string(&config)?;
    let (begin, end, _) = weather_choice(&old)?;
    let mut updated = old.clone();
    updated.replace_range(begin..end, if enabled { "true" } else { "false" });
    write_weather_choice(&config, &updated)?;
    refresh_random_weather_status();
    Ok(())
}

static RAIN_FIX: AtomicU8 = AtomicU8::new(0);
static RAIN_DENSITY: AtomicU8 = AtomicU8::new(100);
static RAIN_HOOK: AtomicBool = AtomicBool::new(false);

/// None uses the enabled-by-default runtime setting.
pub fn rain_fix() -> Option<bool> {
    match RAIN_FIX.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// Multiplier for the falling precipitation requested by the rain fix.
pub fn rain_density() -> f32 {
    f32::from(RAIN_DENSITY.load(Ordering::Relaxed)) / 100.0
}

/// Called once during startup, after the weather update hook is ready.
pub fn set_rain_hook_available() {
    RAIN_HOOK.store(true, Ordering::Relaxed);
}

fn state() -> std::sync::MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The choice of `s` whose text is `value` (any case) or whose number it
/// is; `Some(None)` for `default`, `None` if it is neither.
fn parse(s: &Setting, value: &str) -> Option<Pick> {
    if value.eq_ignore_ascii_case("default") {
        return Some(None);
    }
    // Perfis anteriores gravavam 100% para o modo neural nativo.
    let value = if s.target == Target::NeuralRenderingScale && value == "100%" {
        "native"
    } else {
        value
    };
    if let Some(i) = s
        .choices
        .iter()
        .position(|c| c.text.eq_ignore_ascii_case(value))
    {
        return Some(Some(i));
    }
    let n = value.parse::<f64>().ok()?;
    s.choices
        .iter()
        .position(|c| (c.value - n).abs() < 1e-4)
        .map(Some)
}

/// Padrões distribuídos pelo PortGB. Valores ausentes preservam o padrão do jogo.
fn preferred(s: &Setting) -> Pick {
    // The inherited resolution must never become a fixed profile size.
    if matches!(s.target, Target::OutputSize { .. }) {
        return None;
    }
    // O launcher grava o perfil pessoal junto ao executável. A leitura ocorre
    // uma vez por sessão, antes de o menu consultar os padrões.
    static PERSONAL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let personal = PERSONAL.get_or_init(|| {
        let path = std::env::current_exe()
            .ok()?
            .parent()?
            .join("perfil-preferido-f10.ini");
        std::fs::read_to_string(path).ok()
    });
    if let Some(value) = personal.as_deref().and_then(|text| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| key.trim() == s.key)
            .map(|(_, value)| value.trim())
    }) && let Some(pick) = parse(s, value)
    {
        return pick;
    }
    include_str!("settings/portgb-padroes.ini")
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == s.key)
        .and_then(|(_, value)| parse(s, value.trim()))
        .flatten()
}

// A value declared by the layer can also be shown explicitly in the menu.
// This is for presentation only. The stored default policy remains unchanged.
fn display_preferred(s: &Setting) -> Pick {
    preferred(s).or_else(|| s.target.layer_default().and_then(|v| parse(s, v)).flatten())
}

/// GBTHEFLASH_PANEL_SCALE accepts either a percentage (120 or 120%) or the
/// equivalent factor (1.2). A bare percentage is unique to this setting.
fn parse_panel_scale_env(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Ok(percent) = text.parse::<f64>()
        && (75.0..=200.0).contains(&percent)
    {
        return Some(percent / 100.0);
    }
    parse_scale_env(text, 0.75, 2.0)
}

fn parse_scale_env(text: &str, min: f64, max: f64) -> Option<f64> {
    let t = text.trim();
    let v = if let Some(pct) = t.strip_suffix('%') {
        pct.trim().parse::<f64>().ok()? / 100.0
    } else {
        t.parse::<f64>().ok()?
    };
    (v.is_finite() && (min..=max).contains(&v)).then_some(v)
}

/// The environment's value for `s`, if a variable fixes it.
fn env(s: &Setting) -> Option<(String, f64)> {
    // The CMD exports the saved size for aspect patches. Keep the INI-owned
    // menu editable so another size can be selected for the next start.
    if matches!(s.target, Target::OutputSize { .. }) {
        return None;
    }
    let var = s.env?;
    let text = std::env::var(var).ok()?;
    let value = match s.target {
        Target::Exposure => parse(s, text.trim()).flatten().map(|i| s.choices[i].value),
        Target::UpscalerScale => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (0.25..=1.0).contains(v)),
        Target::Field { .. } => text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|r| (1..=1000).contains(r))
            .map(f64::from),
        // One of the option's own values, by its text, or its number; off
        // also leaves the title's upscaler unhooked
        // (`gbtheflash_gpu::dlss::wanted`).
        Target::FrameCamera => match text.trim() {
            "0" => Some(0.0),
            "1" => Some(1.0),
            "2" => Some(2.0),
            t => s
                .choices
                .iter()
                .find(|c| c.text.eq_ignore_ascii_case(t))
                .map(|c| c.value),
        },
        Target::Upscaler | Target::FrameGenerator => match text.trim() {
            "0" if s.target == Target::Upscaler => Some(0.0),
            "1" => Some(1.0),
            "2" => Some(2.0),
            "3" => Some(3.0),
            "4" if s.target == Target::FrameGenerator => Some(4.0),
            t => s
                .choices
                .iter()
                .find(|c| c.text.eq_ignore_ascii_case(t))
                .map(|c| c.value),
        },
        // A strength from 0 to 1, or off.
        Target::XessSharpening => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (-0.25..=1.0).contains(v)),
        },
        Target::Sharpening | Target::FsrSharpening => match text.trim() {
            t if t.eq_ignore_ascii_case("off") => Some(0.0),
            t => t.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v)),
        },
        // DLSS sharpening filter: rcas (0) or cas (1).
        Target::Sharpener | Target::XessSharpener => {
            match text.trim().to_ascii_lowercase().as_str() {
                "0" | "rcas" => Some(0.0),
                "1" | "cas" => Some(1.0),
                _ => None,
            }
        }
        // One of the option's own values, by its text.
        Target::Reflex | Target::DlssPreset | Target::RrPreset | Target::XessPreset => s
            .choices
            .iter()
            .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
            .map(|c| c.value),
        // `frame_warp` is intentionally settings-only (`env: None`).
        Target::FrameWarp => None,
        // Degrees, using the exact same parse + clamp policy as `gbtheflash_gpu::framewarp`.
        Target::FrameWarpReach => gbtheflash_gpu::framewarp::parse_reach_env(&text).map(f64::from),
        // The same, or the variable's numbers: 0 none, 1 or 2 one picture
        // to each frame, 3 two, 4 three.
        Target::FrameGeneration => match text.trim() {
            "0" => Some(0.0),
            "1" | "2" => Some(1.0),
            "3" => Some(2.0),
            "4" => Some(3.0),
            "5" => Some(4.0),
            "6" => Some(5.0),
            t => s
                .choices
                .iter()
                .find(|c| c.text.eq_ignore_ascii_case(t))
                .map(|c| c.value),
        },
        // One of the title's sizes, by its text (`2560x1440`).
        Target::OutputSize { .. } => s
            .choices
            .iter()
            .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
            .map(|c| c.value),
        // The levels down, 0 to 2 (0 or 1 for a switch), or one of the
        // option's own values.
        Target::TextureDetail | Target::FirstPerson => match text.trim() {
            "0" => Some(0.0),
            "1" => Some(1.0),
            "2" if s.target == Target::TextureDetail => Some(2.0),
            t => s
                .choices
                .iter()
                .find(|c| c.text.eq_ignore_ascii_case(t))
                .map(|c| c.value),
        },
        Target::RayReconstruction | Target::ScreenEffect(_) | Target::Hdr => {
            match text.trim().to_ascii_lowercase().as_str() {
                "0" | "off" | "false" | "no" => Some(0.0),
                "1" | "on" | "true" | "yes" => Some(1.0),
                _ => None,
            }
        }
        Target::DisplayMode => match text.trim().to_ascii_lowercase().as_str() {
            "windowed" | "window" | "0" => Some(0.0),
            "borderless"
            | "borderless-fullscreen"
            | "borderless_fullscreen"
            | "fullscreen"
            | "exclusive"
            | "1" => Some(1.0),
            _ => None,
        },
        Target::BackendScale(_)
        | Target::XessExposure
        | Target::XessVelocity
        | Target::XessJitter
        | Target::Fov(_)
        | Target::FidelityProfile
        | Target::NeuralRendering
        | Target::NeuralRenderingBackend
        | Target::NeuralRenderingModel
        | Target::NeuralTuning(_)
        | Target::NeuralRenderingScale
        | Target::PortMod(_)
        | Target::RainFix
        | Target::RainDensity
        | Target::RandomWeather
        | Target::IdleHeapTrim
        | Target::NeuralPriority
        | Target::VramLimit => None,
        Target::DualSenseAudio(0..=2) => match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(0.0),
            "1" | "on" | "true" => Some(1.0),
            "0" | "off" | "false" | "no" => Some(2.0),
            _ => None,
        },
        Target::DualSenseAudio(_) => text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| (-24.0..=24.0).contains(v) && v.fract() == 0.0),
        Target::RawRrLive => None,
        Target::RawRr => match text.trim().to_ascii_lowercase().as_str() {
            "1" | "on" => Some(2.0),
            "arm" => Some(1.0),
            "0" | "off" => Some(0.0),
            _ => None,
        },
        Target::RawRrTitle => s
            .choices
            .iter()
            .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
            .map(|c| c.value),
        Target::MfgUnlocker => None,
        Target::DualSenseFeel => match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(0.0),
            "1" | "on" | "true" => Some(1.0),
            "0" | "off" | "false" | "no" => Some(2.0),
            _ => None,
        },
        Target::DrawScale => parse_scale_env(&text, 0.20, 1.50),
        Target::CrowdDensity
        | Target::InteriorScenarioDensity
        | Target::TrafficDensity
        | Target::ParkedDensity => parse_scale_env(&text, 0.0, 1.50),
        Target::PanelScale => parse_panel_scale_env(&text),
        Target::HdrPaperWhite | Target::HdrPeakNits => None,
    };
    match value {
        Some(v) => Some((text.trim().to_owned(), v)),
        None => {
            tracing::warn!("settings: {var}={text} is not a value this option takes, not used");
            None
        }
    }
}

/// Gives the layer the value of one of its own options that takes effect
/// while the title runs (`None`: its default); nothing for the others.
fn ours(target: Target, value: Option<f64>) {
    use gbtheflash_gpu::reflex::{self, Mode};
    match target {
        Target::Reflex => reflex::set(match value {
            Some(0.0) => Mode::Off,
            Some(2.0) => Mode::Boost,
            _ => Mode::On,
        }),
        Target::FrameWarp => gbtheflash_gpu::framewarp::set_mode(
            gbtheflash_gpu::framewarp::Mode::from_u8(value.unwrap_or(0.0) as u8),
        ),
        Target::FrameWarpReach => gbtheflash_gpu::framewarp::set_reach(value.map(|v| v as f32)),
        Target::FrameGeneration => {
            gbtheflash_gpu::dlssfg::ask(value.unwrap_or(0.0) as u32);
        }
        Target::Upscaler => gbtheflash_gpu::dlss::ask_upscaler(value.map(|v| v as u32)),
        Target::UpscalerScale => gbtheflash_gpu::dlss::ask_scale(value.unwrap_or(0.5)),
        Target::BackendScale(backend) => gbtheflash_gpu::dlss::ask_backend_scale(backend, value),
        Target::XessSharpening => gbtheflash_gpu::sharpen::ask_xess(value.unwrap_or(0.0)),
        Target::FsrSharpening => gbtheflash_gpu::sharpen::ask_fsr(value),
        Target::XessSharpener => gbtheflash_gpu::sharpen::ask_xess_mode(value.map(|v| v as u32)),
        Target::RrPreset => gbtheflash_gpu::rr::set_menu_preset(value.map(|v| v as u32)),
        Target::XessPreset => gbtheflash_gpu::xess::ask_preset(value.map(|v| v as u32)),
        Target::XessExposure => gbtheflash_gpu::xess::set_calibration(0, value),
        Target::XessVelocity => gbtheflash_gpu::xess::set_calibration(1, value),
        Target::XessJitter => gbtheflash_gpu::xess::set_calibration(2, value),
        Target::Sharpening => gbtheflash_gpu::sharpen::ask(value.unwrap_or(0.2)),
        Target::Sharpener => gbtheflash_gpu::sharpen::ask_mode(value.unwrap_or(1.0) as u32),
        Target::DlssPreset => gbtheflash_gpu::dlss::set_menu_preset(value.unwrap_or(11.0) as u32),
        Target::Exposure => gbtheflash_gpu::set_exposure(value.unwrap_or(0.0)),
        Target::RayReconstruction => gbtheflash_gpu::rr::ask(value.map(|v| v != 0.0)),
        Target::FidelityProfile => gbtheflash_gpu::console::set_ps5_pro_profile(value == Some(1.0)),
        Target::NeuralRendering => gbtheflash_gpu::dlss::nr::ask(value.map(|v| v != 0.0)),
        Target::NeuralRenderingBackend => {
            gbtheflash_gpu::dlss::nr::ask_backend(value.unwrap_or(0.0) as u32)
        }
        Target::NeuralRenderingModel => {
            gbtheflash_gpu::dlss::nr::ask_model(value.unwrap_or(0.0) as u32)
        }
        Target::NeuralTuning(index) => gbtheflash_gpu::dlss::nr::ask_tuning(index, value),
        Target::NeuralRenderingScale => gbtheflash_gpu::dlss::nr::ask_scale(value),
        Target::FrameGenerator => gbtheflash_gpu::dlssfg::ask_generator(value.map(|v| v as u32)),
        Target::FrameCamera => gbtheflash_gpu::dlssfg::ask_camera_mode(value.unwrap_or(0.0) as u32),
        Target::TextureDetail => {
            gbtheflash_gpu::cardmem::ask_texture_drop(value.unwrap_or(0.0) as u32)
        }
        Target::FirstPerson => crate::firstperson::set(value == Some(1.0)),
        Target::Fov(view) => FOV[view.index()].store(value.unwrap_or(0.0) as u8, Ordering::Relaxed),
        // Read once, at the first translation; the aim vignette by `apps/gbtheflash` through
        // [`screen_effect_kept`].
        Target::ScreenEffect(effect) => {
            let kept = value.is_none_or(|v| v >= 0.5);
            match effect {
                ScreenEffect::DepthOfField => {
                    gbtheflash_gpu::shader_cache::ask_depth_of_field(kept)
                }
                ScreenEffect::Vignette => gbtheflash_gpu::shader_cache::ask_vignette(kept),
                ScreenEffect::DarkEdges => gbtheflash_gpu::shader_cache::ask_dark_edges(kept),
                ScreenEffect::HeatHaze => gbtheflash_gpu::shader_cache::ask_heat_haze(kept),
                ScreenEffect::AimVignette => {}
            }
        }
        // Borderless fullscreen by default unless windowed is chosen.
        Target::DisplayMode => gbtheflash_gpu::ask_display_mode(value.is_none_or(|v| v >= 0.5)),
        Target::Hdr => gbtheflash_gpu::hdr::ask_hdr(value.is_some_and(|v| v >= 0.5)),
        Target::HdrPaperWhite => gbtheflash_gpu::hdr::ask_paper_white(value.map(|v| v as f32)),
        Target::HdrPeakNits => gbtheflash_gpu::hdr::ask_peak_nits(value.map(|v| v as f32)),
        Target::CrowdDensity => crate::population::set_crowd(value.map(|v| v as f32)),
        // The bundled native bridge applies this setting on the script thread.
        Target::InteriorScenarioDensity => {}
        Target::TrafficDensity => crate::population::set_traffic(value.map(|v| v as f32)),
        Target::ParkedDensity => crate::population::set_parked(value.map(|v| v as f32)),
        Target::IdleHeapTrim => gbtheflash_gpu::ask_idle_trim(value.map(|v| v != 0.0)),
        Target::NeuralPriority => {
            gbtheflash_gpu::dlss::nr::ask_neural_priority(value.map(|v| v != 0.0))
        }
        Target::VramLimit => gbtheflash_gpu::cardmem::ask_percent(value.unwrap_or(0.0) as u32),
        Target::DualSenseFeel => {
            crate::modules::gameinput::set_ps5_feel(value.unwrap_or(0.0) as u8)
        }
        Target::DualSenseAudio(option) => {
            crate::modules::gameinput::set_dualsense_audio(option, value)
        }
        Target::RawRrLive => ask_raw_live(value),
        Target::MfgUnlocker | Target::RawRr | Target::RawRrTitle => {}
        Target::RandomWeather | Target::PortMod(_) => {}
        Target::RainFix => RAIN_FIX.store(
            value.map_or(0, |v| if v == 0.0 { 1 } else { 2 }),
            Ordering::Relaxed,
        ),
        Target::RainDensity => {
            let percent = (value.unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as u8;
            RAIN_DENSITY.store(percent, Ordering::Relaxed);
        }
        Target::PanelScale => {
            gbtheflash_gpu::overlay::ask_panel_scale((value.unwrap_or(1.0) * 100.0).round() as u32)
        }
        Target::Field { .. } | Target::OutputSize { .. } | Target::DrawScale => {}
    }
}

/// How one of the layer's own options stands, where it can say: a line
/// for the menu, empty with nothing to say.
fn ours_status(target: Target) -> String {
    let status = match target {
        Target::RainFix | Target::RainDensity if !RAIN_HOOK.load(Ordering::Relaxed) => {
            "Rain Fix unavailable. Requires the weather hook for build 1.0.2.1.".into()
        }
        Target::RawRr | Target::RawRrTitle | Target::RawRrLive => {
            let p = gbtheflash_gpu::rrraw::state::probe();
            let refusal = RAW_REFUSAL
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
                .unwrap_or_default();
            format!(
                "Sessao: armado={}, solicitado={}, ativo={}, motivo={:?}. {} Reinicie para mudar a integracao inicial.",
                p.armed, p.wanted, p.engaged, p.reason, refusal
            )
        }
        Target::MfgUnlocker => gbtheflash_gpu::dlssfg::mfg_status(),
        Target::RandomWeather => random_weather_status(),
        Target::RainFix
        | Target::RainDensity
        | Target::IdleHeapTrim
        | Target::NeuralPriority
        | Target::VramLimit
        | Target::DualSenseFeel
        | Target::DualSenseAudio(_) => String::new(),
        Target::Reflex => gbtheflash_gpu::reflex::status(),
        Target::FrameWarp | Target::FrameWarpReach => gbtheflash_gpu::framewarp::status(),
        Target::FrameGeneration => gbtheflash_gpu::dlssfg::status(),
        Target::Upscaler | Target::UpscalerScale | Target::BackendScale(_) => {
            gbtheflash_gpu::dlss::status()
        }
        Target::XessSharpening | Target::XessSharpener => gbtheflash_gpu::sharpen::xess_status(),
        Target::FsrSharpening => "FSR usa o filtro RCAS do runtime.".into(),
        Target::RrPreset => String::new(),
        Target::XessPreset => gbtheflash_gpu::xess::preset_status(),
        Target::XessExposure | Target::XessVelocity | Target::XessJitter => {
            "1 mantém a calibração do jogo. Ajuste experimental.".into()
        }
        Target::Sharpening | Target::Sharpener => gbtheflash_gpu::sharpen::status(),
        Target::DlssPreset | Target::Exposure => String::new(),
        Target::RayReconstruction => gbtheflash_gpu::rr::status(),
        Target::FidelityProfile => String::new(),
        Target::NeuralRendering
        | Target::NeuralRenderingBackend
        | Target::NeuralRenderingModel
        | Target::NeuralRenderingScale
        | Target::NeuralTuning(_) => gbtheflash_gpu::dlss::nr::status(),
        Target::FrameGenerator => gbtheflash_gpu::dlssfg::status(),
        Target::FrameCamera => gbtheflash_gpu::dlssfg::camera_status(),
        Target::TextureDetail => gbtheflash_gpu::cardmem::texture_drop_status(),
        Target::DisplayMode => gbtheflash_gpu::display_mode_status(),
        Target::Hdr | Target::HdrPaperWhite | Target::HdrPeakNits => gbtheflash_gpu::hdr::status(),
        Target::CrowdDensity => crate::population::crowd_status(),
        Target::InteriorScenarioDensity => String::new(),
        Target::TrafficDensity => crate::population::traffic_status(),
        Target::ParkedDensity => crate::population::traffic_status(),
        Target::Fov(_) if !crate::camera_fov::available() => {
            "FOV indisponível nesta versão. O valor fica salvo para uma versão compatível.".into()
        }
        Target::FirstPerson
        | Target::PortMod(_)
        | Target::Fov(_)
        | Target::ScreenEffect(_)
        | Target::DrawScale
        | Target::PanelScale
        | Target::Field { .. }
        | Target::OutputSize { .. } => String::new(),
    };
    status_pt::localize(status)
}

fn sharing_violation(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(32 | 33))
}

fn read_settings(path: &Path) -> std::io::Result<Option<String>> {
    for attempt in 0..6 {
        match std::fs::read_to_string(path) {
            Ok(text) if text.as_bytes().contains(&0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "settings.ini contains NUL bytes (expected UTF-8)",
                ));
            }
            Ok(text) => return Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) if sharing_violation(&error) && attempt < 5 => {
                std::thread::sleep(std::time::Duration::from_millis(20 << attempt));
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!()
}

fn settings_pending_path(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.portgb-pending"))
}

/// Flush a unique sibling file and only replace the settings snapshot it read.
fn save(path: &Path, previous: Option<&str>, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let new = path.with_extension(format!("ini.{}.{id}.new", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        for attempt in 0..6 {
            if read_settings(path)?.as_deref() != previous {
                return Err(std::io::Error::other("settings.ini changed while saving"));
            }
            match std::fs::rename(&new, path) {
                Ok(()) => return Ok(()),
                Err(error) if sharing_violation(&error) && attempt < 5 => {
                    std::thread::sleep(std::time::Duration::from_millis(20 << attempt));
                }
                Err(error) => return Err(error),
            }
        }
        unreachable!()
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(new);
    }
    result
}

fn save_pending(path: &Path, def: &Setting, value: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("settings.ini");
    let pending = settings_pending_path(path);
    let mut changes = match std::fs::read_to_string(&pending) {
        Ok(text) if !text.as_bytes().contains(&0) => file::File::parse(&text),
        Ok(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "pending settings.ini contains NUL bytes",
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => file::File::parse(""),
        Err(error) => return Err(error),
    };
    changes.set(def.key, value, def.page);
    let text = changes.text();
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let new = parent.join(format!(".{name}.{}.{id}.pending.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, &pending)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

fn recover_pending_settings(path: &Path) -> Option<String> {
    let pending = settings_pending_path(path);
    let changes_text = std::fs::read_to_string(&pending).ok()?;
    if changes_text.as_bytes().contains(&0) {
        tracing::warn!(file = %pending.display(), "ignoring invalid pending settings.ini");
        return None;
    }
    let changes = file::File::parse(&changes_text);
    let previous = match read_settings(path) {
        Ok(previous) => previous,
        Err(error) if sharing_violation(&error) => {
            tracing::warn!(file = %path.display(), %error, "using pending settings for this session");
            return Some(changes_text);
        }
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "using pending settings for this session");
            return Some(changes_text);
        }
    };
    let mut merged = file::File::parse(previous.as_deref().unwrap_or(&file::default_text()));
    for entry in changes.entries() {
        let Some(def) = SETTINGS.iter().find(|def| def.key == entry.key) else {
            tracing::warn!(file = %pending.display(), key = entry.key, "ignoring unknown pending setting");
            continue;
        };
        merged.set(def.key, entry.value, def.page);
    }
    let text = merged.text();
    match save(path, previous.as_deref(), &text) {
        Ok(()) => {
            let _ = std::fs::remove_file(pending);
        }
        Err(error) => {
            tracing::warn!(file = %path.display(), %error, "pending settings will be retried next launch")
        }
    }
    Some(text)
}

/// Apply a menu choice live even when Windows briefly keeps settings.ini open.
fn save_choice(
    path: &Path,
    file: &mut file::File,
    def: &Setting,
    value: &str,
) -> std::io::Result<()> {
    let previous = match read_settings(path) {
        Ok(previous) => previous,
        Err(error) if sharing_violation(&error) => None,
        Err(error) => return Err(error),
    };
    let current = previous
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| file.text());
    let mut pending = file::File::parse(&current);
    pending.set(def.key, value, def.page);
    let text = pending.text();
    match save(path, previous.as_deref(), &text) {
        Ok(()) => {}
        Err(error) if sharing_violation(&error) => save_pending(path, def, value)?,
        Err(error) => return Err(error),
    }
    *file = pending;
    Ok(())
}

/// Offline translation needs the same screen effects as gameplay before
/// the first cache lookup. Do not create settings, initialize the F10 menu,
/// or apply unrelated options when preparing shaders.
pub fn prepare_screen_effects(path: &Path) {
    let text = read_settings(path).unwrap_or_else(|e| {
        tracing::warn!(error = ?e.kind(), "settings: could not read the screen effects for shader preparation, using defaults");
        None
    });
    let file = file::File::parse(text.as_deref().unwrap_or_default());
    for o in options(path, &file) {
        if matches!(o.def.target, Target::ScreenEffect(_)) {
            ours(o.def.target, o.written());
        }
    }
}

/// Reads the settings file at `path`, writing it with its defaults first
/// if there is none, and says in the log what it changes. Call before the
/// title runs.
pub fn load(path: PathBuf) {
    refresh_random_weather_status();
    let text = if let Some(text) = recover_pending_settings(&path) {
        text
    } else {
        match read_settings(&path) {
            Ok(Some(text)) => text,
            Ok(None) => {
                let text = file::default_text();
                match save(&path, None, &text) {
                    Ok(()) => println!(
                        "settings       {} written with its defaults",
                        path.display()
                    ),
                    Err(e) => tracing::warn!(
                        "settings: {} not written ({e}), the defaults are used",
                        path.display()
                    ),
                }
                text
            }
            Err(e) => {
                tracing::warn!(
                    "settings: {} not read ({e}), the defaults are used",
                    path.display()
                );
                String::new()
            }
        }
    };
    let file = file::File::parse(&text);
    let key = file
        .entries()
        .filter(|e| e.key == "portgb_first_person_key")
        .last()
        .and_then(|e| e.value.parse::<u8>().ok())
        .filter(|k| *k != 27 && *k != 46)
        .unwrap_or(0x76);
    crate::firstperson::configure_key(key);
    let opts = options(&path, &file);
    // Budget-dependent allocators can initialize before the title applies
    // its settings. Publish the saved cap before those first allocations.
    let vram_limit = opts
        .iter()
        .find(|o| o.def.target == Target::VramLimit)
        .and_then(Opt::written)
        .unwrap_or(0.0) as u32;
    gbtheflash_gpu::cardmem::ask_percent(vram_limit);
    let raw = opts
        .iter()
        .find(|o| o.def.target == Target::RawRr)
        .and_then(Opt::written)
        .map(|v| v as u32);
    let title = opts
        .iter()
        .find(|o| o.def.target == Target::RawRrTitle)
        .and_then(Opt::written)
        .map(|v| v as u32);
    if !gbtheflash_gpu::rrraw::state::configure_boot(raw) {
        tracing::warn!("Raw RR boot configuration was already fixed before settings load");
    }
    crate::rrtitle::configure_title(title);
    for o in &opts {
        ours(o.def.target, o.written());
        if o.def.key == "frame_rate" {
            gbtheflash_gpu::frame::configure_fps(o.written().map(|v| v.round() as u32));
        }
    }
    install(path, file, opts);
}

fn options(path: &Path, file: &file::File) -> Vec<Opt> {
    let mut opts: Vec<Opt> = SETTINGS
        .iter()
        .map(|def| Opt {
            def,
            wanted: preferred(def),
            running: None,
            profile: None,
            queued: None,
            title: None,
            env: env(def),
        })
        .collect();
    for line in file.strays() {
        tracing::warn!(
            "settings: {} line {line}: not a `key = value` line, ignored",
            path.display()
        );
    }
    // The old single first-person slider applied to both foot and vehicle.
    // Seed both views only when the new per-view keys are absent. The explicit
    // new values below always win, regardless of the order of INI lines.
    if let Some(legacy) = file
        .entries()
        .filter(|e| e.key == "first_person_fov")
        .last()
    {
        for o in opts.iter_mut().filter(|o| {
            matches!(
                o.def.target,
                Target::Fov(FovView::FirstOnFoot | FovView::FirstVehicle)
            )
        }) {
            if let Some(pick) = parse(o.def, legacy.value) {
                o.wanted = pick;
            }
        }
    }
    let has_vehicle_texture_key = file
        .entries()
        .any(|e| e.key == "vehicle_max_texture_quality");
    for e in file.entries() {
        // Old profiles and the global FOV scale no longer alter the runtime.
        if matches!(
            e.key,
            "first_person_fov" | "fov_scale" | "profile_4k" | "portgb_first_person_key"
        ) {
            continue;
        }
        let key = gbtheflash_game::settings::canonical_key(e.key);
        if key != e.key && has_vehicle_texture_key {
            continue;
        }
        let Some(o) = opts.iter_mut().find(|o| o.def.key == key) else {
            tracing::warn!(
                "settings: {} line {}: unknown key `{}`, ignored",
                path.display(),
                e.line,
                e.key
            );
            continue;
        };
        if o.def.at_launch() {
            // Not read from the file; `default` there asks for nothing.
            if !e.value.eq_ignore_ascii_case("default") {
                tracing::warn!(
                    "settings: {} line {}: {} is given at the launch ({}), not in this file; ignored",
                    path.display(),
                    e.line,
                    e.key,
                    o.def.env.unwrap_or_default()
                );
            }
            continue;
        }
        match parse(o.def, e.value) {
            Some(pick) => o.wanted = pick.or_else(|| preferred(o.def)),
            None => tracing::warn!(
                "settings: {} line {}: `{}` is not a value of {} ({}), ignored",
                path.display(),
                e.line,
                e.value,
                e.key,
                file::values(o.def)
            ),
        }
    }
    for o in &mut opts {
        // Older files used "default" for Rain Fix. Treat it as on so the
        // menu exposes only the two actual states.
        if o.def.target == Target::RainFix && o.wanted.is_none() {
            o.wanted = Some(1);
        }
        o.running = o.wanted;
    }
    fidelity::apply(&mut opts);
    opts
}

fn install(path: PathBuf, file: file::File, opts: Vec<Opt>) {
    let set: Vec<String> = opts
        .iter()
        .filter(|o| o.wanted.is_some())
        .map(|o| format!("{}={}", o.def.key, o.text(o.wanted)))
        .collect();
    let fixed: Vec<String> = opts
        .iter()
        .filter_map(|o| {
            o.env
                .as_ref()
                .map(|(t, _)| format!("{}={t} ({})", o.def.key, o.def.env.unwrap_or_default()))
        })
        .collect();
    println!(
        "settings       {}: {}{}",
        path.display(),
        if set.is_empty() {
            "every option at default (the title's own values)".to_owned()
        } else {
            format!(
                "{} of {} options set: {}",
                set.len(),
                opts.iter().filter(|o| !o.def.at_launch()).count(),
                set.join(", ")
            )
        },
        if fixed.is_empty() {
            String::new()
        } else {
            format!("; fixed by the environment: {}", fixed.join(", "))
        }
    );
    for o in opts
        .iter()
        .filter(|o| matches!(o.def.target, Target::OutputSize { .. }))
    {
        let given = match o.written() {
            Some(v) => o.number(v),
            None => "the title's own, its saved setting".to_owned(),
        };
        println!("resolution     the title's output size this run: {given}");
    }
    *state() = Some(State {
        path,
        file,
        opts,
        menu: menu::Menu::default(),
        manager: None,
        live: false,
        applied: false,
    });
}

/// The output size selected at startup; `None` where the
/// title keeps its own saved one. Known from [`load`] on.
pub fn output_size() -> Option<(u32, u32)> {
    let guard = state();
    let s = guard.as_ref()?;
    let o = s
        .opts
        .iter()
        .find(|o| matches!(o.def.target, Target::OutputSize { .. }))?;
    o.written().map(size_of)
}

/// Whether this run keeps one of the title's screen effects (the variable's value, else the
/// file's at the start; kept at default and before the settings are loaded): for
/// `apps/gbtheflash`'s patch before the title runs.
pub fn screen_effect_kept(effect: ScreenEffect) -> bool {
    let guard = state();
    let Some(s) = guard.as_ref() else { return true };
    s.opts
        .iter()
        .find(|o| o.def.target == Target::ScreenEffect(effect))
        .and_then(Opt::written)
        .is_none_or(|v| v >= 0.5)
}

/// The title's settings manager is hooked: its apply always, its update's
/// condition if `live` (else every change waits for the next start).
pub fn hooked(manager: &'static SettingsManager, live: bool) {
    APPLIED.store(true, Ordering::Relaxed);
    LIVE.store(live, Ordering::Relaxed);
    if let Some(s) = state().as_mut() {
        s.manager = Some(manager);
        s.live = live;
    }
    #[cfg(feature = "diagnostics")]
    if live {
        let _ = count::TABLE.set(manager);
        gbtheflash_gpu::on_report(count::report);
    }
}

/// Diagnostics: what the hooks of the manager's update and of its condition
/// saw since the last report, so a run's log says whether a change made in
/// the menu was given, held by a flag of the manager ([`asking`] gives
/// nothing while either is set), and committed by an update.
#[cfg(feature = "diagnostics")]
mod count {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use gbtheflash_game::hooks::SettingsManager;

    /// The manager's offsets, read at every entry without the state's lock.
    pub(super) static TABLE: OnceLock<&'static SettingsManager> = OnceLock::new();
    /// Updates entered, and times the update's condition was asked.
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static ASKED: AtomicU64 = AtomicU64::new(0);
    /// Of them, with the pending flag set and with the restart flag set at
    /// entry, whether or not a change of ours waited.
    static PENDING: AtomicU64 = AtomicU64::new(0);
    static RESTART: AtomicU64 = AtomicU64::new(0);
    /// Of them, with a change of ours waiting, and of those held by a flag.
    static WAITING: AtomicU64 = AtomicU64::new(0);
    static HELD: AtomicU64 = AtomicU64::new(0);
    /// Sets of ours given, and of those the title took as no change.
    static GIVEN: AtomicU64 = AtomicU64::new(0);
    static UNCHANGED: AtomicU64 = AtomicU64::new(0);

    /// At the update's entry.
    ///
    /// # Safety
    /// As [`super::updating`].
    pub(super) unsafe fn entered(manager: usize) {
        CALLS.fetch_add(1, Relaxed);
        let Some(m) = TABLE.get() else { return };
        // SAFETY: the manager's flag bytes (the caller; offsets of the table).
        let (pending, restart) = unsafe {
            (
                ((manager + m.pending_flag_at) as *const u8).read() != 0,
                ((manager + m.restart_flag_at) as *const u8).read() != 0,
            )
        };
        PENDING.fetch_add(u64::from(pending), Relaxed);
        RESTART.fetch_add(u64::from(restart), Relaxed);
    }

    pub(super) fn asked() {
        ASKED.fetch_add(1, Relaxed);
    }

    pub(super) fn waiting() {
        WAITING.fetch_add(1, Relaxed);
    }

    pub(super) fn held() {
        HELD.fetch_add(1, Relaxed);
    }

    pub(super) fn given(changed: bool) {
        GIVEN.fetch_add(1, Relaxed);
        UNCHANGED.fetch_add(u64::from(!changed), Relaxed);
    }

    /// The report's line: when the update ran or a change of ours waits.
    pub(super) fn report() {
        let take = |c: &AtomicU64| c.swap(0, Relaxed);
        let (calls, asked) = (take(&CALLS), take(&ASKED));
        let (pending, restart) = (take(&PENDING), take(&RESTART));
        let (waiting, held) = (take(&WAITING), take(&HELD));
        let (given, unchanged) = (take(&GIVEN), take(&UNCHANGED));
        let queued = super::QUEUED.load(Relaxed);
        if calls == 0 && given == 0 && !queued {
            return;
        }
        tracing::debug!(
            "settings manager's update since the last report: {calls} calls, at entry the pending flag set in \
             {pending} and the restart flag in {restart}; its condition asked {asked} times, {waiting} with a \
             change of ours waiting, {held} of them held by a flag; {given} sets given ({unchanged} taken as no \
             change); a change of ours waiting now: {}",
            if queued { "yes" } else { "no" }
        );
    }
}

/// Reads a field of a settings block.
///
/// # Safety
/// `block` must be a settings block of [`BLOCK_SIZE`] bytes.
unsafe fn read(block: *const u8, at: usize, kind: Kind) -> f64 {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => f64::from(p.read()),
            Kind::U32 => f64::from(p.cast::<u32>().read_unaligned()),
            Kind::I32 => f64::from(p.cast::<i32>().read_unaligned()),
            Kind::F32 => f64::from(p.cast::<f32>().read_unaligned()),
        }
    }
}

/// Writes a field of a settings block.
///
/// # Safety
/// As [`read`], and the block writable.
unsafe fn write(block: *mut u8, at: usize, kind: Kind, v: f64) {
    // SAFETY: inside the block, by the caller and the table.
    unsafe {
        let p = block.add(at);
        match kind {
            Kind::Bool => p.write(u8::from(v != 0.0)),
            Kind::U32 => p.cast::<u32>().write_unaligned(v as u32),
            Kind::I32 => p.cast::<i32>().write_unaligned(v as i32),
            Kind::F32 => p.cast::<f32>().write_unaligned(v as f32),
        }
    }
}

/// The value an option has in a settings block; `None` for one of the
/// layer's own options.
///
/// # Safety
/// As [`read`].
unsafe fn get(block: *const u8, target: Target) -> Option<f64> {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => Some(read(block, at, kind)),
            Target::OutputSize {
                width_at,
                height_at,
            } => Some(size(
                read(block, width_at, Kind::U32) as u32,
                read(block, height_at, Kind::U32) as u32,
            )),
            Target::UpscalerScale
            | Target::BackendScale(_)
            | Target::Reflex
            | Target::FrameWarp
            | Target::FrameWarpReach
            | Target::Upscaler
            | Target::Sharpening
            | Target::XessSharpening
            | Target::FsrSharpening
            | Target::XessSharpener
            | Target::RrPreset
            | Target::XessPreset
            | Target::XessExposure
            | Target::XessVelocity
            | Target::XessJitter
            | Target::Sharpener
            | Target::DlssPreset
            | Target::Exposure
            | Target::RayReconstruction
            | Target::FidelityProfile
            | Target::NeuralRendering
            | Target::NeuralRenderingBackend
            | Target::NeuralRenderingModel
            | Target::NeuralTuning(_)
            | Target::NeuralRenderingScale
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::FrameCamera
            | Target::TextureDetail
            | Target::FirstPerson
            | Target::Fov(_)
            | Target::ScreenEffect(_)
            | Target::DisplayMode
            | Target::Hdr
            | Target::HdrPaperWhite
            | Target::HdrPeakNits
            | Target::DrawScale
            | Target::CrowdDensity
            | Target::InteriorScenarioDensity
            | Target::TrafficDensity
            | Target::ParkedDensity
            | Target::PanelScale
            | Target::PortMod(_)
            | Target::RainFix
            | Target::RainDensity
            | Target::RandomWeather
            | Target::IdleHeapTrim
            | Target::NeuralPriority
            | Target::VramLimit
            | Target::DualSenseFeel
            | Target::DualSenseAudio(_)
            | Target::MfgUnlocker
            | Target::RawRr
            | Target::RawRrTitle
            | Target::RawRrLive => None,
        }
    }
}

/// Puts an option's value into a settings block; nothing for one of the
/// layer's own options.
///
/// # Safety
/// As [`write`].
unsafe fn put(block: *mut u8, target: Target, v: f64) {
    // SAFETY: the caller's block; the offsets lie inside it (the table).
    unsafe {
        match target {
            Target::Field { at, kind } => write(block, at, kind, v),
            Target::OutputSize {
                width_at,
                height_at,
            } => {
                let (w, h) = size_of(v);
                write(block, width_at, Kind::U32, f64::from(w));
                write(block, height_at, Kind::U32, f64::from(h));
            }
            Target::UpscalerScale
            | Target::BackendScale(_)
            | Target::Reflex
            | Target::FrameWarp
            | Target::FrameWarpReach
            | Target::Upscaler
            | Target::Sharpening
            | Target::XessSharpening
            | Target::FsrSharpening
            | Target::XessSharpener
            | Target::RrPreset
            | Target::XessPreset
            | Target::XessExposure
            | Target::XessVelocity
            | Target::XessJitter
            | Target::Sharpener
            | Target::DlssPreset
            | Target::Exposure
            | Target::RayReconstruction
            | Target::FidelityProfile
            | Target::NeuralRendering
            | Target::NeuralRenderingBackend
            | Target::NeuralRenderingModel
            | Target::NeuralTuning(_)
            | Target::NeuralRenderingScale
            | Target::FrameGeneration
            | Target::FrameGenerator
            | Target::FrameCamera
            | Target::TextureDetail
            | Target::FirstPerson
            | Target::Fov(_)
            | Target::ScreenEffect(_)
            | Target::DisplayMode
            | Target::Hdr
            | Target::HdrPaperWhite
            | Target::HdrPeakNits
            | Target::DrawScale
            | Target::CrowdDensity
            | Target::InteriorScenarioDensity
            | Target::TrafficDensity
            | Target::ParkedDensity
            | Target::PanelScale
            | Target::PortMod(_)
            | Target::RainFix
            | Target::RainDensity
            | Target::RandomWeather
            | Target::IdleHeapTrim
            | Target::NeuralPriority
            | Target::VramLimit
            | Target::DualSenseFeel
            | Target::DualSenseAudio(_)
            | Target::MfgUnlocker
            | Target::RawRr
            | Target::RawRrTitle
            | Target::RawRrLive => {}
        }
    }
}

fn is_draw_scale_controlled(key: &str) -> bool {
    matches!(key, "lod_scale" | "grass_lod" | "small_cull_threshold")
}

fn draw_scale_value(opts: &[Opt]) -> Option<f64> {
    opts.iter()
        .find(|o| o.def.target == Target::DrawScale)
        .and_then(Opt::written)
}

/// Scales un-overridden draw-distance fields (`lod_scale`, `grass_lod`,
/// and inverse `small_cull_threshold` for `< 1.0`) from their captured base `o.title`,
/// or restores `o.title` when `scale` is `None`.
///
/// # Safety
/// `block` must be a writable settings block of [`BLOCK_SIZE`] bytes.
unsafe fn apply_draw_scale(block: *mut u8, opts: &[Opt], scale: Option<f64>) {
    for o in opts {
        if !is_draw_scale_controlled(o.def.key) || o.written().is_some() {
            continue;
        }
        let Some(base) = o.title else {
            continue;
        };
        let val = match scale {
            None => base,
            Some(s) => match o.def.key {
                "lod_scale" => {
                    if base > 0.0 {
                        (base * s).clamp(0.15, 4.0)
                    } else {
                        base
                    }
                }
                "grass_lod" => {
                    if base > 0.0 {
                        (base * s).clamp(0.10, 4.0)
                    } else {
                        base
                    }
                }
                "small_cull_threshold" => {
                    if s < 1.0 {
                        if base > 0.0 {
                            (base / s).min(4.0)
                        } else {
                            ((1.0 - s) * 2.5).clamp(0.0, 4.0)
                        }
                    } else {
                        base
                    }
                }
                _ => base,
            },
        };
        // SAFETY: `o.def.target` is a valid `Target::Field` within `BLOCK_SIZE` bytes of `block`.
        unsafe { put(block, o.def.target, val) };
    }
}

/// At the entry of `frame_settings_mgr_apply(manager, block, flag)`: our
/// values into `block`, which the title is about to make current; the
/// title's own values read from it first where ours are not in it.
///
/// # Safety
/// `block` must be the title's settings block, [`BLOCK_SIZE`] bytes,
/// writable, and not read by another thread meanwhile.
pub unsafe fn applying(block: *mut u8) {
    // Vibration & Haptics Strength, confirmed at all 11 positions in
    // 1.0.2.1. The title copies this u32 at +0x1d708fe. Observe it even
    // when no launcher settings override is active.
    // SAFETY: block is BLOCK_SIZE bytes and contains this field at +0x230.
    let strength = unsafe { block.add(0x230).cast::<u32>().read_unaligned() };
    crate::modules::gameinput::set_feedback_strength(strength);
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let first = !s.applied;
    s.applied = true;
    let draw_scale = draw_scale_value(&s.opts);
    let mut ours = Vec::new();
    let (mut reflection, mut gi) = (None, None);
    for o in &mut s.opts {
        // SAFETY: the caller's block.
        let Some(was) = (unsafe { get(block, o.def.target) }) else {
            continue;
        };
        let written = rt_setting(o.def.key, o.written(), Some(was));
        match o.def.key {
            "reflection_quality" => reflection = Some(written.unwrap_or(was)),
            "global_illumination_quality" => gi = Some(written.unwrap_or(was)),
            _ => {}
        }
        match written {
            None => {
                if first
                    || o.title.is_none()
                    || !(draw_scale.is_some() && is_draw_scale_controlled(o.def.key))
                {
                    o.title = Some(was);
                }
            }
            Some(v) => {
                if first {
                    o.title = Some(was);
                }
                // SAFETY: as above, and writable (the caller).
                unsafe { put(block, o.def.target, v) };
                if first {
                    ours.push(format!(
                        "{} {} (the title's {})",
                        o.def.key,
                        o.number(v),
                        o.number(was)
                    ));
                }
                if o.def.env == Some("GBTHEFLASH_FRAME_RATE") && o.env.is_some() && was != v {
                    println!(
                        "frame rate     the title's settings held a cap of {was} frames a second: made {v} (GBTHEFLASH_FRAME_RATE)"
                    );
                }
            }
        }
    }
    crate::rrtitle::settings_applied(reflection, gi);
    if let Some(scale) = draw_scale {
        // SAFETY: `block` is writable (`BLOCK_SIZE` bytes) per caller contract.
        unsafe { apply_draw_scale(block, &s.opts, Some(scale)) };
        if first {
            ours.push(format!("draw_scale {}%", (scale * 100.0).round() as u32));
        }
    }
    // SAFETY: the caller's block, writable.
    unsafe { ui_layout(block, first) };
    if first {
        println!(
            "settings       the title's first settings apply: {}",
            if ours.is_empty() {
                "nothing of ours in it".to_owned()
            } else {
                format!("ours put in: {}", ours.join(", "))
            }
        );
    }
}

/// The output this run's first settings apply made current.
struct RunOutput {
    /// The size the title makes its targets at, once (`(0, 0)` before it).
    size: (u32, u32),
    /// Whether that is the listed size put in place of one the title does
    /// not list ([`settle_output`]): kept so at every apply.
    fell_back: bool,
}

static RUN_OUTPUT: std::sync::Mutex<RunOutput> = std::sync::Mutex::new(RunOutput {
    size: (0, 0),
    fell_back: false,
});

/// The run's output size in `block` (its width and height at `at`): read at
/// the first apply into `run`. A size the title does not list (16:10: asked
/// for, or saved from a run that had `gbtheflash-ultrawide`'s any-resolution
/// patches) without such patches in (`patched`, asked then: none asked
/// for, or they declined) would leave the title on one of its own modes
/// while the budget was sized for this one, so the listed size inside it
/// takes its place; the budget follows (`ON_OUTPUT`). That stays so at every
/// later apply, which would otherwise put the environment's size back
/// (`applying`) for the next frame reset to build its targets at.
///
/// # Safety
/// `block` must be a writable settings block of [`BLOCK_SIZE`] bytes.
unsafe fn settle_output(
    block: *mut u8,
    (width_at, height_at): (usize, usize),
    first: bool,
    run: &mut RunOutput,
    patched: impl FnOnce() -> bool,
) {
    // SAFETY: inside the block (the table), by the caller.
    unsafe {
        if first {
            run.size = (
                read(block, width_at, Kind::U32) as u32,
                read(block, height_at, Kind::U32) as u32,
            );
            let (w, h) = run.size;
            if w != 0 && h != 0 && !gbtheflash_game::settings::title_lists(w, h) && !patched() {
                let (lw, lh) = listed_within(w, h);
                println!(
                    "ui layout      output {w}x{h} is not one of the title's sizes and no any-resolution patches are in (see the uw: lines): {lw}x{lh}"
                );
                run.size = (lw, lh);
                run.fell_back = true;
            }
        }
        if run.fell_back {
            write(block, width_at, Kind::U32, f64::from(run.size.0));
            write(block, height_at, Kind::U32, f64::from(run.size.1));
        }
    }
}

/// Called once with the run's output size at the first settings apply,
/// before the title makes its back buffers ([`on_output`]).
static ON_OUTPUT: std::sync::OnceLock<Box<dyn Fn(u32, u32) + Send + Sync>> =
    std::sync::OnceLock::new();

/// `f` is called once with the run's output size, at the title's first
/// settings apply: the size whichever way it was chosen (the environment,
/// or the title's own saved one), for what must be sized from it
/// before the title makes its back buffers (`apps/gbtheflash` hooks'
/// `backbuffer_budget`).
pub fn on_output(f: impl Fn(u32, u32) + Send + Sync + 'static) {
    let _ = ON_OUTPUT.set(Box::new(f));
}

/// Whether `gbtheflash-ultrawide`'s any-resolution patches are in the title this
/// run (`apps/gbtheflash` mods, before the title starts, give the question;
/// [`ui_layout`] asks it once, at the first settings apply): only then does
/// the title take an output size it does not list.
static ANY_SIZE: std::sync::OnceLock<Box<dyn Fn() -> bool + Send + Sync>> =
    std::sync::OnceLock::new();

/// Gives [`ANY_SIZE`]'s question: `patched` answers whether the
/// any-resolution patches are in, and from then on that they stay as they
/// are (`gbtheflash_ultrawide::settle`).
pub fn any_size_patches(patched: impl Fn() -> bool + Send + Sync + 'static) {
    let _ = ANY_SIZE.set(Box::new(patched));
}

fn any_size() -> bool {
    ANY_SIZE.get().is_some_and(|patched| patched())
}

/// The largest of the title's own sizes inside `w` x `h` (the smallest of
/// them when none fits).
fn listed_within(w: u32, h: u32) -> (u32, u32) {
    gbtheflash_game::settings::TITLE_SIZES
        .iter()
        .copied()
        .filter(|&(lw, lh)| lw <= w && lh <= h)
        .max_by_key(|&(lw, lh)| u64::from(lw) * u64::from(lh))
        .unwrap_or((1280, 720))
}

/// Retail b99f876b: the UI plane (the video settings' `uiOverlay` +0x638 and
/// `uiResolution` +0x63C, +0x640). With it on, the title makes a second set
/// of back buffers at that size, draws its interface into it and hands both
/// planes over (`gbtheflash_gpu` planes stretches each over the window). With an
/// output other than 4K it is on at 4K, as the back-buffer budget sized for
/// that output expects (`apps/gbtheflash` hooks' `backbuffer_budget`), also for a
/// size the title does not list (16:10): `gbtheflash-ultrawide` reads this layer's
/// detour of the settings apply as a fork that forces 3840x2160 here, and
/// maps its UI from that size; at 4K it is
/// off, as the stock budget expects (a flag the title saved from a run at
/// another size would otherwise stay on). The size is the run's, from its
/// first apply: the title makes its back buffers once.
///
/// # Safety
/// `block` must be the title's settings block, writable.
unsafe fn ui_layout(block: *mut u8, first: bool) {
    let Some((width_at, height_at)) = SETTINGS.iter().find_map(|d| match d.target {
        Target::OutputSize {
            width_at,
            height_at,
        } => Some((width_at, height_at)),
        _ => None,
    }) else {
        return;
    };
    let mut guard = RUN_OUTPUT.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: inside the block (the table), by the caller.
    unsafe {
        settle_output(block, (width_at, height_at), first, &mut guard, any_size);
        let run = &guard.size;
        if first {
            println!(
                "ui layout      output {}x{}; the title's UI plane as it came: on {}, {}x{}",
                run.0,
                run.1,
                read(block, 0x638, Kind::Bool),
                read(block, 0x63C, Kind::U32),
                read(block, 0x640, Kind::U32)
            );
            if let Some(f) = ON_OUTPUT.get() {
                f(run.0, run.1);
            }
        }
        match *run {
            (0, _) | (_, 0) => {}
            (3840, 2160) => write(block, 0x638, Kind::Bool, 0.0),
            _ => {
                write(block, 0x638, Kind::Bool, 1.0);
                write(block, 0x63C, Kind::U32, 3840.0);
                write(block, 0x640, Kind::U32, 2160.0);
            }
        }
    }
}

/// At the entry of `frame_settings_mgr_update(manager)`, in a diagnostics
/// build: counted.
///
/// # Safety
/// `manager` must be the title's settings manager.
#[cfg(feature = "diagnostics")]
pub unsafe fn updating(manager: usize) {
    // SAFETY: the caller's.
    unsafe { count::entered(manager) };
}

/// At the entry of `frame_settings_mgr_needs_update(manager)`: a change
/// waiting to take effect in this run goes to the manager's set in a copy
/// of its current block, unless the manager holds a pending or a
/// restart-pending block of its own (then at a later frame).
///
/// The place is the title's: the manager's update is a node of a job
/// graph the title begins every frame, and this function is the node's
/// condition. With the settings file idle and nothing pending it answers
/// no and the update is not entered, which is every frame of the world;
/// the update itself is no place to hand a change over. The condition is
/// asked every frame, after the frame before's run of the graph was waited
/// for and before this one's update can be queued, so the set races with
/// no update, and its answer then has the pending flag the set raised:
/// the update commits the change in the same frame. A change of the
/// restart list needs no update (`gbtheflash_game::settings::When::Reset`).
///
/// # Safety
/// `manager` must be the title's settings manager, at the entry of its
/// update's condition.
pub unsafe fn asking(manager: usize) {
    crate::rtultra::frame();
    crate::rrtitle::probe();
    #[cfg(feature = "diagnostics")]
    count::asked();
    if !QUEUED.load(Ordering::Acquire) {
        return;
    }
    #[cfg(feature = "diagnostics")]
    count::waiting();
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return };
    let Some(m) = s.manager else { return };
    // SAFETY: the manager's flag bytes (the caller; offsets of the table).
    let busy = unsafe {
        ((manager + m.pending_flag_at) as *const u8).read() != 0
            || ((manager + m.restart_flag_at) as *const u8).read() != 0
    };
    if busy {
        #[cfg(feature = "diagnostics")]
        count::held();
        return;
    }
    // Aligned as the title's own blocks; a copy the title only reads.
    let mut copy = vec![0u128; BLOCK_SIZE.div_ceil(16)];
    let block = copy.as_mut_ptr().cast::<u8>();
    // SAFETY: the manager's current block, BLOCK_SIZE bytes; written only
    // on this thread (by the apply).
    unsafe {
        std::ptr::copy_nonoverlapping((manager + m.current_at) as *const u8, block, BLOCK_SIZE)
    };
    let mut given = Vec::new();
    let mut live_frame_rate = None;
    let mut recalc_draw_scale = false;
    for o in &mut s.opts {
        let Some(pick) = o.queued.take() else {
            continue;
        };
        o.running = pick;
        if o.def.key == "frame_rate" {
            live_frame_rate = Some((o.written(), o.title));
        }
        if o.def.target == Target::DrawScale {
            recalc_draw_scale = true;
            given.push(format!(
                "draw_scale={}",
                pick.map_or("default", |i| o.def.choices[i].text)
            ));
        } else if o.def.target.in_block()
            && let Some(v) = rt_setting(o.def.key, o.written(), o.title).or(o.title)
        {
            // SAFETY: our copy, BLOCK_SIZE bytes.
            unsafe { put(block, o.def.target, v) };
            given.push(format!("{}={}", o.def.key, o.number(v)));
            if is_draw_scale_controlled(o.def.key) && pick.is_none() {
                recalc_draw_scale = true;
            }
        }
    }
    if recalc_draw_scale {
        let scale = draw_scale_value(&s.opts);
        // SAFETY: our copy, BLOCK_SIZE bytes.
        unsafe { apply_draw_scale(block, &s.opts, scale) };
    }
    QUEUED.store(false, Ordering::Release);
    drop(guard);
    // Clearing the cap also clears the clock override when the title has
    // supplied no value to write back to its settings block.
    if let Some((configured, title)) = live_frame_rate {
        if let Some(fps) = configured {
            gbtheflash_gpu::frame::apply_live_fps(Some(fps.round() as u32));
        } else {
            gbtheflash_gpu::frame::restore_title_fps(title.map(|v| v.round() as u32));
        }
    }
    if given.is_empty() {
        return;
    }
    // SAFETY: the manager's vtable and its set slot (the table); the set
    // reads the copy (frame_settings_copy into its pending block) and does
    // not keep it.
    let changed = unsafe {
        let vtable = *(manager as *const usize);
        let set: extern "system" fn(usize, usize) -> u8 =
            std::mem::transmute(*((vtable + m.set_slot) as *const usize));
        set(manager, block as usize)
    };
    #[cfg(feature = "diagnostics")]
    count::given(changed & 1 != 0);
    println!(
        "settings       given at once to the title's settings manager ({}): {}{}",
        thread(),
        given.join(", "),
        if changed & 1 != 0 {
            ""
        } else {
            "; it took no change"
        }
    );
    drop(copy);
}

/// The calling thread, for the log.
fn thread() -> String {
    // SAFETY: a plain query.
    let id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    format!("thread {id}")
}
#[cfg(test)]
mod tests {
    #[test]
    fn vehicle_texture_legacy_name_and_explicit_value() {
        use super::*;
        for (text, expected) in [
            ("vehicle_texture_limit = low\n", 0.0),
            (
                "vehicle_texture_limit = low\nvehicle_max_texture_quality = high\n",
                2.0,
            ),
            (
                "vehicle_max_texture_quality = high\nvehicle_texture_limit = low\n",
                2.0,
            ),
        ] {
            let file = file::File::parse(text);
            let opts = options(Path::new("settings.ini"), &file);
            let opt = opts
                .iter()
                .find(|o| o.def.key == "vehicle_max_texture_quality")
                .unwrap();
            assert_eq!(opt.written(), Some(expected));
        }
        let mut file = file::File::parse("vehicle_texture_limit = low\n");
        file.set(
            "vehicle_max_texture_quality",
            "default",
            gbtheflash_game::settings::Page::Picture,
        );
        assert!(!file.text().contains("vehicle_texture_limit"));
        assert!(
            file.text()
                .contains("vehicle_max_texture_quality = default")
        );
    }

    #[test]
    fn rt_overrides_preserve_explicit_choices_and_stock_when_features_are_off() {
        use super::rt_setting_for;
        assert_eq!(
            rt_setting_for(
                "reflection_quality",
                Some(1.0),
                Some(2.0),
                true,
                false,
                false
            ),
            Some(1.0)
        );
        assert_eq!(
            rt_setting_for("reflection_quality", None, Some(2.0), true, false, false),
            Some(3.0)
        );
        assert_eq!(
            rt_setting_for("reflection_quality", None, Some(2.0), false, false, false),
            None
        );
        assert_eq!(
            rt_setting_for(
                "global_illumination_quality",
                Some(3.0),
                Some(2.0),
                false,
                false,
                false
            ),
            Some(3.0)
        );
        assert_eq!(
            rt_setting_for(
                "global_illumination_quality",
                None,
                Some(3.0),
                false,
                false,
                false
            ),
            None
        );
        assert_eq!(
            rt_setting_for(
                "global_illumination_quality",
                Some(3.0),
                Some(2.0),
                false,
                true,
                false
            ),
            Some(2.0)
        );
        assert_eq!(
            rt_setting_for(
                "global_illumination_quality",
                Some(3.0),
                Some(2.0),
                false,
                true,
                true
            ),
            Some(3.0)
        );
    }

    #[test]
    fn system_options_preserve_f10_choices() {
        use super::*;
        let feel = SETTINGS
            .iter()
            .find(|s| s.target == Target::DualSenseFeel)
            .unwrap();
        let cap = SETTINGS
            .iter()
            .find(|s| s.target == Target::VramLimit)
            .unwrap();
        assert!(matches!(feel.when, When::Start(_)));
        assert!(matches!(cap.when, When::Now));
        assert_eq!(parse(feel, "auto"), Some(Some(0)));
        assert_eq!(parse(feel, "on"), Some(Some(1)));
        assert_eq!(parse(feel, "off"), Some(Some(2)));
        for percent in (50..=95).step_by(5) {
            let pick = parse(cap, &format!("{percent}%")).unwrap().unwrap();
            assert_eq!(cap.choices[pick].value, f64::from(percent));
        }
        assert_eq!(parse(cap, "off"), Some(Some(0)));
    }

    #[test]
    fn dualsense_audio_and_mfg_choices_round_trip() {
        use super::*;
        for index in 0..5 {
            let def = SETTINGS
                .iter()
                .find(|s| s.target == Target::DualSenseAudio(index))
                .unwrap();
            assert!(if index < 3 {
                matches!(def.when, When::Start(_))
            } else {
                matches!(def.when, When::Now)
            });
            for (i, choice) in def.choices.iter().enumerate() {
                assert_eq!(parse(def, choice.text), Some(Some(i)));
            }
        }
        let mfg = SETTINGS
            .iter()
            .find(|s| s.target == Target::MfgUnlocker)
            .unwrap();
        assert!(matches!(mfg.when, When::Start(_)));
        assert_eq!(parse(mfg, "auto"), Some(Some(0)));
        assert_eq!(parse(mfg, "on"), Some(Some(1)));
        assert_eq!(parse(mfg, "off"), Some(Some(2)));
    }
    use super::*;

    #[test]
    fn frame_interpolation_choices_round_trip() {
        let camera = SETTINGS
            .iter()
            .find(|s| s.target == Target::FrameCamera)
            .unwrap();
        assert_eq!(camera.when, When::Now);
        assert_eq!(parse(camera, "real"), Some(Some(0)));
        assert_eq!(parse(camera, "projeção"), Some(Some(1)));
        assert_eq!(parse(camera, "2"), Some(Some(2)));
        assert_eq!(parse(camera, "synced"), Some(Some(2)));
        let generator = SETTINGS
            .iter()
            .find(|s| s.target == Target::FrameGenerator)
            .unwrap();
        assert_eq!(parse(generator, "mvfg"), Some(Some(3)));
        let generation = SETTINGS
            .iter()
            .find(|s| s.target == Target::FrameGeneration)
            .unwrap();
        assert_eq!(parse(generation, "5x"), Some(Some(4)));
        assert_eq!(parse(generation, "6x"), Some(Some(5)));
    }

    #[test]
    fn frame_rate_uses_the_effective_setting_and_keeps_the_title_default_separate() {
        let file =
            file::File::parse("[picture]\nframe_rate = 30\nframe_rate = 40\nframe_rate = 45\n");
        let mut opts = options(Path::new("settings.ini"), &file);
        let rate = opts.iter_mut().find(|o| o.def.key == "frame_rate").unwrap();
        rate.env = None;
        assert_eq!(rate.written(), Some(40.0));
        rate.env = Some(("60".to_owned(), 60.0));
        assert_eq!(rate.written(), Some(60.0));
        rate.env = Some(("40".to_owned(), 40.0));
        rate.running = parse(rate.def, "30").unwrap();
        assert_eq!(rate.written(), Some(40.0));
        rate.env = None;
        rate.title = Some(40.0);
        rate.running = parse(rate.def, "default").unwrap();
        assert_eq!(rate.written(), None);
        assert_eq!(rate.title, Some(40.0));
    }

    #[test]
    fn offline_screen_effects_use_the_runtime_file_and_override_precedence() {
        let file = file::File::parse(
            "[picture]\nvignette = on\nvignette = OFF\nvignette = typo\nheat_haze = off\nheat_haze = default\n",
        );
        let mut opts = options(Path::new("settings.ini"), &file);
        let vignette = opts.iter_mut().find(|o| o.def.key == "vignette").unwrap();
        vignette.env = None;
        assert_eq!(vignette.written(), Some(0.0));
        vignette.env = Some(("on".to_owned(), 1.0));
        assert_eq!(vignette.written(), Some(1.0));
        let haze = opts.iter_mut().find(|o| o.def.key == "heat_haze").unwrap();
        haze.env = None;
        assert_eq!(
            haze.written(),
            preferred(haze.def).map(|i| haze.def.choices[i].value)
        );
    }

    #[test]
    fn frame_warp_and_its_reach_are_live_picture_options() {
        let picture: Vec<_> = SETTINGS
            .iter()
            .filter(|s| {
                s.page == gbtheflash_game::settings::Page::Picture
                    && !s.at_launch()
                    && !s.ini_only()
            })
            .map(|s| s.key)
            .collect();
        assert!(picture.contains(&"frame_warp") && picture.contains(&"frame_warp_reach"));
        let text = file::default_text();
        assert!(text.contains("frame_warp = off\n") && text.contains("frame_warp_reach = 1.9\n"));
        let warp = SETTINGS
            .iter()
            .find(|d| d.target == Target::FrameWarp)
            .unwrap();
        assert_eq!(warp.when, When::Now);
        assert_eq!(parse(warp, "on"), Some(Some(1)));
        let reach = SETTINGS
            .iter()
            .find(|d| d.target == Target::FrameWarpReach)
            .unwrap();
        assert_eq!(reach.when, When::Now);
        assert_eq!(parse(reach, "default"), Some(None));
        assert_eq!(parse(reach, "1.9"), Some(Some(2)));
        assert_eq!(parse(reach, "2.50"), Some(Some(3)));
        assert_eq!(parse(reach, "2.2"), None);
        let file = file::File::parse("[picture]\nframe_warp_reach = 3.0\n");
        let mut opts = options(Path::new("settings.ini"), &file);
        let opt = opts
            .iter_mut()
            .find(|o| o.def.target == Target::FrameWarpReach)
            .unwrap();
        opt.env = None;
        assert_eq!(opt.written(), Some(3.0));
    }

    #[test]
    fn panel_scale_env_takes_a_percent_or_a_factor_within_bounds() {
        let def = SETTINGS
            .iter()
            .find(|d| d.target == Target::PanelScale)
            .unwrap();
        assert_eq!(parse(def, "50%"), None);
        assert_eq!(parse(def, "default"), Some(None));
        assert!(file::default_text().contains("panel_scale = 75%\n"));
        for (text, factor) in [
            ("120", 1.2),
            ("120%", 1.2),
            ("1.2", 1.2),
            (" 75 % ", 0.75),
            ("0.75", 0.75),
            ("200", 2.0),
            ("2", 2.0),
            ("200%", 2.0),
        ] {
            assert_eq!(parse_panel_scale_env(text), Some(factor), "{text}");
        }
        for text in [
            "50", "74.99%", "200.01", "0.5", "3", "1.2%", "big", "", "NaN", "inf",
        ] {
            assert_eq!(parse_panel_scale_env(text), None, "{text}");
        }
    }

    #[test]
    fn panel_scale_menu_saves_resets_and_respects_the_environment() {
        use gbtheflash_gpu::overlay::panel_scale;
        use std::fs;

        // Isolate the menu state and environment from concurrent settings tests.
        const CHILD: &str = "GBTHEFLASH_TEST_PANEL_SCALE";
        let Ok(case) = std::env::var(CHILD) else {
            for value in ["50", "1.236"] {
                let output = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        std::thread::current().name().unwrap(),
                        "--nocapture",
                    ])
                    .env(CHILD, value)
                    .env("GBTHEFLASH_PANEL_SCALE", value)
                    .output()
                    .unwrap();
                let stdout = String::from_utf8_lossy(&output.stdout);
                assert!(
                    output.status.success() && stdout.contains("1 passed;"),
                    "{stdout}{}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            return;
        };

        let path =
            std::env::temp_dir().join(format!("gbtheflash-panel-{}.ini", std::process::id()));
        let text = "[picture]\nfirst_person_fov = 91\npanel_scale = 75%\n";
        fs::write(&path, text).unwrap();
        load(path.clone());
        let press = |action| {
            assert!(input(action, true));
            input(0, false);
        };
        let row = menu::test_row(state().as_ref().unwrap(), 0, Target::PanelScale).unwrap();
        press(TOGGLE);
        for _ in 0..row {
            press(DOWN);
        }
        if case == "50" {
            // An invalid override leaves the saved choice editable.
            assert_eq!(panel_scale(), 75);
            for (label, percent) in [
                ("100%", 100),
                ("125%", 125),
                ("150%", 150),
                ("200%", 200),
                ("75%", 75),
            ] {
                press(CONFIRM);
                press(RIGHT);
                press(CONFIRM);
                assert_eq!(panel_scale(), percent);
                assert_eq!(
                    fs::read_to_string(&path).unwrap(),
                    text.replace("75%", label)
                );
                assert!(!QUEUED.load(Ordering::Acquire));
            }
        } else {
            assert_eq!(panel_scale(), 124);
            press(CONFIRM);
            press(RIGHT);
            press(CONFIRM);
            assert_eq!(panel_scale(), 124);
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        press(TOGGLE);
        assert_eq!(fov(FovView::FirstOnFoot), Some(91.0));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn each_fov_has_a_native_default_and_whole_degree_choices() {
        let template = file::default_text();
        assert!(!template.contains("profile_4k ="));
        assert!(!template.contains("fov_scale ="));
        for view in FovView::ALL {
            let defs: Vec<_> = SETTINGS
                .iter()
                .filter(|s| s.target == Target::Fov(view))
                .collect();
            assert_eq!(defs.len(), 1);
            let def = defs[0];
            assert!(!def.target.in_block());
            assert_eq!(def.when, When::Now);
            assert_eq!(parse(def, "default"), Some(None));
            let value = preferred(def).map_or("default", |i| def.choices[i].text);
            assert!(template.contains(&format!("{} = {value}\n", def.key)));
            assert_eq!(file::values(def), "default, 70 to 120");
            for (i, value) in (70..=120).enumerate() {
                assert_eq!(parse(def, &value.to_string()), Some(Some(i)));
                assert_eq!(def.choices[i].value, f64::from(value));
            }
            assert_eq!(parse(def, "90.0"), parse(def, "90"));
            for invalid in ["", "0", "69", "121", "90.5", "NaN", "inf"] {
                assert_eq!(parse(def, invalid), None);
            }
        }
    }

    #[test]
    fn legacy_fov_migrates_only_where_new_values_are_absent() {
        let text = "[picture]\nfov_first_vehicle = 105\nfirst_person_fov = 91\nfov_third_on_foot = 80\nprofile_4k = performance\nfov_scale = 1.5\n";
        let file = file::File::parse(text);
        let opts = options(Path::new("settings.ini"), &file);
        let value = |view| {
            opts.iter()
                .find(|o| o.def.target == Target::Fov(view))
                .and_then(|o| o.wanted.map(|i| o.def.choices[i].value))
        };
        assert_eq!(value(FovView::FirstOnFoot), Some(91.0));
        assert_eq!(value(FovView::FirstVehicle), Some(105.0));
        assert_eq!(value(FovView::ThirdOnFoot), Some(80.0));
        let third_vehicle = opts
            .iter()
            .find(|o| o.def.target == Target::Fov(FovView::ThirdVehicle))
            .unwrap();
        assert_eq!(
            value(FovView::ThirdVehicle),
            preferred(third_vehicle.def).map(|i| third_vehicle.def.choices[i].value)
        );
        let explicit_default =
            file::File::parse("[picture]\nfirst_person_fov = 95\nfov_first_on_foot = default\n");
        let opts = options(Path::new("settings.ini"), &explicit_default);
        let first = opts
            .iter()
            .find(|o| o.def.target == Target::Fov(FovView::FirstOnFoot))
            .unwrap();
        assert_eq!(first.wanted, preferred(first.def));
        assert!(
            opts.iter()
                .find(|o| o.def.target == Target::Fov(FovView::FirstVehicle))
                .unwrap()
                .wanted
                .is_some()
        );
    }

    #[test]
    fn game_default_is_a_display_label_only_for_the_upscaler() {
        for (key, expected) in [("upscaler", "Game Default (TAAU)"), ("reflex", "off")] {
            let def = SETTINGS.iter().find(|d| d.key == key).unwrap();
            let i = def
                .choices
                .iter()
                .position(|choice| choice.text == "off")
                .unwrap();
            let opt = Opt {
                def,
                wanted: Some(i),
                running: Some(i),
                profile: None,
                queued: None,
                title: None,
                env: None,
            };
            assert_eq!(opt.text(Some(i)), expected);
            assert_eq!(opt.def.choices[i].text, "off");
        }
    }

    #[test]
    fn the_output_settles_once_and_a_fallback_holds_at_later_applies() {
        let (width_at, height_at) = SETTINGS
            .iter()
            .find_map(|d| match d.target {
                Target::OutputSize {
                    width_at,
                    height_at,
                } => Some((width_at, height_at)),
                _ => None,
            })
            .unwrap();
        let mut block = vec![0u8; BLOCK_SIZE];
        let b = block.as_mut_ptr();
        let size = |b: *mut u8| unsafe {
            (
                read(b, width_at, Kind::U32) as u32,
                read(b, height_at, Kind::U32) as u32,
            )
        };
        let put = |b: *mut u8, (w, h): (u32, u32)| unsafe {
            write(b, width_at, Kind::U32, f64::from(w));
            write(b, height_at, Kind::U32, f64::from(h));
        };

        // 16:10 asked for, the patches declined: 2560x1440, and still at a
        // later apply that puts the environment's 2560x1600 back.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (2560, 1600));
        unsafe { settle_output(b, (width_at, height_at), true, &mut run, || false) };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((2560, 1440), true, (2560, 1440))
        );
        put(b, (2560, 1600));
        unsafe {
            settle_output(b, (width_at, height_at), false, &mut run, || {
                panic!("asked once")
            })
        };
        assert_eq!((run.size, size(b)), ((2560, 1440), (2560, 1440)));

        // The patches in: 16:10 stays.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (2560, 1600));
        unsafe { settle_output(b, (width_at, height_at), true, &mut run, || true) };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((2560, 1600), false, (2560, 1600))
        );

        // A listed size: the patches are not asked about.
        let mut run = RunOutput {
            size: (0, 0),
            fell_back: false,
        };
        put(b, (1920, 1080));
        unsafe {
            settle_output(b, (width_at, height_at), true, &mut run, || {
                panic!("not asked")
            })
        };
        assert_eq!(
            (run.size, run.fell_back, size(b)),
            ((1920, 1080), false, (1920, 1080))
        );
    }

    #[test]
    fn an_unlisted_size_without_the_patches_falls_back_to_the_listed_one_inside() {
        assert_eq!(listed_within(2560, 1600), (2560, 1440));
        assert_eq!(listed_within(3840, 2400), (3840, 2160));
        assert_eq!(listed_within(1920, 1200), (1920, 1080));
        assert_eq!(listed_within(1680, 1050), (1664, 936));
        assert_eq!(listed_within(1280, 800), (1280, 720));
        assert_eq!(listed_within(800, 600), (1280, 720));
    }

    #[test]
    fn bom_is_not_part_of_a_section_or_the_first_key() {
        use gbtheflash_game::settings::Page;
        let mut file = file::File::parse("\u{feff}hdr = on\n[picture]\nb = 1\n");
        let first = file.entries().next().unwrap();
        assert_eq!((first.line, first.key, first.value), (1, "hdr", "on"));
        file.set("hdr", "off", Page::Picture);
        assert_eq!(file.text(), "\u{feff}hdr = off\n[picture]\nb = 1\n");
        let mut file = file::File::parse("\u{feff}[picture]\r\na = 1\r\n");
        file.set("b", "2", Page::Picture);
        assert_eq!(file.text(), "\u{feff}[picture]\r\na = 1\r\nb = 2\r\n");
        assert_eq!(file::File::parse("\u{feff}; comment\n").strays().count(), 0);
        assert_eq!(file::File::parse("plain = text\n").text(), "plain = text\n");
    }

    #[test]
    fn menu_preserves_unreadable_settings_and_merges_after_recovery() {
        use std::fs;
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("gbtheflash-ini-{}-{unique}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        let def = SETTINGS
            .iter()
            .find(|s| s.target == Target::Fov(FovView::FirstOnFoot))
            .unwrap();
        let mut parsed = file::File::parse("");
        for bytes in [b"\xff\xfeh\0d\0r\0".as_slice(), b"h\0d\0r\0", b"; \xe9"] {
            fs::write(&path, bytes).unwrap();
            assert!(save_choice(&path, &mut parsed, def, "85").is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }

        let actual = "\u{feff}[picture]\r\n; keep this\r\nhdr = on\r\nfov_first_on_foot = 80\r\n";
        fs::write(&path, actual).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let mut parsed = file::File::parse(actual);
            let lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            save_choice(&path, &mut parsed, def, "85").unwrap();
            assert!(settings_pending_path(&path).is_file());
            drop(lock);
            let replayed = recover_pending_settings(&path).unwrap();
            let expected = actual.replace("fov_first_on_foot = 80", "fov_first_on_foot = 85");
            assert_eq!(replayed, expected);
            assert_eq!(fs::read_to_string(&path).unwrap(), expected);
            assert!(!settings_pending_path(&path).exists());
        }
        save_choice(&path, &mut parsed, def, "85").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            actual.replace("80", "85")
        );
        assert!(save(&path, Some(actual), "stale").is_err());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            actual.replace("80", "85")
        );
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_file(&path).unwrap();
        save(&path, None, actual).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), actual);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn pending_settings_merge_multiple_f10_choices_with_latest_file() {
        use std::fs;
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "gbtheflash-pending-settings-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        let actual = "[picture]\n; preserve\nhdr = on\nfov_first_on_foot = 80\n";
        fs::write(&path, actual).unwrap();
        let fov = SETTINGS
            .iter()
            .find(|s| s.target == Target::Fov(FovView::FirstOnFoot))
            .unwrap();
        let hdr = SETTINGS.iter().find(|s| s.target == Target::Hdr).unwrap();
        save_pending(&path, fov, "84").unwrap();
        save_pending(&path, fov, "85").unwrap();
        save_pending(&path, hdr, "off").unwrap();
        let expected = actual
            .replace("hdr = on", "hdr = off")
            .replace("fov_first_on_foot = 80", "fov_first_on_foot = 85");
        assert_eq!(
            recover_pending_settings(&path).as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert!(!settings_pending_path(&path).exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ray_reconstruction_changes_live_and_saves_from_picture_menu() {
        const CHILD: &str = "GBTHEFLASH_TEST_RR_MENU";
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
        let def = SETTINGS
            .iter()
            .find(|setting| setting.target == Target::RayReconstruction)
            .unwrap();
        let path =
            std::env::temp_dir().join(format!("gbtheflash-rr-menu-{}.ini", std::process::id()));
        let contents = "[picture]\nray_reconstruction = off\n";
        let off = parse(def, "off").unwrap();
        let on = parse(def, "on").unwrap();
        *state() = Some(State {
            path: path.clone(),
            file: file::File::parse(contents),
            opts: vec![Opt {
                def,
                wanted: off,
                running: off,
                profile: None,
                queued: None,
                title: None,
                env: None,
            }],
            menu: menu::Menu::default(),
            manager: None,
            live: false,
            applied: false,
        });
        ours(def.target, Some(0.0));

        let press = |action| {
            assert!(input(action, true));
            input(0, false);
        };
        press(TOGGLE);
        let page = (0..8)
            .find(|&page| {
                menu::test_row(state().as_ref().unwrap(), page, Target::RayReconstruction).is_some()
            })
            .unwrap();
        menu::test_select(state().as_mut().unwrap(), page, Target::RayReconstruction);
        press(CONFIRM);
        press(RIGHT);
        press(CONFIRM);
        assert!(gbtheflash_gpu::rr::asked());
        assert_eq!(state().as_ref().unwrap().opts[0].running, on);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("ray_reconstruction = on")
        );

        press(CONFIRM);
        press(LEFT);
        press(CONFIRM);
        assert!(!gbtheflash_gpu::rr::asked());
        assert_eq!(state().as_ref().unwrap().opts[0].running, off);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("ray_reconstruction = off")
        );

        press(TOGGLE);
        *state() = None;
        gbtheflash_gpu::rr::ask(None);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn neural_rendering_is_off_by_default() {
        let def = SETTINGS
            .iter()
            .find(|setting| setting.target == Target::NeuralRendering)
            .unwrap();
        assert_eq!(def.key, "neural_rendering");
        assert_eq!(def.target.layer_default(), Some("off"));
        assert_eq!(def.choices[0].text, "off");
        assert_eq!(parse(def, "default"), Some(None));
        assert_eq!(parse(def, "off"), Some(Some(0)));
        assert_eq!(parse(def, "on"), Some(Some(1)));
        assert_eq!(parse(def, "unknown"), None);
    }

    #[test]
    fn neural_rendering_resolution_defaults_to_full() {
        let def = SETTINGS
            .iter()
            .find(|setting| setting.target == Target::NeuralRenderingScale)
            .unwrap();
        assert_eq!(def.key, "neural_rendering_scale");
        assert_eq!(def.target.layer_default(), Some("native"));
        assert!(
            def.choices
                .iter()
                .any(|c| c.text == "native" && c.value == 1.0)
        );
        assert_eq!(parse(def, "100%"), parse(def, "native"));
        for text in ["125%", "150%", "175%", "200%"] {
            assert_eq!(parse(def, text), None);
        }
        for (text, scale) in [("100%", 1.0), ("75%", 0.75), ("50%", 0.5), ("25%", 0.25)] {
            let pick = parse(def, text).unwrap().expect("one of the choices");
            assert_eq!(def.choices[pick].value, scale);
        }
        for value in [0.75, 0.25] {
            let pick = parse(def, &value.to_string()).unwrap().unwrap();
            assert_eq!(def.choices[pick].value, value);
        }
    }
}
mod context_help;
mod nvidia_help;
