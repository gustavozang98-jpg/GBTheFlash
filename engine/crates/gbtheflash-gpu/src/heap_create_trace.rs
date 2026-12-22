//! Opt-in CPU wall-time counters for D3D12MA's actual CreateHeap calls.
//! A snapshot is cumulative and may straddle updates from different threads.
//! This measures API latency, not GPU execution or physical residency.
use std::sync::OnceLock;

unsafe extern "C" {
    fn gbtheflash_d3d12ma_heap_create_stats(out: *mut u64);
    #[cfg(test)]
    fn gbtheflash_d3d12ma_heap_create_self_test() -> u32;
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("GBTHEFLASH_D3D12MA_HEAP_TIMES").as_deref() == Ok("1"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Snapshot {
    calls: u64,
    failures: u64,
    successful_bytes: u64,
    cpu_ns: u64,
}

impl From<[u64; 4]> for Snapshot {
    fn from([calls, failures, successful_bytes, cpu_ns]: [u64; 4]) -> Self {
        Self { calls, failures, successful_bytes, cpu_ns }
    }
}

pub(crate) fn summary() {
    if !enabled() { return; }
    let mut raw = [0u64; 4];
    // SAFETY: the C function writes exactly four u64 values to this buffer.
    unsafe { gbtheflash_d3d12ma_heap_create_stats(raw.as_mut_ptr()) };
    let s = Snapshot::from(raw);
    tracing::info!(calls = s.calls, failures = s.failures,
        successful_bytes = s.successful_bytes, cpu_ns = s.cpu_ns,
        "D3D12MA heap creation: cumulative CPU wall time");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_counter_contract_and_native_aggregation() {
        let s = Snapshot::from([3, 1, 8192, 42]);
        assert_eq!((s.calls, s.failures, s.successful_bytes, s.cpu_ns), (3, 1, 8192, 42));
        // SAFETY: pure native aggregation test on a local stack object.
        assert_eq!(unsafe { gbtheflash_d3d12ma_heap_create_self_test() }, 1);
    }
}
