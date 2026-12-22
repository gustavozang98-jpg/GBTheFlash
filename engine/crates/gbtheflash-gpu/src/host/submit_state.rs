//! Cheap summaries of command-list work and optional F9 submission timings.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub(super) const READ_BACK: u8 = 1;
pub(super) const WRITE_BACK: u8 = 2;
pub(super) const END_WRITE: u8 = 4;
pub(super) const OPEN_USES: u8 = 8;
const RELEASED: u8 = 16;

/// Updated under the same locks as the corresponding list state. Readers
/// can skip acquiring a mutex when the recording has no work of that kind.
pub(super) struct ListSummary(AtomicU8);

impl ListSummary {
    pub(super) fn new(released: bool) -> Self {
        Self(AtomicU8::new(if released { RELEASED } else { 0 }))
    }

    pub(super) fn has(&self, bits: u8) -> bool {
        self.0.load(Ordering::Acquire) & bits != 0
    }

    pub(super) fn mark(&self, bits: u8) {
        if self.0.load(Ordering::Relaxed) & bits != bits {
            self.0.fetch_or(bits, Ordering::Release);
        }
    }

    pub(super) fn unmark(&self, bits: u8) {
        self.0.fetch_and(!bits, Ordering::Release);
    }

    pub(super) fn reset_recording(&self) {
        self.0.fetch_and(RELEASED, Ordering::Release);
    }

    pub(super) fn set_released(&self, released: bool) {
        if released {
            self.mark(RELEASED);
        } else {
            self.unmark(RELEASED);
        }
    }

    pub(super) fn released(&self) -> bool {
        self.has(RELEASED)
    }
}

static PHASE_US: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static SAMPLES: AtomicU64 = AtomicU64::new(0);
static OVERLAY: Mutex<[Option<f64>; 5]> = Mutex::new([None; 5]);

/// Only the full F9 panel enables these coarse CPU timestamps. No GPU wait
/// or per-draw timestamp is issued. Stages include any waits inside them.
pub(super) struct SubmitPhases(Option<(Instant, usize, [u64; 5])>);

impl SubmitPhases {
    pub(super) fn begin() -> Self {
        Self(crate::overlay::perf::full().then(|| (Instant::now(), 0, [0; 5])))
    }

    /// Exclude a separately reported flight wait from the current CPU stage.
    pub(super) fn exclude_wait(&mut self, wait: std::time::Duration) {
        if let Some((last, _, _)) = &mut self.0 {
            *last += wait;
        }
    }

    pub(super) fn cut(&mut self) {
        if let Some((last, index, times)) = &mut self.0 {
            let now = Instant::now();
            times[*index] = now.duration_since(*last).as_micros() as u64;
            *last = now;
            *index += 1;
        }
    }

    pub(super) fn finish(mut self) {
        self.cut();
        if let Some((_, index, times)) = self.0 {
            debug_assert_eq!(index, times.len());
            for (total, time) in PHASE_US.iter().zip(times) {
                total.fetch_add(time, Ordering::Relaxed);
            }
            SAMPLES.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Publish the last presentation interval without holding a lock in submit.
pub(crate) fn publish(frames: f64) {
    let samples = SAMPLES.swap(0, Ordering::Relaxed);
    let times = PHASE_US.each_ref().map(|t| t.swap(0, Ordering::Relaxed));
    let values = times.map(|us| (samples > 0 && frames > 0.0).then_some(us as f64 / 1000.0 / frames));
    *OVERLAY.lock().unwrap_or_else(|e| e.into_inner()) = values;
}

pub(crate) fn overlay_phases() -> [Option<f64>; 5] {
    *OVERLAY.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_summary_preserves_release_and_clears_work() {
        let summary = ListSummary::new(false);
        assert!(!summary.has(READ_BACK | WRITE_BACK | END_WRITE | OPEN_USES));
        summary.mark(READ_BACK | END_WRITE);
        summary.mark(WRITE_BACK | OPEN_USES);
        summary.unmark(OPEN_USES);
        assert!(!summary.has(OPEN_USES));
        assert!(summary.has(READ_BACK));
        assert!(summary.has(WRITE_BACK));
        assert!(summary.has(END_WRITE));
        summary.set_released(true);
        summary.reset_recording();
        assert!(summary.released());
        assert!(!summary.has(READ_BACK | WRITE_BACK | END_WRITE | OPEN_USES));
        summary.set_released(false);
        assert!(!summary.released());
    }
}
