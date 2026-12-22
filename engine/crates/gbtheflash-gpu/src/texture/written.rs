//! Address and resource indexes for host-written placed textures.
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Description = (u64, u32, u32, u32, u32, usize);

pub(super) struct Written {
    addresses: BTreeMap<u64, Description>,
    resources: BTreeSet<(usize, u64)>,
}

impl Written {
    pub(super) const fn new() -> Self {
        Self { addresses: BTreeMap::new(), resources: BTreeSet::new() }
    }

    pub(super) fn insert(&mut self, address: u64, description: Description) {
        if let Some(old) = self.addresses.insert(address, description) {
            if old.5 != description.5 {
                self.resources.remove(&(old.5, address));
            }
        }
        self.resources.insert((description.5, address));
    }

    pub(super) fn at(&self, address: u64) -> Option<(u64, Description)> {
        self.addresses
            .range(..=address)
            .next_back()
            .filter(|(start, d)| address - **start < d.0)
            .map(|(start, d)| (*start, *d))
    }

    pub(super) fn forget(&mut self, resource: usize) {
        // Only entries still owned by this resource are indexed here.
        while let Some((_, address)) = self.resources.range((resource, 0)..=(resource, u64::MAX)).next().copied() {
            self.resources.remove(&(resource, address));
            self.addresses.remove(&address);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overwrite_and_multiple_addresses_preserve_ownership() {
        let mut written = Written::new();
        let desc = |resource| (100, 1, 2, 3, 4, resource);
        written.insert(100, desc(1));
        written.insert(300, desc(1));
        written.insert(100, desc(2));
        written.forget(1);
        assert_eq!(written.at(120), Some((100, desc(2))));
        assert_eq!(written.at(300), None);
        written.forget(2);
        assert_eq!(written.at(100), None);
    }

    #[test]
    fn randomized_matches_address_map_with_full_scan() {
        let mut actual = Written::new();
        let mut reference = BTreeMap::<u64, Description>::new();
        let mut seed = 98u64;
        for _ in 0..100_000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let address = ((seed >> 32) % 256) * 128;
            let resource = ((seed >> 48) % 64) as usize;
            if seed & 4 == 0 {
                actual.forget(resource);
                reference.retain(|_, d| d.5 != resource);
            } else {
                let desc = (100, 1, 2, 3, 4, resource);
                actual.insert(address, desc);
                reference.insert(address, desc);
            }
            let expected = reference.range(..=address + 20).next_back()
                .filter(|(start, d)| address + 20 - **start < d.0)
                .map(|(start, d)| (*start, *d));
            assert_eq!(actual.at(address + 20), expected);
        }
    }
}
