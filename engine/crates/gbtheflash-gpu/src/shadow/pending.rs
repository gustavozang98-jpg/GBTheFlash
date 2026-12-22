//! Ordered pending ranges with indexed removal after a flight completes.
use crate::host::{FastMap, FastSet};

type Range = (usize, usize);

#[derive(Default)]
pub(super) struct Pending {
    // Tombstones preserve declaration order. Compact when at least half of
    // the slots are empty, so the total compaction work is amortized.
    list: Vec<Option<Range>>,
    index: FastMap<Range, usize>,
    pub(super) closed: FastSet<Range>,
}

impl Pending {
    pub(super) fn contains(&self, range: &Range) -> bool {
        self.index.contains_key(range)
    }

    pub(super) fn len(&self) -> usize {
        self.index.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Range> {
        self.list.iter().filter_map(Option::as_ref)
    }

    pub(super) fn push(&mut self, range: Range) {
        let at = self.list.len();
        if let std::collections::hash_map::Entry::Vacant(entry) = self.index.entry(range) {
            entry.insert(at);
            self.list.push(Some(range));
        }
    }

    pub(super) fn closed(&self, range: &Range) -> bool {
        !self.closed.is_empty() && self.closed.contains(range)
    }

    pub(super) fn remove_many(&mut self, ranges: &[Range]) {
        for range in ranges {
            if let Some(at) = self.index.remove(range) {
                self.list[at] = None;
                self.closed.remove(range);
            }
        }
        if self.list.len() >= 64 && self.index.len() <= self.list.len() / 2 {
            self.list.retain(Option::is_some);
            for (at, range) in self.list.iter().enumerate() {
                self.index.insert(range.expect("compacted range"), at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removal_keeps_order_and_closed_state_through_compaction() {
        let mut p = Pending::default();
        for i in 0..200 {
            p.push((i, i + 1));
            p.push((i, i + 1));
            if i % 2 == 0 { p.closed.insert((i, i + 1)); }
        }
        let removed: Vec<_> = (0..140).map(|i| (i, i + 1)).collect();
        p.remove_many(&removed);
        p.remove_many(&removed);
        assert_eq!(p.len(), 60);
        assert_eq!(p.iter().copied().collect::<Vec<_>>(), (140..200).map(|i| (i, i + 1)).collect::<Vec<_>>());
        assert!(!p.closed(&(0, 1)));
        assert!(p.closed(&(140, 141)));
        p.push((0, 1));
        assert_eq!(p.iter().last(), Some(&(0, 1)));
        assert!(!p.closed(&(0, 1)));
    }
}
