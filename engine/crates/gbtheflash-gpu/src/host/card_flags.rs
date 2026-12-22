//! Free dwords in the GPU comparison result and ticket buffers.
//!
//! A plan owns one contiguous interval until its results have been consumed.
//! Intervals can be returned out of order. The GPU receives absolute offsets
//! into both buffers, so an interval is never reused while its plan is live.
use std::ops::Range;

pub(super) struct CardFlags {
    capacity: u32,
    free: Vec<Range<u32>>,
}

impl CardFlags {
    pub(super) fn new(bytes: u64) -> Self {
        let capacity = (bytes.min(u64::from(u32::MAX)) / 4) as u32;
        let free = if capacity == 0 { Vec::new() } else { vec![0..capacity] };
        Self { capacity, free }
    }

    /// The largest free interval. The caller holds the card-work lock until
    /// it commits the prefix actually used by the plan.
    pub(super) fn window(&self) -> Range<u32> {
        self.free.iter().max_by_key(|r| r.end - r.start).cloned().unwrap_or(0..0)
    }

    /// Reserve a prefix of a free interval. An empty plan reserves nothing.
    pub(super) fn reserve(&mut self, used: Range<u32>) {
        if used.is_empty() {
            return;
        }
        let at = self.free.partition_point(|r| r.start < used.start);
        let free = self.free.get_mut(at).expect("comparison interval is free");
        assert!(free.start == used.start && used.end <= free.end);
        if used.end == free.end {
            self.free.remove(at);
        } else {
            free.start = used.end;
        }
    }

    /// Return a completed plan's interval and coalesce both neighbours.
    pub(super) fn release(&mut self, mut used: Range<u32>) {
        if used.is_empty() {
            return;
        }
        assert!(used.end <= self.capacity);
        let mut at = self.free.partition_point(|r| r.start < used.start);
        assert!(at == 0 || self.free[at - 1].end <= used.start);
        assert!(at == self.free.len() || used.end <= self.free[at].start);
        if at > 0 && self.free[at - 1].end == used.start {
            used.start = self.free.remove(at - 1).start;
            at -= 1;
        }
        if at < self.free.len() && used.end == self.free[at].start {
            used.end = self.free.remove(at).end;
        }
        self.free.insert(at, used);
    }
}

#[cfg(test)]
mod tests {
    use super::CardFlags;

    #[test]
    fn completed_intervals_are_reused_without_touching_live_plans() {
        let mut flags = CardFlags::new(64);
        flags.reserve(0..4);
        flags.reserve(4..9);
        flags.reserve(9..12);
        flags.release(4..9);
        assert_eq!(flags.window(), 4..9);
        flags.reserve(4..7);
        flags.reserve(7..9);
        flags.release(0..4);
        flags.release(7..9);
        flags.release(9..12);
        flags.release(4..7);
        assert_eq!(flags.window(), 0..16);
        assert_eq!(flags.free.len(), 1);
    }

    #[test]
    fn randomized_lifetimes_match_a_dword_ownership_map() {
        let mut flags = CardFlags::new(4 * 257);
        let mut owners = [false; 257];
        let mut live = Vec::new();
        let mut state = 0x51f1_33bdu32;
        for _ in 0..30_000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if !live.is_empty() && state & 3 == 0 {
                let range: std::ops::Range<u32> = live.swap_remove((state as usize >> 8) % live.len());
                for i in range.clone() {
                    assert!(owners[i as usize]);
                    owners[i as usize] = false;
                }
                flags.release(range);
            } else {
                let window = flags.window();
                if window.is_empty() {
                    continue;
                }
                let len = (1 + ((state >> 8) % 19)).min(window.end - window.start);
                let range = window.start..window.start + len;
                for i in range.clone() {
                    assert!(!owners[i as usize]);
                    owners[i as usize] = true;
                }
                flags.reserve(range.clone());
                live.push(range);
            }
        }
        for range in live {
            flags.release(range);
        }
        assert_eq!(flags.window(), 0..257);
    }
}
