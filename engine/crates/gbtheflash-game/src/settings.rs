//! The title's graphics settings the layer offers the player (the
//! settings file and the menu over the game, `gbtheflash_hle::settings`):
//! where each lies in the title's settings block, its type, the values
//! offered, and when a change reaches the picture.
//!
//! The block (0x6F8 bytes) is the one `frame_settings_mgr_apply` takes
//! and makes current: a profile part at +0x10 and the system part at
//! +0x450, whose graphics part is at +0x460, its advanced graphics part
//! at +0x4E0 and its video part at +0x628. Offsets here are of the
//! block, as read in the title's code.

/// The size of a settings block.
pub const BLOCK_SIZE: usize = 0x6F8;

/// Recognize the name used by older PortGB profiles for this title setting.
pub fn canonical_key(key: &str) -> &str {
    match key {
        "vehicle_texture_limit" => "vehicle_max_texture_quality",
        _ => key,
    }
}


/// How a field is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One byte, 0 or 1.
    Bool,
    U32,
    I32,
    F32,
}

/// What an option sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A field of the title's settings block, at this offset.
    Field { at: usize, kind: Kind },
    /// The render size while an upscaler of ours answers the title's, as
    /// a part of the output size (`apps/gbtheflash` `fsr_render_size`).
    UpscalerScale,
    /// Optional per-backend render scale. 1 = DLSS, 2 = FSR, 3 = XeSS.
    BackendScale(u32),
    /// The driver's low latency mode (`gbtheflash_gpu::reflex`): 0 off, 1 on,
    /// 2 on with boost.
    Reflex,
    /// Experimental NVIDIA Reflex 2 Frame Warp: 0 off (default), 1 on.
    FrameWarp,
    /// The most Frame Warp turns a frame, in degrees
    /// (`gbtheflash_gpu::framewarp::set_reach`).
    FrameWarpReach,
    /// What answers the title's upscaler (`gbtheflash_gpu::dlss`): 0 the
    /// title's own, 1 DLSS, 2 FSR.
    Upscaler,
    /// The upscaled picture's sharpening (`gbtheflash_gpu::sharpen`): 0 off
    /// to 1.
    Sharpening,
    /// Independent XeSS adjustment, from gentle smoothing to sharpening.
    XessSharpening,
    /// FSR's native RCAS strength, independently of DLSS.
    FsrSharpening,
    /// Filter applied to XeSS output, independently of DLSS.
    XessSharpener,
    /// Raw reflection chain boot mode.
    RawRr,
    /// Title-side raw reflection integration selected at startup.
    RawRrTitle,
    /// Request the raw reflection route on a boot already armed for it.
    RawRrLive,
    /// NGX Ray Reconstruction model hint.
    RrPreset,
    XessPreset,
    XessExposure,
    XessVelocity,
    XessJitter,
    /// Which sharpening filter runs on DLSS and XeSS output (`gbtheflash_gpu::sharpen`):
    /// 0 AMD RCAS (default), 1 AMD CAS.
    Sharpener,
    DlssPreset,
    Exposure,
    /// DLSS Ray Reconstruction: 0 off, 1 on.
    RayReconstruction,
    /// DLSS 5 neural rendering on the finished picture
    /// (`gbtheflash_gpu::dlss::nr`, experimental): 0 off, 1 on.
    NeuralRendering,
    /// Optional preset applied by the startup script.
    FidelityProfile,
    /// Neural runtime route, selected before initialization.
    NeuralRenderingBackend,
    NeuralRenderingModel,
    /// Style, intensity, local structure, local tone, skin structure and mask.
    NeuralTuning(u8),
    /// Neural rendering look parameter (style, intensity, structure, tone, skin, mask).
    /// The size its model works at, each side as a part of the picture's
    /// (`gbtheflash_gpu::dlss::nr::ask_scale`): 1, 0.75, 0.5 or 0.25.
    NeuralRenderingScale,
    /// The pictures frame generation makes to each of the title's frames
    /// (`gbtheflash_gpu::dlssfg`): 0 none, 1 to 3.
    FrameGeneration,
    /// What generates them (`gbtheflash_gpu::dlssfg`): 1 DLSS, 2 FSR.
    FrameGenerator,
    /// Camera used for frame interpolation, independent of Frame Warp.
    FrameCamera,
    /// The levels below the title's choice every streamed texture is asked
    /// for (`gbtheflash_gpu::cardmem` `ask_texture_drop`): 0 to 2.
    TextureDetail,
    /// The title's first-person camera: 0 off, 1 on.
    FirstPerson,
    /// Horizontal field of view at 16:9 for one gameplay view.
    Fov(FovView),
    /// One of the title's screen effects ([`ScreenEffect`]): 0 left out, 1 kept (the
    /// title's own look).
    ScreenEffect(ScreenEffect),
    /// A size, two u32 fields of the title's settings block: the width at
    /// `width_at`, the height at `height_at`. Its choices' values are
    /// [`size`]'s.
    OutputSize { width_at: usize, height_at: usize },
    /// How the presentation window is shown (`gbtheflash_gpu::ask_display_mode`):
    /// 0 windowed, 1 borderless fullscreen (default; Alt+Enter toggles).
    DisplayMode,
    /// HDR10 output (`gbtheflash_gpu::hdr::ask_hdr`): 0 off (SDR), 1 on (HDR10).
    Hdr,
    /// Reference white and peak luminance for HDR10, in nits.
    HdrPaperWhite,
    HdrPeakNits,
    /// Composite draw distance scale (`lod_scale`, `grass_lod`, and inverse
    /// `small_cull_threshold` for `< 100%`) applied dynamically to un-overridden fields.
    DrawScale,
    /// Live ambient & scenario pedestrian crowd density multiplier (`gbtheflash_hle::population`).
    CrowdDensity,
    /// Interior scenario density requested through the bundled native bridge.
    InteriorScenarioDensity,
    /// Live road vehicle density multiplier (`gbtheflash_hle::population`).
    TrafficDensity,
    /// Live parked vehicle density, optionally following road traffic.
    ParkedDensity,
    /// F9 performance overlay size relative to the monitor's text scale.
    PanelScale,
    /// Live rain fix toggle, enabled by default.
    RainFix,
    /// Scales the falling rain intensity requested by the rain fix.
    RainDensity,
    /// Controls the Random Weather Luau script through the mod manager.
    RandomWeather,
    /// PortGB mod setting shared with the local launcher.
    PortMod(u8),
    /// Experimental early release of completely idle card heaps at startup.
    IdleHeapTrim,
    /// Prioriza o neural interno diante da previsão de pressão de memória.
    NeuralPriority,
    /// Optional ceiling as a percentage of the adapter's dedicated memory.
    VramLimit,
    /// DualSense PS5 haptic settings, installed before title execution.
    DualSenseFeel,
    /// Haptics, speaker, radio and their two gain controls.
    DualSenseAudio(u8),
    /// Optional external MFG interposer, loaded at startup.
    MfgUnlocker,
}

impl Target {
    /// The text of what the layer does with one of its own options left
    /// at default; `None` for a field of the title's, whose default is the
    /// title's value.
    pub const fn layer_default(self) -> Option<&'static str> {
        match self {
        Target::Field { .. } | Target::OutputSize { .. } => None,
            Target::Upscaler => Some("DLSS where the card has it, else FSR"),
            Target::UpscalerScale => Some("performance"),
            Target::BackendScale(4) => Some("jogo"),
            Target::BackendScale(_) => Some("modo comum"),
            Target::Sharpening => Some("0.2"),
            Target::XessSharpening => Some("off"),
            Target::FsrSharpening => Some("DLSS sharpening strength"),
            Target::XessSharpener => Some("DLSS filter"),
            Target::RrPreset => Some("F"),
            Target::RawRr | Target::RawRrTitle => Some("off"),
            Target::RawRrLive => Some("boot"),
            Target::XessPreset => Some("automático"),
            Target::XessExposure | Target::XessVelocity | Target::XessJitter => Some("1"),
            Target::RayReconstruction => Some("off"),
            Target::NeuralRendering => Some("off"),
            Target::FidelityProfile => Some("off"),
            Target::NeuralRenderingBackend => Some("auto"),
            Target::NeuralRenderingModel => Some("default"),
            Target::NeuralTuning(0) => Some("Style A"),
            Target::NeuralTuning(1 | 2) => Some("1"),
            Target::NeuralTuning(3) => Some("0"),
            Target::NeuralTuning(4) => Some("-1"),
    Target::NeuralTuning(6) => Some("0%"),
    Target::NeuralTuning(7) => Some("0%"),
    Target::NeuralTuning(8) => Some("on"),
            Target::NeuralTuning(9) => Some("Sem limite"),
        Target::NeuralTuning(10) => Some("1"),
        Target::NeuralTuning(11 | 12 | 13) => Some("75%"),
            Target::NeuralTuning(_) => Some("on"),
            Target::NeuralRenderingScale => Some("native"),
            Target::Sharpener => Some("cas"),
            Target::DlssPreset => Some("K"),
            Target::Exposure => Some("0.00"),
            Target::Reflex => Some("on"),
            Target::FrameWarp => Some("off"),
            Target::FrameWarpReach => Some("1.9"),
            Target::FrameGeneration => Some("off"),
            Target::FrameGenerator => Some("DLSS where the card has it, else FSR"),
            Target::FrameCamera => Some("real"),
            Target::TextureDetail => Some("full"),
            Target::FirstPerson => Some("off"),
            Target::Fov(_) => Some("jogo"),
            Target::ScreenEffect(_) => Some("on"),
            Target::DisplayMode => Some("borderless"),
            Target::Hdr => Some("off"),
            Target::HdrPaperWhite | Target::HdrPeakNits => Some("auto"),
            Target::RainFix => Some("on"),
            Target::RainDensity => Some("100%"),
            Target::PortMod(_) => None,
            Target::RandomWeather => Some("launcher"),
            Target::IdleHeapTrim => Some("off"),
            Target::NeuralPriority => Some("on"),
            Target::VramLimit => Some("off"),
            Target::DualSenseFeel => Some("auto"),
            Target::DualSenseAudio(_) | Target::MfgUnlocker => Some("auto"),
            Target::ParkedDensity => Some("Seguir trânsito"),
            Target::InteriorScenarioDensity => Some("100%"),
            Target::DrawScale | Target::CrowdDensity | Target::TrafficDensity | Target::PanelScale => Some("100%"),
        }
    }

    /// Whether it sets fields of the title's settings block (else it is one
    /// of the layer's own options).
    pub const fn in_block(self) -> bool {
        match self {
            Target::Field { .. } | Target::OutputSize { .. } | Target::DrawScale => true,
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
            | Target::XessExposure | Target::XessVelocity | Target::XessJitter
            | Target::Sharpener
            | Target::DlssPreset
            | Target::Exposure
            | Target::RayReconstruction
            | Target::NeuralRendering
            | Target::FidelityProfile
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
            | Target::CrowdDensity
            | Target::InteriorScenarioDensity
            | Target::TrafficDensity
            | Target::ParkedDensity
            | Target::PanelScale
            | Target::PortMod(_) | Target::RainFix | Target::RainDensity | Target::RandomWeather | Target::IdleHeapTrim | Target::NeuralPriority | Target::VramLimit | Target::DualSenseFeel | Target::DualSenseAudio(_) | Target::MfgUnlocker | Target::RawRr | Target::RawRrTitle | Target::RawRrLive => false,
        }
    }
}

/// A gameplay view with an independently adjustable horizontal field of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FovView {
    ThirdOnFoot,
    ThirdVehicle,
    FirstOnFoot,
    FirstVehicle,
}

impl FovView {
    pub const ALL: [Self; 4] = [Self::ThirdOnFoot, Self::ThirdVehicle, Self::FirstOnFoot, Self::FirstVehicle];

    pub const fn index(self) -> usize {
        match self {
            Self::ThirdOnFoot => 0,
            Self::ThirdVehicle => 1,
            Self::FirstOnFoot => 2,
            Self::FirstVehicle => 3,
        }
    }
}

/// One of the title's screen effects the layer can leave out ([`Target::ScreenEffect`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEffect {
    /// Depth of field: the circle of confusion made 0 (`gbtheflash_gpu::shader_cache`).
    DepthOfField,
    /// The vignette of the final composite (`gbtheflash_gpu::shader_cache`).
    Vignette,
    /// The darker vignette when aiming or moving fast (`apps/gbtheflash` `hooks::aim_vignette`).
    AimVignette,
    /// The screen gradient behind the dark screen edges, in the composite and the
    /// local-exposure grid (`gbtheflash_gpu::shader_cache`).
    DarkEdges,
    /// Heat-haze shimmer distortion in `PS_EarlyComposite_HeatHaze_*` and
    /// `CS_*ApplyDiffusionInScattering_HeatHaze` (`gbtheflash_gpu::shader_cache`).
    HeatHaze,
}

/// A size as one number, a [`Choice`]'s value for [`Target::OutputSize`]:
/// width x 65536 + height. Both sides are below 65536, so the number is
/// below 2^32 and an f64 holds it exactly; [`size_of`] gives the two back.
pub const fn size(width: u32, height: u32) -> f64 {
    (width as u64 * 65536 + height as u64) as f64
}

/// The width and the height of a number made by [`size`].
pub fn size_of(v: f64) -> (u32, u32) {
    let n = v as u64;
    ((n >> 16) as u32, (n & 0xFFFF) as u32)
}

/// The output sizes in the title's own fixed mode list (all 16:9). Any
/// other size of the Resolution option needs `gbtheflash-ultrawide`'s
/// any-resolution patches to be shown at that size.
pub const TITLE_SIZES: [(u32, u32); 5] = [
    (3840, 2160),
    (2560, 1440),
    (1920, 1080),
    (1664, 936),
    (1280, 720),
];

/// Whether the title lists `(width, height)` itself ([`TITLE_SIZES`]).
pub fn title_lists(width: u32, height: u32) -> bool {
    TITLE_SIZES.contains(&(width, height))
}

/// The largest the title's UI plane (its second set of back buffers) gets
/// for a `width` x `height` output, for the back-buffer budget: 3840x2160
/// for the sizes it lists; for any other, the size `gbtheflash-ultrawide` lays
/// the UI out at with default HUD scale, including the pause map adjustment
/// at native scale. On Series S the patches set the plane's target to this
/// size while `gbtheflash_hle` keeps `uiResolution` at 3840x2160.
pub fn ui_plane(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 || title_lists(width, height) {
        return (3840, 2160);
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let mut k = (2160.0 / h)
        .max(3840.0 / w)
        .max(1.0)
        .min(16384.0 / w.max(h));
    if (k - 1.0).abs() <= 1e-3 {
        if u64::from(width) * 9 == u64::from(height) * 16 {
            return (width, height);
        }
        k = 1.01;
    }
    ((w * k).round() as u32, (h * k).round() as u32)
}

/// The size a `GBTHEFLASH_RESOLUTION`-style text names, if it is one of the
/// Resolution option's choices (case ignored, e.g. `2560x1600`).
pub fn output_choice(text: &str) -> Option<(u32, u32)> {
    let def = SETTINGS
        .iter()
        .find(|s| matches!(s.target, Target::OutputSize { .. }))?;
    def.choices
        .iter()
        .find(|c| c.text.eq_ignore_ascii_case(text.trim()))
        .map(|c| size_of(c.value))
}

/// When a changed value reaches the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// While it runs: the title does not list the field among those
    /// whose change needs a restart (`frame_settings_needs_restart_cmp`),
    /// and the change goes the way the title's own changes go (its
    /// settings manager's set, then its commit at the manager's update).
    Now,
    /// While it runs, by the title's frame reset: the title lists the
    /// field among those whose change it keeps apart
    /// (`frame_settings_needs_restart_cmp`). Its settings manager's set
    /// puts such a change into its restart-pending block and asks for a
    /// frame reset; at the next frame boundary the render thread commits
    /// the block, gives the alias pool back, runs the 48 callbacks that
    /// make the targets, pools and passes again from the current
    /// settings, and builds the pool anew (the frame reset).
    /// The change goes to the same set as one that takes
    /// effect at once.
    Reset,
    /// At the next start, for the reason given. Only [`Setting::at_launch`]
    /// options are excluded from the file and menu.
    Start(&'static str),
}

/// The page of the menu and the section of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Fields whose effect was read in the title's code, and the layer's
    /// own option.
    Picture,
    /// Fields the title reads whose effect on this host is not known.
    Untested,
}

/// One value offered: its text in the file and the menu, and the number
/// stored (as the field's kind; for one of the layer's own options, as its
/// [`Target`] says).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub text: &'static str,
    pub value: f64,
}

/// One option: of the file and the menu, or given at the launch alone
/// ([`Setting::at_launch`]).
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    /// The file's key (ours, not the title's); the option's name in the log.
    pub key: &'static str,
    pub page: Page,
    pub label: &'static str,
    /// What it does, in one line.
    pub about: &'static str,
    pub target: Target,
    pub choices: &'static [Choice],
    pub when: When,
    /// An environment variable that sets the same thing and wins over
    /// the file.
    pub env: Option<&'static str>,
}

impl Setting {
    /// Omitted from F10 and its generated settings.ini template. The launcher can opt in.
    /// None is now: Reflex 2 Frame Warp is listed in F10 with its reach.
    pub const fn ini_only(&self) -> bool {
        false
    }


    /// Whether an option is excluded from the persistent in-game menu.
    /// Startup options are visible and explain that a restart is required.
    pub const fn at_launch(&self) -> bool {
        false
    }
}

/// An option given at the launch alone has a variable to be given by.
const _: () = {
    let mut i = 0;
    while i < SETTINGS.len() {
        assert!(!SETTINGS[i].at_launch() || SETTINGS[i].env.is_some());
        i += 1;
    }
};

const fn c(text: &'static str, value: f64) -> Choice {
    Choice { text, value }
}

// Keep the INI text and the slider's numeric steps identical.
macro_rules! degrees {
    ($($angle:literal),+ $(,)?) => {
        &[$(c(stringify!($angle), $angle as f64)),+]
    };
}

const SWITCH: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
const RAIN_DENSITY_STEPS: &[Choice] = &[
    c("0%", 0.0), c("10%", 0.1), c("20%", 0.2), c("30%", 0.3),
    c("40%", 0.4), c("50%", 0.5), c("60%", 0.6), c("70%", 0.7),
    c("80%", 0.8), c("90%", 0.9), c("100%", 1.0),
];
const PERCENT_STEPS: &[Choice] = &[
    c("25%", 25.0 / 100.0),
    c("26%", 26.0 / 100.0),
    c("27%", 27.0 / 100.0),
    c("28%", 28.0 / 100.0),
    c("29%", 29.0 / 100.0),
    c("30%", 30.0 / 100.0),
    c("31%", 31.0 / 100.0),
    c("32%", 32.0 / 100.0),
    c("33%", 33.0 / 100.0),
    c("34%", 34.0 / 100.0),
    c("35%", 35.0 / 100.0),
    c("36%", 36.0 / 100.0),
    c("37%", 37.0 / 100.0),
    c("38%", 38.0 / 100.0),
    c("39%", 39.0 / 100.0),
    c("40%", 40.0 / 100.0),
    c("41%", 41.0 / 100.0),
    c("42%", 42.0 / 100.0),
    c("43%", 43.0 / 100.0),
    c("44%", 44.0 / 100.0),
    c("45%", 45.0 / 100.0),
    c("46%", 46.0 / 100.0),
    c("47%", 47.0 / 100.0),
    c("48%", 48.0 / 100.0),
    c("49%", 49.0 / 100.0),
    c("50%", 50.0 / 100.0),
    c("51%", 51.0 / 100.0),
    c("52%", 52.0 / 100.0),
    c("53%", 53.0 / 100.0),
    c("54%", 54.0 / 100.0),
    c("55%", 55.0 / 100.0),
    c("56%", 56.0 / 100.0),
    c("57%", 57.0 / 100.0),
    c("58%", 58.0 / 100.0),
    c("59%", 59.0 / 100.0),
    c("60%", 60.0 / 100.0),
    c("61%", 61.0 / 100.0),
    c("62%", 62.0 / 100.0),
    c("63%", 63.0 / 100.0),
    c("64%", 64.0 / 100.0),
    c("65%", 65.0 / 100.0),
    c("66%", 66.0 / 100.0),
    c("67%", 67.0 / 100.0),
    c("68%", 68.0 / 100.0),
    c("69%", 69.0 / 100.0),
    c("70%", 70.0 / 100.0),
    c("71%", 71.0 / 100.0),
    c("72%", 72.0 / 100.0),
    c("73%", 73.0 / 100.0),
    c("74%", 74.0 / 100.0),
    c("75%", 75.0 / 100.0),
    c("76%", 76.0 / 100.0),
    c("77%", 77.0 / 100.0),
    c("78%", 78.0 / 100.0),
    c("79%", 79.0 / 100.0),
    c("80%", 80.0 / 100.0),
    c("81%", 81.0 / 100.0),
    c("82%", 82.0 / 100.0),
    c("83%", 83.0 / 100.0),
    c("84%", 84.0 / 100.0),
    c("85%", 85.0 / 100.0),
    c("86%", 86.0 / 100.0),
    c("87%", 87.0 / 100.0),
    c("88%", 88.0 / 100.0),
    c("89%", 89.0 / 100.0),
    c("90%", 90.0 / 100.0),
    c("91%", 91.0 / 100.0),
    c("92%", 92.0 / 100.0),
    c("93%", 93.0 / 100.0),
    c("94%", 94.0 / 100.0),
    c("95%", 95.0 / 100.0),
    c("96%", 96.0 / 100.0),
    c("97%", 97.0 / 100.0),
    c("98%", 98.0 / 100.0),
    c("99%", 99.0 / 100.0),
    c("100%", 100.0 / 100.0),
];
// O modo nativo usa toda a resolução da apresentação. As demais escolhas
// mantêm a escala manual, em incrementos de 1%.
const fn neural_scale_steps() -> [Choice; 76] {
    let mut choices = [c("native", 1.0); 76];
    let mut i = 0;
    while i < 75 {
        choices[i + 1] = PERCENT_STEPS[i];
        i += 1;
    }
    choices
}
const NEURAL_SCALE_STEPS: [Choice; 76] = neural_scale_steps();
// A escala comum é uma escolha explícita que remove a escala específica.
const fn backend_scale_steps() -> [Choice; 77] {
    let mut choices = [c("modo comum", 0.0); 77];
    let mut i = 0;
    while i < PERCENT_STEPS.len() {
        choices[i + 1] = PERCENT_STEPS[i];
        i += 1;
    }
    choices
}
const BACKEND_SCALE_STEPS: [Choice; 77] = backend_scale_steps();
const MODE_NAMES: [Choice; 11] = [
    c("native", 1.0), c("ultra quality", 0.77), c("quality", 2.0 / 3.0),
    c("balanced", 0.58), c("performance", 0.5), c("ultra performance", 1.0 / 3.0),
    c("XeSS 1.3x", 1.0 / 1.3), c("XeSS 1.5x", 1.0 / 1.5),
    c("XeSS 1.7x", 1.0 / 1.7), c("XeSS 2.0x", 0.5), c("XeSS 2.3x", 1.0 / 2.3),
];
const fn mode_steps() -> [Choice; 87] {
    let mut choices = [c("", 0.0); 87];
    let mut i = 0;
    while i < MODE_NAMES.len() {
        choices[i] = MODE_NAMES[i];
        i += 1;
    }
    let mut j = 0;
    while j < PERCENT_STEPS.len() {
        choices[i + j] = PERCENT_STEPS[j];
        j += 1;
    }
    choices
}
const MODE_STEPS: [Choice; 87] = mode_steps();
const SHARPEN_STEPS: &[Choice] = &[
    c("off", 0.0), c("0.05", 0.05), c("0.10", 0.10), c("0.15", 0.15),
    c("0.20", 0.20), c("0.25", 0.25), c("0.30", 0.30), c("0.35", 0.35),
    c("0.40", 0.40), c("0.45", 0.45), c("0.50", 0.50), c("0.55", 0.55),
    c("0.60", 0.60), c("0.65", 0.65), c("0.70", 0.70), c("0.75", 0.75),
    c("0.80", 0.80), c("0.85", 0.85), c("0.90", 0.90), c("0.95", 0.95), c("1", 1.0),
];
const CALIBRATION_STEPS: &[Choice] = &[
    c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.25", 1.25), c("1.5", 1.5), c("1.75", 1.75), c("2", 2.0),
];
const NEURAL_STRENGTH: &[Choice] = &[
    c("0", 0.00), c("0.25", 0.25), c("0.5", 0.50), c("0.75", 0.75), c("1", 1.00),
    c("1.25", 1.25), c("1.5", 1.50), c("1.75", 1.75), c("2", 2.00), c("2.25", 2.25),
    c("2.5", 2.50), c("2.75", 2.75), c("3", 3.00), c("3.25", 3.25), c("3.5", 3.50),
    c("3.75", 3.75), c("4", 4.00), c("4.25", 4.25), c("4.5", 4.5),
    c("4.75", 4.75), c("5", 5.0),
];
const NEURAL_INTENSITY: &[Choice] = &[
    c("0", 0.00), c("0.25", 0.25), c("0.5", 0.50), c("0.75", 0.75), c("1", 1.00),
    c("1.25", 1.25), c("1.5", 1.50), c("1.75", 1.75), c("2", 2.00), c("2.25", 2.25),
    c("2.5", 2.50), c("2.75", 2.75), c("3", 3.00),
];
const NEURAL_DETAIL: &[Choice] = &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0)];
const NEURAL_PROTECT: &[Choice] = &[c("0%", 0.0), c("25%", 0.25), c("50%", 0.5), c("75%", 0.75), c("100%", 1.0)];
const NEURAL_FADE: &[Choice] = &[c("0%", 0.0), c("25%", 0.25), c("50%", 0.5), c("60%", 0.6), c("75%", 0.75), c("85%", 0.85), c("95%", 0.95), c("99%", 0.99)];
const NEURAL_DISTANCE: &[Choice] = &[c("Sem limite", 0.0), c("10", 10.0), c("20", 20.0), c("30", 30.0), c("40", 40.0), c("50", 50.0), c("75", 75.0), c("100", 100.0), c("150", 150.0), c("200", 200.0), c("300", 300.0), c("500", 500.0), c("750", 750.0), c("1000", 1000.0), c("1500", 1500.0), c("2000", 2000.0)];
const NEURAL_PRESERVATION: &[Choice] = &[
    c("0%", 0.0), c("25%", 0.25), c("50%", 0.5), c("75%", 0.75),
    c("90%", 0.90), c("100%", 1.0),
];
const NEURAL_TONE: &[Choice] = &[
    c("-1", -1.0), c("-0.75", -0.75), c("-0.5", -0.5), c("-0.25", -0.25), c("0", 0.0),
    c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0),
    c("1.25", 1.25), c("1.5", 1.5), c("1.75", 1.75), c("2", 2.0),
];
const FOV: &[Choice] = degrees![
    70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86,
    87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102,
    103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115,
    116, 117, 118, 119, 120,
];

const fn fov_setting(key: &'static str, label: &'static str, about: &'static str, view: FovView) -> Setting {
    Setting { key, page: Page::Picture, label, about, target: Target::Fov(view), choices: FOV, when: When::Now, env: None }
}
/// The title's quality levels (its enum table 0x146D70D18 also has
/// Custom 4 and Special 5, which are not offered).
const QUALITY: &[Choice] = &[c("low", 0.0), c("medium", 1.0), c("high", 2.0), c("ultra", 3.0)];
const DRAW_SCALE: &[Choice] = &[
    c("20%", 0.20),
    c("30%", 0.30),
    c("40%", 0.40),
    c("50%", 0.50),
    c("60%", 0.60),
    c("70%", 0.70),
    c("80%", 0.80),
    c("90%", 0.90),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
];
const PANEL_SCALES: &[Choice] = &[
    c("75%", 0.75),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
    c("200%", 2.0),
];

const DENSITY_SCALE: &[Choice] = &[
    c("0%", 0.0),
    c("10%", 0.10),
    c("25%", 0.25),
    c("40%", 0.40),
    c("50%", 0.50),
    c("65%", 0.65),
    c("75%", 0.75),
    c("85%", 0.85),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
];

const PARKED_DENSITY_SCALE: &[Choice] = &[
    c("0%", 0.0),
    c("10%", 0.10),
    c("25%", 0.25),
    c("40%", 0.40),
    c("50%", 0.50),
    c("65%", 0.65),
    c("75%", 0.75),
    c("85%", 0.85),
    c("100%", 1.0),
    c("125%", 1.25),
    c("150%", 1.50),
];

const INTERIOR_DENSITY_SCALE: &[Choice] = &[
    c("0%", 0.0),
    c("10%", 0.10),
    c("25%", 0.25),
    c("40%", 0.40),
    c("50%", 0.50),
    c("65%", 0.65),
    c("75%", 0.75),
    c("85%", 0.85),
    c("100%", 1.0),
];

const fn field(at: usize, kind: Kind) -> Target {
    Target::Field { at, kind }
}

const fn untested(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    at: usize,
    kind: Kind,
    choices: &'static [Choice],
    when: When,
) -> Setting {
    Setting { key, page: Page::Untested, label, about, target: field(at, kind), choices, when, env: None }
}

/// Every option: those of the file and the menu in their order there, and
/// the one given at the launch alone. Left out of the
/// title's graphics, advanced graphics and video parts: what the layer's
/// presentation decides on this host (adapter and output, the other
/// resolutions, refresh rate, the window, triple buffering) and the HDR
/// fields (the layer's swap chain is not an HDR one).
const DUALSENSE_GAINS: &[Choice] = &[c("-24 dB", -24.0), c("-23 dB", -23.0), c("-22 dB", -22.0), c("-21 dB", -21.0), c("-20 dB", -20.0), c("-19 dB", -19.0), c("-18 dB", -18.0), c("-17 dB", -17.0), c("-16 dB", -16.0), c("-15 dB", -15.0), c("-14 dB", -14.0), c("-13 dB", -13.0), c("-12 dB", -12.0), c("-11 dB", -11.0), c("-10 dB", -10.0), c("-9 dB", -9.0), c("-8 dB", -8.0), c("-7 dB", -7.0), c("-6 dB", -6.0), c("-5 dB", -5.0), c("-4 dB", -4.0), c("-3 dB", -3.0), c("-2 dB", -2.0), c("-1 dB", -1.0), c("0 dB", 0.0), c("1 dB", 1.0), c("2 dB", 2.0), c("3 dB", 3.0), c("4 dB", 4.0), c("5 dB", 5.0), c("6 dB", 6.0), c("7 dB", 7.0), c("8 dB", 8.0), c("9 dB", 9.0), c("10 dB", 10.0), c("11 dB", 11.0), c("12 dB", 12.0), c("13 dB", 13.0), c("14 dB", 14.0), c("15 dB", 15.0), c("16 dB", 16.0), c("17 dB", 17.0), c("18 dB", 18.0), c("19 dB", 19.0), c("20 dB", 20.0), c("21 dB", 21.0), c("22 dB", 22.0), c("23 dB", 23.0), c("24 dB", 24.0)];

const PORTGB_MOD_CHOICES_0: &[Choice] = &[c("off", 0.0), c("on", 1.0)];
const PORTGB_MOD_CHOICES_1: &[Choice] = &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0), c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0), c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0), c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("28", 28.0), c("29", 29.0), c("30", 30.0), c("31", 31.0), c("32", 32.0), c("33", 33.0), c("34", 34.0), c("35", 35.0), c("36", 36.0), c("37", 37.0), c("38", 38.0), c("39", 39.0), c("40", 40.0), c("41", 41.0), c("42", 42.0), c("43", 43.0), c("44", 44.0), c("45", 45.0), c("47", 47.0), c("48", 48.0), c("49", 49.0), c("50", 50.0), c("51", 51.0), c("52", 52.0), c("53", 53.0), c("54", 54.0), c("55", 55.0), c("56", 56.0), c("57", 57.0), c("58", 58.0), c("59", 59.0), c("60", 60.0), c("61", 61.0), c("62", 62.0), c("63", 63.0), c("64", 64.0), c("65", 65.0), c("66", 66.0), c("67", 67.0), c("68", 68.0), c("69", 69.0), c("70", 70.0), c("71", 71.0), c("72", 72.0), c("73", 73.0), c("74", 74.0), c("75", 75.0), c("76", 76.0), c("77", 77.0), c("78", 78.0), c("79", 79.0), c("80", 80.0), c("81", 81.0), c("82", 82.0), c("83", 83.0), c("84", 84.0), c("85", 85.0), c("86", 86.0), c("87", 87.0), c("88", 88.0), c("89", 89.0), c("90", 90.0), c("91", 91.0), c("92", 92.0), c("93", 93.0), c("94", 94.0), c("95", 95.0), c("96", 96.0), c("97", 97.0), c("98", 98.0), c("99", 99.0), c("100", 100.0), c("101", 101.0), c("102", 102.0), c("103", 103.0), c("104", 104.0), c("105", 105.0), c("106", 106.0), c("107", 107.0), c("108", 108.0), c("109", 109.0), c("110", 110.0), c("111", 111.0), c("112", 112.0), c("113", 113.0), c("114", 114.0), c("115", 115.0), c("116", 116.0), c("117", 117.0), c("118", 118.0), c("119", 119.0), c("120", 120.0), c("121", 121.0), c("122", 122.0), c("123", 123.0), c("124", 124.0), c("125", 125.0), c("126", 126.0), c("127", 127.0), c("128", 128.0), c("129", 129.0), c("130", 130.0), c("131", 131.0), c("132", 132.0), c("133", 133.0), c("134", 134.0), c("135", 135.0), c("136", 136.0), c("137", 137.0), c("138", 138.0), c("139", 139.0), c("140", 140.0), c("141", 141.0), c("142", 142.0), c("143", 143.0), c("144", 144.0), c("145", 145.0), c("146", 146.0), c("147", 147.0), c("148", 148.0), c("149", 149.0), c("150", 150.0), c("151", 151.0), c("152", 152.0), c("153", 153.0), c("154", 154.0), c("155", 155.0), c("156", 156.0), c("157", 157.0), c("158", 158.0), c("159", 159.0), c("160", 160.0), c("161", 161.0), c("162", 162.0), c("163", 163.0), c("164", 164.0), c("165", 165.0), c("166", 166.0), c("167", 167.0), c("168", 168.0), c("169", 169.0), c("170", 170.0), c("171", 171.0), c("172", 172.0), c("173", 173.0), c("174", 174.0), c("175", 175.0), c("176", 176.0), c("177", 177.0), c("178", 178.0), c("179", 179.0), c("180", 180.0), c("181", 181.0), c("182", 182.0), c("183", 183.0), c("184", 184.0), c("185", 185.0), c("186", 186.0), c("187", 187.0), c("188", 188.0), c("189", 189.0), c("190", 190.0), c("191", 191.0), c("192", 192.0), c("193", 193.0), c("194", 194.0), c("195", 195.0), c("196", 196.0), c("197", 197.0), c("198", 198.0), c("199", 199.0), c("200", 200.0), c("201", 201.0), c("202", 202.0), c("203", 203.0), c("204", 204.0), c("205", 205.0), c("206", 206.0), c("207", 207.0), c("208", 208.0), c("209", 209.0), c("210", 210.0), c("211", 211.0), c("212", 212.0), c("213", 213.0), c("214", 214.0), c("215", 215.0), c("216", 216.0), c("217", 217.0), c("218", 218.0), c("219", 219.0), c("220", 220.0), c("221", 221.0), c("222", 222.0), c("223", 223.0), c("224", 224.0), c("225", 225.0), c("226", 226.0), c("227", 227.0), c("228", 228.0), c("229", 229.0), c("230", 230.0), c("231", 231.0), c("232", 232.0), c("233", 233.0), c("234", 234.0), c("235", 235.0), c("236", 236.0), c("237", 237.0), c("238", 238.0), c("239", 239.0), c("240", 240.0), c("241", 241.0), c("242", 242.0), c("243", 243.0), c("244", 244.0), c("245", 245.0), c("246", 246.0), c("247", 247.0), c("248", 248.0), c("249", 249.0), c("250", 250.0), c("251", 251.0), c("252", 252.0), c("253", 253.0), c("254", 254.0)];
const PORTGB_MOD_CHOICES_2: &[Choice] = &[c("2", 2.0), c("4", 4.0), c("8", 8.0)];
const PORTGB_MOD_CHOICES_3: &[Choice] = &[c("0", 0.0), c("0.05", 0.05), c("0.1", 0.1), c("0.15", 0.15), c("0.2", 0.2), c("0.25", 0.25), c("0.3", 0.3), c("0.35", 0.35), c("0.4", 0.4), c("0.45", 0.45), c("0.5", 0.5), c("0.55", 0.55), c("0.6", 0.6), c("0.65", 0.65), c("0.7", 0.7), c("0.75", 0.75), c("0.8", 0.8), c("0.85", 0.85), c("0.9", 0.9), c("0.95", 0.95), c("1", 1.0), c("1.05", 1.05), c("1.1", 1.1), c("1.15", 1.15), c("1.2", 1.2), c("1.25", 1.25), c("1.3", 1.3), c("1.35", 1.35), c("1.4", 1.4), c("1.45", 1.45), c("1.5", 1.5)];
const PORTGB_MOD_CHOICES_4: &[Choice] = &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0), c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0), c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0)];
const PORTGB_MOD_CHOICES_5: &[Choice] = &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0), c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0), c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0), c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0), c("29", 29.0), c("30", 30.0)];
const PORTGB_MOD_CHOICES_6: &[Choice] = &[c("0", 0.0), c("0.1", 0.1), c("0.2", 0.2), c("0.3", 0.3), c("0.4", 0.4), c("0.5", 0.5), c("0.6", 0.6), c("0.7", 0.7), c("0.8", 0.8), c("0.9", 0.9), c("1", 1.0), c("1.1", 1.1), c("1.2", 1.2), c("1.3", 1.3), c("1.4", 1.4), c("1.5", 1.5), c("1.6", 1.6), c("1.7", 1.7), c("1.8", 1.8), c("1.9", 1.9), c("2", 2.0)];
const PORTGB_MOD_CHOICES_7: &[Choice] = &[c("0.4", 0.4), c("0.45", 0.45), c("0.5", 0.5), c("0.55", 0.55), c("0.6", 0.6), c("0.65", 0.65), c("0.7", 0.7), c("0.75", 0.75), c("0.8", 0.8), c("0.85", 0.85), c("0.9", 0.9), c("0.95", 0.95), c("1", 1.0), c("1.05", 1.05), c("1.1", 1.1), c("1.15", 1.15), c("1.2", 1.2), c("1.25", 1.25), c("1.3", 1.3), c("1.35", 1.35), c("1.4", 1.4), c("1.45", 1.45), c("1.5", 1.5)];
const PORTGB_MOD_CHOICES_8: &[Choice] = &[c("1.1", 1.1), c("1.15", 1.15), c("1.2", 1.2), c("1.25", 1.25), c("1.3", 1.3), c("1.35", 1.35), c("1.4", 1.4), c("1.45", 1.45), c("1.5", 1.5), c("1.55", 1.55), c("1.6", 1.6), c("1.65", 1.65), c("1.7", 1.7), c("1.75", 1.75), c("1.8", 1.8)];

pub const SETTINGS: &[Setting] = &[
    Setting {
        key: "resolution",
        page: Page::Picture,
        label: "Resolução do jogo",
        about: "Define a imagem produzida pelo jogo antes da apresentação. Com reconstrução nativa, corresponde à resolução interna. Reinicie para aplicar.",
        // video.resolutionFullscreen: frame_settings_fill_device_cfg copies
        // it into the device config and takes the mode of that size from
        // the title's own fixed list ([`TITLE_SIZES`]; one not in it
        // becomes a listed one there, while the frame resets take the
        // setting as it is). rdev_init makes the window and the back
        // buffers at the config's size, once; nothing makes the back
        // buffers again for a changed size. For unlisted sizes (16:10
        // and 3440x1440), `apps/gbtheflash` starts `gbtheflash-ultrawide`'s any-resolution
        // patches for them, which put the size in the list and give the
        // camera, the UI and the render pools its aspect.
        target: Target::OutputSize { width_at: 0x654, height_at: 0x658 },
        choices: &[
            c("3840x2400", size(3840, 2400)),
            c("3840x2160", size(3840, 2160)),
            c("3440x1440", size(3440, 1440)),
            c("2560x1600", size(2560, 1600)),
            c("2560x1440", size(2560, 1440)),
            c("1920x1200", size(1920, 1200)),
            c("1920x1080", size(1920, 1080)),
            c("1680x1050", size(1680, 1050)),
            c("1664x936", size(1664, 936)),
            c("1280x800", size(1280, 800)),
            c("1280x720", size(1280, 720)),
        ],
        when: When::Start("the title makes its window and back buffers at this size once, at start"),
        env: Some("GBTHEFLASH_RESOLUTION"),
    },
    Setting {
        key: "display_mode",
        page: Page::Picture,
        label: "Modo de janela",
        about: "Sem bordas ocupa a tela. Janela permite mover a imagem. Alt+Enter alterna.",
        target: Target::DisplayMode,
        choices: &[c("borderless", 1.0), c("windowed", 0.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_DISPLAY_MODE"),
    },
    Setting {
        key: "hdr",
        page: Page::Picture,
        label: "HDR10",
        about: "Amplia brilho e cores em tela HDR com HDR ativado no Windows.",
        target: Target::Hdr,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Start("the title queries HDR capability once at startup"),
        env: Some("GBTHEFLASH_HDR"),
    },
    Setting {
        key: "hdr_paper_white",
        page: Page::Picture,
        label: "HDR — branco de referência",
        about: "Brilho de referência da interface em nits. Padrão usa 150 nits. Muda ao vivo no HDR10.",
        target: Target::HdrPaperWhite,
        choices: &[c("40", 40.0), c("60", 60.0), c("80", 80.0), c("100", 100.0), c("120", 120.0), c("150", 150.0), c("200", 200.0), c("250", 250.0), c("300", 300.0), c("400", 400.0), c("500", 500.0), c("600", 600.0), c("800", 800.0), c("1000", 1000.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "hdr_peak_nits",
        page: Page::Picture,
        label: "HDR — pico do monitor",
        about: "Pico em nits para o HDR10. Padrão usa o monitor. Atualiza os metadados ao vivo.",
        target: Target::HdrPeakNits,
        choices: &[c("100", 100.0), c("200", 200.0), c("400", 400.0), c("600", 600.0), c("800", 800.0), c("1000", 1000.0), c("1200", 1200.0), c("1500", 1500.0), c("2000", 2000.0), c("4000", 4000.0), c("6000", 6000.0), c("10000", 10000.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "frame_rate",
        page: Page::Picture,
        label: "Limite de FPS",
        about: "Define a taxa de quadros desejada pelo jogo.",
        // video.frameRateLimit: frame_settings_apply_display_q makes the
        // target interval and the game timer's least step from it at
        // every apply.
        target: field(0x660, Kind::U32),
        choices: &[c("20", 20.0), c("30", 30.0), c("40", 40.0), c("60", 60.0), c("75", 75.0), c("90", 90.0), c("100", 100.0), c("120", 120.0), c("144", 144.0), c("165", 165.0), c("180", 180.0), c("240", 240.0), c("360", 360.0), c("ilimitado", 1000.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_FRAME_RATE"),
    },
    Setting {
        key: "upscaler",
        page: Page::Picture,
        label: "Reconstrutor de imagem",
        about: "Escolhe DLSS, FSR ou XeSS. Padrão usa o reconstrutor do jogo.",
        target: Target::Upscaler,
        choices: &[c("off", 0.0), c("dlss", 1.0), c("fsr", 2.0), c("xess", 3.0)],
        when: When::Reset,
        env: Some("GBTHEFLASH_UPSCALER"),
    },
    Setting {
        key: "upscaler_mode",
        page: Page::Picture,
        label: "Modo de reconstrução",
        about: "Define a escala interna por lado. As opções nomeadas usam perfis comuns. A saída permanece independente.",
        target: Target::UpscalerScale,
        choices: &MODE_STEPS,
        when: When::Reset,
        env: Some("GBTHEFLASH_UPSCALER_SCALE"),
    },
    Setting {
        key: "taau_scale",
        page: Page::Picture,
        label: "Escala TAAU",
        about: "Escala interna do reconstrutor do jogo. Jogo preserva a escala original. A saída permanece independente.",
        target: Target::BackendScale(4),
        choices: PERCENT_STEPS,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "dlss_scale",
        page: Page::Picture,
        label: "Escala DLSS",
        about: "Escala interna por lado para este reconstrutor. Padrão usa o modo comum. Muda no próximo reset de renderização.",
        target: Target::BackendScale(1),
        choices: &BACKEND_SCALE_STEPS,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "fsr_scale",
        page: Page::Picture,
        label: "Escala FSR",
        about: "Escala interna por lado para este reconstrutor. Padrão usa o modo comum. Muda no próximo reset de renderização.",
        target: Target::BackendScale(2),
        choices: &BACKEND_SCALE_STEPS,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "xess_scale",
        page: Page::Picture,
        label: "Escala XeSS",
        about: "Escala interna por lado para este reconstrutor. Padrão usa o modo comum. Muda no próximo reset de renderização.",
        target: Target::BackendScale(3),
        choices: &BACKEND_SCALE_STEPS,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "upscaler_sharpening",
        page: Page::Picture,
        label: "Nitidez DLSS",
        about: "Ajusta a nitidez do DLSS. Zero evita o filtro adicional. XeSS tem controle próprio.",
        target: Target::Sharpening,
        choices: &[
            c("off", 0.0),
            c("0.1", 0.1),
            c("0.2", 0.2),
            c("0.3", 0.3),
            c("0.4", 0.4),
            c("0.5", 0.5),
            c("0.6", 0.6),
            c("0.7", 0.7),
            c("0.8", 0.8),
            c("0.9", 0.9),
            c("1", 1.0),
        ],
        when: When::Now,
        env: Some("GBTHEFLASH_SHARPENING"),
    },
    Setting {
        key: "xess_sharpening",
        page: Page::Picture,
        label: "Nitidez XeSS",
        about: "Valores negativos suavizam a imagem XeSS. Zero mantém a saída original. Positivos aumentam a nitidez. Muda ao vivo.",
        target: Target::XessSharpening,
        choices: &[
            c("-0.25", -0.25), c("-0.15", -0.15), c("-0.05", -0.05),
            c("off", 0.0), c("0.1", 0.1), c("0.2", 0.2), c("0.3", 0.3),
            c("0.4", 0.4), c("0.5", 0.5), c("0.6", 0.6), c("0.7", 0.7),
            c("0.8", 0.8), c("0.9", 0.9), c("1", 1.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "fsr_sharpening", page: Page::Picture, label: "Nitidez FSR",
        about: "Controla a nitidez RCAS do FSR de forma independente. Padrão herda a força antiga do DLSS. Zero desliga a nitidez.",
        target: Target::FsrSharpening, choices: SHARPEN_STEPS, when: When::Now, env: None,
    },
    Setting {
        key: "xess_sharpener", page: Page::Picture, label: "Filtro XeSS",
        about: "Escolhe RCAS ou CAS para o filtro adicional do XeSS. Padrão acompanha o filtro DLSS. A força é ajustada em Nitidez XeSS.",
        target: Target::XessSharpener, choices: &[c("rcas", 0.0), c("cas", 1.0)], when: When::Now, env: None,
    },
    Setting {
        key: "xess_preset", page: Page::Picture, label: "Preset XeSS",
        about: "Escolhe o perfil XeSS. Automático adapta à escala. A troca recria os recursos no próximo quadro. Perfis incompatíveis usam o automático.",
        target: Target::XessPreset,
        choices: &[c("automático", 0.0), c("native AA", 106.0), c("ultra quality plus", 105.0), c("ultra quality", 104.0), c("quality", 103.0), c("balanced", 102.0), c("performance", 101.0), c("ultra performance", 100.0)],
        when: When::Reset, env: None,
    },
    Setting {
        key: "xess_exposure", page: Page::Picture, label: "Exposição XeSS",
        about: "Multiplica a exposição enviada ao XeSS. 1 mantém a calibração do jogo. Valores diferentes podem alterar brilho e estabilidade temporal.",
        target: Target::XessExposure, choices: CALIBRATION_STEPS, when: When::Now, env: None,
    },
    Setting {
        key: "xess_velocity", page: Page::Picture, label: "Escala de movimento XeSS",
        about: "Calibração experimental dos vetores de movimento. 1 preserva os valores do jogo. Outros valores podem criar rastros. Muda ao vivo.",
        target: Target::XessVelocity, choices: CALIBRATION_STEPS, when: When::Now, env: None,
    },
    Setting {
        key: "xess_jitter", page: Page::Picture, label: "Jitter XeSS",
        about: "Multiplica o deslocamento subpixel enviado ao XeSS. 1 mantém o jogo. Outros valores podem causar cintilação. Experimental, muda ao vivo.",
        target: Target::XessJitter, choices: CALIBRATION_STEPS, when: When::Now, env: None,
    },
    Setting {
        key: "exposure",
        page: Page::Picture,
        label: "Exposição",
        about: "Ajusta o brilho antes da composição da interface.",
        target: Target::Exposure,
        choices: &[c("-2.00", -2.00), c("-1.75", -1.75), c("-1.50", -1.50), c("-1.25", -1.25), c("-1.00", -1.00), c("-0.75", -0.75), c("-0.50", -0.50), c("-0.25", -0.25), c("0.00", 0.00), c("+0.25", 0.25), c("+0.50", 0.50), c("+0.75", 0.75), c("+1.00", 1.00), c("+1.25", 1.25), c("+1.50", 1.50), c("+1.75", 1.75), c("+2.00", 2.00)],
        when: When::Now,
        env: Some("GBTHEFLASH_EXPOSURE"),
    },
    Setting {
        key: "dlss_preset",
        page: Page::Picture,
        label: "Preset DLSS",
        about: "Sugestão de modelo para super-resolução DLSS. O driver pode substituir a escolha.",
        target: Target::DlssPreset,
        choices: &[c("A", 1.0), c("B", 2.0), c("C", 3.0), c("D", 4.0), c("E", 5.0), c("F", 6.0), c("G", 7.0), c("H", 8.0), c("I", 9.0), c("J", 10.0), c("K", 11.0), c("L", 12.0), c("M", 13.0), c("N", 14.0), c("O", 15.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_DLSS_PRESET"),
    },
    Setting {
        key: "upscaler_sharpener",
        page: Page::Picture,
        label: "Filtro de nitidez",
        about: "Escolhe RCAS ou CAS para a nitidez do DLSS. XeSS pode herdar este filtro ou usar sua própria escolha. CAS é o padrão. Muda ao vivo.",
        target: Target::Sharpener,
        choices: &[c("rcas", 0.0), c("cas", 1.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_SHARPENER"),
    },
    Setting {
        key: "ray_reconstruction",
        page: Page::Picture,
        label: "Reconstrução de raios",
        about: "Ligada reduz ruído de reflexos e sombras traçados. Requer a biblioteca DLSS RR.",
        target: Target::RayReconstruction,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_RR"),
    },
    Setting {
        key: "rr_raw", page: Page::Picture, label: "Reflexos brutos (experimental)",
        about: "Off mantem o caminho normal. Arm prepara o caminho experimental e mantem a imagem normal. On solicita o caminho bruto. Exige RR e um modo de titulo compativel. Reinicie para aplicar.",
        target: Target::RawRr, choices: &[c("off", 0.0), c("arm", 1.0), c("on", 2.0)],
        when: When::Start("os hooks de reflexos sao instalados antes do jogo"), env: Some("GBTHEFLASH_RR_RAW"),
    },
    Setting {
        key: "rr_raw_title", page: Page::Picture, label: "Integracao de reflexos brutos",
        about: "Off usa Beer quando o caminho bruto e solicitado. Beer fixa o caminho bruto; Hooks permite alternar quando armado; Full mantem o caminho completo do titulo. Exige RR bruto armado e reinicializacao.",
        target: Target::RawRrTitle, choices: &[c("off", 0.0), c("beer", 1.0), c("hooks", 2.0), c("full", 3.0)],
        when: When::Start("os hooks de reflexos sao instalados antes do jogo"), env: Some("GBTHEFLASH_RR_RAW_TITLE"),
    },
    Setting {
        key: "rr_raw_live", page: Page::Picture, label: "Uso de reflexos brutos",
        about: "Boot segue a escolha inicial. On e Off solicitam a troca no proximo quadro se o caminho estiver armado e o modo do titulo permitir. Beer e Full restringem a troca.",
        target: Target::RawRrLive, choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now, env: None,
    },
    Setting {
        key: "rr_preset", page: Page::Picture, label: "Preset Ray Reconstruction",
        about: "Sugere o modelo do RR ao driver NVIDIA. A troca recria o recurso. O runtime pode ignorar presets sem suporte.",
        target: Target::RrPreset,
        choices: &[c("A", 1.0), c("B", 2.0), c("C", 3.0), c("D", 4.0), c("E", 5.0), c("F", 6.0), c("G", 7.0), c("J", 10.0), c("K", 11.0), c("L", 12.0), c("M", 13.0)],
        when: When::Now, env: Some("GBTHEFLASH_RR_PRESET"),
    },
    Setting {
        key: "ps5_pro_profile",
        page: Page::Picture,
        label: "PS5 Pro (inspirado)",
        about: "Aplica o perfil de qualidade de iluminação, sombras, água, texturas e outros efeitos quando estão em Padrão. Preserva resolução, reconstrução, geração de quadros e escolhas manuais. Reinicie para aplicar.",
        target: Target::FidelityProfile,
        choices: SWITCH,
        when: When::Start("perfil de fidelidade"),
        env: None,
    },
    Setting {
        key: "neural_rendering",
        page: Page::Picture,
        label: "Renderização neural",
        about: "Realce neural interno. Requer upscaler e runtime compatível.",
        target: Target::NeuralRendering,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_backend",
        page: Page::Picture,
        label: "Runtime neural",
        about: "Auto escolhe o runtime. NGX exige suporte da GPU; openNR usa a compatibilidade local. Reinicie ao mudar.",
        target: Target::NeuralRenderingBackend,
        choices: &[c("auto", 0.0), c("nvidia ngx", 1.0), c("opennr", 2.0)],
        when: When::Start("neural runtime initialization"),
        env: None,
    },
    Setting {
        key: "neural_rendering_model",
        page: Page::Picture,
        label: "Rede neural",
        about: "A solicita Legacy; B solicita Small FP8. Padrão segue o runtime. A troca recria o recurso neural e pode usar fallback.",
        target: Target::NeuralRenderingModel,
        choices: &[c("default", 0.0), c("A legacy", 1.0), c("B small fp8", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_rendering_scale",
        page: Page::Picture,
        label: "Modo geral neural",
        about: "Nativo usa 100% da resolução do jogo. As porcentagens ajustam a resolução do modelo neural.",
        target: Target::NeuralRenderingScale,
        choices: &NEURAL_SCALE_STEPS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_style", page: Page::Picture, label: "Estilo neural",
        about: "Solicita o estilo A, B ou C ao modelo neural. O runtime pode ignorar estilos sem suporte.",
        target: Target::NeuralTuning(0), choices: &[c("Style A", 0.0), c("Style B", 1.0), c("Style C", 2.0)], when: When::Now, env: None,
    },
    Setting {
        key: "neural_intensity", page: Page::Picture, label: "Intensidade neural",
        about: "Intensidade de 0 a 3. Acima de 1, o PortGB reforça detalhes locais na composição.",
        target: Target::NeuralTuning(1), choices: NEURAL_INTENSITY, when: When::Now, env: None,
    },
    Setting {
        key: "neural_structure", page: Page::Picture, label: "Estrutura neural",
        about: "Ajusta a estrutura neural de 0 a 5. De 4 a 5, o reforço local usa limites de luminância.",
        target: Target::NeuralTuning(2), choices: NEURAL_STRENGTH, when: When::Now, env: None,
    },
    Setting {
        key: "neural_tone", page: Page::Picture, label: "Tom neural local",
        about: "Ajusta o tom local solicitado. O port usa zero por padrão; o runtime usa um. Muda ao vivo.",
        target: Target::NeuralTuning(3), choices: NEURAL_TONE, when: When::Now, env: None,
    },
    Setting {
        key: "neural_skin", page: Page::Picture, label: "Estrutura de pele neural",
        about: "Ajusta a estrutura de pele. Menos 1 usa a decisão automática do modelo. Muda ao vivo.",
        target: Target::NeuralTuning(4), choices: &[c("-1", -1.0), c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)], when: When::Now, env: None,
    },
    Setting {
        key: "neural_auto_mask", page: Page::Picture, label: "Máscara neural automática",
        about: "Permite ao modelo usar sua máscara automática. A disponibilidade depende do runtime.",
        target: Target::NeuralTuning(5), choices: SWITCH, when: When::Now, env: None,
    },
    Setting {
        key: "neural_keep_luma", page: Page::Picture, label: "Preservar luz neural",
        about: "Mistura a luminosidade original. Em 0% o efeito neural mantém a alteração de luz. Em 100% prioriza a luz original.",
        target: Target::NeuralTuning(6), choices: NEURAL_PRESERVATION, when: When::Now, env: None,
    },
    Setting {
        key: "neural_keep_color", page: Page::Picture, label: "Preservar cor neural",
        about: "Mistura a cor original. Em 0% o efeito neural mantém a alteração de cor. Em 100% prioriza a cor original.",
        target: Target::NeuralTuning(7), choices: NEURAL_PRESERVATION, when: When::Now, env: None,
    },
    Setting {
        key: "neural_temporal", page: Page::Picture, label: "Guias temporais TAAU",
        about: "Usa profundidade e movimento reais no neural quando as dimensões coincidem. Sem guias compatíveis, usa o passe espacial. Pode aumentar uso de memória e GPU.",
        target: Target::NeuralTuning(8), choices: SWITCH, when: When::Now, env: None,
    },
    Setting {
        key: "neural_distance", page: Page::Picture, label: "Distância do efeito neural",
        about: "Limita visualmente o efeito por profundidade em unidades da cena, com transição suave. Sem profundidade válida, mantém o efeito completo. O modelo continua processando a imagem inteira.",
        target: Target::NeuralTuning(9), choices: NEURAL_DISTANCE, when: When::Now, env: None,
    },
    Setting {
        key: "neural_detail_gain", page: Page::Picture, label: "Microcontraste local",
        about: "Reforça detalhes locais na composição, com ajuste de 0 a 1.",
        target: Target::NeuralTuning(10), choices: NEURAL_DETAIL, when: When::Now, env: None,
    },
    Setting {
        key: "neural_edge_protection", page: Page::Picture, label: "Proteção de bordas",
        about: "Reduz o reforço local em bordas de alto contraste.",
        target: Target::NeuralTuning(11), choices: NEURAL_PROTECT, when: When::Now, env: None,
    },
    Setting {
        key: "neural_shadow_protection", page: Page::Picture, label: "Proteção de sombras",
        about: "Reduz o reforço de detalhe em sombras.",
        target: Target::NeuralTuning(12), choices: NEURAL_PROTECT, when: When::Now, env: None,
    },
    Setting {
        key: "neural_fade_start", page: Page::Picture, label: "Transição de distância",
        about: "Percentual da distância escolhida em que o efeito começa a desaparecer. Depende de profundidade válida.",
        target: Target::NeuralTuning(13), choices: NEURAL_FADE, when: When::Now, env: None,
    },
    Setting {
        key: "frame_generation",
        page: Page::Picture,
        label: "Geração de quadros",
        about: "Gera quadros entre os reais. Requer upscaling. Desligado mostra só quadros reais. Pode aumentar a latência.",
        target: Target::FrameGeneration,
        choices: &[c("off", 0.0), c("2x", 1.0), c("3x", 2.0), c("4x", 3.0), c("5x", 4.0), c("6x", 5.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_FRAME_GENERATION"),
    },
    Setting {
        key: "frame_generator",
        page: Page::Picture,
        label: "Gerador de quadros",
        about: "Escolhe DLSS, FSR, XeSS ou MVFG. MVFG é o gerador do port. Cada método tem limites próprios de quadros e hardware.",
        target: Target::FrameGenerator,
        choices: &[c("dlss", 1.0), c("fsr", 2.0), c("xess", 3.0), c("mvfg", 4.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_FRAME_GENERATOR"),
    },
    Setting {
        key: "frame_camera", page: Page::Picture, label: "Câmera da geração de quadros",
        about: "Real usa a câmera do jogo. Projeção usa pose neutra. Synced tenta capturar a câmera do resolve da GPU e usa projeção e vetores sem captura válida. Muda ao vivo.",
        target: Target::FrameCamera, choices: &[c("real", 0.0), c("projeção", 1.0), c("synced", 2.0)],
        when: When::Now, env: Some("GBTHEFLASH_FRAME_CAMERA"),
    },
    Setting {
        key: "reflex",
        page: Page::Picture,
        label: "NVIDIA Reflex",
        about: "Ligado reduz a latência em GPUs NVIDIA. Boost também mantém o clock elevado, podendo aumentar o consumo.",
        target: Target::Reflex,
        choices: &[c("off", 0.0), c("on", 1.0), c("boost", 2.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_REFLEX"),
    },
    Setting {
        key: "frame_warp",
        page: Page::Picture,
        label: "Reflex 2 Frame Warp",
        about: "Experimental. Requer RTX, nvngx_latewarp.dll e upscaling. DLSS FG ou sem FG; evita FSR/XeSS FG.",
        target: Target::FrameWarp,
        choices: &[c("off", 0.0), c("on", 1.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "frame_warp_reach",
        page: Page::Picture,
        label: "Alcance do Frame Warp",
        about: "Limita a correção da mira em graus. Valores altos podem borrar as bordas.",
        target: Target::FrameWarpReach,
        choices: &[c("1.0", 1.0), c("1.5", 1.5), c("1.9", 1.9), c("2.5", 2.5), c("3.0", 3.0), c("4.0", 4.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_FRAME_WARP_MAX_DEG"),
    },
    Setting {
        key: "texture_detail",
        page: Page::Picture,
        label: "Detalhe de texturas",
        about: "Reduz níveis de textura carregados para economizar VRAM. Padrão preserva a escolha do jogo.",
        target: Target::TextureDetail,
        choices: &[c("full", 0.0), c("1 level down", 1.0), c("2 levels down", 2.0)],
        when: When::Now,
        env: Some("GBTHEFLASH_TEXTURE_DETAIL"),
    },
    Setting {
        key: "vehicle_max_texture_quality",
        page: Page::Picture,
        label: "Texturas de veículos",
        about: "Limite de qualidade das texturas de veículos. O efeito no runtime ainda precisa de teste. Padrão mantém a escolha do jogo.",
        target: field(0x5d8, Kind::I32),
        choices: QUALITY,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "vehicle_lod_bias", page: Page::Picture, label: "Detalhe de veículos",
        about: "Solicita ao jogo um desvio no detalhe de veículos. Valores negativos favorecem mais detalhe. O efeito depende do streaming.",
        target: field(0x5d4, Kind::F32), choices: &[c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], when: When::Now, env: None,
    },
    Setting {
        key: "vehicle_hd_count", page: Page::Picture, label: "Limite de veículos HD",
        about: "Solicita ao jogo a quantidade de veículos em alta definição. Valores menores podem reduzir o detalhe. O efeito ainda precisa de teste na sessão.",
        target: field(0x5dc, Kind::I32), choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0)], when: When::Now, env: None,
    },
    Setting {
        key: "depth_of_field",
        page: Page::Picture,
        label: "Profundidade de campo",
        about: "Experimental. Desligado remove o desfoque de profundidade.",
        target: Target::ScreenEffect(ScreenEffect::DepthOfField),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("GBTHEFLASH_DEPTH_OF_FIELD"),
    },
    Setting {
        key: "first_person",
        page: Page::Picture,
        label: "Visão em primeira pessoa",
        about: "Alterna a visão a pé e ao dirigir. F7 também alterna. Versão 1.0.2.1.",
        target: Target::FirstPerson,
        choices: SWITCH,
        when: When::Now,
        env: Some("GBTHEFLASH_FIRST_PERSON"),
    },
    fov_setting("fov_first_on_foot", "FOV 1ª pessoa a pé",
        "Campo horizontal em graus a 16:9, na primeira pessoa a pé. Padrão mantém o jogo. O zoom permanece disponível.", FovView::FirstOnFoot),
    fov_setting("fov_first_vehicle", "FOV 1ª pessoa em veículo",
        "Campo horizontal em graus a 16:9, na primeira pessoa em veículos. Padrão mantém o jogo. O zoom permanece disponível.", FovView::FirstVehicle),
    fov_setting("fov_third_on_foot", "FOV 3ª pessoa a pé",
        "Campo horizontal em graus a 16:9, na terceira pessoa a pé. Padrão mantém o jogo. O zoom permanece disponível.", FovView::ThirdOnFoot),
    fov_setting("fov_third_vehicle", "FOV 3ª pessoa em veículo",
        "Campo horizontal em graus a 16:9, na terceira pessoa em veículos. Padrão mantém o jogo. O zoom permanece disponível.", FovView::ThirdVehicle),
    Setting {
        key: "vignette",
        page: Page::Picture,
        label: "Vinheta",
        about: "Experimental. Desligado remove o escurecimento dos cantos.",
        target: Target::ScreenEffect(ScreenEffect::Vignette),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("GBTHEFLASH_VIGNETTE"),
    },
    Setting {
        key: "aim_vignette",
        page: Page::Picture,
        label: "Vinheta de mira e velocidade",
        about: "Experimental. Desligado remove o escurecimento ao mirar ou acelerar.",
        target: Target::ScreenEffect(ScreenEffect::AimVignette),
        choices: SWITCH,
        when: When::Start("the title's code is patched for it once, before it runs"),
        env: Some("GBTHEFLASH_AIM_VIGNETTE"),
    },
    Setting {
        key: "dark_edges",
        page: Page::Picture,
        label: "Bordas escuras",
        about: "Experimental. Desligado remove o escurecimento das bordas. Reative se surgirem blocos.",
        target: Target::ScreenEffect(ScreenEffect::DarkEdges),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("GBTHEFLASH_DARK_EDGES"),
    },
    Setting {
        key: "heat_haze",
        page: Page::Picture,
        label: "Distorção de calor",
        about: "Experimental. Desligado remove a distorção de calor. Preserva o céu e a atmosfera.",
        target: Target::ScreenEffect(ScreenEffect::HeatHaze),
        choices: SWITCH,
        when: When::Start("the title's shaders are translated with it once, at start"),
        env: Some("GBTHEFLASH_HEAT_HAZE"),
    },
    Setting {
        key: "draw_scale",
        page: Page::Picture,
        label: "Distância de desenho",
        about: "Reduzir pode aliviar CPU ao desenhar menos objetos distantes.",
        target: Target::DrawScale,
        choices: DRAW_SCALE,
        when: When::Now,
        env: Some("GBTHEFLASH_DRAW_SCALE"),
    },
    Setting {
        key: "crowd_density",
        page: Page::Picture,
        label: "Densidade de pedestres",
        about: "Ajusta a quantidade de pedestres. Reduzir pode aliviar a CPU.",
        target: Target::CrowdDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("GBTHEFLASH_CROWD_DENSITY"),
    },
    Setting {
        key: "traffic_density",
        page: Page::Picture,
        label: "Densidade de trânsito",
        about: "Ajusta a quantidade de veículos. Reduzir pode aliviar a CPU.",
        target: Target::TrafficDensity,
        choices: DENSITY_SCALE,
        when: When::Now,
        env: Some("GBTHEFLASH_TRAFFIC_DENSITY"),
    },
    Setting {
        key: "interior_scenario_ped_density",
        page: Page::Picture,
        label: "NPCs de cenário em interiores",
        about: "Solicita ao jogo a densidade de cenários em interiores. 100% preserva o comportamento normal. Pedestres gerais e NPCs de missão podem ter controles próprios.",
        target: Target::InteriorScenarioDensity,
        choices: INTERIOR_DENSITY_SCALE,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "parked_vehicle_density",
        page: Page::Picture,
        label: "Densidade de veículos estacionados",
        about: "Ajusta o multiplicador de veículos estacionados usado pelo jogo. Seguir trânsito mantém o comportamento anterior. A alteração vale para novas criações.",
        target: Target::ParkedDensity,
        choices: PARKED_DENSITY_SCALE,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "scaling_mode",
        page: Page::Picture,
        label: "Escala de renderização do jogo",
        about: "Escala interna do jogo. Com DLSS ou FSR, vale a escala do reconstrutor.",
        // advancedGraphics.scalingMode: frame_render_ratio_by_mode_q.
        target: field(0x594, Kind::I32),
        choices: &[
            c("1/1", 0.0),
            c("1/2", 1.0),
            c("2/3", 2.0),
            c("3/4", 3.0),
            c("4/5", 4.0),
            c("5/6", 5.0),
            c("7/8", 6.0),
            c("9/10", 7.0),
            c("11/12", 8.0),
            c("14/15", 9.0),
            c("29/30", 10.0),
        ],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "taa",
        page: Page::Picture,
        label: "Antisserrilhado temporal",
        about: "Zero desliga o filtro temporal. Valores positivos o ativam.",
        // graphics.taa: frame_settings_apply_sharpen_taa_fsr (> 0, == 1).
        target: field(0x4CC, Kind::I32),
        choices: &[c("0", 0.0), c("1", 1.0), c("2", 2.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur",
        page: Page::Picture,
        label: "Desfoque de movimento",
        about: "Ajusta o desfoque causado pelo movimento.",
        // advancedGraphics.motionBlur: frame_settings_apply_motion_blur.
        target: field(0x56C, Kind::Bool),
        choices: SWITCH,
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "motion_blur_limit",
        page: Page::Picture,
        label: "Limite do desfoque",
        about: "Define o comprimento máximo do desfoque de movimento.",
        // advancedGraphics.motionBlurLimit: read every frame by
        // frame_settings_apply_motion_blur.
        target: field(0x570, Kind::F32),
        choices: &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "motion_blur_scale",
        page: Page::Picture,
        label: "Escala do desfoque",
        about: "Multiplica a intensidade do desfoque de movimento.",
        target: field(0x574, Kind::F32),
        choices: &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "gamma",
        page: Page::Picture,
        label: "Gamma",
        about: "Ajusta a gama da imagem. O valor padrão do jogo é 15, equivalente a aproximadamente 2,4.",
        // graphics.gamma: frame_render_settings_init_q at the renderer's
        // start, and frame_settings_listener_gamma_q, a listener of the
        // settings manager's, at every apply that changes it.
        target: field(0x490, Kind::U32),
        choices: &[
            c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("5", 5.0), c("6", 6.0), c("7", 7.0),
            c("8", 8.0), c("9", 9.0), c("10", 10.0), c("11", 11.0), c("12", 12.0), c("13", 13.0), c("14", 14.0),
            c("15", 15.0), c("16", 16.0), c("17", 17.0), c("18", 18.0), c("19", 19.0), c("20", 20.0), c("21", 21.0),
            c("22", 22.0), c("23", 23.0), c("24", 24.0), c("25", 25.0), c("26", 26.0), c("27", 27.0), c("28", 28.0),
            c("29", 29.0), c("30", 30.0),
        ],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "sync_interval",
        page: Page::Picture,
        label: "Intervalo de sincronização",
        about: "Define quantas atualizações de tela duram um quadro.",
        // video.vSync: frame_settings_target_fps.
        target: field(0x664, Kind::U32),
        choices: &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)],
        when: When::Reset,
        env: None,
    },
    Setting {
        key: "mfg_unlocker",
        page: Page::Picture,
        label: "MFG Unlocker",
        about: "Auto segue a configuração do launcher. On solicita o interposer externo configurado. Off impede seu carregamento. Reinicie para aplicar.",
        target: Target::MfgUnlocker,
        choices: &[c("auto", 0.0), c("on", 1.0), c("off", 2.0)],
        when: When::Start("o interposer é carregado antes da criação do dispositivo"),
        env: None,
    },
    Setting {
        key: "dualsense_haptics",
        page: Page::Picture,
        label: "Áudio háptico DualSense",
        about: "Envia o áudio háptico do jogo aos atuadores via USB ou Bluetooth. Auto usa o controle PlayStation detectado. Reinicie para aplicar.",
        target: Target::DualSenseAudio(0),
        choices: &[c("auto", 0.0), c("on", 1.0), c("off", 2.0)],
        when: When::Start("os hooks de áudio são instalados na inicialização"),
        env: Some("GBTHEFLASH_DS_HAPTICS"),
    },
    Setting {
        key: "dualsense_speaker",
        page: Page::Picture,
        label: "Alto-falante DualSense",
        about: "Roteia o áudio destinado ao controle para o alto-falante USB. Com fones conectados mantém a saída do controle nos fones. Reinicie para aplicar.",
        target: Target::DualSenseAudio(1),
        choices: &[c("auto", 0.0), c("on", 1.0), c("off", 2.0)],
        when: When::Start("os hooks de áudio são instalados na inicialização"),
        env: Some("GBTHEFLASH_DS_SPEAKER"),
    },
    Setting {
        key: "dualsense_radio",
        page: Page::Picture,
        label: "Rádio da polícia no DualSense",
        about: "Roteia a voz do rádio ao alto-falante USB quando o áudio do controle está ativo. Off mantém a voz na saída principal. Reinicie para aplicar.",
        target: Target::DualSenseAudio(2),
        choices: &[c("auto", 0.0), c("on", 1.0), c("off", 2.0)],
        when: When::Start("os hooks de áudio são instalados na inicialização"),
        env: Some("GBTHEFLASH_DS_POLICE_RADIO"),
    },
    Setting {
        key: "dualsense_haptics_gain",
        page: Page::Picture,
        label: "Ganho háptico DualSense",
        about: "Ajusta o volume dos sinais dos atuadores em decibéis. Valores positivos intensificam e negativos reduzem a vibração. Muda ao vivo.",
        target: Target::DualSenseAudio(3),
        choices: DUALSENSE_GAINS,
        when: When::Now,
        env: Some("GBTHEFLASH_HAPTICS_GAIN_DB"),
    },
    Setting {
        key: "dualsense_speaker_gain",
        page: Page::Picture,
        label: "Ganho do alto-falante DualSense",
        about: "Ajusta o volume do áudio roteado ao controle em decibéis. Valores positivos amplificam e negativos reduzem. Muda ao vivo.",
        target: Target::DualSenseAudio(4),
        choices: DUALSENSE_GAINS,
        when: When::Now,
        env: Some("GBTHEFLASH_DS_SPEAKER_GAIN_DB"),
    },
    Setting {
        key: "dualsense_ps5_feel",
        page: Page::Picture,
        label: "Sensação PS5 no controle",
        about: "Auto instala os efeitos de vibração e motor do PS5 ao detectar um controle PlayStation na inicialização. On força os efeitos e off mantém os originais. Reinicie para aplicar.",
        target: Target::DualSenseFeel,
        choices: &[c("auto", 0.0), c("on", 1.0), c("off", 2.0)],
        when: When::Start("os hooks de vibração são instalados antes do jogo"),
        env: Some("GBTHEFLASH_DS_PS5_FEEL"),
    },
    Setting {
        key: "vram_limit",
        page: Page::Picture,
        label: "Limite de VRAM",
        about: "Define o teto do orçamento de memória dedicada. Off usa o orçamento do Windows. O teto respeita o limite manual em MB quando menor.",
        target: Target::VramLimit,
        choices: &[c("off", 0.0), c("50%", 50.0), c("55%", 55.0), c("60%", 60.0), c("65%", 65.0), c("70%", 70.0), c("75%", 75.0), c("80%", 80.0), c("85%", 85.0), c("90%", 90.0), c("95%", 95.0)],
        when: When::Now,
        env: None,
    },
    Setting {
        key: "neural_priority",
        page: Page::Picture,
        label: "Manter neural na VRAM",
        about: "Tenta manter o neural interno ativo sob pressão de VRAM. Muda ao vivo. Pode causar pausas do driver ou falha de alocação.",
        target: Target::NeuralPriority,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "idle_heap_trim",
        page: Page::Picture,
        label: "Limpeza rápida de heaps",
        about: "Experimental. Devolve heaps vazios após 2 s sob pressão de VRAM. Muda ao vivo. Pode aumentar recriações.",
        target: Target::IdleHeapTrim,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "random_weather",
        page: Page::Picture,
        label: "Clima aleatório",
        about: "Liga ou desliga a variação automática do clima.",
        target: Target::RandomWeather,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "rain_fix",
        page: Page::Picture,
        label: "Correção de chuva",
        about: "Restaura os presets de precipitação em clima chuvoso fora de missões. Desligar devolve o controle ao jogo.",
        target: Target::RainFix,
        choices: SWITCH,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "rain_density",
        page: Page::Picture,
        label: "Densidade da chuva",
        about: "Escala a intensidade da chuva que cai pela correção. 100% mantém o efeito original. 0% reduz essa chuva a zero. Requer a correção ligada.",
        target: Target::RainDensity,
        choices: RAIN_DENSITY_STEPS,
        when: When::Now,
        env: None,
    },
    Setting {
        key: "panel_scale",
        page: Page::Picture,
        label: "Tamanho do painel F9",
        about: "Ajusta o tamanho dos textos e do painel de desempenho.",
        target: Target::PanelScale,
        choices: PANEL_SCALES,
        when: When::Now,
        env: Some("GBTHEFLASH_PANEL_SCALE"),
    },
    untested("desired_fps", "FPS desejado", "FPS desejado armazenado pelo jogo. Nenhum leitor foi identificado.", 0x49c, Kind::U32, &[c("30", 30.0), c("40", 40.0), c("60", 60.0)], When::Now),
    untested("directional_shadow_quality", "Qualidade das sombras solares", "Ajusta qualidade das sombras solares. Efeito em teste.", 0x4a0, Kind::I32, QUALITY, When::Reset),
    untested("global_illumination_quality", "Qualidade da iluminação global", "Ajusta qualidade da iluminação global. Efeito em teste.", 0x4a8, Kind::I32, QUALITY, When::Reset),
    untested("graphics_quality_preset", "Predefinição gráfica", "Número da predefinição gráfica. Nenhum leitor foi identificado.", 0x4ac, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("lighting_quality", "Qualidade da iluminação", "Ajusta qualidade da iluminação. Efeito em teste.", 0x4b4, Kind::I32, QUALITY, When::Now),
    untested("local_shadow_quality", "Qualidade das sombras locais", "Ajusta qualidade das sombras locais. Efeito em teste.", 0x4b8, Kind::I32, QUALITY, When::Reset),
    untested("mirror_quality", "Qualidade dos espelhos", "Ajusta qualidade dos espelhos. Efeito em teste.", 0x4bc, Kind::I32, QUALITY, When::Reset),
    untested("particle_quality", "Qualidade das partículas", "Ajusta qualidade das partículas. Efeito em teste.", 0x4c0, Kind::I32, QUALITY, When::Now),
    untested("reflection_quality", "Qualidade dos reflexos", "Ajusta qualidade dos reflexos. Efeito em teste.", 0x4c4, Kind::I32, QUALITY, When::Start("a crash was reported after changing reflections during play")),
    untested("subsurface_scatter_quality", "Dispersão subsuperficial", "Ajusta dispersão subsuperficial. Efeito em teste.", 0x4c8, Kind::I32, QUALITY, When::Reset),
    untested("tessellation", "Tesselação", "Ajusta tesselação. Efeito em teste.", 0x4d0, Kind::I32, QUALITY, When::Now),
    untested("texture_quality", "Qualidade das texturas", "Qualidade das texturas. Nenhum leitor foi identificado.", 0x4d4, Kind::I32, QUALITY, When::Now),
    untested("volumetrics_quality", "Qualidade dos volumétricos", "Ajusta qualidade dos volumétricos. Efeito em teste.", 0x4d8, Kind::I32, QUALITY, When::Now),
    untested("water_quality", "Qualidade da água", "Ajusta qualidade da água. Efeito em teste.", 0x4dc, Kind::I32, QUALITY, When::Now),
    untested("async_compute_enabled", "Cômputo assíncrono", "Permite trabalho na fila assíncrona de processamento.", 0x4f0, Kind::Bool, SWITCH, When::Now),
    untested("alpha_transmission", "Transmissão de luz fina", "Ajusta transmissão de luz fina. Efeito em teste.", 0x4f4, Kind::I32, QUALITY, When::Now),
    untested("bvh_quality", "Estruturas de raios", "Ajusta estruturas de raios. Efeito em teste.", 0x4f8, Kind::I32, QUALITY, When::Now),
    untested("damage_models_enabled", "Modelos de danos", "Ajusta modelos de danos. Efeito em teste.", 0x4fc, Kind::Bool, SWITCH, When::Now),
    untested("decal_quality", "Qualidade dos decalques", "Ajusta qualidade dos decalques. Efeito em teste.", 0x500, Kind::I32, QUALITY, When::Now),
    untested("decoration_resolution_shift", "Desloc. de textura decorativa", "Ajusta deslocamento de texturas decorativas. Efeito em teste.", 0x504, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Reset),
    untested("deepsurface_quality", "Superfícies profundas", "Ajusta qualidade de superfícies profundas. Efeito em teste.", 0x508, Kind::I32, QUALITY, When::Reset),
    untested("directional_screen_space_shadow_quality", "Sombras solares em tela", "Ajusta sombras solares em tela. Efeito em teste.", 0x50c, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("fur_display_quality", "Qualidade da pelagem", "Ajusta qualidade da pelagem. Efeito em teste.", 0x514, Kind::I32, QUALITY, When::Now),
    untested("grass_lod", "Distância da grama", "Ajusta distância da grama. Efeito em teste.", 0x518, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("hair_gpu_memory_budget", "Orçamento de cabelo", "Ajusta orçamento de cabelo. Efeito em teste.", 0x51c, Kind::I32, QUALITY, When::Now),
    untested("hair_simulation_quality", "Simulação de cabelo", "Ajusta simulação de cabelo. Efeito em teste.", 0x520, Kind::I32, QUALITY, When::Now),
    untested("lod_scale", "Distância dos objetos", "Ajusta distância dos objetos. Efeito em teste.", 0x524, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_global", "Distância de todas as texturas", "Ajusta distância de todas as texturas. Efeito em teste.", 0x528, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_mat_high", "Dist. texturas de mat. altos", "Ajusta distância de texturas de materiais altos. Efeito em teste.", 0x52c, Kind::F32, &[c("0.0625", 0.0625), c("0.125", 0.125), c("0.1875", 0.1875), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("1", 1.0)], When::Now),
    untested("tex_lod_scale_mat_med", "Dist. texturas de mat. médios", "Ajusta distância de texturas de materiais médios. Efeito em teste.", 0x530, Kind::F32, &[c("0.125", 0.125), c("0.25", 0.25), c("0.375", 0.375), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("2", 2.0)], When::Now),
    untested("tex_lod_scale_mat_low", "Dist. texturas de mat. baixos", "Ajusta distância de texturas de materiais baixos. Efeito em teste.", 0x534, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_buildings", "Dist. texturas de prédios", "Ajusta distância de texturas de prédios. Efeito em teste.", 0x538, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_objects", "Dist. texturas de objetos", "Ajusta distância de texturas de objetos. Efeito em teste.", 0x53c, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_hd", "Dist. texturas de modelos HD", "Ajusta distância de texturas de modelos HD. Efeito em teste.", 0x540, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_orphan_hd", "Dist. modelos HD isolados", "Ajusta distância de modelos HD isolados. Efeito em teste.", 0x544, Kind::F32, &[c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("tex_lod_scale_lod", "Distância de texturas distantes", "Ajusta distância de texturas distantes. Efeito em teste.", 0x548, Kind::F32, &[c("0.5", 0.5), c("1", 1.0), c("1.5", 1.5), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("tex_lod_scale_slod1", "Texturas distantes nível 1", "Ajusta texturas distantes nível 1. Efeito em teste.", 0x54c, Kind::F32, &[c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("16", 16.0)], When::Now),
    untested("tex_lod_scale_slod2", "Texturas distantes nível 2", "Ajusta texturas distantes nível 2. Efeito em teste.", 0x550, Kind::F32, &[c("2", 2.0), c("4", 4.0), c("6", 6.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("32", 32.0)], When::Now),
    untested("tex_lod_scale_slod3", "Texturas distantes nível 3", "Ajusta texturas distantes nível 3. Efeito em teste.", 0x554, Kind::F32, &[c("4", 4.0), c("8", 8.0), c("12", 12.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("64", 64.0)], When::Now),
    untested("tex_lod_scale_slod4", "Texturas distantes nível 4", "Ajusta texturas distantes nível 4. Efeito em teste.", 0x558, Kind::F32, &[c("8", 8.0), c("16", 16.0), c("24", 24.0), c("32", 32.0), c("48", 48.0), c("64", 64.0), c("128", 128.0)], When::Now),
    untested("small_cull_threshold", "Limite de objetos pequenos", "Ajusta limite de objetos pequenos. Efeito em teste.", 0x55c, Kind::F32, &[c("0", 0.0), c("0.5", 0.5), c("1", 1.0), c("2", 2.0), c("4", 4.0)], When::Now),
    untested("max_tex_upgrades_per_frame", "Texturas atualizadas por quadro", "Limita atualizações de detalhe de textura por quadro.", 0x560, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("5", 5.0), c("10", 10.0), c("20", 20.0), c("40", 40.0)], When::Now),
    untested("texture_streaming_quality", "Qualidade do fluxo de texturas", "Ajusta qualidade do streaming de texturas. Efeito em teste.", 0x564, Kind::I32, QUALITY, When::Now),
    untested("lens_flares_screen_res_div_exponent", "Resolução dos brilhos de lente", "Ajusta resolução dos brilhos de lente. Efeito em teste.", 0x568, Kind::I32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0), c("4", 4.0)], When::Now),
    untested("ped_max_texture_quality", "Limite de textura de pessoas", "Ajusta limite de textura de pessoas. Efeito em teste.", 0x57c, Kind::I32, QUALITY, When::Now),
    untested("ped_prop_max_texture_quality", "Limite de textura de acessórios", "Ajusta limite de textura de acessórios. Efeito em teste.", 0x580, Kind::I32, QUALITY, When::Now),
    untested("pom_quality", "Oclusão por paralaxe", "Ajusta oclusão por paralaxe. Efeito em teste.", 0x584, Kind::I32, QUALITY, When::Now),
    untested("rt_directional_shadows", "Sombras solares por raios", "Ajusta sombras solares por raios. Efeito em teste.", 0x588, Kind::I32, QUALITY, When::Now),
    untested("rt_local_shadows", "Sombras locais por raios", "Ajusta sombras locais por raios. Efeito em teste.", 0x58c, Kind::I32, QUALITY, When::Now),
    untested("rt_lod_light_shadows", "Sombras de luzes distantes", "Ajusta sombras de luzes distantes. Efeito em teste.", 0x590, Kind::Bool, SWITCH, When::Now),
    untested("rt_dynamic_shadows", "Sombras de objetos móveis", "Ajusta sombras de objetos móveis. Efeito em teste.", 0x591, Kind::Bool, SWITCH, When::Now),
    untested("shadow_alpha_shadow_quality", "Qual. sombras transparentes", "Ajusta qualidade de sombras transparentes. Efeito em teste.", 0x59c, Kind::I32, QUALITY, When::Now),
    untested("shadow_alpha_tinted_shadows", "Sombras transparentes coloridas", "Ajusta sombras transparentes coloridas. Efeito em teste.", 0x5a0, Kind::Bool, SWITCH, When::Now),
    untested("shadow_grass_shadows", "Sombras da grama", "Ajusta sombras da grama. Efeito em teste.", 0x5a4, Kind::I32, QUALITY, When::Now),
    untested("shadow_long_shadows", "Sombras longas", "Ajusta sombras longas. Efeito em teste.", 0x5a8, Kind::Bool, SWITCH, When::Now),
    untested("shadow_particle_shadows", "Sombras de partículas", "Ajusta sombras de partículas. Efeito em teste.", 0x5a9, Kind::Bool, SWITCH, When::Now),
    untested("shadow_soft_shadows", "Sombras suaves", "Ajusta sombras suaves. Efeito em teste.", 0x5ac, Kind::I32, QUALITY, When::Reset),
    untested("sharpen_intensity", "Força de nitidez avançada", "Nitidez avançada adicional. Nenhum leitor foi identificado.", 0x5b4, Kind::F32, &[c("0", 0.0), c("0.25", 0.25), c("0.5", 0.5), c("0.75", 0.75), c("1", 1.0), c("1.25", 1.25), c("1.5", 1.5), c("2", 2.0)], When::Now),
    untested("ssro_sample_count", "Amostras em espaço de tela", "Ajusta amostras em espaço de tela. Efeito em teste.", 0x5b8, Kind::I32, &[c("1", 1.0), c("2", 2.0), c("4", 4.0), c("8", 8.0)], When::Now),
    untested("transfer_queues_enabled", "Filas de transferência", "Permite ao jogo usar suas filas de transferência.", 0x5c4, Kind::Bool, SWITCH, When::Now),
    untested("tree_quality", "Qualidade das árvores", "Ajusta qualidade das árvores. Efeito em teste.", 0x5c8, Kind::I32, QUALITY, When::Now),
    untested("tree_tessellation_enabled", "Tesselação de árvores", "Ajusta tesselação de árvores. Efeito em teste.", 0x5cc, Kind::Bool, SWITCH, When::Now),
    untested("imposter_quality", "Qualidade de modelos distantes", "Ajusta qualidade de modelos distantes. Efeito em teste.", 0x5d0, Kind::I32, QUALITY, When::Now),
    untested("volumetrics_lighting_quality", "Iluminação volumétrica", "Ajusta iluminação volumétrica. Efeito em teste.", 0x5e0, Kind::I32, QUALITY, When::Reset),
    untested("volumetrics_raymarch_resolution_unclamped", "Volumétricos em resolução plena", "Ajusta volumétricos em resolução plena. Efeito em teste.", 0x5e8, Kind::Bool, SWITCH, When::Reset),
    untested("water_lighting_quality", "Iluminação da água", "Ajusta iluminação da água. Efeito em teste.", 0x5ec, Kind::I32, QUALITY, When::Reset),
    untested("water_reflection_res_x", "Largura do reflexo da água", "Ajusta largura do reflexo da água. Efeito em teste.", 0x5f0, Kind::I32, &[c("256", 256.0), c("512", 512.0), c("1024", 1024.0), c("2048", 2048.0)], When::Now),
    untested("water_reflection_res_y", "Altura do reflexo da água", "Ajusta altura do reflexo da água. Efeito em teste.", 0x5f4, Kind::I32, &[c("128", 128.0), c("256", 256.0), c("512", 512.0), c("1024", 1024.0)], When::Now),
    untested("water_reflection_ssr", "Reflexos da água em tela", "Ajusta reflexos da água em tela. Efeito em teste.", 0x5f8, Kind::Bool, SWITCH, When::Now),
    untested("water_simulation_quality", "Simulação da água", "Ajusta simulação da água. Efeito em teste.", 0x604, Kind::I32, QUALITY, When::Reset),
    untested("water_surface_wave_sim_quality", "Simulação de ondas", "Ajusta simulação de ondas. Efeito em teste.", 0x608, Kind::I32, QUALITY, When::Now),
    untested("water_tessellation_quality", "Tesselação da água", "Ajusta tesselação da água. Efeito em teste.", 0x60c, Kind::I32, QUALITY, When::Now),
    untested("weapon_max_texture_quality", "Limite de textura de armas", "Ajusta limite de textura de armas. Efeito em teste.", 0x610, Kind::I32, QUALITY, When::Now),
    untested("world_height_shadow_quality", "Sombras por mapa de altura", "Ajusta sombras por mapa de altura. Efeito em teste.", 0x614, Kind::F32, &[c("0", 0.0), c("1", 1.0), c("2", 2.0), c("3", 3.0)], When::Now),
    untested("map_msaa", "Multiamostragem do mapa", "Ajusta multiamostragem do mapa. Efeito em teste.", 0x618, Kind::Bool, SWITCH, When::Now),
    untested("vrs_enabled", "Taxa variável de sombreamento", "Ajusta taxa variável de sombreamento. Efeito em teste.", 0x619, Kind::Bool, SWITCH, When::Now),
    untested("timecycle_quality", "Qualidade do ciclo diário", "Ajusta qualidade do ciclo diário. Efeito em teste.", 0x61c, Kind::I32, QUALITY, When::Now),
    untested("manual_mip_bias", "Desvio de nível de textura", "Valores negativos tornam texturas mais nítidas. Positivos suavizam.", 0x620, Kind::F32, &[c("-2", -2.0), c("-1", -1.0), c("-0.5", -0.5), c("0", 0.0), c("0.5", 0.5), c("1", 1.0)], When::Now),
    // Opções dos mods PortGB. Geradas por lixo/gerar_f10_mods.py.
    Setting {
        key: "portgb_mod_prone_active", page: Page::Picture,
        label: "ProneToggle · Ativo",
        about: "Ativa o mod na próxima inicialização.",
        target: Target::PortMod(0), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_prone_key", page: Page::Picture,
        label: "ProneToggle · Tecla para alternar posição",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(1), choices: PORTGB_MOD_CHOICES_1, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_cidade_viva_active", page: Page::Picture,
        label: "Cidade Viva · Ativo",
        about: "Ativa o mod na próxima inicialização.",
        target: Target::PortMod(6), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_cidade_viva_interval", page: Page::Picture,
        label: "Cidade Viva · Intervalo de observação (segundos)",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(7), choices: PORTGB_MOD_CHOICES_2, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_cidade_viva_drivers", page: Page::Picture,
        label: "Cidade Viva · Ajustar motoristas ambientes",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(8), choices: PORTGB_MOD_CHOICES_0, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_cidade_viva_looks", page: Page::Picture,
        label: "Cidade Viva · Olhares ocasionais dos pedestres",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(9), choices: PORTGB_MOD_CHOICES_0, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_menu_active", page: Page::Picture,
        label: "VISE Menu · Ativo",
        about: "Ativa o mod na próxima inicialização.",
        target: Target::PortMod(10), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_menu_toggle", page: Page::Picture,
        label: "VISE Menu · Tecla do VISE Menu",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(11), choices: PORTGB_MOD_CHOICES_1, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_menu_gamepad", page: Page::Picture,
        label: "VISE Menu · Navegação do menu pelo controle",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(12), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_menu_haptics", page: Page::Picture,
        label: "VISE Menu · Sensação sonora do menu",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(13), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_active", page: Page::Picture,
        label: "Living Leonida · Ativo",
        about: "Ativa o mod na próxima inicialização.",
        target: Target::PortMod(21), choices: PORTGB_MOD_CHOICES_0, when: When::Start("carregamento do mod"), env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_enabled", page: Page::Picture,
        label: "Living Leonida · Densidade dinâmica",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(22), choices: PORTGB_MOD_CHOICES_0, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_master", page: Page::Picture,
        label: "Living Leonida · Densidade geral",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(23), choices: PORTGB_MOD_CHOICES_7, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_cap", page: Page::Picture,
        label: "Living Leonida · Limite de pico",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(24), choices: PORTGB_MOD_CHOICES_8, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_hud", page: Page::Picture,
        label: "Living Leonida · Mostrar informações na tela",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(25), choices: PORTGB_MOD_CHOICES_0, when: When::Now, env: None,
    },
    Setting {
        key: "portgb_mod_living_traffic_audio", page: Page::Picture,
        label: "Living Leonida · Áudio ambiente de multidão",
        about: "Ajusta esta opção do mod PortGB. A disponibilidade depende de o mod estar ativo.",
        target: Target::PortMod(26), choices: PORTGB_MOD_CHOICES_0, when: When::Now, env: None,
    },

];

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, width: usize) -> usize {
        let mut lines = 1;
        let mut col = 0;
        for word in text.split_whitespace() {
            let w = word.chars().count();
            if col > 0 && col + 1 + w <= width {
                col += 1 + w;
            } else {
                if col > 0 {
                    lines += 1;
                }
                col = w;
            }
        }
        lines
    }

    #[test]
    fn resolution_offers_listed_and_patched_sizes_in_descending_order() {
        let def = SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        let sizes: Vec<(u32, u32)> = def.choices.iter().map(|c| size_of(c.value)).collect();
        assert!(sizes.windows(2).all(|pair| pair[0] > pair[1]));
        for (w, h) in TITLE_SIZES {
            assert!(sizes.contains(&(w, h)), "{w}x{h}");
            assert!(title_lists(w, h));
        }
        for c in def.choices {
            let (w, h) = size_of(c.value);
            assert_eq!(c.text, format!("{w}x{h}"));
            assert_eq!(output_choice(&c.text.to_uppercase()), Some((w, h)));
            // Only offer unlisted sizes covered by the hosted patches.
            if !title_lists(w, h) {
                assert!(w * 10 == h * 16 || (w, h) == (3440, 1440), "{w}x{h}");
                assert!((640..=7680).contains(&w) && (360..=4320).contains(&h));
            }
        }
        assert_eq!(ui_plane(2560, 1600), (3840, 2400));
        assert_eq!(ui_plane(1920, 1200), (3840, 2400));
        assert_eq!(ui_plane(3840, 2400), (3878, 2424));
        assert_eq!(ui_plane(5120, 2160), (5171, 2182));
        assert_eq!(ui_plane(1920, 1080), (3840, 2160));
        assert_eq!(output_choice(" 2560x1600 "), Some((2560, 1600)));
        assert!(!title_lists(2560, 1600));
        assert_eq!(output_choice("3441x1440"), None);
    }

    #[test]
    fn ultrawide_preset_is_visible_and_keeps_the_resolution_patch_contract() {
        let def = SETTINGS.iter().find(|s| s.key == "resolution").unwrap();
        assert!(!def.at_launch());
        assert_eq!(def.env, Some("GBTHEFLASH_RESOLUTION"));
        let (w, h) = output_choice(" 3440X1440 ").unwrap();
        assert_eq!((w, h), (3440, 1440));
        assert!(!title_lists(w, h));
        assert_eq!(ui_plane(w, h), (5160, 2160));
    }

    #[test]
    fn native_mode_and_series_s_help_fit_the_menu() {
        let mode = SETTINGS.iter().find(|s| s.key == "upscaler_mode").unwrap();
        assert!(lines(mode.about, 74) <= 2);
        for size in ["1920x1080", "2560x1440"] {
            assert!(output_choice(size).is_some());
        }
        assert!(mode.choices.iter().any(|c| c.text == "native" && c.value == 1.0));
        assert!(mode.choices.iter().any(|c| c.text == "quality" && c.value == 2.0 / 3.0));
    }

    #[test]
    fn neural_rendering_is_opt_in_and_defaults_to_full_resolution() {
        assert_eq!(Target::NeuralRendering.layer_default(), Some("off"));
        let def = SETTINGS.iter().find(|s| s.key == "neural_rendering_scale").unwrap();
        assert_eq!(def.target, Target::NeuralRenderingScale);
        assert_eq!(def.target.layer_default(), Some("native"));
        assert_eq!(def.choices[0].text, "native");
        assert_eq!(def.choices[0].value, 1.0);
        assert_eq!(def.choices.len(), PERCENT_STEPS.len());
        assert!(!def.choices.iter().any(|c| c.value > 1.0));
    }


    #[test]
    fn idle_heap_trim_is_opt_in_and_changes_live() {
        let def = SETTINGS.iter().find(|s| s.key == "idle_heap_trim").unwrap();
        assert_eq!(def.target, Target::IdleHeapTrim);
        assert_eq!(def.target.layer_default(), Some("off"));
        assert_eq!(def.when, When::Now);
    }

    #[test]
    fn rain_fix_is_a_live_override_with_an_editable_default() {
        let def = SETTINGS.iter().find(|s| s.key == "rain_fix").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::RainFix);
        assert_eq!(def.when, When::Now);
        assert_eq!(def.choices, SWITCH);
        assert_eq!(def.env, None, "the launcher must not lock the F10 switch");
        assert_eq!(def.target.layer_default(), Some("on"));
        assert!(!def.target.in_block() && !def.at_launch() && !def.ini_only());
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
    }

    #[test]
    fn panel_scale_is_a_live_picture_setting() {
        let def = SETTINGS.iter().find(|s| s.key == "panel_scale").unwrap();
        assert_eq!(def.page, Page::Picture);
        assert_eq!(def.target, Target::PanelScale);
        assert_eq!(def.target.layer_default(), Some("100%"));
        assert!(!def.target.in_block() && !def.at_launch() && !def.ini_only());
        assert_eq!(def.when, When::Now);
        assert_eq!(def.env, Some("GBTHEFLASH_PANEL_SCALE"));
        assert!(def.label.len() < 32 && lines(def.about, 74) <= 2);
        assert_eq!(def.choices.len(), 5);
        for (choice, percent) in def.choices.iter().zip([75, 100, 125, 150, 200]) {
            assert_eq!(choice.text, format!("{percent}%"));
            assert_eq!(choice.value, f64::from(percent) / 100.0);
        }
    }

    #[test]
    fn frame_warp_is_a_live_f10_option_with_its_reach() {
        let warp = SETTINGS.iter().find(|s| s.key == "frame_warp").unwrap();
        assert_eq!(warp.page, Page::Picture);
        assert_eq!(warp.target.layer_default(), Some("off"));
        assert_eq!(warp.when, When::Now);
        assert!(!warp.target.in_block() && !warp.at_launch() && !warp.ini_only());
        // F10 draws the value at column 34 and two 74-column rows of help.
        assert!(warp.label.len() < 32 && lines(warp.about, 74) <= 2, "{}", warp.about);
        assert!(warp.about.starts_with("Experimental"));
        for needed in ["RTX", "nvngx_latewarp.dll", "upscaling", "DLSS FG", "FSR/XeSS"] {
            assert!(warp.about.contains(needed), "{needed}");
        }
        let reach = SETTINGS.iter().find(|s| s.key == "frame_warp_reach").unwrap();
        assert_eq!(reach.page, Page::Picture);
        assert_eq!(reach.target, Target::FrameWarpReach);
        assert_eq!(reach.target.layer_default(), Some("1.9"));
        assert_eq!(reach.when, When::Now);
        assert_eq!(reach.env, Some("GBTHEFLASH_FRAME_WARP_MAX_DEG"));
        assert!(!reach.target.in_block() && !reach.at_launch() && !reach.ini_only());
        assert!(reach.label.len() < 32 && lines(reach.about, 74) <= 2, "{}", reach.about);
        let values: Vec<f64> = reach.choices.iter().map(|c| c.value).collect();
        assert_eq!(values, [1.0, 1.5, 1.9, 2.5, 3.0, 4.0]);
        for choice in reach.choices {
            assert_eq!(choice.text.parse::<f64>().unwrap(), choice.value);
        }
        assert!(SETTINGS.iter().all(|s| !s.ini_only()));
    }

    #[test]
    fn every_key_is_in_the_table_once() {
        for (n, s) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[n + 1..].iter().all(|o| o.key != s.key), "{}", s.key);
            if let Some(env) = s.env {
                assert!(SETTINGS[n + 1..].iter().all(|o| o.env != Some(env)), "{env}");
            }
        }
    }

    #[test]
    fn the_screen_effects_keep_the_titles_look_unless_asked() {
        let keys = ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"];
        for key in keys {
            let s = SETTINGS.iter().find(|s| s.key == key).expect(key);
            assert!(matches!(s.target, Target::ScreenEffect(_)), "{key}");
            assert_eq!(s.page, Page::Picture, "{key}");
            assert_eq!(s.choices, SWITCH, "{key}");
            assert_eq!(s.target.layer_default(), Some("on"), "{key}");
            assert!(!s.target.in_block(), "{key}");
            assert!(!s.at_launch(), "{key}");
            assert!(matches!(s.when, When::Start(_)), "{key}");
            assert_eq!(s.env, Some(format!("GBTHEFLASH_{}", key.to_ascii_uppercase()).as_str()), "{key}");
            assert!(s.about.starts_with("Experimental"), "{key}");
            assert!(lines(s.about, 74) <= 2, "{key}: {}", s.about);
        }
    }
}
