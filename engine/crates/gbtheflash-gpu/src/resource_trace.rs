//! Optional bounded resource-lifetime diagnostics. These are observations of
//! layer-owned D3D12 objects and recorded copy commands, not physical residency.
//! The OS's DXGI budget/use remains the authority for process memory accounting.
//!
//! A stable hash of the COM interface address selects roughly one in 64 tagged
//! resources. An address may be reused after release; the monotonically
//! increasing id distinguishes lifetimes. No COM calls or resource references
//! are retained. Untagged resources still contribute to copy totals at the
//! instrumented call sites. The fixed caps bound memory even in long sessions.
use crate::hostmem::{Place, Pool, TextureKind};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::core::Interface;

const ACTIVE_LIMIT: usize = 8192;
const RETIRED_LIMIT: usize = 256;
const SHOW: usize = 8;

#[inline]
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("GBTHEFLASH_RESOURCE_TRACE").as_deref() == Ok("1"))
        && crate::cardzones::diagnostics_active()
}

// Mix away the alignment bits before sampling. A given interface address
// always makes the same decision for both allocation and copy events.
#[inline]
fn selected(address: usize) -> bool {
    let mut x = (address as u64) >> 4;
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    address != 0 && x & 63 == 0
}

#[derive(Clone, Copy)]
pub(crate) struct Key { address: usize, id: u64 }

#[derive(Clone, Copy, Debug)]
struct Resource {
    id: u64,
    pool: Pool,
    place: Place,
    texture: Option<TextureKind>,
    bytes: u64,
    born: u64,
    last_copy: Option<&'static str>,
    reads: u64,
    writes: u64,
    read_bytes: u64,
    write_bytes: u64,
    unknown_reads: u64,
    unknown_writes: u64,
    released: Option<u64>,
}

#[derive(Clone, Copy, Default, Debug)]
struct Totals {
    allocations: u64,
    releases: u64,
    live_bytes: u64,
    peak_bytes: u64,
}

struct Registry {
    next_id: u64,
    active: HashMap<usize, Resource>,
    retired: VecDeque<Resource>,
    totals: [Totals; 14 * 2],
    refused: u64,
}

impl Registry {
    fn new() -> Self {
        Self { next_id: 1, active: HashMap::new(), retired: VecDeque::new(),
            totals: [Totals::default(); 14 * 2], refused: 0 }
    }
    fn slot(pool: Pool, place: Place) -> usize { pool as usize * 2 + place as usize }
    fn allocate(&mut self, address: usize, pool: Pool, place: Place,
        bytes: u64, texture: Option<TextureKind>, frame: u64) -> Option<Key> {
        if self.active.len() >= ACTIVE_LIMIT || self.active.contains_key(&address) {
            self.refused = self.refused.saturating_add(1);
            return None;
        }
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1)?;
        self.active.insert(address, Resource { id, pool, place, texture, bytes, born: frame,
            last_copy: None, reads: 0, writes: 0, read_bytes: 0, write_bytes: 0,
            unknown_reads: 0, unknown_writes: 0, released: None });
        let t = &mut self.totals[Self::slot(pool, place)];
        t.allocations = t.allocations.saturating_add(1);
        t.live_bytes = t.live_bytes.saturating_add(bytes);
        t.peak_bytes = t.peak_bytes.max(t.live_bytes);
        Some(Key { address, id })
    }
    fn release(&mut self, key: Key, frame: u64) {
        if !self.active.get(&key.address).is_some_and(|r| r.id == key.id) { return; }
        let mut r = self.active.remove(&key.address).unwrap();
        r.released = Some(frame);
        let t = &mut self.totals[Self::slot(r.pool, r.place)];
        t.releases = t.releases.saturating_add(1);
        t.live_bytes = t.live_bytes.saturating_sub(r.bytes);
        if self.retired.len() == RETIRED_LIMIT { self.retired.pop_front(); }
        self.retired.push_back(r);
    }
    fn copy(&mut self, address: usize, bytes: Option<u64>, kind: &'static str, write: bool) {
        let Some(r) = self.active.get_mut(&address) else { return };
        r.last_copy = Some(kind);
        let (calls, known, unknown) = if write {
            (&mut r.writes, &mut r.write_bytes, &mut r.unknown_writes)
        } else {
            (&mut r.reads, &mut r.read_bytes, &mut r.unknown_reads)
        };
        *calls = calls.saturating_add(1);
        match bytes {
            Some(n) => *known = known.saturating_add(n),
            None => *unknown = unknown.saturating_add(1),
        }
    }
}

static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
fn registry() -> &'static Mutex<Registry> {
    REGISTRY.get_or_init(|| Mutex::new(Registry::new()))
}

/// Called only for a layer-owned resource whose private data tag tracks its
/// lifetime. The caller must pass the same inherited interface pointer used
/// by ID3D12Resource at copy sites.
pub(crate) fn allocated(address: usize, pool: Pool, place: Place,
    bytes: u64, texture: Option<TextureKind>) -> Option<Key> {
    if !enabled() || !selected(address) { return None; }
    registry().lock().unwrap_or_else(|e| e.into_inner())
        .allocate(address, pool, place, bytes, texture, crate::frame::current())
}

pub(crate) fn released(key: Key) {
    registry().lock().unwrap_or_else(|e| e.into_inner()).release(key, crate::frame::current());
}

// These totals count instrumented calls, not all device transfers. A texture
// region with unknown logical size is reported as unknown instead of using
// its padded allocation size as transferred bytes.
const KINDS: [&str; 4] = ["upload", "twin", "alias", "texture relocation completed"];
#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum CopyKind { Upload = 0, Twin = 1, Alias = 2 }
impl CopyKind {
    fn name(self) -> &'static str { KINDS[self as usize] }
}
// Copy totals include unsampled resources. Keep the counters exact while
// avoiding a single cache line bouncing between recording threads.
const COPY_SHARDS: usize = 32;
#[repr(align(64))]
struct CopyCounts {
    calls: [AtomicU64; 4],
    bytes: [AtomicU64; 4],
    unknown: [AtomicU64; 4],
}
impl CopyCounts {
    const fn new() -> Self {
        Self {
            calls: [const { AtomicU64::new(0) }; 4],
            bytes: [const { AtomicU64::new(0) }; 4],
            unknown: [const { AtomicU64::new(0) }; 4],
        }
    }
    fn add(&self, i: usize, bytes: Option<u64>) {
        self.calls[i].fetch_add(1, Relaxed);
        if let Some(n) = bytes { self.bytes[i].fetch_add(n, Relaxed); }
        else { self.unknown[i].fetch_add(1, Relaxed); }
    }
}
static COPY_COUNTS: [CopyCounts; COPY_SHARDS] = [const { CopyCounts::new() }; COPY_SHARDS];
static NEXT_COPY_SHARD: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static COPY_SHARD: usize = NEXT_COPY_SHARD.fetch_add(1, Relaxed) % COPY_SHARDS;
}
fn copy_totals(counts: &[CopyCounts], i: usize) -> (u64, u64, u64) {
    counts.iter().fold((0u64, 0u64, 0u64), |(calls, bytes, unknown), c| (
        calls.wrapping_add(c.calls[i].load(Relaxed)),
        bytes.wrapping_add(c.bytes[i].load(Relaxed)),
        unknown.wrapping_add(c.unknown[i].load(Relaxed)),
    ))
}
static RELOCATION_SUBMISSIONS: AtomicU64 = AtomicU64::new(0);
static RELOCATION_SUBMITTED_BYTES: AtomicU64 = AtomicU64::new(0);
static RELOCATION_SAMPLES: AtomicU64 = AtomicU64::new(0);
static RELOCATION_SAMPLE_BYTES: AtomicU64 = AtomicU64::new(0);

fn count_copy(kind: CopyKind, bytes: Option<u64>) {
    COPY_SHARD.with(|&shard| COPY_COUNTS[shard].add(kind as usize, bytes));
}

/// A copy command was recorded at an instrumented site. This is not proof of
/// submission or completion. The two endpoints are attributed where sampled.
pub(crate) fn copy(src: &ID3D12Resource, dst: &ID3D12Resource, bytes: Option<u64>, kind: CopyKind) {
    if !enabled() { return; }
    count_copy(kind, bytes);
    let (src, dst) = (src.as_raw() as usize, dst.as_raw() as usize);
    let (read, write) = (selected(src), selected(dst));
    if !read && !write { return; }
    let mut r = registry().lock().unwrap_or_else(|e| e.into_inner());
    if read { r.copy(src, bytes, kind.name(), false); }
    if write { r.copy(dst, bytes, kind.name(), true); }
}

/// All actual relocation batches submitted at the instrumented site.
pub(crate) fn submitted_relocation(bytes: u64) {
    if !enabled() { return; }
    RELOCATION_SUBMISSIONS.fetch_add(1, Relaxed);
    RELOCATION_SUBMITTED_BYTES.fetch_add(bytes, Relaxed);
}

/// Only batches whose completion was observed by a sampled fence.
pub(crate) fn completed_relocation(bytes: u64) {
    if !enabled() { return; }
    RELOCATION_SAMPLES.fetch_add(1, Relaxed);
    RELOCATION_SAMPLE_BYTES.fetch_add(bytes, Relaxed);
}

#[cfg(test)]
mod relocation_contract_tests {
    use super::*;
    #[test]
    fn copy_totals_include_all_shards_and_keep_unknown_sizes_separate() {
        let counts = [CopyCounts::new(), CopyCounts::new()];
        counts[0].add(0, Some(128));
        counts[1].add(0, Some(256));
        counts[1].add(0, None);
        counts[0].add(1, None);
        assert_eq!(copy_totals(&counts, 0), (3, 384, 1));
        assert_eq!(copy_totals(&counts, 1), (1, 0, 1));
        assert_eq!(copy_totals(&counts, 2), (0, 0, 0));
    }
    #[test]
    fn unknown_copy_sizes_do_not_become_allocation_bytes() {
        let mut registry = Registry::new();
        registry.allocate(10, Pool::Textures, Place::Card, 4096, None, 1).unwrap();
        registry.copy(10, None, "alias", false);
        let r = registry.active[&10];
        assert_eq!((r.reads, r.read_bytes, r.unknown_reads), (1, 0, 1));
    }
}

/// Called on the existing memory-report cadence. Formatting and sorting stay
/// out of allocation and copy paths. Snapshots are approximate across threads.
pub(crate) fn summary() {
    crate::heap_create_trace::summary();
    if !enabled() { return; }
    let now = crate::frame::current();
    let (totals, refused, mut active, mut retired) = {
        let r = registry().lock().unwrap_or_else(|e| e.into_inner());
        (r.totals, r.refused, r.active.values().copied().collect::<Vec<_>>(),
            r.retired.iter().copied().collect::<Vec<_>>())
    };
    for pool in crate::hostmem::POOLS {
        for place in [Place::Card, Place::Pc] {
            let t = totals[Registry::slot(pool, place)];
            if t.allocations != 0 {
                tracing::info!(pool = pool.name(), ?place, allocations = t.allocations,
                    releases = t.releases, live_bytes = t.live_bytes, peak_bytes = t.peak_bytes,
                    "resource trace: sampled tagged pool lifetime");
            }
        }
    }
    for (i, kind) in KINDS.iter().enumerate() {
        let (calls, known_bytes, unknown_size) = copy_totals(&COPY_COUNTS, i);
        if calls != 0 {
            tracing::info!(kind, calls, known_bytes, unknown_size, "resource trace: instrumented copy commands");
        }
    }
    tracing::info!(active = active.len(), recent_releases = retired.len(), refused,
        relocation_submitted = RELOCATION_SUBMISSIONS.load(Relaxed),
        relocation_submitted_bytes = RELOCATION_SUBMITTED_BYTES.load(Relaxed),
        relocation_completed_samples = RELOCATION_SAMPLES.load(Relaxed),
        relocation_completed_sample_bytes = RELOCATION_SAMPLE_BYTES.load(Relaxed),
        "resource trace: coverage");
    // Most frequently copied live objects and longest-lived recent releases
    // answer different questions. IDs are lifetime-specific, never pointers.
    active.sort_unstable_by_key(|r| (std::cmp::Reverse(r.reads.saturating_add(r.writes)),
        std::cmp::Reverse(r.bytes), r.id));
    retired.sort_unstable_by_key(|r| (std::cmp::Reverse(r.released.unwrap_or(now).saturating_sub(r.born)), r.id));
    for (state, rows) in [("live", active), ("recently released", retired)] {
        for r in rows.into_iter().take(SHOW) {
            tracing::info!(state, id = r.id, pool = r.pool.name(), place = ?r.place,
                texture = ?r.texture, allocation_bytes = r.bytes,
                age_frames = r.released.unwrap_or(now).saturating_sub(r.born),
                reads = r.reads, writes = r.writes, read_bytes = r.read_bytes,
                write_bytes = r.write_bytes, unknown_reads = r.unknown_reads,
                unknown_writes = r.unknown_writes, last_copy = ?r.last_copy,
                "resource trace: sampled resource");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle_and_reused_address_have_distinct_ids() {
        let mut r = Registry::new();
        let a = r.allocate(32, Pool::Textures, Place::Card, 100, Some(TextureKind::Depth), 5).unwrap();
        r.copy(32, Some(12), "twin", false);
        r.copy(32, None, "twin", true);
        r.release(a, 15);
        let b = r.allocate(32, Pool::Textures, Place::Card, 80, None, 16).unwrap();
        r.release(a, 17); // An old key cannot remove a newer lifetime.
        assert_ne!(a.id, b.id);
        assert_eq!(r.active[&32].id, b.id);
        let old = r.retired[0];
        assert_eq!((old.reads, old.read_bytes, old.writes, old.unknown_writes), (1, 12, 1, 1));
        assert_eq!(old.released, Some(15));
        let totals = r.totals[Registry::slot(Pool::Textures, Place::Card)];
        assert_eq!((totals.allocations, totals.releases, totals.live_bytes, totals.peak_bytes), (2, 1, 80, 100));
    }
    #[test]
    fn bounded_registry_refuses_duplicates_and_evicts_old_releases() {
        let mut r = Registry::new();
        for i in 1..=ACTIVE_LIMIT { r.allocate(i, Pool::Copies, Place::Pc, 1, None, 0).unwrap(); }
        assert!(r.allocate(ACTIVE_LIMIT + 1, Pool::Copies, Place::Pc, 1, None, 0).is_none());
        for i in 1..=RETIRED_LIMIT + 2 {
            let key = Key { address: i, id: r.active[&i].id };
            r.release(key, 2);
        }
        assert_eq!(r.retired.len(), RETIRED_LIMIT);
        assert_eq!(r.refused, 1);
    }
    #[test]
    fn sampling_is_stable_and_excludes_null() {
        assert!(!selected(0));
        let count = (1..=65536).filter(|n| selected(n * 16)).count();
        assert!((800..=1250).contains(&count), "{count}");
        for n in 1..1000 { assert_eq!(selected(n * 16), selected(n * 16)); }
    }
}
