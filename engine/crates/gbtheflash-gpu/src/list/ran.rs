//! Membership of the lists that actually ran in a submission.
pub(super) struct Ran<'a> {
    indices: &'a [usize],
    flags: Option<Vec<u64>>,
}

impl<'a> Ran<'a> {
    pub(super) fn new(count: usize, indices: &'a [usize]) -> Self {
        let flags = if count >= 32 && indices.len() >= 8 {
            let mut flags = vec![0u64; count.div_ceil(64)];
            for &i in indices {
                if i < count {
                    flags[i / 64] |= 1u64 << (i % 64);
                }
            }
            Some(flags)
        } else {
            None
        };
        Self { indices, flags }
    }

    #[inline]
    pub(super) fn contains(&self, index: usize) -> bool {
        match &self.flags {
            Some(flags) => flags.get(index / 64).is_some_and(|word| word & (1u64 << (index % 64)) != 0),
            None => self.indices.contains(&index),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_membership_with_duplicates_and_out_of_range_indices() {
        for n in [0, 1, 31, 32, 64, 65, 4096] {
            let indices: Vec<_> = (0..n * 2 + 3).map(|i| (i * 17) % (n + 3)).collect();
            let ran = Ran::new(n, &indices);
            for i in 0..n {
                assert_eq!(ran.contains(i), indices.contains(&i));
            }
        }
    }
}
