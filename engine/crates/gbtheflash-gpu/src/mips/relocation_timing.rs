//! Optional graphics-queue timestamps around one actual compaction copy.
//! Readback is polled against the host submission fence without waiting.
use std::sync::{Mutex, OnceLock, atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Release, Relaxed}}};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_QUERY_HEAP_DESC, D3D12_QUERY_HEAP_TYPE_TIMESTAMP, D3D12_QUERY_TYPE_TIMESTAMP,
    D3D12_RANGE, ID3D12GraphicsCommandList, ID3D12QueryHeap, ID3D12Resource,
};

pub(crate) struct Sample {
    heap: ID3D12QueryHeap,
    back: ID3D12Resource,
    hz: u64,
    fence: u64,
    bytes: u64,
}
static PENDING: Mutex<Option<Sample>> = Mutex::new(None);
static HAS_PENDING: AtomicBool = AtomicBool::new(false);
static BATCHES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("GBTHEFLASH_MIP_RELOCATION_GPU_TIMING").is_some_and(|v| v == "1"))
        && crate::cardzones::diagnostics_active()
}

/// CPU time spent in the synchronous allocator call, including failures.
/// This does not measure heap creation separately.
pub(crate) fn allocation(elapsed: std::time::Duration, success: bool) {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static MICROS: AtomicU64 = AtomicU64::new(0);
    static FAILED: AtomicU64 = AtomicU64::new(0);
    let us = elapsed.as_micros().min(u128::from(u64::MAX)) as u64;
    MICROS.fetch_add(us, Relaxed);
    if !success { FAILED.fetch_add(1, Relaxed); }
    let calls = CALLS.fetch_add(1, Relaxed) + 1;
    if calls % 256 == 0 {
        tracing::info!(calls, total_us = MICROS.load(Relaxed), failed = FAILED.load(Relaxed),
            "texture relocation CPU allocation");
    }
}

fn due(batch: u64) -> bool { batch % 300 == 0 }

/// Called only when a real relocation copy is present. At most one sample is
/// outstanding. The host serializes submission recording.
pub(crate) fn poll() {
    // A sample submitted while F9 was open must still retire after it closes.
    if !HAS_PENDING.load(Acquire) { return; }
    let Ok(mut pending) = PENDING.try_lock() else { return; };
    if let Some(s) = pending.as_ref() {
        if crate::host::finished() < s.fence { return; }
    }
    if let Some(s) = pending.take() {
        HAS_PENDING.store(false, Release);
        crate::resource_trace::completed_relocation(s.bytes);
        let range = D3D12_RANGE { Begin: 0, End: 16 };
        let mut ptr = std::ptr::null_mut();
        // SAFETY: finished() covers the submitted list and query resolve.
        unsafe {
            if s.back.Map(0, Some(&range), Some(&mut ptr)).is_ok() {
                if !ptr.is_null() {
                    let [a, b] = ptr.cast::<[u64; 2]>().read_unaligned();
                    if b >= a {
                        tracing::info!(bytes = s.bytes, submission = s.fence,
                            gpu_ms = (b-a) as f64 * 1000.0 / s.hz as f64,
                            "sampled texture relocation GPU copy");
                    }
                }
                s.back.Unmap(0, Some(&D3D12_RANGE::default()));
            }
        }
    }
}

pub(crate) fn begin(host: &crate::host::Host, bytes: u64) -> Option<Sample> {
    if !enabled() { return None; }
    poll();
    let pending = PENDING.try_lock().ok()?;
    if pending.is_some() { return None; }
    if !due(BATCHES.fetch_add(1, Relaxed)) { return None; }
    let hz = host.graphics_timestamp_frequency()?;
    let desc = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: 2, NodeMask: 0 };
    let mut heap = None;
    // SAFETY: valid fixed size timestamp heap on the host device.
    unsafe { host.device.CreateQueryHeap(&desc, &mut heap) }.ok()?;
    Some(Sample { heap: heap?, back: host.read_back_buffer(crate::hostmem::Pool::FrameGen, 16)?,
        hz, fence: 0, bytes })
}

impl Sample {
    pub(crate) fn before(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: caller records both marks and resolve on the same open list.
        unsafe { list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0); }
    }
    pub(crate) fn after(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: both timestamps are recorded before resolve.
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, 1);
            list.ResolveQueryData(&self.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, 2, &self.back, 0);
        }
    }
    /// Retain the query and readback through the same submission as the list,
    /// including lists coalesced into the submission's graphics prelude.
    pub(crate) fn submitted(mut self, number: u64) {
        self.fence = number;
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        // Submission recording is serialized; avoid dropping an in-flight
        // sample even if that contract changes.
        if pending.is_none() {
            *pending = Some(self);
            HAS_PENDING.store(true, Release);
        } else {
            // Unexpected overlap: keep GPU references alive until completion.
            crate::host::retire(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_are_spaced_by_relocation_batches() {
        for n in 0..901 { assert_eq!(due(n), n % 300 == 0); }
    }
}
