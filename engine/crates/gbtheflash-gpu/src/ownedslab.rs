//! Host copies of memory the GPU owns outside the title's alias pool
//! (`crate::shadow`'s owned copies), placed in heaps shared by many.
//!
//! Each such copy was a committed buffer of its own. Making one is a call
//! into the kernel, 1 to 3 ms on an RTX 5060, on the title's render thread
//! that binds the view asking for it. A frame reset made about 210 of them
//! in one frame (190 to 370 ms of the reset's stall), and the world's entry
//! 2,320 (640 ms). Placing a buffer in a heap made already takes
//! microseconds.
//!
//! A copy is placed at the next free offset of the heap made last, and a
//! range is never placed twice: a heap is zeroed when it is made, so a copy
//! starts with zeroed bytes, as a committed buffer did. When a copy does not
//! fit, a new heap is made and the last one is let go here: each placed copy
//! holds its heap (`crate::poolheap::hold`), so a heap goes with the last
//! copy in it, after the card is done with that copy. A copy larger than
//! [`LARGEST`] is committed as before, and so is one whose heap or placement
//! the host refuses.
//!
//! **What heaps keep.** A copy that lives on keeps its whole heap, with the
//! ranges of copies gone before it. So the bytes of the copies alive
//! (`Counts::live`) and of the heaps they keep (`Counts::kept`) are
//! counted, and a heap is made only while the heaps kept, with it, stay
//! within twice the copies alive and [`SLACK`] ([`may_grow`]). Past that a
//! copy is committed on its own until copies are let go. So the heaps
//! kept never pass twice the most bytes of copies alive at once, the slack
//! and the heap being filled; a committed buffer each kept the bytes alive.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::{Acquire, AcqRel, Relaxed, Release}};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_DEFAULT, ID3D12Heap, ID3D12Resource,
};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};

/// The bytes of a heap.
const HEAP: u64 = 16 << 20;
// Under pressure, a single long-lived placement can pin an entire slab.
// Smaller new heaps cap that exposure at 2 MiB per pinned heap. Existing
// resources and their heap references remain untouched.
const PRESSURE_HEAP: u64 = 2 << 20;
static NEXT_HEAP: AtomicU64 = AtomicU64::new(HEAP);
static PRESSURE_EPOCH: AtomicU64 = AtomicU64::new(0);

pub(crate) fn pressure(over_budget: bool) {
    let bytes = if over_budget { PRESSURE_HEAP } else { HEAP };
    if NEXT_HEAP.swap(bytes, Relaxed) != bytes {
        PRESSURE_EPOCH.fetch_add(1, Relaxed);
        tracing::info!(heap_bytes = bytes, over_budget, "host copies: capacity for new slabs changed");
    }
}
/// The largest copy placed: one heap holds 16 of them at least.
const LARGEST: u64 = 1 << 20;
/// A buffer's placement alignment.
const ALIGN: u64 = 1 << 16;
/// At pressure, bound the unused tail of a newly created DEFAULT heap.
/// The current heap is always tried first and old ranges are never reused.
fn heap_for_request(limit: u64, size: u64) -> u64 {
    if limit != PRESSURE_HEAP { return limit; }
    let aligned = size.saturating_add(ALIGN - 1) / ALIGN * ALIGN;
    aligned.saturating_mul(4).clamp(4 * ALIGN, PRESSURE_HEAP)
}

/// Grow only after exhausting a heap in the same pressure period. A trim
/// removes `now`, and a pressure transition changes the epoch, resetting
/// the next growth to the request-sized minimum.
fn growth_capacity(limit: u64, size: u64, previous: Option<(u64, u64)>, epoch: u64) -> u64 {
    let initial = heap_for_request(limit, size);
    if limit != PRESSURE_HEAP { return initial; }
    let Some((last, last_epoch)) = previous else { return initial };
    if last_epoch != epoch || last > PRESSURE_HEAP { return initial; }
    initial.max(last.saturating_mul(2).min(PRESSURE_HEAP))
}
/// What the heaps kept may hold past twice the copies alive.
const SLACK: u64 = 64 << 20;

/// The bytes of copies placed and alive, and of the heaps that hold them
/// (with the one placed in now).
#[derive(Default)]
struct Counts {
    live: AtomicU64,
    kept: AtomicU64,
    reserved: AtomicU64,
}

static COUNTS: Counts = Counts {
    live: AtomicU64::new(0),
    kept: AtomicU64::new(0),
    reserved: AtomicU64::new(0),
};

/// A heap's share of `Counts::kept`, given back when the last copy in it
/// and the heap's turn as the one placed in are over.
struct Book {
    counts: &'static Counts,
    heap_bytes: u64,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.counts.kept.fetch_sub(self.heap_bytes, Relaxed);
    }
}

/// A copy's place: kept with the copy, it counts the copy's bytes as alive
/// and its heap as kept until the copy is let go.
pub(crate) struct Placed {
    // Reusable placements are accounted to the resource's COM tag, which
    // can outlive the shadow. Only the fresh-range path keeps this book.
    book: Option<Arc<Book>>,
    bytes: u64,
}

impl Drop for Placed {
    fn drop(&mut self) {
        if let Some(book) = &self.book {
            book.counts.live.fetch_sub(self.bytes, Relaxed);
        }
    }
}

/// Where in a heap whose next free offset is `next` a buffer of `size`
/// bytes goes (the offset, and the next free one after it); `None` if it
/// does not fit.
#[cfg(test)]
fn fit(next: u64, size: u64) -> Option<(u64, u64)> {
    fit_in(next, size, HEAP)
}

fn fit_in(next: u64, size: u64, capacity: u64) -> Option<(u64, u64)> {
    let at = next.checked_next_multiple_of(ALIGN)?;
    let end = at.checked_add(size.checked_next_multiple_of(ALIGN)?)?;
    (end <= capacity).then_some((at, end))
}

/// Whether one more heap may be made for a copy of `size` bytes, with
/// `live` bytes of copies alive and `kept` bytes of heaps kept.
fn may_grow(live: u64, kept: u64, size: u64, heap_bytes: u64) -> bool {
    kept.saturating_add(heap_bytes)
        <= live
            .saturating_add(size)
            .saturating_mul(2)
            .saturating_add(SLACK)
}

/// The heap placed in now, and its next free offset.
struct Now<H> {
    idle_since: Option<u64>,
    heap: H,
    next: u64,
    book: Arc<Book>,
    pressure_epoch: u64,
}

/// The heaps copies are placed in, of `H` (a host heap; a stand-in in the
/// tests).
struct Slabs<H> {
    counts: &'static Counts,
    now: Option<Now<H>>,
}

/// Adapted from GBTHEFLASH #1644 (gbtheflashcity/gbtheflash #6276, VictoryX-dev/Revive #110).
/// The old heap may call into the driver on final release, even if growth failed.
struct Placing<H> {
    placed: Option<(H, u64, Placed)>,
    gone: Option<H>,
}

impl<H: Clone> Slabs<H> {
    #[cfg(test)]
    fn place(&mut self, size: u64, make: impl FnOnce() -> Option<H>) -> Option<(H, u64, Placed)> {
        self.place_with_gone(size, make).placed
    }

    /// A heap and an offset in it, never placed before, for a buffer of
    /// `size` bytes, made by `make` if the last does not hold it; `None`
    /// for a copy to commit on its own.
    #[cfg(test)]
    fn place_with_gone(&mut self, size: u64, make: impl FnOnce() -> Option<H>) -> Placing<H> {
        self.place_sized(size, HEAP, make)
    }

    fn place_sized(&mut self, size: u64, heap_bytes: u64, make: impl FnOnce() -> Option<H>) -> Placing<H> {
        let mut out = Placing { placed: None, gone: None };
        if size == 0 || size > LARGEST {
            return out;
        }
        let bytes = size.next_multiple_of(ALIGN);
        let counts = self.counts;
        if let Some(n) = self.now.as_mut()
            && let Some((at, end)) = fit_in(n.next, bytes, n.book.heap_bytes)
        {
            n.next = end;
            n.idle_since = None;
            counts.live.fetch_add(bytes, Relaxed);
            let placed = Placed {
                book: Some(n.book.clone()),
                bytes,
            };
            out.placed = Some((n.heap.clone(), at, placed));
            return out;
        }
        // Release the book before checking the budget. The last placed
        // copy, if any, still keeps its share of the accounting alive.
        out.gone = self.now.take().map(|n| n.heap);
        if !may_grow(counts.live.load(Relaxed), counts.kept.load(Relaxed), bytes, heap_bytes) {
            return out;
        }
        let Some((at, end)) = fit_in(0, bytes, heap_bytes) else { return out };
        let Some(heap) = make() else { return out };
        counts.kept.fetch_add(heap_bytes, Relaxed);
        let book = Arc::new(Book { counts, heap_bytes });
        counts.live.fetch_add(bytes, Relaxed);
        let placed = Placed {
            book: Some(book.clone()),
            bytes,
        };
        self.now = Some(Now {
            idle_since: None,
            heap: heap.clone(),
            next: end,
            book,
            pressure_epoch: PRESSURE_EPOCH.load(Relaxed),
        });
        out.placed = Some((heap, at, placed));
        out
    }
}

// The two heap types have different budgets and mapping requirements.
// Do not let system memory occupancy prevent a VRAM allocation or vice
// versa. A slab never reuses a range, so a partial copy still starts zeroed.
static SHARED_COUNTS: Counts = Counts {
    live: AtomicU64::new(0),
    kept: AtomicU64::new(0),
    reserved: AtomicU64::new(0),
};
static SLABS: Mutex<Slabs<ID3D12Heap>> = Mutex::new(Slabs { counts: &COUNTS, now: None });
// Uploaded buffer objects have a different lifetime from title-memory copies.
static UPLOADED: Mutex<Slabs<ID3D12Heap>> = Mutex::new(Slabs { counts: &COUNTS, now: None });
static SHARED: Mutex<Slabs<ID3D12Heap>> = Mutex::new(Slabs { counts: &SHARED_COUNTS, now: None });

// Adapted from the archived GBTHEFLASH 0.8 copy-slab allocator.
static REUSE_COUNTS: Counts = Counts { live: AtomicU64::new(0), kept: AtomicU64::new(0), reserved: AtomicU64::new(0) };
struct ReuseBook { counts: &'static Counts, capacity: u64, published: bool }
impl Drop for ReuseBook {
    fn drop(&mut self) {
        if self.published { self.counts.kept.fetch_sub(self.capacity, Relaxed); }
        self.counts.reserved.fetch_sub(self.capacity, Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PoolKind {
    Owned,
    Uploaded,
}

struct ReuseHeap<H> {
    id: u64,
    heap: H,
    size: u64,
    zeroed_hwm: u64,
    free: BTreeMap<u64, u64>,
    live_bytes: u64,
    free_bytes: u64,
    empty_since: Option<u64>,
    _book: ReuseBook,
}

impl<H> ReuseHeap<H> {
    fn candidate(&self, bytes: u64, can_zero: bool) -> Option<u64> {
        if self.size - self.zeroed_hwm >= bytes {
            return Some(self.zeroed_hwm);
        }
        if !can_zero {
            return None;
        }
        self.free.iter().find_map(|(&at, &len)| (len >= bytes).then_some(at))
    }

    fn take(&mut self, offset: u64, bytes: u64) -> bool {
        let needs_zero = offset < self.zeroed_hwm;
        if needs_zero {
            let len = self.free.remove(&offset).unwrap();
            if len > bytes {
                self.free.insert(offset + bytes, len - bytes);
            }
        } else {
            self.zeroed_hwm += bytes;
        }
        self.empty_since = None;
        self.live_bytes += bytes;
        self.free_bytes -= bytes;
        needs_zero
    }

    fn give(&mut self, mut offset: u64, bytes: u64) {
        let mut len = bytes;
        if let Some((&at, &prev)) = self.free.range(..offset).next_back()
            && at + prev == offset
        {
            self.free.remove(&at);
            offset = at;
            len += prev;
        }
        if let Some(next) = self.free.remove(&(offset + len)) {
            len += next;
        }
        self.free.insert(offset, len);
        self.live_bytes -= bytes;
        self.free_bytes += bytes;
        if self.live_bytes == 0 {
            self.empty_since = Some(crate::host::now_ms());
        }
    }
}

struct ReuseSlabs<H> {
    pools: Mutex<[Vec<ReuseHeap<H>>; 2]>,
    counts: &'static Counts,
    over_budget: fn() -> bool,
}

static REUSE_SLABS: ReuseSlabs<ID3D12Heap> = ReuseSlabs::new(&REUSE_COUNTS, over_budget);

fn over_budget() -> bool {
    NEXT_HEAP.load(Relaxed) == PRESSURE_HEAP
}

fn reuse_capacity(tight: bool) -> u64 {
    if tight { 4 << 20 } else { 8 << 20 }
}

impl<H> ReuseSlabs<H> {
    const fn new(counts: &'static Counts, over_budget: fn() -> bool) -> Self {
        Self { pools: Mutex::new([Vec::new(), Vec::new()]), counts, over_budget }
    }

    fn sweep(&self, idle: impl Fn(u64) -> bool) {
        let mut gone = Vec::new();
        let Ok(mut pools) = self.pools.try_lock() else { return };
        for pool in pools.iter_mut() {
            gone.extend(pool.extract_if(.., |h| h.empty_since.is_some_and(&idle)));
        }
        drop(pools);
        drop(gone);
    }
}

impl<H: Clone> ReuseSlabs<H> {
    fn allocate(
        &'static self, pool: PoolKind, size: u64, capacity: u64, can_zero: bool,
        allow: impl FnOnce(u64) -> bool, make: impl FnOnce(u64) -> Option<H>,
    ) -> Option<Slot<H>> {
        if size == 0 || size > LARGEST {
            return None;
        }
        let bytes = size.next_multiple_of(ALIGN);
        let counts = self.counts;
        let place = |heaps: &mut Vec<ReuseHeap<H>>| {
            // Minimum free space among fitting heaps, without sorting or
            // making a temporary vector on every allocation.
            let (h, offset) = heaps.iter_mut()
                .filter(|h| h.free_bytes >= bytes)
                .filter_map(|h| h.candidate(bytes, can_zero).map(|at| (h, at)))
                .min_by_key(|(h, _)| h.free_bytes)?;
            let needs_zero = h.take(offset, bytes);
            counts.live.fetch_add(bytes, Relaxed);
            Some(Slot { slabs: self, pool, heap: h.heap.clone(), heap_id: h.id, offset, bytes, needs_zero })
        };
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = place(&mut pools[pool as usize]) {
            return Some(hit);
        }
        if !may_grow(counts.live.load(Relaxed), counts.reserved.load(Relaxed), bytes, capacity)
            || !allow(capacity)
        {
            return None;
        }
        counts.reserved.fetch_add(capacity, Relaxed);
        let mut book = ReuseBook { counts, capacity, published: false };
        drop(pools);
        let heap = make(capacity)?;
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[pool as usize];
        if let Some(hit) = place(heaps) {
            drop(pools);
            drop(heap);
            return Some(hit);
        }
        counts.kept.fetch_add(capacity, Relaxed);
        book.published = true;
        heaps.push(ReuseHeap {
            id: crate::host::fresh_id(), heap, size: capacity, zeroed_hwm: 0,
            free: BTreeMap::new(), live_bytes: 0, free_bytes: capacity,
            empty_since: None, _book: book,
        });
        place(heaps)
    }
}

/// Moved into the COM tag on success. Failed resource creation returns
/// the reservation synchronously. The heap reference outlives the return.
struct Slot<H: 'static> {
    slabs: &'static ReuseSlabs<H>,
    pool: PoolKind,
    heap: H,
    heap_id: u64,
    offset: u64,
    bytes: u64,
    needs_zero: bool,
}

impl<H> Drop for Slot<H> {
    fn drop(&mut self) {
        let mut pools = self.slabs.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[self.pool as usize];
        let Some(index) = heaps.iter().position(|h| h.id == self.heap_id) else { return };
        heaps[index].give(self.offset, self.bytes);
        self.slabs.counts.live.fetch_sub(self.bytes, Relaxed);
        if heaps[index].live_bytes != 0 {
            return;
        }
        let other = heaps.iter().position(|h| h.id != self.heap_id && h.live_bytes == 0);
        let gone = other.is_some().then(|| heaps.swap_remove(index));
        drop(pools);
        drop(gone);
        if !(self.slabs.over_budget)() {
            return;
        }
        // Reclaim the last empty spare when tight and over budget, querying
        // cardmem outside the pool lock to preserve lock ordering.
        let mut pools = self.slabs.pools.lock().unwrap_or_else(|e| e.into_inner());
        let heaps = &mut pools[self.pool as usize];
        let spare = heaps.iter().position(|h| h.live_bytes == 0).map(|i| heaps.swap_remove(i));
        drop(pools);
        drop(spare);
    }
}

const SLOT_TAG_GUID: GUID = GUID::from_u128(0x5a91_6b22_1939_4f86_a8da_561b_e265_cd84);

#[repr(C)]
struct SlotTag<H: 'static> {
    methods: &'static IUnknown_Vtbl,
    refs: AtomicU32,
    slot: Slot<H>,
}

impl<H: Send + Sync> SlotTag<H> {
    const METHODS: IUnknown_Vtbl = IUnknown_Vtbl {
        QueryInterface: Self::query, AddRef: Self::add_ref, Release: Self::release,
    };

    fn unknown(slot: Slot<H>) -> IUnknown {
        let tag = Box::new(Self { methods: &Self::METHODS, refs: AtomicU32::new(1), slot });
        // SAFETY: repr(C) with the IUnknown vtable first, one owned reference.
        unsafe { IUnknown::from_raw(Box::into_raw(tag).cast()) }
    }

    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        use windows::Win32::Foundation::{E_NOINTERFACE, E_POINTER, S_OK};
        if out.is_null() {
            return E_POINTER;
        }
        // SAFETY: the caller supplies a live tag and interface pointers.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Self::add_ref(this);
                *out = this;
                return S_OK;
            }
            *out = std::ptr::null_mut();
        }
        E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live tag of this vtable's type.
        unsafe { &*this.cast::<Self>() }.refs.fetch_add(1, Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: this call consumes one owned tag reference.
        let left = unsafe { &*this.cast::<Self>() }.refs.fetch_sub(1, AcqRel) - 1;
        if left == 0 {
            // SAFETY: last reference to the Box allocated by unknown.
            let tag = unsafe { Box::from_raw(this.cast::<Self>()) };
            // Slot owns both the range and the heap. A new copy-queue clear
            // must wait for every submission that could still use these bytes.
            crate::host::retire(tag.slot);
        }
        left
    }
}

struct ZeroSource {
    buffer: ID3D12Resource,
    seed: Mutex<Option<ID3D12Resource>>,
}

static ZERO_SOURCE: OnceLock<Option<ZeroSource>> = OnceLock::new();
static PENDING_ZEROS: Mutex<Vec<(ID3D12Resource, u64)>> = Mutex::new(Vec::new());
static ZEROS_WAITING: AtomicBool = AtomicBool::new(false);
// A rejected COM tag cannot safely be returned to the allocator. Stop
// creating reusable slots in this session rather than quarantining a new
// slot every time a driver consistently refuses the tag.
static REUSE_TAG_FAILED: AtomicBool = AtomicBool::new(false);

enum TagInstallFailure<T, E> {
    Disabled(T),
    Refused(E),
}

fn try_install_tag<T, E>(
    failed: &AtomicBool,
    tag: T,
    attach: impl FnOnce(&T) -> Result<(), E>,
) -> Result<(), TagInstallFailure<T, E>> {
    if failed.load(Acquire) {
        return Err(TagInstallFailure::Disabled(tag));
    }
    if let Err(error) = attach(&tag) {
        failed.store(true, Release);
        // The driver may have retained a reference despite the error. Keep
        // this tag and its slot alive for the session, even if so.
        std::mem::forget(tag);
        return Err(TagInstallFailure::Refused(error));
    }
    Ok(())
}

pub(crate) fn zero_source() -> Option<&'static ID3D12Resource> {
    ZERO_SOURCE.get_or_init(|| {
        use crate::hostmem::Pool;
        let host = crate::host::host()?;
        let buffer = host.uav_buffer(Pool::Copies, LARGEST)?;
        let (seed, data) = host.upload_buffer(Pool::Copies, LARGEST)?;
        if data.is_null() { return None; }
        // SAFETY: the upload allocation is mapped for its whole width, and
        // only this producer owns it until the initialized source is published.
        unsafe {
            data.write_bytes(0, LARGEST as usize);
            seed.Unmap(0, None);
        }
        Some(ZeroSource { buffer, seed: Mutex::new(Some(seed)) })
    }).as_ref().map(|source| &source.buffer)
}

fn take_seed<T>(seed: &Mutex<Option<T>>) -> Option<T> {
    seed.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Only the serialized host submission path may take the seed. It copies
/// it to the DEFAULT source on the copy queue before sending any slot clears.
pub(crate) fn take_zero_seed() -> Option<(ID3D12Resource, u64)> {
    take_seed(&ZERO_SOURCE.get()?.as_ref()?.seed).map(|seed| (seed, LARGEST))
}

fn queue_zero<T>(pending: &Mutex<Vec<(T, u64)>>, waiting: &AtomicBool, needs_zero: bool, dst: &T, size: u64)
where T: Clone {
    if needs_zero {
        let mut queue = pending.lock().unwrap_or_else(|e| e.into_inner());
        queue.push((dst.clone(), size));
        waiting.store(true, Release);
    }
}

pub(crate) fn zeros_waiting() -> bool {
    ZEROS_WAITING.load(Acquire)
}

pub(crate) fn take_pending_zeros() -> Vec<(ID3D12Resource, u64)> {
    let mut queue = PENDING_ZEROS.lock().unwrap_or_else(|e| e.into_inner());
    ZEROS_WAITING.store(false, Release);
    std::mem::take(&mut *queue)
}

fn reuse_buffer(size: u64, pool: PoolKind) -> Option<(ID3D12Resource, Placed)> {
    if REUSE_TAG_FAILED.load(Acquire) {
        return None;
    }
    let host = crate::host::host()?;
    let tight = crate::cardmem::tight_budget();
    let slot = REUSE_SLABS.allocate(
        pool, size, reuse_capacity(tight), !matches!(ZERO_SOURCE.get(), Some(None)),
        |_| true,
        |cap| make(false, cap),
    )?;
    if REUSE_TAG_FAILED.load(Acquire) {
        return None;
    }
    let needs_zero = slot.needs_zero;
    if needs_zero {
        zero_source()?;
    }
    let buffer = match pool {
        PoolKind::Owned => host.owned_title_buffer(size, Some((&slot.heap, slot.offset)))?,
        PoolKind::Uploaded => host.uav_buffer_from(&slot.heap, slot.offset, size)?,
    };
    let unknown = SlotTag::unknown(slot);
    // SAFETY: the resource retains the tag through its final COM release.
    match try_install_tag(&REUSE_TAG_FAILED, unknown, |tag| unsafe { buffer.SetPrivateDataInterface(&SLOT_TAG_GUID, tag) }) {
        Ok(()) => {}
        Err(TagInstallFailure::Refused(error)) => {
            tracing::warn!(%error, "copy slab tag refused, quarantined slot and disabled further reuse for this session");
            return None;
        }
        Err(TagInstallFailure::Disabled(tag)) => {
            // No tag attachment was attempted. Destroy the unpublished
            // resource before returning the unused reservation.
            drop(buffer);
            drop(tag);
            return None;
        }
    }
    // Clear only the resource width. Padding to the next slot is inaccessible.
    queue_zero(&PENDING_ZEROS, &ZEROS_WAITING, needs_zero, &buffer, size);
    crate::host::note_buffer("unordered access", &buffer, size);
    Some((buffer, Placed { book: None, bytes: 0 }))
}

pub(crate) fn owned_buffer(size: u64) -> Option<(ID3D12Resource, Placed)> {
    if !enabled() || size == 0 || size > LARGEST {
        return None;
    }
    if reuse_enabled() {
        if let Some(hit) = reuse_buffer(size, PoolKind::Owned) {
            return Some(hit);
        }
        // An ordinary placement failure uses a committed copy as before. A
        // tag failure disables reuse and falls back to the fresh-range path.
        if !REUSE_TAG_FAILED.load(Acquire) {
            return None;
        }
    }
    let (heap, offset, placed) = place(size)?;
    let buffer = crate::host::host()?.owned_title_buffer(size, Some((&heap, offset)))?;
    crate::poolheap::hold(&buffer, &heap).then_some((buffer, placed))
}

// Only release the allocator's own reference. Resource-held heap
// references survive until the resource is actually retired.
pub(crate) fn trim_idle_card(now: u64, idle_ms: u64) {
    trim_idle(&SLABS, now, idle_ms);
    trim_idle(&UPLOADED, now, idle_ms);
    REUSE_SLABS.sweep(|since| now.saturating_sub(since) >= idle_ms);
}

/// Free the allocator's own system-memory heap under RAM pressure too.
pub(crate) fn trim_idle_shared(now: u64, idle_ms: u64) {
    trim_idle(&SHARED, now, idle_ms);
}

/// Placed bytes still tracked by shadows and the bytes of slabs they keep.
/// The actual COM resource/heap may live longer, so these are ownership
/// counters, separate from the hostmem committed heap counters.
pub(crate) fn figures() -> [[u64; 2]; 2] {
    let [mut card, shared] = [&COUNTS, &SHARED_COUNTS].map(|c| [c.live.load(Relaxed), c.kept.load(Relaxed)]);
    card[0] += REUSE_COUNTS.live.load(Relaxed);
    card[1] += REUSE_COUNTS.kept.load(Relaxed);
    [card, shared]
}

fn trim_idle<H>(pool: &Mutex<Slabs<H>>, now: u64, idle_ms: u64) {
    let Ok(mut slabs) = pool.try_lock() else { return };
    let Some(current) = slabs.now.as_mut() else { return };
    if Arc::strong_count(&current.book) != 1 {
        current.idle_since = None;
        return;
    }
    if now.saturating_sub(*current.idle_since.get_or_insert(now)) < idle_ms {
        return;
    }
    let retired = slabs.now.take();
    drop(slabs);
    drop(retired);
}

/// Owned-copy slab placement defaults on (VGLALALA, gbtheflash#1634).
fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::perf_flags::env_bool(&ON, "GBTHEFLASH_COPY_SLAB", "owned-copy slab heaps")
}

// Opt in while validating the actual PortGB queue implementation separately
// from the upstream allocator. The original fresh-zeroed path remains usable.
fn reuse_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("GBTHEFLASH_COPY_SLAB_REUSE").as_deref() == Ok("1");
        tracing::info!(on, "owned-copy slabs: reusable GPU-zeroed slots");
        on
    }) && !REUSE_TAG_FAILED.load(Acquire)
}

/// A fresh range for an owned copy, or None to commit on its own.
pub(crate) fn place(size: u64) -> Option<(ID3D12Heap, u64, Placed)> {
    place_default(&SLABS, size)
}

fn place_default(slabs: &Mutex<Slabs<ID3D12Heap>>, size: u64) -> Option<(ID3D12Heap, u64, Placed)> {
    if !enabled() || size == 0 || size > LARGEST { return None; }
    let out = {
        let mut slabs = slabs.lock().unwrap_or_else(|e| e.into_inner());
        let limit = NEXT_HEAP.load(Relaxed);
        let previous = slabs.now.as_ref().map(|n| (n.book.heap_bytes, n.pressure_epoch));
        let capacity = growth_capacity(limit, size, previous, PRESSURE_EPOCH.load(Relaxed));
        slabs.place_sized(size, capacity, || make(false, capacity))
    };
    drop(out.gone);
    out.placed
}

fn place_owned<H: Clone>(
    slabs: &Mutex<Slabs<H>>,
    size: u64,
    enabled: bool,
    make: impl FnOnce() -> Option<H>,
) -> Option<(H, u64, Placed)> {
    place_owned_sized(slabs, size, enabled, HEAP, make)
}

fn place_owned_sized<H: Clone>(
    slabs: &Mutex<Slabs<H>>, size: u64, enabled: bool, heap_bytes: u64,
    make: impl FnOnce() -> Option<H>,
) -> Option<(H, u64, Placed)> {
    if !enabled {
        return None;
    }
    let out = slabs.lock().unwrap_or_else(|e| e.into_inner()).place_sized(size, heap_bytes, make);
    drop(out.gone);
    out.placed
}

/// Adapted from gbtheflashcity/gbtheflash#5400. Retain the heap on the resource
/// itself before publishing it, including when it is a staging buffer
/// whose lifetime can extend past the shadow's.
pub(crate) fn shadow_buffer(size: u64, shared: bool) -> Option<(windows::Win32::Graphics::Direct3D12::ID3D12Resource, Placed)> {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if size == 0 || size > LARGEST || !crate::perf_flags::env_bool(&ON, "GBTHEFLASH_SHADOW_SLABS", "pool small shadow buffers") {
        return None;
    }
    if !shared && enabled() && reuse_enabled() {
        if let Some(hit) = reuse_buffer(size, PoolKind::Uploaded) {
            return Some(hit);
        }
        if !REUSE_TAG_FAILED.load(Acquire) {
            return None;
        }
    }
    let (heap, offset, placed) = if shared {
        place_owned(&SHARED, size, true, || make(true, HEAP))?
    } else {
        place_default(&UPLOADED, size)?
    };
    let buffer = crate::host::host()?.uav_buffer_from(&heap, offset, size)?;
    if !crate::poolheap::hold(&buffer, &heap) {
        return None;
    }
    crate::host::note_buffer(if shared { "shared" } else { "unordered access" }, &buffer, size);
    Some((buffer, placed))
}

fn properties(shared: bool) -> D3D12_HEAP_PROPERTIES {
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_CPU_PAGE_PROPERTY_WRITE_BACK, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0,
    };
    if shared {
        D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_CUSTOM,
            CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
            MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
            ..Default::default()
        }
    } else {
        D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }
    }
}

fn make(shared: bool, heap_bytes: u64) -> Option<ID3D12Heap> {
    let host = crate::host::host()?;
    let counts = if shared { &SHARED_COUNTS } else { &COUNTS };
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: heap_bytes,
        Properties: properties(shared),
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { host.device.CreateHeap(&desc, &mut heap) };
    let Some(heap) = made.as_ref().ok().and(heap) else {
        static SAID: [std::sync::Once; 2] = [const { std::sync::Once::new() }; 2];
        SAID[usize::from(shared)].call_once(|| {
            tracing::warn!(error = ?made.err(), shared, "host copies: no heap to place them in: each is made on its own (said once)")
        });
        return None;
    };
    crate::hostmem::heap(crate::hostmem::Pool::Copies, &heap);
    crate::host::name(&heap, || if shared { "shared buffer copies".to_owned() } else { "GPU buffer copies".to_owned() });
    tracing::debug!(
        shared,
        heap_bytes,
        live_mb = counts.live.load(Relaxed) >> 20,
        kept_mb = (counts.kept.load(Relaxed) + heap_bytes) >> 20,
        "host copies: a heap made for buffer copies"
    );
    Some(heap)
}

#[cfg(test)]
mod tests {
    #[test]
    fn explicit_zero_seed_is_drained_only_once() {
        let seed = Mutex::new(Some(42));
        let taken = AtomicU64::new(0);
        std::thread::scope(|scope| {
            for _ in 0..16 {
                scope.spawn(|| {
                    if let Some(value) = take_seed(&seed) {
                        assert_eq!(value, 42);
                        taken.fetch_add(1, Relaxed);
                    }
                });
            }
        });
        assert_eq!(taken.load(Relaxed), 1);
        assert!(take_seed(&seed).is_none());
    }

    #[test]
    fn rejected_tag_latches_and_only_the_failed_attachment_is_quarantined() {
        struct TagProbe<'a>(&'a AtomicU64);
        impl Drop for TagProbe<'_> {
            fn drop(&mut self) { self.0.fetch_add(1, Relaxed); }
        }
        let failed = AtomicBool::new(false);
        let attempted = AtomicU64::new(0);
        let dropped = AtomicU64::new(0);
        for i in 0..32 {
            match try_install_tag(&failed, TagProbe(&dropped), |_| {
                attempted.fetch_add(1, Relaxed);
                Err("rejected")
            }) {
                Err(TagInstallFailure::Refused(error)) => {
                    assert_eq!(i, 0);
                    assert_eq!(error, "rejected");
                }
                Err(TagInstallFailure::Disabled(tag)) => {
                    assert_ne!(i, 0);
                    drop(tag);
                }
                Ok(()) => panic!("unexpected tag attachment"),
            }
            assert!(failed.load(Acquire));
        }
        assert_eq!(attempted.load(Relaxed), 1);
        assert_eq!(dropped.load(Relaxed), 31);
    }

    fn reusable<H>(over: fn() -> bool) -> &'static ReuseSlabs<H> {
        Box::leak(Box::new(ReuseSlabs::new(counts(), over)))
    }

    fn slot(slabs: &'static ReuseSlabs<u64>, pool: PoolKind, bytes: u64) -> Slot<u64> {
        slabs.allocate(pool, bytes, 4 * ALIGN, true, |_| true, |_| Some(crate::host::fresh_id())).unwrap()
    }

    #[test]
    fn reused_slot_queues_zero_and_virgin_slot_does_not() {
        let slabs = reusable(|| false);
        let pending = Mutex::new(Vec::new());
        let waiting = AtomicBool::new(false);
        let first = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        let id = first.heap_id;
        drop(first);
        let tail = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        assert_eq!((tail.heap_id, tail.offset), (id, 2 * ALIGN));
        queue_zero(&pending, &waiting, tail.needs_zero, &tail.offset, tail.bytes);
        assert!(!waiting.load(Acquire));
        // A failed zero-source allocation disables reuse, including holes
        // large enough for the request.
        assert!(slabs.allocate(PoolKind::Owned, ALIGN, 4 * ALIGN, false, |_| false, |_| unreachable!()).is_none());
        let reused = slot(slabs, PoolKind::Owned, ALIGN);
        assert_eq!((reused.heap_id, reused.offset), (id, 0));
        queue_zero(&pending, &waiting, reused.needs_zero, &reused.offset, reused.bytes);
        assert!(waiting.load(Acquire));
        assert_eq!(*pending.lock().unwrap(), [(0, ALIGN)]);
        let split = slot(slabs, PoolKind::Owned, ALIGN);
        assert_eq!((split.heap_id, split.offset, split.needs_zero), (id, ALIGN, true));
    }

    #[test]
    fn retained_range_does_not_force_growth_when_other_slots_retire() {
        let slabs = reusable(|| false);
        let retained = slot(slabs, PoolKind::Owned, ALIGN);
        let heap_id = retained.heap_id;
        let mut reused = 0;
        for i in 0..32 {
            let temporary = slot(slabs, PoolKind::Owned, 3 * ALIGN);
            assert_eq!(temporary.heap_id, heap_id);
            assert_eq!(temporary.offset, ALIGN);
            assert_eq!(temporary.needs_zero, i != 0);
            if temporary.needs_zero { reused += temporary.bytes; }
            drop(temporary);
            assert_eq!(slabs.counts.kept.load(Relaxed), 4 * ALIGN);
            assert_eq!(slabs.counts.live.load(Relaxed), ALIGN);
        }
        assert_eq!(reused, 31 * 3 * ALIGN);
        drop(retained);
        slabs.sweep(|_| true);
        assert_eq!(slabs.counts.kept.load(Relaxed), 0);
    }

    #[test]
    fn slot_only_returns_after_last_ref_drop_and_coalesces_off_lock() {
        let slabs = reusable(|| false);
        let a = slot(slabs, PoolKind::Owned, ALIGN);
        let b = slot(slabs, PoolKind::Owned, ALIGN);
        let id = b.heap_id;
        let c = slot(slabs, PoolKind::Owned, 2 * ALIGN);
        let resource = SlotTag::unknown(b);
        let descriptor = resource.cast::<IUnknown>().unwrap();
        let list = descriptor.clone();
        drop((a, c, resource, descriptor, Placed { book: None, bytes: 0 }));
        assert_eq!(slabs.counts.live.load(Relaxed), ALIGN);
        assert!(slabs.allocate(PoolKind::Owned, 3 * ALIGN, 4 * ALIGN, true, |_| false, |_| unreachable!()).is_none());
        drop(list);
        assert_eq!(slabs.counts.live.load(Relaxed), 0);
        let all = slot(slabs, PoolKind::Owned, 4 * ALIGN);
        assert_eq!((all.heap_id, all.offset, all.needs_zero), (id, 0, true));
        slabs.sweep(|_| true);
        assert_eq!(slabs.counts.kept.load(Relaxed), 4 * ALIGN);
        drop(all);
        slabs.sweep(|_| false);
        assert_eq!(slabs.counts.kept.load(Relaxed), 4 * ALIGN);
        slabs.sweep(|_| true);
        assert_eq!(slabs.counts.reserved.load(Relaxed), 0);
    }

    struct Probe(&'static ReuseSlabs<Arc<Probe>>, Arc<AtomicU64>);

    impl Drop for Probe {
        fn drop(&mut self) {
            assert!(self.0.pools.try_lock().is_ok(), "final heap release under lock");
            self.1.fetch_add(1, Relaxed);
        }
    }

    #[test]
    fn fullest_heap_first_drains_sparse_heaps_and_releases_empty_off_lock() {
        let slabs = reusable(|| false);
        let releases = Arc::new(AtomicU64::new(0));
        let take = |n| slabs.allocate(PoolKind::Uploaded, n * ALIGN, 4 * ALIGN, true, |_| true,
            |_| Some(Arc::new(Probe(slabs, releases.clone())))).unwrap();
        let sparse = take(1);
        let gone = take(3);
        let full = take(3);
        drop(gone);
        let fill = take(1);
        assert_eq!(fill.heap_id, full.heap_id);
        assert_ne!(fill.heap_id, sparse.heap_id);
        drop(sparse);
        assert_eq!(releases.load(Relaxed), 0);
        drop((full, fill));
        assert_eq!(releases.load(Relaxed), 1);
        assert_eq!(slabs.counts.kept.load(Relaxed), 4 * ALIGN);
        slabs.sweep(|_| true);
        assert_eq!(releases.load(Relaxed), 2);
        assert_eq!(slabs.counts.reserved.load(Relaxed), 0);
    }

    #[test]
    fn reuse_growth_rolls_back_failure_and_losing_creator_off_lock() {
        let slabs = reusable(|| false);
        let c = slabs.counts;
        let releases = Arc::new(AtomicU64::new(0));
        let make = || Some(Arc::new(Probe(slabs, releases.clone())));
        let cap = 4 * ALIGN;
        assert!(slabs.allocate(PoolKind::Owned, ALIGN, cap, true, |_| true, |_| None).is_none());
        assert_eq!(c.reserved.load(Relaxed), 0);
        let mut peer = None;
        let hit = slabs.allocate(PoolKind::Owned, ALIGN, cap, true, |_| true, |_| {
            assert!(slabs.pools.try_lock().is_ok());
            assert_eq!(c.reserved.load(Relaxed), cap);
            peer = slabs.allocate(PoolKind::Owned, ALIGN, cap, true, |_| true, |_| make());
            assert_eq!((c.reserved.load(Relaxed), c.kept.load(Relaxed)), (2 * cap, cap));
            make()
        }).unwrap();
        assert_eq!((c.reserved.load(Relaxed), c.kept.load(Relaxed)), (cap, cap));
        assert_eq!(releases.load(Relaxed), 1);
        let peer = peer.unwrap();
        assert_eq!(hit.heap_id, peer.heap_id);
        assert_ne!(hit.offset, peer.offset);
        drop((hit, peer));
        slabs.sweep(|_| true);
        assert_eq!(releases.load(Relaxed), 2);
    }

    #[test]
    fn owned_and_uploaded_never_share_a_heap() {
        let slabs = reusable(|| false);
        let owned = slot(slabs, PoolKind::Owned, ALIGN);
        let uploaded = slot(slabs, PoolKind::Uploaded, ALIGN);
        assert_ne!(owned.heap, uploaded.heap);
        assert_ne!(owned.heap_id, uploaded.heap_id);
        drop((owned, uploaded));
        assert_eq!(slabs.counts.kept.load(Relaxed), 8 * ALIGN);
    }

    #[test]
    #[ignore = "requires a D3D12 hardware device, run alone"]
    fn reuse_slot_zero_fill_clears_prior_bytes_on_d3d12() {
        use crate::hostmem::Pool;
        // Match the project's other physical-device tests: initialize the
        // same D3D12 host in offline mode, without presentation plugins.
        // Windows builds needing Agility require GBTHEFLASH_TEST_AGILITY=1.
        let host = crate::host::offline_host().expect("D3D12 adapter (build tests with GBTHEFLASH_TEST_AGILITY=1)");
        let (upload, data) = host.upload_buffer(Pool::Copies, LARGEST).unwrap();
        let readback = host.read_back_buffer(Pool::Copies, LARGEST).unwrap();
        // SAFETY: the mapped upload is CPU-owned until the first copy.
        unsafe { data.write_bytes(0xa5, LARGEST as usize) };
        let check = |expected: u8| {
            let mut data = std::ptr::null_mut();
            // SAFETY: the test copy helper waits for the entire transfer.
            unsafe {
                readback.Map(0, None, Some(&mut data)).unwrap();
                let matches = std::slice::from_raw_parts(data.cast::<u8>(), LARGEST as usize)
                    .iter().all(|&v| v == expected);
                readback.Unmap(0, None);
                assert!(matches, "expected every byte to be {expected:#x}");
            }
        };
        // Exercise both creation APIs: legacy COMMON uploaded buffers and
        // enhanced-barrier GPU-owned title buffers with initial UNDEFINED.
        for pool in [PoolKind::Uploaded, PoolKind::Owned] {
            let take = || reuse_buffer(LARGEST, pool).unwrap();
            let (first, placed) = take();
            let _pins: Vec<_> = (1..reuse_capacity(crate::cardmem::tight_budget()) / LARGEST).map(|_| take()).collect();
            assert!(!zeros_waiting());
            // The heap remains live via the other placements.
            host.slab_test_copy(&first, &readback, LARGEST);
            check(0);
            host.slab_test_copy(&upload, &first, LARGEST);
            host.slab_test_copy(&first, &readback, LARGEST);
            check(0xa5);
            drop((first, placed));
            let (second, _placed) = take();
            assert!(zeros_waiting());
            host.slab_test_copy(&second, &readback, LARGEST);
            assert!(!zeros_waiting());
            check(0);
        }
    }


    #[test]
    fn pressure_growth_steps_reset_on_trim_and_mode_change() {
        use super::*;
        let epoch = 42;
        let mut previous = None;
        let mut sizes = Vec::new();
        for _ in 0..6 {
            let next = growth_capacity(PRESSURE_HEAP, ALIGN, previous, epoch);
            sizes.push(next);
            previous = Some((next, epoch));
        }
        assert_eq!(sizes, [4 * ALIGN, 8 * ALIGN, 16 * ALIGN, 32 * ALIGN, 32 * ALIGN, 32 * ALIGN]);
        assert_eq!(growth_capacity(PRESSURE_HEAP, ALIGN, None, epoch), 4 * ALIGN);
        assert_eq!(growth_capacity(PRESSURE_HEAP, ALIGN, previous, epoch + 1), 4 * ALIGN);
        assert_eq!(growth_capacity(HEAP, ALIGN, previous, epoch), HEAP);
        assert_eq!(growth_capacity(PRESSURE_HEAP, ALIGN, Some((HEAP, epoch)), epoch), 4 * ALIGN);
        assert_eq!(growth_capacity(PRESSURE_HEAP, LARGEST, None, epoch), PRESSURE_HEAP);
    }

    #[test]
    fn pressure_growth_dense_burst_reuses_tails() {
        use super::*;
        let c = counts();
        let mut slabs = Slabs { counts: c, now: None };
        let mut heaps = Vec::new();
        let mut placements = Vec::new();
        for _ in 0..64 {
            let previous = slabs.now.as_ref().map(|n| (n.book.heap_bytes, n.pressure_epoch));
            let size = growth_capacity(PRESSURE_HEAP, ALIGN, previous, PRESSURE_EPOCH.load(Relaxed));
            let placement = slabs.place_sized(ALIGN, size, || {
                heaps.push(size);
                Some(heaps.len())
            }).placed.unwrap();
            placements.push(placement);
        }
        assert_eq!(heaps, [4 * ALIGN, 8 * ALIGN, 16 * ALIGN, 32 * ALIGN, 32 * ALIGN]);
        assert_eq!(c.live.load(Relaxed), 64 * ALIGN);
        assert_eq!(c.kept.load(Relaxed), 92 * ALIGN);
        placements.truncate(1);
        slabs.now = None;
        assert_eq!(c.kept.load(Relaxed), 4 * ALIGN);
        drop(placements);
        assert_eq!((c.live.load(Relaxed), c.kept.load(Relaxed)), (0, 0));
    }

    #[test]
    fn pressure_request_sizing_bounds_pinned_tails() {
        use super::*;
        assert_eq!(heap_for_request(HEAP, ALIGN), HEAP);
        assert_eq!(heap_for_request(PRESSURE_HEAP, 1), 4 * ALIGN);
        assert_eq!(heap_for_request(PRESSURE_HEAP, ALIGN + 1), 8 * ALIGN);
        assert_eq!(heap_for_request(PRESSURE_HEAP, LARGEST), PRESSURE_HEAP);
        for size in [1, ALIGN, ALIGN + 1, LARGEST] {
            let capacity = heap_for_request(PRESSURE_HEAP, size);
            assert!(capacity >= size.next_multiple_of(ALIGN));
            assert!(capacity <= PRESSURE_HEAP && capacity.is_multiple_of(ALIGN));
        }
        let c = counts();
        let mut slabs = Slabs { counts: c, now: None };
        let capacity = heap_for_request(PRESSURE_HEAP, ALIGN);
        let first = slabs.place_sized(ALIGN, capacity, || Some(1_u32)).placed.unwrap();
        // Reuse the unplaced zeroed tail even if the next request would
        // choose a different size for a new heap.
        let next = slabs.place_sized(2 * ALIGN, PRESSURE_HEAP, || unreachable!()).placed.unwrap();
        assert_eq!((next.0, next.1), (1, ALIGN));
        slabs.now = None;
        assert_eq!(c.kept.load(Relaxed), 4 * ALIGN);
        drop((first, next));
        assert_eq!((c.kept.load(Relaxed), c.live.load(Relaxed)), (0, 0));
    }

    #[test]
    fn pressure_request_sizing_dense_allocation_tradeoff() {
        fn simulate(adaptive: bool) -> (u64, u64) {
            let c = counts();
            let mut slabs = Slabs { counts: c, now: None };
            let mut heaps = 0;
            let mut allocations = Vec::new();
            for _ in 0..64 {
                let capacity = if adaptive { heap_for_request(PRESSURE_HEAP, ALIGN) } else { PRESSURE_HEAP };
                let placed = slabs.place_sized(ALIGN, capacity, || {
                    heaps += 1;
                    Some(heaps)
                }).placed.unwrap();
                allocations.push(placed);
            }
            let kept = c.kept.load(Relaxed);
            drop(allocations);
            slabs.now = None;
            assert_eq!(c.kept.load(Relaxed), 0);
            (heaps, kept)
        }
        assert_eq!(simulate(false), (2, 4 << 20));
        assert_eq!(simulate(true), (16, 4 << 20));
    }

    #[test]
    fn pressure_slab_bounds_retention_of_one_surviving_copy() {
        use super::*;
        let c = counts();
        let mut slabs = Slabs { counts: c, now: None };
        let survivor = slabs.place_sized(ALIGN, PRESSURE_HEAP, || Some(1u32)).placed.unwrap();
        slabs.now = None;
        assert_eq!(c.live.load(Relaxed), ALIGN);
        assert_eq!(c.kept.load(Relaxed), 2 << 20);
        assert!(c.kept.load(Relaxed) < HEAP);
        drop(survivor);
        assert_eq!((c.live.load(Relaxed), c.kept.load(Relaxed)), (0, 0));
    }

    #[test]
    fn pressure_slab_tradeoff_sparse_and_dense_lifetimes() {
        fn simulate(capacity: u64, sparse: bool) -> (usize, u64, u64) {
            let c = counts();
            let mut slabs = Slabs { counts: c, now: None };
            let mut heaps = 0;
            let mut placements = Vec::new();
            for _ in 0..(4 << 20) / ALIGN {
                let placement = slabs.place_sized(ALIGN, capacity, || {
                    heaps += 1;
                    Some(heaps)
                }).placed.unwrap();
                placements.push(placement);
            }
            slabs.now = None;
            if sparse {
                placements.truncate(1);
            }
            let result = (heaps, c.live.load(Relaxed), c.kept.load(Relaxed));
            drop(placements);
            assert_eq!((c.live.load(Relaxed), c.kept.load(Relaxed)), (0, 0));
            result
        }
        assert_eq!(simulate(4 << 20, false), (1, 4 << 20, 4 << 20));
        assert_eq!(simulate(PRESSURE_HEAP, false), (2, 4 << 20, 4 << 20));
        assert_eq!(simulate(4 << 20, true), (1, ALIGN, 4 << 20));
        assert_eq!(simulate(PRESSURE_HEAP, true), (2, ALIGN, PRESSURE_HEAP));
    }
    #[test]
    fn distinct_lifetimes_use_distinct_slab_streams() {
        static COUNTS_TEST: Counts = Counts { live: AtomicU64::new(0), kept: AtomicU64::new(0), reserved: AtomicU64::new(0) };
        let a = Mutex::new(Slabs { counts: &COUNTS_TEST, now: None });
        let b = Mutex::new(Slabs { counts: &COUNTS_TEST, now: None });
        let first = place_owned_sized(&a, ALIGN, true, HEAP, || Some(1_u32)).unwrap();
        let second = place_owned_sized(&b, ALIGN, true, HEAP, || Some(2_u32)).unwrap();
        assert_eq!((first.0, first.1), (1, 0));
        assert_eq!((second.0, second.1), (2, 0));
        assert_eq!(COUNTS_TEST.live.load(Relaxed), 2 * ALIGN);
    }
    use super::*;

    #[test]
    fn pressure_heaps_keep_existing_ranges_and_account_mixed_sizes() {
        let c = counts();
        let mut slabs = Slabs { counts: c, now: None };
        let old = slabs.place_sized(LARGEST, HEAP, || Some(1u32)).placed.unwrap();
        // A pressure transition still consumes unused zeroed space in the
        // existing heap. It changes the capacity only on the next growth.
        let tail = slabs.place_sized(LARGEST, PRESSURE_HEAP, || unreachable!()).placed.unwrap();
        assert_eq!((tail.0, tail.1), (1, LARGEST));
        slabs.now.as_mut().unwrap().next = HEAP;
        let small = slabs.place_sized(LARGEST, PRESSURE_HEAP, || Some(2)).placed.unwrap();
        assert_eq!((small.0, small.1), (2, 0));
        assert_eq!(c.kept.load(Relaxed), HEAP + PRESSURE_HEAP);
        assert_eq!(fit_in(PRESSURE_HEAP - ALIGN, 2 * ALIGN, PRESSURE_HEAP), None);
        drop((old, tail));
        assert_eq!(c.kept.load(Relaxed), PRESSURE_HEAP);
        drop(small);
        slabs.now = None;
        assert_eq!((c.kept.load(Relaxed), c.live.load(Relaxed)), (0, 0));
    }

    fn counts() -> &'static Counts {
        Box::leak(Box::default())
    }

    #[test]
    fn trim_never_releases_a_held_slab_and_restarts_the_idle_clock_after_use() {
        let c = counts();
        let slabs = Mutex::new(Slabs { counts: c, now: None });
        let a = place_owned(&slabs, ALIGN, true, || Some(1u32)).unwrap();
        trim_idle(&slabs, 10_000, 1000);
        assert!(slabs.lock().unwrap().now.is_some());
        drop(a);
        trim_idle(&slabs, 11_000, 1000);
        assert_eq!(c.kept.load(Relaxed), HEAP);
        let b = place_owned(&slabs, ALIGN, true, || unreachable!()).unwrap();
        drop(b);
        trim_idle(&slabs, 12_000, 1000);
        trim_idle(&slabs, 12_999, 1000);
        assert_eq!(c.kept.load(Relaxed), HEAP);
        trim_idle(&slabs, 13_000, 1000);
        assert!(slabs.lock().unwrap().now.is_none());
        assert_eq!(c.kept.load(Relaxed), 0);
    }

    #[test]
    fn replaced_heap_releases_after_unlock_even_when_growth_fails() {
        use std::sync::Weak;

        struct Probe(Weak<Mutex<Slabs<Arc<Probe>>>>, Arc<AtomicU64>);
        impl Drop for Probe {
            fn drop(&mut self) {
                if let Some(slabs) = self.0.upgrade() {
                    assert!(slabs.try_lock().is_ok(), "heap released under the placement lock");
                    self.1.fetch_add(1, Relaxed);
                }
            }
        }

        for grow in [true, false] {
            let c = counts();
            let slabs = Arc::new(Mutex::new(Slabs { counts: c, now: None }));
            let released = Arc::new(AtomicU64::new(0));
            let make = || Arc::new(Probe(Arc::downgrade(&slabs), released.clone()));
            drop(place_owned(&slabs, ALIGN, true, || Some(make())).unwrap());
            slabs.lock().unwrap().now.as_mut().unwrap().next = HEAP;
            let next = place_owned(&slabs, ALIGN, true, || grow.then(make));
            assert_eq!(released.load(Relaxed), 1);
            assert_eq!(next.is_some(), grow);
            assert_eq!(slabs.lock().unwrap().now.is_some(), grow);
            assert_eq!(c.kept.load(Relaxed), if grow { HEAP } else { 0 });
            assert_eq!(c.live.load(Relaxed), if grow { ALIGN } else { 0 });
        }
    }

    #[test]
    fn failed_growth_preserves_outstanding_placements_and_allows_retry() {
        let c = counts();
        let slabs = Mutex::new(Slabs { counts: c, now: None });
        let old = place_owned(&slabs, ALIGN, true, || Some(1)).unwrap();
        slabs.lock().unwrap().now.as_mut().unwrap().next = HEAP;
        assert!(place_owned(&slabs, ALIGN, true, || None).is_none());
        assert_eq!((c.kept.load(Relaxed), c.live.load(Relaxed)), (HEAP, ALIGN));
        let new = place_owned(&slabs, ALIGN, true, || Some(2)).unwrap();
        assert_eq!((new.0, new.1), (2, 0));
        assert_eq!(c.kept.load(Relaxed), 2 * HEAP);
        drop(old);
        assert_eq!((c.kept.load(Relaxed), c.live.load(Relaxed)), (HEAP, ALIGN));
    }

    #[test]
    fn disabled_copy_slabs_fall_back_without_allocating_or_consuming_a_range() {
        let c = counts();
        let slabs = Mutex::new(Slabs { counts: c, now: None });
        assert!(place_owned(&slabs, ALIGN, false, || unreachable!()).is_none());
        assert!(place_owned(&slabs, ALIGN, true, || None).is_none());
        let a = place_owned(&slabs, ALIGN, true, || Some(1u32)).unwrap();
        assert!(place_owned(&slabs, ALIGN, false, || unreachable!()).is_none());
        let b = place_owned(&slabs, ALIGN, true, || unreachable!()).unwrap();
        assert_eq!((a.0, a.1, b.0, b.1), (1, 0, 1, ALIGN));
        assert_eq!((c.live.load(Relaxed), c.kept.load(Relaxed)), (2 * ALIGN, HEAP));
    }

    #[test]
    fn shared_placements_match_the_committed_buffer_mapping_and_have_their_own_budget() {
        use windows::Win32::Graphics::Direct3D12::*;
        let shared = properties(true);
        assert_eq!(shared.Type, D3D12_HEAP_TYPE_CUSTOM);
        assert_eq!(shared.CPUPageProperty, D3D12_CPU_PAGE_PROPERTY_WRITE_BACK);
        assert_eq!(shared.MemoryPoolPreference, D3D12_MEMORY_POOL_L0);
        assert_eq!(properties(false).Type, D3D12_HEAP_TYPE_DEFAULT);
        assert!(!std::ptr::eq(&COUNTS, &SHARED_COUNTS));
        assert!(shadow_buffer(0, true).is_none());
        assert!(shadow_buffer(LARGEST + 1, false).is_none());
    }

    #[test]
    fn copies_are_placed_one_after_another_on_64_kib() {
        assert_eq!(fit(0, 1), Some((0, ALIGN)));
        assert_eq!(fit(ALIGN, 3 * ALIGN), Some((ALIGN, 4 * ALIGN)));
        assert_eq!(fit(ALIGN + 1, ALIGN), Some((2 * ALIGN, 3 * ALIGN)));
    }

    #[test]
    fn a_copy_that_does_not_fit_asks_for_a_new_heap() {
        assert_eq!(fit(HEAP - ALIGN, ALIGN), Some((HEAP - ALIGN, HEAP)));
        assert_eq!(fit(HEAP - ALIGN, ALIGN + 1), None);
        assert_eq!(fit(HEAP, 1), None);
        assert_eq!(fit(u64::MAX - 1, ALIGN), None);
    }

    #[test]
    fn the_largest_copy_fits_a_fresh_heap_many_times() {
        const { assert!(LARGEST <= HEAP / 16) };
        assert_eq!(fit(0, LARGEST), Some((0, LARGEST)));
    }

    #[test]
    fn copies_and_heaps_are_counted_until_let_go() {
        let c = counts();
        let mut slabs = Slabs::<u32> {
            counts: c,
            now: None,
        };
        let a = slabs.place(1, || Some(1)).unwrap();
        let b = slabs.place(ALIGN + 1, || unreachable!()).unwrap();
        assert_eq!((a.0, a.1, b.0, b.1), (1, 0, 1, ALIGN));
        assert_eq!(
            (c.live.load(Relaxed), c.kept.load(Relaxed)),
            (3 * ALIGN, HEAP)
        );
        assert!(slabs.place(LARGEST + 1, || unreachable!()).is_none());
        drop((a, b));
        assert_eq!(c.live.load(Relaxed), 0);
        // The heap placed in now is still kept.
        assert_eq!(c.kept.load(Relaxed), HEAP);
        slabs.now = None;
        assert_eq!(c.kept.load(Relaxed), 0);
    }

    /// Places 200,000 copies of 64 KiB, the `n`th let go `life(n)` copies
    /// later (never for `None`), and checks after each that the heaps kept
    /// stay within twice the most copies alive so far, the slack and the
    /// heap being filled. Returns the copies placed, those left to commit,
    /// and the bytes of copies alive and of heaps kept at the end.
    fn churn(life: impl Fn(u32) -> Option<u32>) -> (u32, u32, u64, u64) {
        let c = counts();
        let mut slabs = Slabs::<u32> {
            counts: c,
            now: None,
        };
        let mut alive: std::collections::BTreeMap<u32, Vec<Placed>> = Default::default();
        let mut forever = Vec::new();
        let (mut placed, mut committed, mut most) = (0, 0, 0);
        for n in 0..200_000u32 {
            alive.remove(&n);
            match slabs.place(ALIGN, || Some(n)) {
                Some((_, _, p)) => {
                    placed += 1;
                    match life(n) {
                        Some(l) => alive.entry(n + l.max(1)).or_default().push(p),
                        None => forever.push(p),
                    }
                }
                None => committed += 1,
            }
            let (live, kept) = (c.live.load(Relaxed), c.kept.load(Relaxed));
            most = most.max(live);
            assert!(
                kept <= 2 * most + SLACK + HEAP,
                "kept {kept} most alive {most} at {n}"
            );
        }
        (
            placed,
            committed,
            c.live.load(Relaxed),
            c.kept.load(Relaxed),
        )
    }

    /// Copies let go after a few hundred others, as a frame's are: all are
    /// placed.
    #[test]
    fn short_lived_copies_are_all_placed() {
        let (placed, committed, _, kept) = churn(|n| Some(200 + n % 300));
        assert_eq!((placed, committed), (200_000, 0));
        // The copies of about two heaps alive at the end.
        assert!(kept <= 3 * HEAP, "kept {kept}");
    }

    /// Lifetimes from one copy to about 100,000, spread: the heaps kept stay
    /// within the bound, and every copy is placed or committed.
    #[test]
    fn staggered_lifetimes_stay_within_the_bound() {
        let (placed, committed, _, _) = churn(|n| Some(n.wrapping_mul(2_654_435_761) % 100_000));
        assert_eq!(placed + committed, 200_000);
    }

    /// One copy in seven kept for good pins every heap: past the bound the
    /// rest are committed on their own, and the heaps kept stay within it.
    #[test]
    fn copies_kept_for_good_fall_back_to_their_own_buffers() {
        let (placed, committed, _, _) = churn(|n| (n % 7 != 0).then_some(300));
        assert!(
            placed > 0 && committed > 0,
            "placed {placed} committed {committed}"
        );
    }
}
