//! Sparse local GPU timestamps, adapted from somacoder's GBTHEFLASH #272.
//! One sample at a time. A delayed list can only postpone the next sample.
//! The timestamps cover this graphics queue's recorded NR work. They exclude
//! CPU time, other queues, and the game's remaining rendering work.
use super::{Host, ID3D12GraphicsCommandList};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_QUERY_HEAP_DESC, D3D12_QUERY_HEAP_TYPE_TIMESTAMP, D3D12_QUERY_TYPE_TIMESTAMP,
    D3D12_RANGE, ID3D12QueryHeap, ID3D12Resource,
};

pub(super) struct Timer {
    heap: ID3D12QueryHeap,
    readback: ID3D12Resource,
    hz: u64,
    pending: Option<(u64, Sample)>,
    cadence: Cadence,
}

/// Dimensions are captured when the commands are recorded, not when the
/// asynchronous readback completes. `model` is the actual NR work size.
#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub serial: u64,
    pub output: [u32; 2],
    pub model: [u32; 2],
    pub evaluated: bool,
}

const SAMPLE_INTERVAL: u16 = 300;

/// Throttle attempts, including failed submissions. A stalled fence never
/// permits a second outstanding query or a burst of catch-up measurements.
struct Cadence {
    remaining: u16,
}

impl Cadence {
    fn new() -> Self {
        Self { remaining: 0 }
    }

    fn due(&mut self, pending: bool) -> bool {
        if self.remaining != 0 {
            self.remaining -= 1;
            return false;
        }
        if pending {
            return false;
        }
        self.remaining = SAMPLE_INTERVAL - 1;
        true
    }
}

impl Timer {
    pub(super) fn new(host: &Host) -> Option<Self> {
        // Independent of the full card profiler. The launcher enables this
        // sparse diagnostic with medir_neural_gpu. No GPU objects are made
        // when the diagnostic or its log level is disabled.
        if std::env::var("GBTHEFLASH_NEURAL_GPU_TIMING").as_deref() != Ok("1")
            || !tracing::enabled!(tracing::Level::INFO)
        {
            return None;
        }
        let hz = host.graphics_timestamp_frequency()?;
        let desc = D3D12_QUERY_HEAP_DESC {
            Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
            Count: 4,
            NodeMask: 0,
        };
        let mut heap = None;
        // SAFETY: a fixed-size timestamp heap owned by the NR session.
        unsafe { host.device.CreateQueryHeap(&desc, &mut heap) }.ok()?;
        Some(Self {
            heap: heap?,
            readback: host.read_back_buffer(crate::hostmem::Pool::FrameGen, 32)?,
            hz,
            pending: None,
            cadence: Cadence::new(),
        })
    }

    pub(super) fn sample_due(&mut self) -> bool {
        self.cadence.due(self.pending.is_some())
    }

    pub(super) fn mark(&self, list: &ID3D12GraphicsCommandList, index: u32) {
        // SAFETY: the open list records four ordered timestamps. No other
        // list can touch this heap until the submission's fence passes.
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, index);
            if index == 3 {
                list.ResolveQueryData(
                    &self.heap,
                    D3D12_QUERY_TYPE_TIMESTAMP,
                    0,
                    4,
                    &self.readback,
                    0,
                );
            }
        }
    }

    pub(super) fn submitted(&mut self, fence: u64, sample: Sample) {
        debug_assert!(self.pending.is_none());
        self.pending = Some((fence, sample));
    }

    pub(super) fn reap(&mut self, finished: u64) {
        let Some((fence, sample)) = self.pending else {
            return;
        };
        if finished < fence || finished == u64::MAX {
            return;
        }
        self.pending = None;
        let range = D3D12_RANGE { Begin: 0, End: 32 };
        let mut data = std::ptr::null_mut();
        // SAFETY: the resolve has completed and the buffer holds four u64s.
        let ticks = unsafe {
            if self.readback.Map(0, Some(&range), Some(&mut data)).is_err() {
                return;
            }
            if data.is_null() {
                self.readback.Unmap(0, Some(&D3D12_RANGE::default()));
                return;
            }
            let ticks = data.cast::<[u64; 4]>().read_unaligned();
            self.readback.Unmap(0, Some(&D3D12_RANGE::default()));
            ticks
        };
        if ticks.is_sorted() {
            let ms = |ticks: u64| ticks as f64 * 1_000.0 / self.hz as f64;
            tracing::info!(
                serial = sample.serial,
                output_width = sample.output[0],
                output_height = sample.output[1],
                model_width = sample.model[0],
                model_height = sample.model[1],
                evaluated = sample.evaluated,
                gpu_eval_ms = ms(ticks[2] - ticks[1]),
                gpu_pass_ms = ms(ticks[3] - ticks[0]),
                "DLSS neural rendering: sampled GPU timing"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempts_are_spaced_even_when_submissions_fail() {
        let mut cadence = Cadence::new();
        assert!(cadence.due(false));
        for _ in 1..SAMPLE_INTERVAL {
            assert!(!cadence.due(false));
        }
        assert!(cadence.due(false));
    }

    #[test]
    fn pending_fence_never_accumulates_catch_up_samples() {
        let mut cadence = Cadence::new();
        assert!(cadence.due(false));
        for _ in 0..SAMPLE_INTERVAL * 3 {
            assert!(!cadence.due(true));
        }
        assert!(cadence.due(false));
        assert!(!cadence.due(false));
    }
}
