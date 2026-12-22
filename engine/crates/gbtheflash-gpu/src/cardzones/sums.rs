//! Accumulate timestamp stretches without hashing long static names per mark.
use super::Sum;
use crate::host::FastMap;
use std::borrow::Cow;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Sums {
    // Borrowed names have static lifetimes. Include the length for static slices
    // sharing an address. Equal text at different addresses is merged on report.
    borrowed: FastMap<(usize, usize), (&'static str, Sum)>,
    owned: HashMap<String, Sum>,
}

impl Sums {
    #[inline]
    pub(super) fn add(&mut self, name: &Cow<'static, str>, ticks: u64) {
        let sum = match name {
            Cow::Borrowed(name) => {
                let key = (name.as_ptr() as usize, name.len());
                &mut self.borrowed.entry(key).or_insert_with(|| (*name, Sum::default())).1
            }
            Cow::Owned(name) => match self.owned.get_mut(name.as_str()) {
                Some(sum) => sum,
                None => self.owned.entry(name.clone()).or_default(),
            },
        };
        sum.stretches += 1;
        sum.ticks += ticks;
        sum.longest = sum.longest.max(ticks);
    }

    pub(super) fn into_names(mut self) -> HashMap<String, Sum> {
        for (_, (name, sum)) in self.borrowed.drain() {
            let dst = self.owned.entry(name.to_owned()).or_default();
            dst.stretches += sum.stretches;
            dst.ticks += sum.ticks;
            dst.longest = dst.longest.max(sum.longest);
        }
        self.owned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_equal_names_from_distinct_addresses_and_owned_names() {
        static A: [u8; 4] = *b"same";
        static B: [u8; 4] = *b"same";
        let mut sums = Sums::default();
        sums.add(&Cow::Borrowed(std::str::from_utf8(&A).unwrap()), 3);
        sums.add(&Cow::Borrowed(std::str::from_utf8(&B).unwrap()), 7);
        sums.add(&Cow::Owned("same".to_owned()), 5);
        let result = sums.into_names();
        let sum = result.get("same").unwrap();
        assert_eq!((sum.stretches, sum.ticks, sum.longest), (3, 15, 7));
        assert_eq!(result.len(), 1);
    }
}
