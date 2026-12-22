//! Low-frequency, read-only resource pressure monitor. No GPU readbacks or
//! per-draw hooks. DXGI usage is the process's local video-memory accounting.
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

const HISTORY: usize = 60;
const CONFIRM: u8 = 3;
const GIB: u64 = 1 << 30;
const CPU: u8 = 1;
const RAM: u8 = 2;
const VRAM: u8 = 4;

static DROPPED_DRAWS: AtomicU64 = AtomicU64::new(0);
static CLIPPED_SLOTS: AtomicU64 = AtomicU64::new(0);

/// Count actual rejected draws, including repetitions after the first warning.
pub(crate) fn draw_dropped() { DROPPED_DRAWS.fetch_add(1, Relaxed); }

/// A host heap can expose fewer title slots than the title requested.
pub(crate) fn note_clipped_slots(count: u32) {
    CLIPPED_SLOTS.fetch_max(u64::from(count), Relaxed);
}

pub(crate) fn descriptor_events() -> (u64, u64) {
    (DROPPED_DRAWS.load(Relaxed), CLIPPED_SLOTS.load(Relaxed))
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Sample {
    pub(crate) cpu_percent: Option<f64>,
    pub(crate) process_ram: u64,
    pub(crate) ram: Option<(u64, u64)>, // available, total
    pub(crate) vram: Option<(u64, u64)>, // used, budget
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Snapshot {
    pub(crate) latest: Sample,
    pub(crate) peak_cpu: Option<f64>,
    pub(crate) peak_ram: u64,
    pub(crate) peak_vram: Option<u64>,
    pub(crate) alarms: u8,
    pub(crate) samples: usize,
}

fn pressure(s: Sample, active: u8) -> u8 {
    let mut flags = 0;
    if s.cpu_percent.is_some_and(|v| v >= if active & CPU != 0 { 80.0 } else { 85.0 }) {
        flags |= CPU;
    }
    if s.ram.is_some_and(|(free, total)| total != 0 &&
        (free < GIB || (free as f64 / total as f64) < if active & RAM != 0 { 0.12 } else { 0.10 })) {
        flags |= RAM;
    }
    if s.vram.is_some_and(|(used, budget)| budget != 0 &&
        used as f64 / budget as f64 > if active & VRAM != 0 { 0.95 } else { 1.0 }) {
        flags |= VRAM;
    }
    flags
}

#[derive(Default)]
struct State {
    history: VecDeque<Sample>,
    snapshot: Snapshot,
    streaks: [u8; 3],
}

impl State {
    fn record(&mut self, sample: Sample) -> bool {
        if self.history.len() == HISTORY { self.history.pop_front(); }
        self.history.push_back(sample);
        let before = self.snapshot.alarms;
        let wanted = pressure(sample, before);
        for (i, bit) in [CPU, RAM, VRAM].into_iter().enumerate() {
            if wanted & bit == before & bit {
                self.streaks[i] = 0;
            } else {
                self.streaks[i] = self.streaks[i].saturating_add(1);
                if self.streaks[i] >= CONFIRM {
                    self.snapshot.alarms ^= bit;
                    self.streaks[i] = 0;
                }
            }
        }
        self.snapshot.latest = sample;
        self.snapshot.samples = self.history.len();
        self.snapshot.peak_cpu = self.history.iter().filter_map(|s| s.cpu_percent).reduce(f64::max);
        self.snapshot.peak_ram = self.history.iter().map(|s| s.process_ram).max().unwrap_or(0);
        self.snapshot.peak_vram = self.history.iter().filter_map(|s| s.vram.map(|v| v.0)).max();
        before != self.snapshot.alarms
    }
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

pub(crate) fn snapshot() -> Option<Snapshot> {
    let state = STATE.get()?.lock().unwrap_or_else(|e| e.into_inner());
    (state.snapshot.samples != 0).then_some(state.snapshot)
}

pub(crate) fn alarms(s: Snapshot) -> &'static str {
    match s.alarms {
        0 => "normal", CPU => "CPU", RAM => "RAM", VRAM => "VRAM",
        3 => "CPU + RAM", 5 => "CPU + VRAM", 6 => "RAM + VRAM", _ => "CPU + RAM + VRAM",
    }
}

#[cfg(windows)]
fn process_time() -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the process pseudo-handle and all four output pointers are valid.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ok != 0).then(|| ticks(kernel).saturating_add(ticks(user)))
}

#[cfg(not(windows))]
fn process_time() -> Option<u64> { None }

fn cpu_delta(previous: Option<(Instant, u64)>, now: Option<(Instant, u64)>, cores: usize) -> Option<f64> {
    let ((a, x), (b, y)) = previous.zip(now)?;
    let wall = b.checked_duration_since(a)?.as_secs_f64();
    if wall <= 0.0 || y < x { return None; }
    Some(((y - x) as f64 * 1e-7 / wall / cores.max(1) as f64 * 100.0).clamp(0.0, 100.0))
}

/// Started once after the first title frame. Sleeping thread, one query set per
/// second, and a fixed-size history. Warnings are emitted only on transitions.
pub(crate) fn start() {
    static START: OnceLock<()> = OnceLock::new();
    START.get_or_init(|| {
        STATE.get_or_init(|| Mutex::new(State::default()));
        if let Err(error) = std::thread::Builder::new().name("gbtheflash-resource-monitor".into()).spawn(|| {
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            let mut previous = process_time().map(|t| (Instant::now(), t));
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let now = process_time().map(|t| (Instant::now(), t));
                let cpu_percent = cpu_delta(previous, now, cores);
                previous = now;
                let sample = Sample {
                    cpu_percent,
                    process_ram: crate::host::private_resident(),
                    ram: crate::host::physical_ram_pair(),
                    vram: crate::host::host().and_then(|h| h.video_memory_groups()).map(|g| (g[0][1], g[0][0])),
                };
                let changed = {
                    let mut state = STATE.get().unwrap().lock().unwrap_or_else(|e| e.into_inner());
                    state.record(sample).then_some(state.snapshot.alarms)
                };
                if let Some(flags) = changed {
                    tracing::info!(flags, cpu_percent = ?sample.cpu_percent, process_ram = sample.process_ram,
                        ram = ?sample.ram, vram = ?sample.vram, "resource monitor: pressure changed");
                }
            }
        }) {
            tracing::warn!(%error, "resource monitor: could not start");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_requires_sustained_change_and_has_hysteresis() {
        let mut state = State::default();
        let hot = Sample { cpu_percent: Some(90.0), ram: Some((GIB / 2, 32 * GIB)),
            vram: Some((9 * GIB, 8 * GIB)), ..Default::default() };
        assert!(!state.record(hot));
        assert!(!state.record(hot));
        assert!(state.record(hot));
        assert_eq!(state.snapshot.alarms, CPU | RAM | VRAM);
        let near = Sample { cpu_percent: Some(82.0), ram: Some((3 * GIB, 32 * GIB)),
            vram: Some((99 * GIB / 10, 10 * GIB)), ..Default::default() };
        assert!(!state.record(near));
        let clear = Sample { cpu_percent: Some(20.0), ram: Some((16 * GIB, 32 * GIB)),
            vram: Some((4 * GIB, 8 * GIB)), ..Default::default() };
        assert!(!state.record(clear));
        assert!(!state.record(clear));
        assert!(state.record(clear));
        assert_eq!(state.snapshot.alarms, 0);
        for _ in 0..100 { state.record(clear); }
        assert_eq!(state.history.len(), HISTORY);
    }

    #[test]
    fn cpu_time_is_normalized_by_logical_processors() {
        let a = Instant::now();
        assert_eq!(cpu_delta(Some((a, 0)), Some((a + Duration::from_secs(1), 10_000_000)), 4), Some(25.0));
        assert_eq!(cpu_delta(Some((a, 10)), Some((a + Duration::from_secs(1), 1)), 4), None);
    }
}
