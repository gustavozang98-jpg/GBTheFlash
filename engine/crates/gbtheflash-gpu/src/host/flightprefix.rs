//! Find the ready prefix of the ordered GPU flight line without materializing it.

/// Count entries before the first flight whose queue has not completed it.
/// Writes and signals have no fence of their own and follow the preceding flight.
#[inline]
pub(crate) fn ready_prefix(line: impl Iterator<Item = Option<(usize, u64)>>, completed: [u64; 2]) -> usize {
    line.take_while(|flight| flight.is_none_or(|(queue, fence)| fence <= completed[queue])).count()
}

#[cfg(test)]
mod tests {
    use super::ready_prefix;
    use std::cell::Cell;

    #[test]
    fn stops_at_first_unfinished_flight() {
        let line = [None, Some((1, 3)), None, Some((0, 7)), Some((1, 1))];
        let visited = Cell::new(0);
        let iter = line.into_iter().inspect(|_| visited.set(visited.get() + 1));
        assert_eq!(ready_prefix(iter, [6, 3]), 3);
        assert_eq!(visited.get(), 4);
        assert_eq!(ready_prefix(line.into_iter(), [7, 3]), line.len());
    }

    #[test]
    fn matches_materialized_reference_for_mixed_queues() {
        let mut seed = 0x4c91_8a23u32;
        for len in 0..300 {
            let line: Vec<_> = (0..len)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    if seed & 3 == 0 { None } else { Some(((seed >> 4 & 1) as usize, u64::from(seed >> 8 & 31))) }
                })
                .collect();
            for completed in [[0, 0], [15, 31], [31, 15], [31, 31]] {
                let expected = line.iter().position(|f| f.is_some_and(|(q, v)| v > completed[q])).unwrap_or(line.len());
                assert_eq!(ready_prefix(line.iter().copied(), completed), expected);
            }
        }
    }
}
