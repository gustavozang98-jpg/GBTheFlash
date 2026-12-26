//! NVIDIA DLSS 5 neural rendering ("DLSS-NR") on the title's finished
//! picture. Experimental and off by default. Enable via F10 or the launcher.
//!
//! Adapted from bangforyourbuck-sudo (GBTHEFLASH #479, 27e8bae), with the
//! capability and debounce design from somacoder (#272, f83fb8d). Based on
//! work by Git-Uzair and morphberry, HDR by Giuseppe Barchetta and
//! resolution scaling by Jx275. GPL-3.0.
//!
//! Feature 18 is reserved in the public NGX headers. The parameter names
//! come from the community integrations and may change with the driver.
//!
//! Native Windows, GeForce RTX only. Every copy of nvngx_dlssnr.dll on
//! NGX's search path must be Authenticode-signed by NVIDIA Corporation.
//! Prefer the signed model when NGX reports support. The separate openNR
//! backend accepts only the pinned build in dlss-nr-compat, outside NGX's
//! folders (gbtheflashcity/gbtheflash#3157, @Git-Uzair, @morphberry, @clshortfuse).
//!
//! It runs at the title's present ([`present`], from `Host::present`), on
//! the picture the title hands to the display, before frame generation
//! reads it, so generated frames are made from the picture it gives. Its
//! guides are the frame's depth and motion vectors, the copies frame
//! generation gathers at the title's upscaler dispatch
//! ([`crate::dlssfg::peek_for_nr`]); a present without them (a menu, a
//! film) is shown as it is. All on a list of ours on the graphics queue,
//! behind the title's lists and before the present's own: behind every
//! compute flight of the title's in the air too, and marked so that its
//! later compute work goes behind it, since the picture and the guides
//! may be made there (`Host::run_own_over_picture`). It holds the picture
//! until it has run (`nr/shader.hlsl` does the colour work):
//!
//! - a pass of ours makes the "proxy" the model is shown: the picture as
//!   8-bit, display-encoded colour at the model's working size ([`scale`]:
//!   100%, 75%, 50% or 25% of each side). An HDR10 picture is
//!   brought to linear light relative to the paper white and pressed into
//!   the proxy's range by one hue-keeping scalar;
//! - the model is evaluated on the proxy;
//! - a second pass lays the model's answer on the picture at its own size
//!   and in its own encoding, into a private presentation texture. The
//!   title's image is never a copy destination. Where the source matches
//!   the proxy (full-size SDR), we use the model's answer. Where the source
//!   is finer or brighter than that (the model worked smaller, or an HDR
//!   highlight was pressed into the proxy), the model's change is laid on
//!   as a ratio of each channel's light, so the picture keeps its own
//!   detail and highlights.
//!
//! Not done: the model's interface and mask inputs (planes the title lays
//! over its picture stay out of it; an interface drawn into the picture
//! goes through the model). A floating-point HDR picture (scRGB) is shown
//! as it is; the title presents HDR10.

mod runtime;
mod timing;

use crate::resource::HostTexture;
use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16G16_FLOAT, DXGI_FORMAT_R32_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::core::Interface;

use crate::dlss::{Map, succeeded};
use crate::host::{Host, transition};

/// `NVSDK_NGX_Feature_Reserved18` (`nvsdk_ngx_defs.h`): neural rendering.
const NGX_FEATURE_NEURAL_RENDERING: i32 = 18;

/// The state the proxy is in between lists: read by the model.
const PROXY_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
/// The model output rests in UAV state. The presentation surface rests in COMMON.
const OUTPUT_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

/// The proxy's and the model's format: the one the model was seen to take.
const PROXY_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

/// HDR10: the most a pixel's light is raised by the model's change (a
/// highlight in a part the model brightened as a whole, at a working size
/// below the picture's).
const MAX_RATIO: f32 = 2.0;

/// Evaluations NGX refuses in a row before neural rendering is given up.
const GIVE_UP_AFTER: u32 = 8;

// settings.ini drives activation and tuning. The separate process-level
// GBTHEFLASH_NEURAL_PRIORITY controls the memory estimate preflight. The layer's
// default is to prioritize neural rendering; an explicit off still disables it.
// Zero is off, one is waiting for the runtime check. Values above one
// identify a specific activation, so a late probe cannot undo an F10 edit.
const PENDING: u64 = 1;
static ASKED_SCALE: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());
static EPOCH: AtomicU64 = AtomicU64::new(0);
static NEEDS_CLEANUP: AtomicBool = AtomicBool::new(false);
static GIVEN_UP: OnceLock<String> = OnceLock::new();
static MODEL_FALLBACK: AtomicBool = AtomicBool::new(false);
// Memory pressure can be temporary. Keep permanent driver failures separate.
static MEMORY_PAUSED: AtomicBool = AtomicBool::new(false);
static SUPER_REJECTED: AtomicBool = AtomicBool::new(false);
static MEMORY_RETRY: Mutex<MemoryRetry> = Mutex::new(MemoryRetry {
    paused: false,
    ready_since: None,
});

struct MemoryRetry {
    paused: bool,
    ready_since: Option<Instant>,
}

impl MemoryRetry {
    fn ready(&mut self, now: Instant, fits: bool) -> bool {
        if !fits {
            self.paused = true;
            self.ready_since = None;
            return false;
        }
        if !self.paused {
            return true;
        }
        let since = *self.ready_since.get_or_insert(now);
        if now.duration_since(since) < Duration::from_secs(5) {
            return false;
        }
        self.paused = false;
        self.ready_since = None;
        true
    }
}

static ACTIVE_SCALE: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicU64 = AtomicU64::new(0);
static EVALUATED: AtomicU64 = AtomicU64::new(0);
static NO_INPUTS: AtomicU64 = AtomicU64::new(0);
static NOT_THIS_PICTURE: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static FEATURES: AtomicU64 = AtomicU64::new(0);

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn ask(on: Option<bool>) {
    if on.unwrap_or(false) {
        let _ = EPOCH.compare_exchange(0, PENDING, Relaxed, Relaxed);
    } else {
        EPOCH.store(0, Relaxed);
        ACTIVE_SCALE.store(0, Relaxed);
        SUPER_REJECTED.store(false, Relaxed);
    }
}

pub fn asked() -> bool {
    EPOCH.load(Relaxed) != 0
}

pub(crate) fn active() -> bool {
    asked() && !MEMORY_PAUSED.load(Relaxed) && ACTIVE_SCALE.load(Relaxed) != 0
}

/// The dispatch path only needs an atomic read. Never verify a DLL or ask
/// the driver from a dispatch, a settings query or offline preparation.
pub(crate) fn epoch() -> u64 {
    match EPOCH.load(Relaxed) {
        0 | PENDING => 0,
        active => active,
    }
}

/// The model's working scale, each side as a part of the picture's: one
/// of the scales it is offered ([`SCALES`]), the nearest to what is asked.
static MODEL_PRESET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static TUNING: [std::sync::atomic::AtomicU32; 14] = [
    std::sync::atomic::AtomicU32::new(0),
    std::sync::atomic::AtomicU32::new(1.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(1.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(0.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new((-1.0_f32).to_bits()),
    std::sync::atomic::AtomicU32::new(1),
    std::sync::atomic::AtomicU32::new(0.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(0.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(1),
    std::sync::atomic::AtomicU32::new(0.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(1.0_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(0.75_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(0.75_f32.to_bits()),
    std::sync::atomic::AtomicU32::new(0.75_f32.to_bits()),
];
static ACTIVE_NATIVE_TEMPORAL: AtomicBool = AtomicBool::new(false);
static ACTIVE_DEPTH: AtomicBool = AtomicBool::new(false);
static ACTIVE_SPATIAL: AtomicBool = AtomicBool::new(false);

pub(crate) fn native_temporal_active() -> bool {
    ACTIVE_NATIVE_TEMPORAL.load(Relaxed)
}

pub fn ask_tuning(index: u8, value: Option<f64>) {
    let d = Tuning::DEFAULT;
    let defaults = [d.style as f64, d.intensity as f64, d.local_structure as f64, d.local_tone as f64,
        d.skin_structure as f64, f64::from(u8::from(d.auto_mask)), d.keep_luma as f64, d.keep_color as f64, 1.0, 0.0, 1.0, 0.75, 0.75, 0.75];
    let Some(slot) = TUNING.get(index as usize) else { return };
    let v = value.filter(|v| v.is_finite()).unwrap_or(defaults[index as usize]) as f32;
    let bits = match index {
        0 => v.clamp(0.0, 2.0) as u32,
        1 => v.clamp(0.0, 3.0).to_bits(),
        2 => bounded_neural_structure(v).to_bits(),
        3 => v.clamp(-1.0, 2.0).to_bits(),
        4 => v.clamp(-1.0, 2.0).to_bits(),
        6 | 7 => v.clamp(0.0, 1.0).to_bits(),
        9 => v.clamp(0.0, 2000.0).to_bits(),
        10 => v.clamp(0.0, 4.0).to_bits(),
        11 | 12 => v.clamp(0.0, 1.0).to_bits(),
        13 => v.clamp(0.0, 0.99).to_bits(),
        _ => u32::from(v >= 0.5),
    };
    slot.store(bits, Relaxed);
}

/// Capture native motion guides only while the neural pass requests them.
pub(crate) fn native_temporal_wanted() -> bool {
    epoch() != 0 && TUNING[8].load(Relaxed) != 0
}
pub(crate) fn native_depth_wanted() -> bool {
    epoch() != 0 && f32::from_bits(TUNING[9].load(Relaxed)) > 0.0
}
pub fn ask_model(preset: u32) {
    MODEL_PRESET.store(preset.min(2), Relaxed);
}

pub fn ask_backend(route: u32) {
    runtime::ask_route(route);
}

pub fn ask_scale(scale: Option<f64>) {
    let bits = scale
        .filter(|v| v.is_finite())
        .map_or(1.0, |v| nearest_scale(v as f32))
        .to_bits();
    ASKED_SCALE.store(bits, Relaxed);
}

fn nearest_scale(v: f32) -> f32 {
    if !v.is_finite() { return 1.0; }
    (v.clamp(0.25, 1.0) * 100.0).round() / 100.0
}

pub fn scale() -> f32 {
    f32::from_bits(ASKED_SCALE.load(Relaxed))
}

/// Keep using the current feature while a sequence of scale edits settles.
struct Resolution {
    applied: f32,
    pending: Option<(f32, Instant)>,
}

impl Resolution {
    fn new(applied: f32) -> Self {
        Self {
            applied,
            pending: None,
        }
    }

    fn update(&mut self, requested: f32, now: Instant) -> f32 {
        const DEBOUNCE: Duration = Duration::from_millis(250);
        match self.pending {
            _ if requested == self.applied => self.pending = None,
            Some((value, since)) if value == requested => {
                if now.duration_since(since) >= DEBOUNCE {
                    self.applied = value;
                    self.pending = None;
                }
            }
            _ => self.pending = Some((requested, now)),
        }
        self.applied
    }
}

/// The model's working size for a picture of `size` at `scale`: even, and
/// at least 64 pixels a side where possible. Above 1 the model works on an
/// interpolated picture and the resolve filters it back to the output size.
fn work_size(size: [u32; 2], scale: f32) -> [u32; 2] {
    if scale == 1.0 || !scale.is_finite() {
        return size;
    }
    let scale = scale.clamp(0.25, 4.0);
    let side = |v: u32| {
        let upper = v.saturating_mul(4);
        (((v as f32 * scale).round() as u32) & !1).clamp(64.min(v).min(upper), upper)
    };
    [side(size[0]), side(size[1])]
}

/// Model defaults shared by creation and evaluation.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tuning {
    preset: u32,
    style: u32,
    intensity: f32,
    local_structure: f32,
    local_tone: f32,
    skin_structure: f32,
    auto_mask: bool,
    keep_luma: f32,
    keep_color: f32,
    native_temporal: bool,
    distance: f32,
    detail: f32,
    edge_protection: f32,
    shadow_protection: f32,
    fade_start: f32,
}

impl Tuning {
    fn same_model(self, other: Self) -> bool {
        self.preset == other.preset && self.style == other.style
            && bounded_neural_structure(self.local_structure) == bounded_neural_structure(other.local_structure)
            && self.local_tone.clamp(-2.0, 4.0) == other.local_tone.clamp(-2.0, 4.0)
            && self.skin_structure == other.skin_structure && self.auto_mask == other.auto_mask
    }

    fn with_model(self, model: Self) -> Self {
        Self {
            preset: model.preset, style: model.style,
            intensity: self.intensity,
            local_structure: model.local_structure,
            local_tone: model.local_tone,
            skin_structure: model.skin_structure, auto_mask: model.auto_mask, ..self
        }
    }
    fn current() -> Self {
        let values = TUNING.each_ref().map(|v| v.load(Relaxed));
        Self {
            preset: MODEL_PRESET.load(Relaxed), style: values[0], intensity: f32::from_bits(values[1]),
            local_structure: f32::from_bits(values[2]), local_tone: f32::from_bits(values[3]),
            skin_structure: f32::from_bits(values[4]), auto_mask: values[5] != 0,
            keep_luma: f32::from_bits(values[6]), keep_color: f32::from_bits(values[7]),
            native_temporal: values[8] != 0, distance: f32::from_bits(values[9]),
            detail: f32::from_bits(values[10]), edge_protection: f32::from_bits(values[11]),
            shadow_protection: f32::from_bits(values[12]), fade_start: f32::from_bits(values[13]),
        }
    }
    const DEFAULT: Tuning = Tuning {
        preset: 0,
        style: 0,
        intensity: 1.0,
        local_structure: 1.0,
        local_tone: 0.0,
        skin_structure: -1.0,
        auto_mask: true,
        keep_luma: 0.0,
        keep_color: 0.0,
        native_temporal: true,
        distance: 0.0,
        detail: 1.0,
        edge_protection: 0.75,
        shadow_protection: 0.75,
        fade_start: 0.75,
    };

    /// Read by the model when the feature is made, and given again at
    /// every evaluation.
    fn set(&self, map: &Map) {
        // The composition owns the full intensity range, including 0..1.
        // Keeping the model fixed avoids a feature rebuild for each adjustment.
        map.set_f32(c"DLSSNR.Intensity", 1.0);
        map.set_u32(c"DLSSNR.Style", self.style);
        // Send the selected structure and tone to the model.
        map.set_f32(c"DLSSNR.LocalStructureStrength", bounded_neural_structure(self.local_structure));
        map.set_f32(c"DLSSNR.LocalToneStrength", self.local_tone.clamp(-2.0, 4.0));
        // The model owns the skin mask.
        map.set_f32(c"DLSSNR.SkinStructureStrength", self.skin_structure);
        map.set_u32(c"DLSSNR.UseAutoMask", u32::from(self.auto_mask));
    }
}

/// Avoid changing NGX's inputs or recreating a feature on every menu step.
/// Resolve-only controls stay responsive while the model choice settles.
fn stable_tuning(requested: Tuning, previous: Option<Tuning>,
                 pending: &mut Option<(Tuning, Instant)>, now: Instant) -> Tuning {
    let Some(previous) = previous else { *pending = None; return requested };
    if requested.same_model(previous) {
        *pending = None;
        return requested;
    }
    match pending {
        Some((candidate, since)) if candidate.same_model(requested) => {
            if now.duration_since(*since) >= Duration::from_millis(600) {
                *pending = None;
                return requested;
            }
        }
        _ => *pending = Some((requested, now)),
    }
    requested.with_model(previous)
}

fn feature_creation_error(result: u32) -> String {
    format!("NR {result:#x}. Check driver and Get Runtimes")
}

fn failure_status(why: &str) -> String {
    // One 74-column F10 row. Long driver errors remain in the local log.
    let message = format!("{why}. Reinicie para tentar.");
    if message.chars().count() <= 74 {
        message
    } else {
        "Indisponível. Consulte o log e reinicie para tentar novamente.".into()
    }
}

/// The latest frame determines status. A cumulative count cannot establish
/// that a new resolution or a resumed scene actually evaluated.
pub fn status() -> String {
    if !asked() {
        return String::new();
    }
    if let Some(why) = GIVEN_UP.get() {
        return failure_status(why);
    }
    if MEMORY_PAUSED.load(Relaxed) {
        return "Pausado por falta de VRAM. Aguardando memória disponível.".into();
    }
    if !crate::dlss::on() && !crate::dlss::taau_active() {
        return "Aguardando o reconstrutor do jogo.".into();
    }
    let applied = f32::from_bits(ACTIVE_SCALE.load(Relaxed));
    if applied == 0.0 {
        return if crate::dlss::taau_active() {
            "TAAU: aguardando o passe neural espacial.".into()
        } else {
            "Aguardando profundidade e movimento do upscaler.".into()
        };
    }
    let mut text = format!("Ativo em {}.", scale_name(applied));
    if MODEL_FALLBACK.load(Relaxed) {
        text.push_str(" Modelo alternativo após recusa do runtime. A intensidade local continua disponível.");
    }
    if SUPER_REJECTED.load(Relaxed) {
        text.push_str(" Superamostragem recusada. Usando 100%.");
    }
    if ACTIVE_SPATIAL.load(Relaxed) {
        text.push_str(" Passe espacial, histórico reiniciado a cada quadro.");
    }
    if native_depth_wanted() {
        text.push_str(if ACTIVE_DEPTH.load(Relaxed) { " Distância: profundidade disponível." }
            else { " Distância: aguardando profundidade válida." });
    }
    let requested = scale();
    if requested != applied && !SUPER_REJECTED.load(Relaxed) {
        text.push_str(&format!(" Pendente {}.", scale_name(requested)));
    }
    text
}

fn scale_name(scale: f32) -> String {
    format!("{:.0}% de resolução", scale * 100.0)
}

/// Keep the saved preference, but require fresh guides when upscaling resumes.
fn suspend() {
    ACTIVE_DEPTH.store(false, Relaxed);
    ACTIVE_SPATIAL.store(false, Relaxed);
    MODEL_FALLBACK.store(false, Relaxed);
    let _ = EPOCH.fetch_update(Relaxed, Relaxed, |current| {
        (current > PENDING).then_some(PENDING)
    });
    ACTIVE_SCALE.store(0, Relaxed);
}

/// Ends neural rendering for the run, saying why once.
fn give_up(why: String) {
    suspend();
    if GIVEN_UP.set(why.clone()).is_ok() {
        tracing::warn!("DLSS neural rendering: off for the rest of the run: {why}");
    }
}

/// How our passes read and write the title's picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Picture {
    /// HDR10: PQ over BT.2020.
    hdr: bool,
    /// The format our passes view the picture in.
    view: DXGI_FORMAT,
    /// That view decodes sRGB itself.
    srgb_view: bool,
    /// The resolved picture's format: the view's without sRGB (an
    /// unordered access view cannot be sRGB), and one a copy takes to the
    /// picture.
    store: DXGI_FORMAT,
}

fn direct_sdr(picture: Picture, work: [u32; 2], size: [u32; 2]) -> bool {
    !picture.hdr && !picture.srgb_view && matches!(picture.view.0, 28 | 87) && work == size
}

/// NGX was observed to accept an RGBA8 UNORM proxy. Only bypass its copy
/// for an identically encoded, typed RGBA8 resource at the same size.
/// BGRA, typeless and sRGB resources still go through the proxy conversion.
fn direct_color(picture: Picture, resource_format: DXGI_FORMAT, work: [u32; 2], size: [u32; 2]) -> bool {
    direct_sdr(picture, work, size) && resource_format == PROXY_FORMAT && picture.view == PROXY_FORMAT
}

/// The picture's resource format as our passes take it, where they can:
/// 8 or 10 bits a channel, and HDR10 (`hdr`, the swap chain's colour
/// space) only in 10 bits.
fn picture(resource: DXGI_FORMAT, hdr: bool) -> Option<Picture> {
    let (view, srgb_view) = match resource.0 {
        27 | 28 => (28, false),
        29 => (29, true),
        87 | 90 => (87, false),
        91 => (91, true),
        23 | 24 => (24, false),
        _ => return None,
    };
    if hdr && view != 24 {
        return None;
    }
    let store = match view {
        29 => 28,
        91 => 87,
        v => v,
    };
    Some(Picture {
        hdr,
        view: DXGI_FORMAT(view),
        srgb_view,
        store: DXGI_FORMAT(store),
    })
}

fn valid_surface(
    desc: &D3D12_RESOURCE_DESC,
    size: [u32; 2],
    format: DXGI_FORMAT,
    kind: Picture,
) -> bool {
    desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.Width == u64::from(size[0])
        && desc.Height == size[1]
        && size.into_iter().all(|side| side >= 64)
        && desc.MipLevels == 1
        && desc.DepthOrArraySize == 1
        && desc.SampleDesc.Count == 1
        && desc.SampleDesc.Quality == 0
        && desc.Flags.0 & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE.0 == 0
        && format == kind.store
}

fn usable(device: &ID3D12Device, format: DXGI_FORMAT, store: bool, sample: bool) -> bool {
    let mut support = D3D12_FEATURE_DATA_FORMAT_SUPPORT {
        Format: format,
        ..Default::default()
    };
    // SAFETY: a plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(
            D3D12_FEATURE_FORMAT_SUPPORT,
            (&raw mut support).cast(),
            size_of_val(&support) as u32,
        )
    };
    asked.is_ok()
        && support.Support1.0 & D3D12_FORMAT_SUPPORT1_SHADER_LOAD.0 != 0
        && (!sample || support.Support1.0 & D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE.0 != 0)
        && (!store
            || (support.Support1.0 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW.0 != 0
                && support.Support2.0 & D3D12_FORMAT_SUPPORT2_UAV_TYPED_STORE.0 != 0))
}

mod budget;

/// Attempt neural allocations even when the DXGI estimate is low.
/// Actual D3D12/NGX failures still use the normal failure and retirement paths.
fn neural_priority() -> bool {
    match NEURAL_PRIORITY.load(Relaxed) {
        1 => false,
        2 => true,
        _ => std::env::var("GBTHEFLASH_NEURAL_PRIORITY").map_or(true, |v| v.trim() != "0"),
    }
}

static NEURAL_PRIORITY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn ask_neural_priority(enabled: Option<bool>) {
    NEURAL_PRIORITY.store(enabled.map_or(0, |v| if v { 2 } else { 1 }), Relaxed);
}

#[cfg(test)]
fn fits_budget(memory: Option<[u64; 4]>, size: [u32; 2], work: [u32; 2]) -> bool {
    budget::fits(memory, size, work)
}

fn fresh_dispatch(serial: u64, last: u64) -> bool {
    serial != 0 && serial != last
}

fn slot_available(next: u64, finished: u64) -> bool {
    next.saturating_sub(u64::from(VIEW_RING)) <= finished
}

/// A motion vector scale as the upscalers take it: 0 says none, which is 1.
fn scale_or_one(v: f32) -> f32 {
    if v == 0.0 { 1.0 } else { v }
}

/// The part of a guide texture the frame uses, within the texture: the
/// whole texture where the frame did not say (a size of 0).
fn guide_region(used: [u32; 2], texture: [u32; 2]) -> [u32; 2] {
    [
        if used[0] == 0 {
            texture[0]
        } else {
            used[0].min(texture[0])
        },
        if used[1] == 0 {
            texture[1]
        } else {
            used[1].min(texture[1])
        },
    ]
}

/// The NGX feature and the map it is made and evaluated with.
struct Feature {
    inner: Arc<runtime::Feature>,
    /// Our fence's value behind the list that made it: evaluated only on
    /// lists that run after that one has finished.
    made_at: u64,
    /// Nothing was evaluated with it yet: the model's history starts anew.
    fresh: bool,
}

/// The model output and resolved picture, plus a proxy when conversion is
/// needed. Direct RGBA8 input does not need a separate proxy allocation.
struct Textures {
    proxy: Option<ID3D12Resource>,
    model: ID3D12Resource,
    resolved: Arc<HostTexture>,
}

/// Native TAAU does not call the external upscaler's guide capture. These
/// neutral guides permit an explicitly reset, spatial-only neural pass.
struct NativeGuides {
    size: [u32; 2],
    depth: ID3D12Resource,
    vectors: ID3D12Resource,
    _views: ID3D12DescriptorHeap,
}

fn native_guides(host: &Host, state: &mut State, size: [u32; 2]) -> Option<Arc<NativeGuides>> {
    if let Some(guides) = &state.native_guides && guides.size == size {
        return Some(guides.clone());
    }
    let flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    let initial = D3D12_RESOURCE_STATE_RENDER_TARGET;
    let depth = texture(host, size, DXGI_FORMAT_R32_FLOAT, flags, initial).ok()?;
    let vectors = texture(host, size, DXGI_FORMAT_R16G16_FLOAT, flags, initial).ok()?;
    let views: ID3D12DescriptorHeap = unsafe {
        host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: 2,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
            NodeMask: 0,
        })
    }.ok()?;
    let first = unsafe { views.GetCPUDescriptorHandleForHeapStart() };
    let step = unsafe { host.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) };
    let second = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: first.ptr + step as usize };
    // SAFETY: the two RTVs refer to new textures in RENDER_TARGET state.
    unsafe {
        host.device.CreateRenderTargetView(&depth, None, first);
        host.device.CreateRenderTargetView(&vectors, None, second);
    }
    let guides = Arc::new(NativeGuides { size, depth, vectors, _views: views });
    let initialized = state.run(host, |list| {
        // SAFETY: the RTVs and textures remain alive through the fence.
        unsafe {
            list.ClearRenderTargetView(first, &[1.0, 0.0, 0.0, 0.0], None);
            list.ClearRenderTargetView(second, &[0.0; 4], None);
            list.ResourceBarrier(&[
                transition(&guides.depth, initial, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
                transition(&guides.vectors, initial, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE),
            ]);
        }
    });
    if !initialized {
        state.retire(Box::new(guides));
        return None;
    }
    if let Some(old) = state.native_guides.replace(guides.clone()) {
        state.retire(Box::new(old));
    }
    Some(guides)
}

/// A spatial evaluation remains possible when the upscaler has not supplied
/// fresh guides. Neutral inputs must never accumulate temporal history.
fn spatial_inputs(host: &Host, state: &mut State, size: [u32; 2]) -> Option<crate::dlssfg::NrInputs> {
    let guides = native_guides(host, state, size)?;
    static SERIAL: AtomicU64 = AtomicU64::new(1 << 63);
    Some(crate::dlssfg::NrInputs {
        depth: guides.depth.clone(), vectors: guides.vectors.clone(), render: size,
        vectors_size: size, vectors_scale: [1.0; 2], reset: true, depth_inverted: false,
        planes: None, serial: SERIAL.fetch_add(1, Relaxed), hold: Box::new(guides),
    })
}

/// What the textures and the feature are made for: made again when any of
/// it changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Made {
    size: [u32; 2],
    work: [u32; 2],
    picture: Picture,
}

/// Our compute passes (`nr/shader.hlsl`): the root signature, the
/// pipeline and a ring of descriptors.
#[derive(Clone)]
struct Pass {
    device: ID3D12Device,
    root: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    guide_pipeline: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    // The title picture changes each frame. The other views refer only to our
    // own textures (or null) and remain valid until those textures retire.
    written: Arc<Mutex<Vec<Option<(usize, i32)>>>>,
}

const SHADER: &str = include_str!("nr/shader.hlsl");
const GUIDE_SHADER: &str = include_str!("nr/guides.hlsl");

/// Smoothly add luminance protection only above structure 2.
fn neural_structure_stability(value: f32) -> f32 {
    let t = ((bounded_neural_structure(value) - 2.0) * 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bounded_neural_structure(value: f32) -> f32 {
    value.clamp(0.0, 4.0)
}

/// The shader's constants, as its `Params`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Constants {
    mode: u32,
    hdr: u32,
    src_srgb: u32,
    same_size: u32,
    src: [u32; 2],
    work: [u32; 2],
    white: f32,
    max_ratio: f32,
    direct_sdr: u32,
    gain: f32,
    keep_luma: f32,
    keep_color: f32,
    depth_near: f32,
    depth_ratio: f32,
    distance: f32,
    depth_inverted: u32,
    depth_size: [u32; 2],
    detail: f32,
    edge_protection: f32,
    shadow_protection: f32,
    fade_start: f32,
    structure_stability: f32,
    tone_extra: f32,
    reserved: [f32; 2],
}

const CONSTANT_WORDS: u32 = (size_of::<Constants>() / 4) as u32;
const _: () = assert!(CONSTANT_WORDS == 28);

/// Three passes, each with four SRVs and two UAVs.
const VIEWS_PER_FRAME: u32 = 18;
/// Frames whose descriptors are kept before they are written again: more
/// than lists of ours are ever in flight.
const VIEW_RING: u32 = 16;

impl Pass {
    fn new(device: &ID3D12Device) -> Result<Pass, String> {
        let ranges = [
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 4,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 0,
            },
            D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                NumDescriptors: 2,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: 4,
            },
        ];
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: CONSTANT_WORDS,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let code = crate::host::compile(
            SHADER,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
        )
        .map_err(|e| format!("its shader did not compile ({e})"))?;
        let guide_code = crate::host::compile(
            GUIDE_SHADER,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
        )
        .map_err(|e| format!("the guide shader did not compile ({e})"))?;
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: the descriptions point at live parameters, ranges, sampler
        // and code; the blob's bytes are used before it is dropped.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)
                .map_err(|e| format!("its root signature was refused ({e})"))?;
            let blob = blob.ok_or("no root signature blob")?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer().cast::<u8>(),
                blob.GetBufferSize(),
            );
            let root: ID3D12RootSignature = device
                .CreateRootSignature(0, bytes)
                .map_err(|e| format!("its root signature was not made ({e})"))?;
            let pipeline: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })
                .map_err(|e| format!("its pipeline was not made ({e})"))?;
            let guide_pipeline: ID3D12PipelineState = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: guide_code.as_ptr().cast(),
                        BytecodeLength: guide_code.len(),
                    },
                    ..Default::default()
                })
                .map_err(|e| format!("the guide pipeline was not made ({e})"))?;
            let views: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: VIEWS_PER_FRAME * VIEW_RING,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(|e| format!("its descriptor heap was not made ({e})"))?;
            Ok(Pass {
                device: device.clone(),
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                root,
                pipeline,
                guide_pipeline,
                views,
                written: Arc::new(Mutex::new(vec![None; (VIEWS_PER_FRAME * VIEW_RING) as usize])),
            })
        }
    }

    fn forget_views(&self) {
        held(&self.written).fill(None);
    }

    /// Records one dispatch over `groups_of` pixels into `list`: `read` as
    /// t0 to t2 (none: a null view), `target` as u0, with `constants`.
    /// Descriptors from `slot` on are written: no list still to run may
    /// use them.
    ///
    /// # Safety
    /// An open list of ours; the resources live and in the states the
    /// views ask for until the list has run.
    unsafe fn dispatch(
        &self,
        list: &ID3D12GraphicsCommandList,
        slot: u32,
        read: [Option<(&ID3D12Resource, DXGI_FORMAT)>; 4],
        target: (&ID3D12Resource, DXGI_FORMAT),
        second_target: Option<(&ID3D12Resource, DXGI_FORMAT)>,
        constants: &Constants,
        groups_of: [u32; 2],
    ) {
        let cpu = |at: u32| D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: self.cpu + ((slot + at) * self.step) as usize,
        };
        let srv = |format: DXGI_FORMAT| D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        };
        // SAFETY: the caller's.
        unsafe {
            let mut written = held(&self.written);
            for (at, view) in read.iter().enumerate() {
                let index = slot as usize + at;
                let key = (view.map_or(0, |(resource, _)| resource.as_raw() as usize),
                    view.map_or(PROXY_FORMAT.0, |(_, format)| format.0));
                // t0 is the title's rotating picture. t1 and t2 are our
                // persistent textures or null. The caller only reuses a slot
                // after its fence has completed.
                if constants.mode != 2 && at != 0 && written[index] == Some(key) {
                    continue;
                }
                let at = cpu(at as u32);
                match view {
                    Some((resource, format)) => {
                        self.device
                            .CreateShaderResourceView(*resource, Some(&srv(*format)), at)
                    }
                    None => self.device.CreateShaderResourceView(
                        None::<&ID3D12Resource>,
                        Some(&srv(PROXY_FORMAT)),
                        at,
                    ),
                }
                crate::shows::wrote(
                    at,
                    view.map(|(r, _)| r),
                    "as a view of neural rendering's passes",
                );
                if index != slot as usize {
                    written[index] = Some(key);
                }
            }
            let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: target.1,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_UAV {
                        MipSlice: 0,
                        PlaneSlice: 0,
                    },
                },
            };
            let index = (slot + 4) as usize;
            let key = (target.0.as_raw() as usize, target.1.0);
            if written[index] != Some(key) {
                self.device.CreateUnorderedAccessView(
                    target.0,
                    None::<&ID3D12Resource>,
                    Some(&uav),
                    cpu(4),
                );
                crate::shows::wrote(
                    cpu(4),
                    Some(target.0),
                    "as the target of neural rendering's passes",
                );
                written[index] = Some(key);
            }
            let second = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: second_target.map_or(DXGI_FORMAT_R16G16_FLOAT, |(_, f)| f),
                ..uav
            };
            let index = (slot + 5) as usize;
            let key = (second_target.map_or(0, |(r, _)| r.as_raw() as usize), second.Format.0);
            if written[index] != Some(key) {
                self.device.CreateUnorderedAccessView(
                    second_target.map(|(r, _)| r),
                    None::<&ID3D12Resource>,
                    Some(&second),
                    cpu(5),
                );
                written[index] = Some(key);
            }
            drop(written);
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(if constants.mode == 2 { &self.guide_pipeline } else { &self.pipeline });
            list.SetComputeRoot32BitConstants(0, CONSTANT_WORDS, (&raw const *constants).cast(), 0);
            list.SetComputeRootDescriptorTable(
                1,
                D3D12_GPU_DESCRIPTOR_HANDLE {
                    ptr: self.gpu + u64::from(slot * self.step),
                },
            );
            list.Dispatch(groups_of[0].div_ceil(8), groups_of[1].div_ceil(8), 1);
        }
    }
}

/// A title texture a list of ours reads, held until that list
/// has run (the title may let go of it before then), and let go of then
/// the way the host lets go of what its lists name ([`crate::host::retire`]).
struct Held(Option<ID3D12Resource>);

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(texture) = self.0.take() {
            crate::host::retire(texture);
        }
    }
}

/// A list of ours and its allocator, and our fence's value behind its last run.
struct OwnList {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    sent: u64,
}

/// Everything neural rendering has on the host, under one lock.
struct State {
    last_tuning: Option<Tuning>,
    pending_tuning: Option<(Tuning, Instant)>,
    /// Keep local controls while using the default model after a refusal.
    fallback_for: Option<Tuning>,
    fence: ID3D12Fence,
    /// The value last signalled behind a list of ours.
    sent: u64,
    lists: Vec<OwnList>,
    /// What the textures and the feature are made for.
    made_for: Option<Made>,
    /// Our passes, made at the first frame.
    pass: Option<Pass>,
    textures: Option<Textures>,
    native_guides: Option<Arc<NativeGuides>>,
    scaled_guides: Option<Arc<ScaledGuides>>,
    native_temporal: bool,
    native_temporal_streak: u8,
    spatial_fallback: bool,
    last_external_serial: u64,
    session: Option<Arc<runtime::Backend>>,
    feature: Option<Feature>,
    /// Things lists of ours name, each until our fence passes its value.
    retiring: Vec<(u64, Box<dyn Any + Send>)>,
    /// The dispatch whose inputs were last evaluated with.
    last_serial: u64,
    epoch: u64,
    resolution: Resolution,
    effective_scale: f32,
    rejected_supersample: Option<([u32; 2], [u32; 2])>,
    timer: Option<timing::Timer>,
    /// The last present was not evaluated: the model's history is not of
    /// the frame before this one.
    gap: bool,
    failures: u32,
    /// A driver may reject a title resource even when its format matches.
    direct_refused: bool,
}

// SAFETY: host objects that are free-threaded, used by whoever holds the lock.
unsafe impl Send for State {}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn reap_completed<T>(finished: u64, retiring: &mut Vec<(u64, T)>) -> Option<u64> {
    // D3D12 reports device removal as UINT64_MAX. No work can be inferred
    // complete, including timestamp readbacks and command allocator reuse.
    if finished == u64::MAX {
        return None;
    }
    retiring.retain(|(value, _)| *value > finished);
    Some(finished)
}

impl State {
    fn new(host: &Host) -> Option<State> {
        // SAFETY: plain object creation.
        let fence = unsafe {
            host.device
                .CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE)
        }
        .ok()?;
        Some(State {
            last_tuning: None,
            pending_tuning: None,
            fallback_for: None,
            fence,
            sent: 0,
            lists: Vec::new(),
            made_for: None,
            pass: None,
            textures: None,
            native_guides: None,
            scaled_guides: None,
            native_temporal: false,
            native_temporal_streak: 0,
            spatial_fallback: false,
            last_external_serial: 0,
            session: None,
            feature: None,
            retiring: Vec::new(),
            last_serial: 0,
            epoch: epoch(),
            resolution: Resolution::new(scale()),
            effective_scale: 1.0,
            rejected_supersample: None,
            timer: timing::Timer::new(host),
            gap: true,
            failures: 0,
            direct_refused: false,
        })
    }

    /// Lets go of what lists that have finished named; our fence's value.
    fn reap(&mut self) -> u64 {
        // SAFETY: our fence.
        let finished = unsafe { self.fence.GetCompletedValue() };
        let Some(finished) = reap_completed(finished, &mut self.retiring) else {
            crate::host::fail(format_args!(
                "DLSS neural rendering: device removed while checking the submission fence"
            ));
        };
        if let Some(timer) = &mut self.timer {
            timer.reap(finished);
        }
        finished
    }

    /// Keeps `thing` until the list of ours run last has finished.
    fn retire(&mut self, thing: Box<dyn Any + Send>) {
        self.retiring.push((self.sent, thing));
    }

    /// The feature and the textures, kept until no list names them.
    fn retire_made(&mut self) {
        if let Some(pass) = &self.pass {
            // Resource addresses can be reused after a resize or scale edit.
            pass.forget_views();
        }
        if let Some(feature) = self.feature.take() {
            self.retire(Box::new(feature));
        }
        if let Some(textures) = self.textures.take() {
            self.retire(Box::new(textures));
        }
        if let Some(guides) = self.scaled_guides.take() {
            self.retire(Box::new(guides));
        }
        self.made_for = None;
        self.gap = true;
    }

    fn fallback_model(&mut self, requested: Tuning, reason: &str) -> bool {
        if self.fallback_for.is_some() || requested.same_model(Tuning::DEFAULT) {
            return false;
        }
        self.fallback_for = Some(requested);
        if let Some(feature) = self.feature.take() {
            self.retire(Box::new(feature));
        }
        self.failures = 0;
        self.gap = true;
        MODEL_FALLBACK.store(true, Relaxed);
        tracing::warn!(reason, "DLSS neural rendering: retrying with the default model and retaining local controls");
        true
    }

    fn reject_supersample(&mut self, size: [u32; 2], work: [u32; 2], why: &str) {
        tracing::warn!(?size, ?work, why, "Neural supersampling rejected; retrying at output resolution");
        self.rejected_supersample = Some((size, work));
        SUPER_REJECTED.store(true, Relaxed);
        self.retire_made();
        self.gap = true;
    }

    /// Records with `record` into a list of ours whose last run has
    /// finished (a new one if none has), runs it on the graphics queue
    /// behind everything sent to it so far and every compute flight in the
    /// air, as a send the compute queue's later work goes behind
    /// (`Host::run_own_over_picture`), and signals our fence behind it.
    /// False if there was no list or it did not run.
    fn run(&mut self, host: &Host, record: impl FnOnce(&ID3D12GraphicsCommandList)) -> bool {
        let finished = self.reap();
        let index = match self.lists.iter().position(|l| l.sent <= finished) {
            Some(i) => i,
            None => {
                // SAFETY: plain object creation.
                let made = unsafe {
                    (|| -> windows::core::Result<OwnList> {
                        let allocator: ID3D12CommandAllocator = host
                            .device
                            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                        let list: ID3D12GraphicsCommandList = host.device.CreateCommandList(
                            0,
                            D3D12_COMMAND_LIST_TYPE_DIRECT,
                            &allocator,
                            None,
                        )?;
                        list.Close()?;
                        Ok(OwnList {
                            allocator,
                            list,
                            sent: 0,
                        })
                    })()
                };
                match made {
                    Ok(list) => {
                        self.lists.push(list);
                        self.lists.len() - 1
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "DLSS neural rendering: no host list");
                        return false;
                    }
                }
            }
        };
        let own = &mut self.lists[index];
        // SAFETY: the list's last run has finished and `record` records into an open list.
        let recorded = unsafe {
            (|| -> windows::core::Result<()> {
                own.allocator.Reset()?;
                own.list.Reset(&own.allocator, None)?;
                record(&own.list);
                own.list.Close()
            })()
        };
        if let Err(error) = recorded {
            tracing::warn!(%error, "DLSS neural rendering: a list of ours did not record");
            return false;
        }
        // The queue may have accepted the list before signalling failed:
        // what it names cannot be let go without the fence.
        if let Err(error) = host.run_own_over_picture(&own.list, &self.fence, self.sent + 1) {
            crate::host::fail(format_args!(
                "DLSS neural rendering: a submitted list could not be tracked ({error})"
            ));
        }
        self.sent += 1;
        own.sent = self.sent;
        true
    }
}

/// A texture of ours for a picture of `width` by `height` in `format`.
fn texture(
    host: &Host,
    [width, height]: [u32; 2],
    format: DXGI_FORMAT,
    flags: D3D12_RESOURCE_FLAGS,
    state: D3D12_RESOURCE_STATES,
) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(width),
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Flags: flags,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture.
    unsafe {
        host.device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            state,
            None,
            &mut made,
        )
    }
    .map_err(|e| {
        format!(
            "a {width}x{height} texture of format {} could not be made ({e})",
            format.0
        )
    })?;
    made.inspect(|t| crate::hostmem::committed(crate::hostmem::Pool::FrameGen, &heap, t))
        .ok_or_else(|| "a texture was not made".to_owned())
}

/// A map of the core's for the feature, with what the model reads when the
/// feature is made: its size, its tuning, and no interface or mask inputs.
fn configure_creation(map: &Map, [width, height]: [u32; 2], tuning: &Tuning) {
    tracing::info!(requested_preset = tuning.preset, width, height, "DLSS neural rendering: network preset requested at creation; runtime may fall back");
    map.set_u32(c"DLSSNR.Enabled", 1);
    map.set_u32(c"DLSSNR.Width", width);
    map.set_u32(c"DLSSNR.Height", height);
    map.set_u32(c"CreationNodeMask", 1);
    map.set_u32(c"VisibilityNodeMask", 1);
    map.set_u32(c"DLSSNR.Hint.Render.Preset", tuning.preset);
    tuning.set(map);
    map.set_u32(c"DLSSNR.UICorrection", 1);
    for name in [
        c"DLSSNR.ControlMask",
        c"DLSSNR.UI",
        c"DLSSNR.UIAlpha",
        c"DLSSNR.Backbuffer",
    ] {
        map.set_resource(name, std::ptr::null_mut());
    }
    for name in [
        c"DLSSNR.UISubrectBaseX",
        c"DLSSNR.UISubrectBaseY",
        c"DLSSNR.UISubrectWidth",
        c"DLSSNR.UISubrectHeight",
        c"DLSSNR.UIAlphaSubrectBaseX",
        c"DLSSNR.UIAlphaSubrectBaseY",
        c"DLSSNR.UIAlphaSubrectWidth",
        c"DLSSNR.UIAlphaSubrectHeight",
        c"DLSSNR.BackbufferSubrectBaseX",
        c"DLSSNR.BackbufferSubrectBaseY",
        c"DLSSNR.BackbufferSubrectWidth",
        c"DLSSNR.BackbufferSubrectHeight",
    ] {
        map.set_u32(name, 0);
    }
}

/// What one evaluation is given.
struct Frame<'a> {
    textures: &'a Textures,
    color: &'a ID3D12Resource,
    inputs: &'a crate::dlssfg::NrInputs,
    size: [u32; 2],
    reset: bool,
}

/// What the model reads at an evaluation: the frame's resources, the part
/// of each it uses, and how its guides are encoded.
fn set_evaluation(map: &Map, frame: &Frame, tuning: &Tuning) {
    let Frame {
        textures,
        color,
        inputs,
        size,
        reset,
    } = frame;
    map.set_resource(c"DLSSNR.Color", color.as_raw());
    map.set_resource(c"DLSSNR.Depth", inputs.depth.as_raw());
    map.set_resource(c"DLSSNR.MVec", inputs.vectors.as_raw());
    map.set_resource(c"DLSSNR.Output", textures.model.as_raw());
    map.set_u32(c"DLSSNR.Enabled", 1);
    map.set_u32(c"DLSSNR.Width", size[0]);
    map.set_u32(c"DLSSNR.Height", size[1]);
    map.set_u32(c"DLSSNR.DepthInverted", u32::from(inputs.depth_inverted));
    map.set_u32(c"DLSSNR.Reset", u32::from(*reset));
    let extent = |texture: &ID3D12Resource| {
        // SAFETY: a live resource.
        let desc = unsafe { texture.GetDesc() };
        [desc.Width as u32, desc.Height]
    };
    let depth = guide_region(inputs.render, extent(&inputs.depth));
    let vectors = guide_region(inputs.vectors_size, extent(&inputs.vectors));
    for (base_x, base_y, width, height, region) in [
        (
            c"DLSSNR.ColorSubrectBaseX",
            c"DLSSNR.ColorSubrectBaseY",
            c"DLSSNR.ColorSubrectWidth",
            c"DLSSNR.ColorSubrectHeight",
            *size,
        ),
        (
            c"DLSSNR.OutputSubrectBaseX",
            c"DLSSNR.OutputSubrectBaseY",
            c"DLSSNR.OutputSubrectWidth",
            c"DLSSNR.OutputSubrectHeight",
            *size,
        ),
        (
            c"DLSSNR.DepthSubrectBaseX",
            c"DLSSNR.DepthSubrectBaseY",
            c"DLSSNR.DepthSubrectWidth",
            c"DLSSNR.DepthSubrectHeight",
            depth,
        ),
        (
            c"DLSSNR.MVecSubrectBaseX",
            c"DLSSNR.MVecSubrectBaseY",
            c"DLSSNR.MVecSubrectWidth",
            c"DLSSNR.MVecSubrectHeight",
            vectors,
        ),
    ] {
        map.set_u32(base_x, 0);
        map.set_u32(base_y, 0);
        map.set_u32(width, region[0]);
        map.set_u32(height, region[1]);
    }
    // The title's own encoding, as its upscaler is told it.
    map.set_f32(c"DLSSNR.MVecScaleX", scale_or_one(inputs.vectors_scale[0]));
    map.set_f32(c"DLSSNR.MVecScaleY", scale_or_one(inputs.vectors_scale[1]));
    tuning.set(map);
}

/// Lets go of everything once no list of ours is still to run; until then
/// it is kept, and asked again at the next present.
fn release(state: &mut Option<State>) {
    let Some(s) = state.as_mut() else { return };
    s.retire_made();
    if s.reap() >= s.sent {
        *state = None;
        tracing::info!("DLSS neural rendering: off; its feature and textures are released");
    }
}

/// Called under the presenter lock. All consumers submit their reads to
/// the graphics queue before the next resolve can overwrite this surface.
/// Each consumer retains the resource to its own fence, including when
/// the next present changes dimensions or disables NR.
pub(crate) fn present(
    host: &Host,
    shown: &HostTexture,
    size: [u32; 2],
    format: DXGI_FORMAT,
) -> Option<Arc<HostTexture>> {
    if !asked() || GIVEN_UP.get().is_some() || (!crate::dlss::on() && !crate::dlss::taau_active()) {
        if epoch() != 0 {
            suspend();
        }
        if NEEDS_CLEANUP.load(Relaxed) {
            let mut state = held(&STATE);
            release(&mut state);
            if state.is_none() {
                crate::dlssfg::release_nr_inputs();
                NEEDS_CLEANUP.store(false, Relaxed);
            }
        }
        return None;
    }
    if epoch() == 0 {
        if let Err(reason) = runtime::check(host) {
            give_up(reason.to_owned());
            return None;
        }
        static NEXT: AtomicU64 = AtomicU64::new(PENDING + 1);
        EPOCH
            .compare_exchange(PENDING, NEXT.fetch_add(1, Relaxed), Relaxed, Relaxed)
            .ok()?;
    }
    let _zone = gbtheflash_tracy::zone!("neural rendering: present");
    let mut guard = held(&STATE);
    let mut enhanced = None;
    let start = Instant::now();
    evaluate(host, shown, size, format, &mut guard, &mut enhanced);
    NEEDS_CLEANUP.store(true, Relaxed);
    let applied = if enhanced.is_some() {
        guard.as_ref().map_or(0, |s| s.effective_scale.to_bits())
    } else {
        0
    };
    ACTIVE_SCALE.store(applied, Relaxed);
    if enhanced.is_none() {
        ACTIVE_NATIVE_TEMPORAL.store(false, Relaxed);
    }
    if !asked() {
        enhanced = None;
        ACTIVE_SCALE.store(0, Relaxed);
    }
    if let Some(s) = guard.as_ref() {
        let count = EVALUATED.load(Relaxed);
        if enhanced.is_some() && (count == 1 || count.is_multiple_of(300)) {
            static LAST_REPORT: Mutex<Option<Instant>> = Mutex::new(None);
            let mut last = held(&LAST_REPORT);
            let now = Instant::now();
            if last.is_none_or(|t| now.duration_since(t).as_secs() >= 10) {
                *last = Some(now);
                tracing::info!(
                    serial = s.last_serial,
                    evaluated = count,
                    no_guides = NO_INPUTS.load(Relaxed),
                    unsupported = NOT_THIS_PICTURE.load(Relaxed),
                    busy = BUSY.load(Relaxed),
                    failures = FAILED.load(Relaxed),
                    cpu_submit_us = start.elapsed().as_micros() as u64,
                    "DLSS neural rendering: local submission statistics"
                );
            }
        }
    }
    enhanced
}

fn evaluate(
    host: &Host,
    shown: &HostTexture,
    size: [u32; 2],
    format: DXGI_FORMAT,
    guard: &mut Option<State>,
    enhanced: &mut Option<Arc<HostTexture>>,
) {
    let current = epoch();
    if current == 0 {
        return;
    }
    let native = crate::dlss::taau_active();
    let inputs = if native { None } else { crate::dlssfg::peek_for_nr(current) };
    if guard.is_none() {
        *guard = State::new(host);
    }
    let Some(s) = guard.as_mut() else {
        give_up("no fence could be made".to_owned());
        return;
    };
    s.reap();
    if s.epoch != current {
        s.epoch = current;
        s.gap = true;
    }
    let applied = s.resolution.update(scale(), Instant::now());
    let requested_work = work_size(size, applied);
    let supersampled = requested_work[0] > size[0] || requested_work[1] > size[1];
    if s.rejected_supersample != Some((size, requested_work)) {
        s.rejected_supersample = None;
        SUPER_REJECTED.store(false, Relaxed);
    }
    if supersampled && requested_work.iter().any(|&v| v > 16384) {
        if s.rejected_supersample.is_none() {
            s.reject_supersample(size, requested_work, "D3D12 texture dimension limit");
        }
    }
    let fallback = s.rejected_supersample == Some((size, requested_work));
    let work = if fallback { size } else { requested_work };
    s.effective_scale = if fallback { 1.0 } else { applied };
    // Check before allocating even the neutral guide textures.
    if supersampled && !fallback && s.made_for.is_none_or(|m| m.size != size || m.work != work)
        && !budget::permits(host.video_memory(), size, work, neural_priority()) {
        s.reject_supersample(size, requested_work, "orçamento de VRAM insuficiente ou desconhecido");
        return;
    }
    let tuning = stable_tuning(Tuning::current(), s.last_tuning, &mut s.pending_tuning, Instant::now());
    if s.fallback_for.is_some_and(|previous| !previous.same_model(tuning)) {
        s.fallback_for = None;
        MODEL_FALLBACK.store(false, Relaxed);
        if let Some(feature) = s.feature.take() {
            s.retire(Box::new(feature));
        }
        s.gap = true;
    }
    let model_tuning = if s.fallback_for.is_some() { Tuning::DEFAULT } else { tuning };
    let mut distance_inputs = None;
    let mut resampled = None;
    let inputs = if native {
        // Real guides are only used when their pixel grid matches the
        // neural model. A different grid needs an explicit guide resample.
        let mut candidate = if native_temporal_wanted() || native_depth_wanted() {
            crate::dlssfg::peek_for_nr(current)
        } else { None };
        let candidate_scaled = if native_temporal_wanted() {
            candidate.as_ref()
                .filter(|i| i.render != work || i.vectors_size != work)
                .and_then(|i| scaled_guides(host, s, work, i))
        } else { None };
        let temporal_candidate = native_temporal_wanted()
            && candidate.as_ref().is_some_and(|i| {
                (i.render == work && i.vectors_size == work) || candidate_scaled.is_some()
            });
        // Require a short uninterrupted run before switching from the spatial
        // pass. An intermittent guide must not toggle the model every frame.
        s.native_temporal_streak = if temporal_candidate {
            s.native_temporal_streak.saturating_add(1)
        } else {
            0
        };
        let captured = if temporal_candidate && (s.native_temporal || s.native_temporal_streak >= 8) {
            candidate.take()
        } else { None };
        if captured.is_some() { resampled = candidate_scaled; }
        if tuning.distance > 0.0 { distance_inputs = candidate; }
        let temporal = captured.is_some();
        if temporal != s.native_temporal {
            s.native_temporal = temporal;
            s.gap = true;
        }
        if let Some(inputs) = captured {
            if let Some(old) = s.native_guides.take() {
                s.retire(Box::new(old));
            }
            Some(inputs)
        } else {
        let Some(guides) = spatial_inputs(host, s, work) else {
            NO_INPUTS.fetch_add(1, Relaxed);
            s.gap = true;
            return;
        };
        // No external dispatch exists for native TAAU. Reset the model each
        // frame so neutral guides cannot accumulate false motion history.
        Some(guides)
        }
    } else {
        s.native_temporal = false;
        s.native_temporal_streak = 0;
        let mut external = inputs.filter(|i| fresh_dispatch(i.serial, s.last_external_serial));
        // Map the title's guides to the neural grid when the sizes differ.
        // If the formats cannot be read safely, retain the spatial fallback.
        if let Some(source) = external.as_ref().filter(|i| i.render != work || i.vectors_size != work) {
            resampled = scaled_guides(host, s, work, source);
            if resampled.is_none() {
                s.last_external_serial = source.serial;
                if tuning.distance > 0.0 { distance_inputs = external.take(); }
                else { external = None; }
            }
        }
        let spatial = external.is_none();
        if spatial != s.spatial_fallback { s.gap = true; }
        s.spatial_fallback = spatial;
        if let Some(input) = external {
            s.last_external_serial = input.serial;
            if let Some(old) = s.native_guides.take() { s.retire(Box::new(old)); }
            Some(input)
        } else {
            spatial_inputs(host, s, work)
        }
    };
    let aside = |s: &mut State, counter: &AtomicU64| {
        counter.fetch_add(1, Relaxed);
        s.gap = true;
    };
    let Some(inputs) = inputs.filter(|i| fresh_dispatch(i.serial, s.last_serial)) else {
        return aside(s, &NO_INPUTS);
    };
    s.last_serial = inputs.serial;
    // SAFETY: a live resource.
    let desc = unsafe { shown.texture.GetDesc() };
    let hdr = crate::hdr::hdr_active();
    let kind = picture(desc.Format, hdr).filter(|p| valid_surface(&desc, size, format, *p));
    let Some(kind) = kind.filter(|p| {
        s.made_for.is_some_and(|m| m.picture == *p)
            || (usable(&host.device, p.view, false, false)
                && usable(&host.device, p.store, true, false)
                && usable(&host.device, PROXY_FORMAT, true, true))
    }) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                format = desc.Format.0,
                hdr,
                mips = desc.MipLevels,
                samples = desc.SampleDesc.Count,
                "DLSS neural rendering: not applied to a picture of this kind (not one plain 8- or 10-bit \
                 image, or HDR other than HDR10); such frames are shown as they are (said once; counted)"
            );
        }
        return aside(s, &NOT_THIS_PICTURE);
    };
    if s.pass.is_none() {
        match Pass::new(&host.device) {
            Ok(pass) => s.pass = Some(pass),
            Err(why) => return give_up(why),
        }
    }
    if s.last_tuning != Some(tuning) {
        if s.last_tuning.is_some_and(|old| old.preset != tuning.preset)
            && let Some(feature) = s.feature.take()
        {
            s.retire(Box::new(feature));
        }
        // Resolve-only controls do not change the model's inputs. Keep its
        // history intact when adjusting those controls in the menu.
        if s.last_tuning.is_none_or(|old| !old.same_model(tuning)) {
            s.gap = true;
        }
        s.last_tuning = Some(tuning);
    }
    let made = Made {
        size,
        work,
        picture: kind,
    };
    if s.made_for != Some(made) {
        // Another picture or working size: the feature and the textures
        // are made again.
        s.retire_made();
        s.reap();
        let priority = neural_priority();
        let fits = budget::permits(host.video_memory(), size, work, priority);
        if !fits && supersampled && !fallback {
            s.reject_supersample(size, requested_work, "orçamento de VRAM insuficiente ou desconhecido");
            return;
        }
        let ready = {
            let mut retry = MEMORY_RETRY.lock().unwrap_or_else(|e| e.into_inner());
            if priority && fits {
                // An explicit live priority change should retry immediately.
                // Keep the stability delay for automatic budget recovery.
                retry.paused = false;
                retry.ready_since = None;
                true
            } else {
                retry.ready(Instant::now(), fits)
            }
        };
        if !ready {
            if !MEMORY_PAUSED.swap(true, Relaxed) {
                tracing::warn!("DLSS neural rendering: paused for GPU memory pressure");
            }
            s.gap = true;
            return;
        }
        if MEMORY_PAUSED.swap(false, Relaxed) {
            tracing::info!("DLSS neural rendering: retrying after stable GPU memory headroom");
        }
        let uav = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        let textures = (|| {
            Ok::<_, String>(Textures {
                proxy: None,
                model: texture(host, work, PROXY_FORMAT, uav, OUTPUT_REST)?,
                resolved: Arc::new(HostTexture::own(
                    texture(host, size, kind.store, uav, D3D12_RESOURCE_STATE_COMMON)?,
                    D3D12_RESOURCE_STATE_COMMON.0 as u32,
                )),
            })
        })();
        match textures {
            Ok(textures) => {
                s.textures = Some(textures);
                s.made_for = Some(made);
            }
            Err(why) if supersampled && !fallback => {
                s.reject_supersample(size, requested_work, &why);
                return;
            }
            Err(why) => return give_up(why),
        }
    }
    if s.feature.is_none() {
        // Made on a list of its own: it is evaluated only once that list
        // has run, so this frame is shown as it is.
        if s.session.is_none() {
            match runtime::Backend::open(host) {
                Ok(session) => s.session = Some(Arc::new(session)),
                Err(why) => return give_up(why),
            }
        }
        let mut inner = match runtime::Feature::prepare(s.session.as_ref().unwrap(), |map| {
            configure_creation(map, work, &model_tuning)
        }) {
            Ok(feature) => feature,
            Err(why) => return give_up(why.into()),
        };
        host.log_video_memory("right before the DLSS neural rendering feature is made");
        let mut result = 0;
        let ran = s.run(host, |list| result = inner.create(list));
        host.log_video_memory("right after the DLSS neural rendering feature is made");
        // (Dropped behind the list that may name it: the map and, if one
        // was made, the feature.)
        let feature = Feature {
            inner: Arc::new(inner),
            made_at: s.sent,
            fresh: true,
        };
        if !ran || !succeeded(result) || !feature.inner.created() {
            s.retire(Box::new(feature));
            if supersampled && !fallback {
                s.reject_supersample(size, requested_work, &feature_creation_error(result));
                return;
            }
            if ran && result != runtime::OUT_OF_DATE
                && s.fallback_model(tuning, "feature creation refused")
            {
                return;
            }
            return give_up(if result == runtime::OUT_OF_DATE {
                runtime::UPDATE.into()
            } else if ran {
                feature_creation_error(result)
            } else {
                "the list that makes the feature did not run".to_owned()
            });
        }
        FEATURES.fetch_add(1, Relaxed);
        tracing::info!(
            picture = format_args!("{}x{} format {}", size[0], size[1], format.0),
            model = format_args!("{}x{}", work[0], work[1]),
            hdr10 = kind.hdr,
            ?tuning,
            "DLSS neural rendering: feature made (experimental; evaluated from the next frame with depth and motion \
             vectors on)"
        );
        s.feature = Some(feature);
        s.gap = true;
        return;
    }
    let finished = s.reap();
    let next = s.sent + 1;
    if !slot_available(next, finished) {
        // This frame's views take the slot of the list sent `VIEW_RING`
        // lists before it, which has not run yet.
        return aside(s, &BUSY);
    }
    let direct = !s.direct_refused && direct_color(kind, desc.Format, work, size);
    if !direct && let Some(textures) = s.textures.as_mut() && textures.proxy.is_none() {
        // A driver refusal of direct input also arrives here on the next
        // frame. Allocate the fallback only when it is actually needed.
        match texture(host, work, PROXY_FORMAT, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, PROXY_REST) {
            Ok(proxy) => textures.proxy = Some(proxy),
            Err(why) => return give_up(why),
        }
    }
    let (Some(feature), Some(textures)) = (s.feature.as_ref(), s.textures.as_ref()) else {
        return;
    };
    if feature.made_at > finished {
        // The list that makes the feature has not run yet.
        s.gap = true;
        return;
    }
    // (Shares of our own: the list names them, and `s` runs it.)
    let textures = Textures {
        proxy: textures.proxy.clone(),
        model: textures.model.clone(),
        resolved: textures.resolved.clone(),
    };
    let Some(pass) = s.pass.clone() else {
        return;
    };
    let inner = feature.inner.clone();
    let model_inputs = resampled.as_ref().map(|(guides, _)| crate::dlssfg::NrInputs {
        depth: guides.depth.clone(),
        vectors: guides.vectors.clone(),
        render: work,
        vectors_size: work,
        vectors_scale: remap_vector_scale(inputs.vectors_scale, inputs.vectors_size, work),
        reset: inputs.reset,
        depth_inverted: inputs.depth_inverted,
        planes: inputs.planes,
        serial: inputs.serial,
        hold: Box::new(()),
    });
    let frame = Frame {
        textures: &textures,
        color: if direct { &shown.texture } else { textures.proxy.as_ref().expect("converted input has a proxy") },
        inputs: model_inputs.as_ref().unwrap_or(&inputs),
        size: work,
        reset: inputs.reset || feature.fresh || s.gap,
    };
    // The copied depth rests in NON_PIXEL_SHADER_RESOURCE. Use it only when
    // its format, dimensions and projection planes are known.
    let depth_inputs = distance_inputs.as_ref().unwrap_or(&inputs);
    let depth_info = depth_inputs.planes.and_then(|planes| {
        let near = planes[0].min(planes[1]);
        let far = planes[0].max(planes[1]);
        if tuning.distance <= 0.0 || !near.is_finite() || !far.is_finite() || near <= 0.0 || far <= near {
            return None;
        }
        let desc = unsafe { depth_inputs.depth.GetDesc() };
        if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1
            || desc.SampleDesc.Count != 1 || depth_inputs.render.contains(&0)
            || u64::from(depth_inputs.render[0]) > desc.Width || depth_inputs.render[1] > desc.Height
        { return None; }
        use windows::Win32::Graphics::Dxgi::Common::*;
        let format = match desc.Format {
            DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => DXGI_FORMAT_R32_FLOAT,
            DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM => DXGI_FORMAT_R16_UNORM,
            DXGI_FORMAT_R24G8_TYPELESS => DXGI_FORMAT_R24_UNORM_X8_TYPELESS,
            DXGI_FORMAT_R32G8X24_TYPELESS => DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS,
            _ => return None,
        };
        Some((format, near, near / far))
    });
    let depth_view = depth_info.map(|(format, _, _)| (&depth_inputs.depth, format));
    let constants = Constants {
        mode: 0,
        hdr: u32::from(kind.hdr),
        src_srgb: u32::from(kind.srgb_view),
        same_size: u32::from(work == size),
        src: size,
        work,
        white: crate::hdr::paper_white(),
        max_ratio: MAX_RATIO,
        direct_sdr: u32::from(direct_sdr(kind, work, size)),
        gain: tuning.intensity,
        keep_luma: tuning.keep_luma,
        keep_color: tuning.keep_color,
        depth_near: depth_info.map_or(0.0, |(_, near, _)| near),
        depth_ratio: depth_info.map_or(0.0, |(_, _, ratio)| ratio),
        distance: if depth_info.is_some() { tuning.distance } else { 0.0 },
        depth_inverted: u32::from(depth_inputs.depth_inverted),
        depth_size: depth_inputs.render,
        detail: tuning.detail, edge_protection: tuning.edge_protection,
        shadow_protection: tuning.shadow_protection, fade_start: tuning.fade_start,
        // Structure above two progressively adds luminance protection.
        structure_stability: neural_structure_stability(tuning.local_structure),
        tone_extra: 0.0,
        // Spatial inputs have no motion history. Bound unusually large changes
        // in the resolve so independent evaluations cannot flash as strongly.
        reserved: [f32::from(u8::from(inputs.planes.is_none())), 0.0],
    };
    // Each frame's descriptors in a slot of the ring of its own.
    let slot = (next % u64::from(VIEW_RING)) as u32 * VIEWS_PER_FRAME;
    let (proxy, model, resolved) = (textures.proxy.as_ref(), &textures.model, &textures.resolved.texture);
    let picture_view = Some((&shown.texture, kind.view));
    let mut result = None;
    let mut timer = s.timer.take();
    let sample = timer.as_mut().is_some_and(|t| t.sample_due());
    let ran = s.run(host, |list| {
        if sample && let Some(t) = &timer {
            t.mark(list, 0);
        }
        let (read, unread) =
            crate::barriers::bracket(shown, crate::barriers::ACCESS_SHADER_RESOURCE);
        // SAFETY: an open list of ours; the title's picture, bracketed to
        // where a shader reads it; our textures, at rest before and after.
        unsafe {
            crate::barriers::record_textures(list, &read);
            if let Some((guides, formats)) = &resampled {
                list.ResourceBarrier(&[
                    transition(&guides.depth, PROXY_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
                    transition(&guides.vectors, PROXY_REST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS),
                ]);
                pass.dispatch(
                    list,
                    slot + 12,
                    [Some((&inputs.depth, formats[0])), Some((&inputs.vectors, formats[1])), None, None],
                    (&guides.depth, DXGI_FORMAT_R32_FLOAT),
                    Some((&guides.vectors, DXGI_FORMAT_R16G16_FLOAT)),
                    &Constants {
                        mode: 2,
                        src: inputs.render,
                        work,
                        depth_size: inputs.vectors_size,
                        depth_inverted: u32::from(inputs.depth_inverted),
                        ..Default::default()
                    },
                    work,
                );
                list.ResourceBarrier(&[
                    transition(&guides.depth, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, PROXY_REST),
                    transition(&guides.vectors, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, PROXY_REST),
                ]);
            }
            // The bracket keeps the title's RGBA8 picture readable for NGX
            // and the resolve. For all other formats the proxy remains needed.
            if !direct {
                let proxy = proxy.expect("converted input has a proxy");
                list.ResourceBarrier(&[transition(
                    proxy,
                    PROXY_REST,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                )]);
                pass.dispatch(
                    list,
                    slot,
                    [picture_view, None, None, None],
                    (proxy, PROXY_FORMAT),
                    None,
                    &constants,
                    work,
                );
                list.ResourceBarrier(&[transition(
                    proxy,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                    PROXY_REST,
                )]);
            }
        }
        if sample && let Some(t) = &timer {
            t.mark(list, 1);
        }
        let evaluated = inner.evaluate(list, |map| set_evaluation(map, &frame, &model_tuning));
        if sample && let Some(t) = &timer {
            t.mark(list, 2);
        }
        result = Some(evaluated);
        let ok = succeeded(evaluated);
        // SAFETY: as above. NGX's evaluation set state of its own on the
        // list: the dispatch sets everything it uses again.
        unsafe {
            if ok {
                let read_back = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
                list.ResourceBarrier(&[
                    transition(model, OUTPUT_REST, read_back),
                    transition(resolved, D3D12_RESOURCE_STATE_COMMON, OUTPUT_REST),
                ]);
                pass.dispatch(
                    list,
                    slot + 6,
                    [
                        picture_view,
                        proxy.map(|p| (p, PROXY_FORMAT)),
                        Some((model, PROXY_FORMAT)),
                        depth_view,
                    ],
                    (resolved, kind.store),
                    None,
                    &Constants {
                        mode: 1,
                        ..constants
                    },
                    size,
                );
                list.ResourceBarrier(&[
                    transition(model, read_back, OUTPUT_REST),
                    transition(resolved, OUTPUT_REST, D3D12_RESOURCE_STATE_COMMON),
                ]);
            }
            crate::barriers::record_textures(list, &unread);
        }
        if sample && let Some(t) = &timer {
            t.mark(list, 3);
        }
    });
    if ran
        && sample
        && let Some(t) = &mut timer
    {
        t.submitted(s.sent, timing::Sample {
            serial: inputs.serial,
            output: size,
            model: work,
            evaluated: result.is_some_and(succeeded),
        });
    }
    s.timer = timer;
    match result {
        Some(code) if ran && succeeded(code) => {
            *enhanced = Some(textures.resolved.clone());
            ACTIVE_NATIVE_TEMPORAL.store(native && s.native_temporal, Relaxed);
            ACTIVE_DEPTH.store(depth_info.is_some(), Relaxed);
            ACTIVE_SPATIAL.store(inputs.planes.is_none(), Relaxed);
            EVALUATED.fetch_add(1, Relaxed);
            s.failures = 0;
            s.gap = false;
            if let Some(feature) = s.feature.as_mut() {
                feature.fresh = false;
            }
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::info!(
                    picture = format_args!("{}x{} format {}", size[0], size[1], format.0),
                    depth = ?frame_region(&frame, false),
                    motion_vectors = ?frame_region(&frame, true),
                    "DLSS neural rendering: the first frame was evaluated"
                );
            }
        }
        Some(code) if direct && ran && code != runtime::OUT_OF_DATE => {
            FAILED.fetch_add(1, Relaxed);
            // Retry with our owned proxy on the next frame. Never keep
            // submitting a resource the runtime has already rejected.
            s.direct_refused = true;
            s.gap = true;
            tracing::warn!(result = format_args!("{code:#x}"), "DLSS neural rendering: direct color refused; using proxy");
        }
        refused => {
            FAILED.fetch_add(1, Relaxed);
            s.failures += 1;
            s.gap = true;
            if let Some(code) = refused.filter(|_| s.failures == 1) {
                tracing::warn!(
                    result = format_args!("{code:#x}"),
                    "DLSS neural rendering: NGX refused an evaluation; the frame is shown as it is"
                );
            }
            if refused == Some(runtime::OUT_OF_DATE) {
                give_up(runtime::UPDATE.into());
            } else if s.failures >= GIVE_UP_AFTER {
                // Keep the submitted inputs alive through the fence below,
                // including when the next frame uses the fallback model.
                if !(refused.is_some() && s.fallback_model(tuning, "evaluation refused")) {
                    give_up(match refused {
                        Some(code) => {
                            format!("NGX refused {GIVE_UP_AFTER} evaluations in a row (last {code:#x})")
                        }
                        None => format!("{GIVE_UP_AFTER} lists in a row did not run"),
                    });
                }
            }
        }
    }
    // Until that list has run: the frame's guides, our textures, and the
    // unmodified title picture it reads.
    s.retire(Box::new((
        inputs.hold,
        distance_inputs,
        resampled,
        inputs.depth,
        inputs.vectors,
        textures,
        Held(Some(shown.texture.clone())),
    )));
}

/// Owned guide textures on the same grid as the neural color.
struct ScaledGuides {
    size: [u32; 2],
    depth: ID3D12Resource,
    vectors: ID3D12Resource,
}

// D3D12 resources are free-threaded. Their use is serialized by State.
unsafe impl Send for ScaledGuides {}
unsafe impl Sync for ScaledGuides {}

fn remap_vector_scale(scale: [f32; 2], from: [u32; 2], to: [u32; 2]) -> [f32; 2] {
    std::array::from_fn(|i| scale_or_one(scale[i]) * to[i] as f32 / from[i].max(1) as f32)
}

fn guide_format(desc: &D3D12_RESOURCE_DESC, size: [u32; 2], depth: bool) -> Option<DXGI_FORMAT> {
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || desc.DepthOrArraySize != 1 || desc.SampleDesc.Count != 1
        || desc.Flags.0 & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE.0 != 0
        || size.contains(&0) || u64::from(size[0]) > desc.Width || size[1] > desc.Height
    {
        return None;
    }
    use windows::Win32::Graphics::Dxgi::Common::*;
    match (depth, desc.Format) {
        (true, DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT) => Some(DXGI_FORMAT_R32_FLOAT),
        (true, DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM) => Some(DXGI_FORMAT_R16_UNORM),
        (true, DXGI_FORMAT_R24G8_TYPELESS) => Some(DXGI_FORMAT_R24_UNORM_X8_TYPELESS),
        (true, DXGI_FORMAT_R32G8X24_TYPELESS) => Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS),
        (false, DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R32G32_FLOAT
            | DXGI_FORMAT_R16G16_SNORM | DXGI_FORMAT_R16G16_UNORM) => Some(desc.Format),
        _ => None,
    }
}

fn scaled_guides(
    host: &Host, state: &mut State, size: [u32; 2], source: &crate::dlssfg::NrInputs,
) -> Option<(Arc<ScaledGuides>, [DXGI_FORMAT; 2])> {
    // SAFETY: both resources are retained by the input's hold.
    let (depth_desc, vector_desc) = unsafe { (source.depth.GetDesc(), source.vectors.GetDesc()) };
    let formats = [
        guide_format(&depth_desc, source.render, true)?,
        guide_format(&vector_desc, source.vectors_size, false)?,
    ];
    if !formats.into_iter().all(|f| usable(&host.device, f, false, false)) {
        return None;
    }
    if state.scaled_guides.as_ref().is_none_or(|g| g.size != size) {
        if !usable(&host.device, DXGI_FORMAT_R32_FLOAT, true, false)
            || !usable(&host.device, DXGI_FORMAT_R16G16_FLOAT, true, false)
        {
            return None;
        }
        let flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        let depth = texture(host, size, DXGI_FORMAT_R32_FLOAT, flags, PROXY_REST).ok()?;
        let vectors = texture(host, size, DXGI_FORMAT_R16G16_FLOAT, flags, PROXY_REST).ok()?;
        if let Some(old) = state.scaled_guides.replace(Arc::new(ScaledGuides { size, depth, vectors })) {
            state.retire(Box::new(old));
        }
    }
    Some((state.scaled_guides.as_ref()?.clone(), formats))
}

/// The part of a frame's depth (or motion vector) texture it uses, for the log.
fn frame_region(frame: &Frame, vectors: bool) -> [u32; 2] {
    let (used, texture) = if vectors {
        (frame.inputs.vectors_size, &frame.inputs.vectors)
    } else {
        (frame.inputs.render, &frame.inputs.depth)
    };
    // SAFETY: a live resource.
    let desc = unsafe { texture.GetDesc() };
    guide_region(used, [desc.Width as u32, desc.Height])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_edits_settle_while_resolve_edits_apply_immediately() {
        let now = Instant::now();
        let base = Tuning::DEFAULT;
        let mut pending = None;
        let requested = Tuning { skin_structure: 8.0, distance: 100.0, ..base };
        let interim = stable_tuning(requested, Some(base), &mut pending, now);
        assert_eq!(interim.skin_structure, base.skin_structure);
        assert_eq!(interim.distance, 100.0);
        assert_eq!(stable_tuning(requested, Some(interim), &mut pending,
            now + Duration::from_millis(599)).skin_structure, base.skin_structure);
        assert_eq!(stable_tuning(requested, Some(interim), &mut pending,
            now + Duration::from_millis(600)), requested);
        assert!(pending.is_none());
    }

    #[test]
    fn local_gain_does_not_change_the_model_fallback_decision() {
        let base = Tuning::DEFAULT;
        assert!(Tuning { intensity: 6.0, ..base }.same_model(base));
        assert!(Tuning { intensity: 1000.0, ..base }.same_model(base));
        assert!(!Tuning { style: 1, ..base }.same_model(base));
        assert!(!Tuning { skin_structure: 8.0, ..base }.same_model(base));
    }

    #[test]
    fn neural_structure_stability_only_ramps_above_two_and_clamps_at_four() {
        assert_eq!(bounded_neural_structure(-1.0), 0.0);
        assert_eq!(bounded_neural_structure(4.0), 4.0);
        assert_eq!(bounded_neural_structure(5.0), 4.0);
        assert_eq!(neural_structure_stability(0.0), 0.0);
        assert_eq!(neural_structure_stability(2.0), 0.0);
        assert!((neural_structure_stability(3.0) - 0.5).abs() < f32::EPSILON);
        assert_eq!(neural_structure_stability(4.0), 1.0);
        assert_eq!(neural_structure_stability(5.0), 1.0);
    }

    #[test]
    fn direct_resolve_requires_native_unorm_sdr() {
        let size = [3840, 2160];
        for format in [28, 87] {
            let plain = picture(DXGI_FORMAT(format), false).unwrap();
            assert!(direct_sdr(plain, size, size));
            assert!(!direct_sdr(plain, [1920, 1080], size));
        }
        for (format, hdr) in [(29, false), (91, false), (24, false), (24, true)] {
            let picture = picture(DXGI_FORMAT(format), hdr).unwrap();
            assert!(!direct_sdr(picture, size, size));
        }
    }

    #[test]
    fn direct_color_requires_typed_rgba8_at_native_sdr_size() {
        let size = [3840, 2160];
        let rgba = picture(DXGI_FORMAT(28), false).unwrap();
        assert!(direct_color(rgba, DXGI_FORMAT(28), size, size));
        assert!(!direct_color(rgba, DXGI_FORMAT(27), size, size));
        assert!(!direct_color(rgba, DXGI_FORMAT(28), [2560, 1440], size));
        for format in [29, 87, 91] {
            let other = picture(DXGI_FORMAT(format), false).unwrap();
            assert!(!direct_color(other, DXGI_FORMAT(format), size, size));
        }
        let hdr = picture(DXGI_FORMAT(24), true).unwrap();
        assert!(!direct_color(hdr, DXGI_FORMAT(24), size, size));
    }

    #[test]
    fn repeated_presents_cannot_evaluate_the_same_guides() {
        assert!(!fresh_dispatch(0, 1));
        assert!(!fresh_dispatch(7, 7));
        assert!(fresh_dispatch(8, 7));
    }

    #[test]
    fn removed_device_never_retires_work_or_returns_a_reusable_fence() {
        let mut retiring = vec![(1, "feature"), (2, "textures")];
        assert_eq!(reap_completed(u64::MAX, &mut retiring), None);
        assert_eq!(retiring, [(1, "feature"), (2, "textures")]);
        assert_eq!(reap_completed(1, &mut retiring), Some(1));
        assert_eq!(retiring, [(2, "textures")]);
        assert_eq!(
            reap_completed(u64::MAX - 1, &mut retiring),
            Some(u64::MAX - 1)
        );
        assert!(retiring.is_empty());
    }

    #[test]
    fn descriptor_reuse_waits_for_the_actual_fence() {
        let n = u64::from(VIEW_RING);
        assert!(slot_available(n, 0));
        assert!(!slot_available(n + 1, 0));
        assert!(slot_available(n + 1, 1));
        assert!(!slot_available(2 * n + 1, n));
    }

    #[test]
    fn bad_surfaces_and_insufficient_budget_bypass_the_model() {
        let size = [1920, 1080];
        let kind = picture(PROXY_FORMAT, false).unwrap();
        let mut desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 1920,
            Height: 1080,
            MipLevels: 1,
            DepthOrArraySize: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Format: PROXY_FORMAT,
            ..Default::default()
        };
        assert!(valid_surface(&desc, size, PROXY_FORMAT, kind));
        assert!(!valid_surface(&desc, [1280, 720], PROXY_FORMAT, kind));
        assert!(!valid_surface(&desc, size, DXGI_FORMAT(24), kind));
        for height in [0, 1, 63] {
            let tiny = D3D12_RESOURCE_DESC { Height: height, ..desc };
            assert!(!valid_surface(&tiny, [1920, height], PROXY_FORMAT, kind));
        }
        desc.Flags = D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE;
        assert!(!valid_surface(&desc, size, PROXY_FORMAT, kind));
        assert!(!fits_budget(None, size, size));
        assert!(!fits_budget(Some([4, 8, 0, 0]), size, size));
        assert!(fits_budget(Some([1 << 30, 0, 0, 0]), size, size));
    }

    #[test]
    fn pictures_are_taken_in_8_or_10_bits_and_hdr10_in_10() {
        use windows::Win32::Graphics::Dxgi::Common::{
            DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
            DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
            DXGI_FORMAT_R10G10B10A2_TYPELESS, DXGI_FORMAT_R10G10B10A2_UNORM,
            DXGI_FORMAT_R16G16B16A16_FLOAT,
        };
        for format in [
            DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_FORMAT_R10G10B10A2_UNORM,
        ] {
            let kind = picture(format, false).expect("an SDR picture");
            assert_eq!(
                (kind.view, kind.store, kind.srgb_view, kind.hdr),
                (format, format, false, false)
            );
        }
        // An sRGB view decodes itself. Resolve to a plain UNORM texture.
        let kind = picture(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, false).unwrap();
        assert_eq!(
            (kind.view, kind.store, kind.srgb_view),
            (
                DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
                DXGI_FORMAT_R8G8B8A8_UNORM,
                true
            )
        );
        let kind = picture(DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, false).unwrap();
        assert_eq!(kind.store, DXGI_FORMAT_B8G8R8A8_UNORM);
        assert_eq!(
            picture(DXGI_FORMAT_R8G8B8A8_TYPELESS, false).unwrap().view,
            DXGI_FORMAT_R8G8B8A8_UNORM
        );
        // HDR10 is PQ in 10 bits; an 8-bit picture in an HDR10 swap chain
        // is not one the passes know how to read.
        let kind = picture(DXGI_FORMAT_R10G10B10A2_TYPELESS, true).expect("an HDR10 picture");
        assert_eq!((kind.view, kind.hdr), (DXGI_FORMAT_R10G10B10A2_UNORM, true));
        assert_eq!(picture(DXGI_FORMAT_R8G8B8A8_UNORM, true), None);
        assert_eq!(picture(DXGI_FORMAT_R16G16B16A16_FLOAT, false), None);
        assert_eq!(
            picture(DXGI_FORMAT_R16G16B16A16_FLOAT, true),
            None,
            "scRGB is shown as it is"
        );
    }

    #[test]
    fn the_working_size_is_even_and_never_tiny() {
        assert_eq!(work_size([3840, 2160], 1.0), [3840, 2160]);
        assert_eq!(work_size([3840, 2160], 0.75), [2880, 1620]);
        assert_eq!(work_size([3840, 2160], 0.5), [1920, 1080]);
        assert_eq!(work_size([2560, 1440], 0.75), [1920, 1080]);
        assert_eq!(work_size([1366, 768], 0.75), [1024, 576]);
        assert_eq!(
            work_size([1365, 767], 1.0),
            [1365, 767],
            "the whole size as it is"
        );
        assert_eq!(work_size([1365, 767], 0.5), [682, 384]);
        assert_eq!(
            work_size([100, 40], 0.5),
            [64, 40],
            "64 a side, or the picture's own if smaller"
        );
    }

    #[test]
    fn quarter_scale_keeps_even_dimensions_and_the_model_minimum() {
        assert_eq!(nearest_scale(0.25), 0.25);
        assert_eq!(nearest_scale(0.376), 0.38);
        assert_eq!(nearest_scale(2.0), 1.0);
        assert_eq!(nearest_scale(4.0), 1.0);
        assert_eq!(nearest_scale(9.0), 1.0);
        assert_eq!(nearest_scale(f32::NAN), 1.0);
        assert_eq!(work_size([2560, 1440], 1.25), [3200, 1800]);
        assert_eq!(work_size([2560, 1440], 2.0), [5120, 2880]);
        assert_eq!(work_size([1920, 1080], 0.25), [480, 270]);
        assert_eq!(work_size([1366, 768], 0.25), [342, 192]);
        assert_eq!(work_size([320, 180], 0.25), [80, 64]);
        assert_eq!(work_size([64, 64], 0.25), [64, 64]);
    }

    #[test]
    fn scale_edits_coalesce_and_cancel() {
        let t = Instant::now();
        let mut r = Resolution::new(1.0);
        let mut set = |ms, v| r.update(v, t + Duration::from_millis(ms));
        assert_eq!(set(0, 0.75), 1.0);
        assert_eq!(set(100, 0.5), 1.0);
        assert_eq!(set(349, 0.5), 1.0);
        assert_eq!(set(350, 0.5), 0.5);
        assert_eq!(set(400, 1.0), 0.5);
        assert_eq!(set(500, 0.5), 0.5);
        assert_eq!(set(800, 1.0), 0.5);
    }

    #[test]
    fn feature_rejection_keeps_the_code_and_guidance_in_one_f10_row() {
        let message = failure_status(&feature_creation_error(0xbad00001));
        assert_eq!(
            message,
            "NR 0xbad00001. Check driver and Get Runtimes. Reinicie para tentar."
        );
        assert!(message.chars().count() <= 74);
        assert!(failure_status(&"x".repeat(56)).contains("log"));
    }

    #[test]
    fn the_status_names_the_model_resolution() {
        assert_eq!(scale_name(1.0), "100% de resolução");
        assert_eq!(scale_name(2.0), "200% de resolução");
        assert_eq!(scale_name(0.75), "75% de resolução");
        assert_eq!(scale_name(0.5), "50% de resolução");
        assert_eq!(scale_name(0.25), "25% de resolução");
    }

    #[test]
    fn the_passes_compile() {
        let code = crate::host::compile(
            SHADER,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
        )
        .unwrap_or_else(|e| panic!("neural rendering's shader failed to compile: {e}"));
        assert!(code.len() > 64, "bytecode unexpectedly tiny");
        let guides = crate::host::compile(
            GUIDE_SHADER,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
        ).unwrap_or_else(|e| panic!("neural guide shader failed to compile: {e}"));
        assert!(guides.len() > 64, "guide bytecode unexpectedly tiny");
    }

    #[test]
    fn resampling_keeps_normalized_motion_unchanged() {
        let scale = remap_vector_scale([1.0, -2.0], [1920, 1080], [1440, 810]);
        assert_eq!(scale, [0.75, -1.5]);
        assert_eq!(remap_vector_scale([0.0, 0.0], [100, 100], [50, 50]), [0.5, 0.5]);
    }

    #[test]
    fn guide_regions_stay_inside_their_textures() {
        assert_eq!(guide_region([1280, 720], [2560, 1440]), [1280, 720]);
        assert_eq!(
            guide_region([0, 0], [2560, 1440]),
            [2560, 1440],
            "a frame that did not say uses the whole"
        );
        assert_eq!(guide_region([4000, 720], [2560, 1440]), [2560, 720]);
    }

    #[test]
    fn a_motion_vector_scale_of_none_is_one() {
        assert_eq!(scale_or_one(0.0), 1.0);
        assert_eq!(scale_or_one(-0.5), -0.5);
        assert_eq!(scale_or_one(1920.0), 1920.0);
    }

    #[test]
    fn disabled_by_default_and_reset_does_not_request_guides() {
        assert!(!asked());
        assert_eq!(scale(), 1.0);
        assert_eq!(epoch(), 0);
        ask(Some(true));
        assert!(asked());
        assert_eq!(epoch(), 0, "no probe has passed");
        EPOCH.store(PENDING + 1, Relaxed);
        ACTIVE_SCALE.store(0.75_f32.to_bits(), Relaxed);
        suspend();
        assert!(asked(), "disabling the upscaler preserves the preference");
        assert_eq!(epoch(), 0, "stale guides cannot be reused");
        assert_eq!(ACTIVE_SCALE.load(Relaxed), 0);
        ask(None);
        assert!(!asked());
        assert_eq!(epoch(), 0);
    }
}

#[cfg(test)]
mod memory_retry_tests {
    use super::*;

    #[test]
    fn memory_retry_requires_continuous_headroom() {
        let t = Instant::now();
        let mut retry = MemoryRetry { paused: false, ready_since: None };
        assert!(retry.ready(t, true));
        assert!(!retry.ready(t, false));
        assert!(!retry.ready(t, true));
        assert!(!retry.ready(t + Duration::from_secs(4), false));
        assert!(!retry.ready(t + Duration::from_secs(5), true));
        assert!(!retry.ready(t + Duration::from_secs(9), true));
        assert!(retry.ready(t + Duration::from_secs(10), true));
        assert!(retry.ready(t + Duration::from_secs(11), true));
    }
}
