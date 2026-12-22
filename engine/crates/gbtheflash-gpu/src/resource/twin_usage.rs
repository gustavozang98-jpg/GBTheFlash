//! Lifetime accounting for requests to depth-texture twins. A zero mask
//! means no request has been observed so far, never that a resource is safe
//! to discard. A copy request can subsequently be elided by the command list.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum TwinPart {
    Colour = 0,
    Plane = 1,
    Through = 2,
}

#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum TwinUse {
    View = 1,
    Barrier = 2,
    Copy = 4,
}

#[derive(Clone, Copy)]
struct Totals {
    counts: [[u64; 8]; 3],
    bytes: [[u64; 8]; 3],
}

impl Totals {
    const EMPTY: Self = Self { counts: [[0; 8]; 3], bytes: [[0; 8]; 3] };

    fn add(&mut self, part: usize, mask: usize, bytes: u64) {
        self.counts[part][mask] += 1;
        self.bytes[part][mask] += bytes;
    }

    fn remove(&mut self, part: usize, mask: usize, bytes: u64) {
        self.counts[part][mask] -= 1;
        self.bytes[part][mask] -= bytes;
    }
}

static TOTALS: Mutex<Totals> = Mutex::new(Totals::EMPTY);

/// The first observation of each kind moves the component between disjoint
/// buckets. Repeated requests only load a byte. The lock serializes updates
/// with snapshots and other first observations, not ordinary resource use.
pub(super) struct TwinUsage<'a> {
    bytes: [u64; 3],
    masks: [AtomicU8; 3],
    totals: &'a Mutex<Totals>,
}

impl TwinUsage<'static> {
    pub(super) fn live(bytes: [u64; 3]) -> Self {
        Self::new(bytes, &TOTALS)
    }
}

impl<'a> TwinUsage<'a> {
    fn new(bytes: [u64; 3], totals: &'a Mutex<Totals>) -> Self {
        {
            let mut t = totals.lock().unwrap_or_else(|e| e.into_inner());
            for (part, size) in bytes.into_iter().enumerate() {
                if size != 0 {
                    t.add(part, 0, size);
                }
            }
        }
        Self { bytes, masks: std::array::from_fn(|_| AtomicU8::new(0)), totals }
    }

    pub(super) fn note(&self, part: TwinPart, usage: TwinUse) {
        let part = part as usize;
        let bit = usage as u8;
        if self.bytes[part] == 0 || self.masks[part].load(Relaxed) & bit != 0 {
            return;
        }
        let mut t = self.totals.lock().unwrap_or_else(|e| e.into_inner());
        let old = self.masks[part].load(Relaxed);
        let new = old | bit;
        if old != new {
            t.remove(part, old as usize, self.bytes[part]);
            t.add(part, new as usize, self.bytes[part]);
            self.masks[part].store(new, Relaxed);
        }
    }
}

impl Drop for TwinUsage<'_> {
    fn drop(&mut self) {
        let mut t = self.totals.lock().unwrap_or_else(|e| e.into_inner());
        for part in 0..3 {
            if self.bytes[part] != 0 {
                t.remove(part, self.masks[part].load(Relaxed) as usize, self.bytes[part]);
            }
        }
    }
}

/// Rows are colour, plane, through. Columns are the bitwise combination of
/// view (1), barrier (2), copy request (4). Counts and bytes are live only.
pub(crate) fn twin_usage_snapshot() -> ([[u64; 8]; 3], [[u64; 8]; 3]) {
    let t = TOTALS.lock().unwrap_or_else(|e| e.into_inner());
    (t.counts, t.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_components_without_double_counting_and_removes_on_drop() {
        let totals = Mutex::new(Totals::EMPTY);
        let usage = TwinUsage::new([100, 0, 200], &totals);
        usage.note(TwinPart::Colour, TwinUse::View);
        usage.note(TwinPart::Colour, TwinUse::View);
        usage.note(TwinPart::Colour, TwinUse::Barrier);
        usage.note(TwinPart::Through, TwinUse::Copy);
        usage.note(TwinPart::Plane, TwinUse::Copy);
        {
            let t = totals.lock().unwrap();
            assert_eq!((t.counts[0][3], t.bytes[0][3]), (1, 100));
            assert_eq!((t.counts[2][4], t.bytes[2][4]), (1, 200));
            assert_eq!(t.counts[1], [0; 8]);
            assert_eq!(t.counts.iter().flatten().sum::<u64>(), 2);
        }
        drop(usage);
        let t = totals.lock().unwrap();
        assert_eq!(t.counts, [[0; 8]; 3]);
        assert_eq!(t.bytes, [[0; 8]; 3]);
    }

    #[test]
    fn concurrent_first_requests_and_drops_leave_no_live_bytes() {
        let totals = Mutex::new(Totals::EMPTY);
        let usage = TwinUsage::new([1024, 512, 256], &totals);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let usage = &usage;
                let totals = &totals;
                scope.spawn(move || {
                    for _ in 0..100 {
                        for part in [TwinPart::Colour, TwinPart::Plane, TwinPart::Through] {
                            for use_ in [TwinUse::View, TwinUse::Barrier, TwinUse::Copy] {
                                usage.note(part, use_);
                            }
                        }
                    }
                    for _ in 0..10 {
                        let local = TwinUsage::new([7, 0, 0], totals);
                        local.note(TwinPart::Colour, TwinUse::Copy);
                    }
                });
            }
        });
        {
            let t = totals.lock().unwrap();
            assert_eq!([t.bytes[0][7], t.bytes[1][7], t.bytes[2][7]], [1024, 512, 256]);
            assert_eq!(t.counts.iter().flatten().sum::<u64>(), 3);
        }
        drop(usage);
        let t = totals.lock().unwrap();
        assert_eq!(t.counts, [[0; 8]; 3]);
        assert_eq!(t.bytes, [[0; 8]; 3]);
    }
}
