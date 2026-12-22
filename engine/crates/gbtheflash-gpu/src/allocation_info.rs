//! Allocation requirements for identical host resource descriptions.
//! The host device is fixed for the lifetime of the process.

use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DESC;

// Include every field passed to GetResourceAllocationInfo, including layout
// and alignment. Castable-format queries are handled separately by the caller.
pub(crate) fn key(d: &D3D12_RESOURCE_DESC) -> [u64; 11] {
    [
        d.Dimension.0 as u64,
        d.Alignment,
        d.Width,
        u64::from(d.Height),
        u64::from(d.DepthOrArraySize),
        u64::from(d.MipLevels),
        d.Format.0 as u64,
        u64::from(d.SampleDesc.Count),
        u64::from(d.SampleDesc.Quality),
        d.Layout.0 as u64,
        d.Flags.0 as u64,
    ]
}

const MAX_ENTRIES: usize = 1024;

thread_local! {
    // No shared lock on the resource creation path. Entries contain metadata
    // only, so eviction cannot affect the lifetime of a GPU resource.
    static INFO: RefCell<HashMap<[u64; 11], (u64, u64)>> = RefCell::new(HashMap::new());
}

fn cached(
    cache: &RefCell<HashMap<[u64; 11], (u64, u64)>>,
    desc: &D3D12_RESOURCE_DESC,
    query: impl FnOnce() -> (u64, u64),
) -> (u64, u64) {
    let key = key(desc);
    if let Some(info) = cache.borrow().get(&key).copied() {
        return info;
    }
    // Do not hold a RefCell borrow across a driver call.
    let info = query();
    if info.0 != u64::MAX && info.1 != 0 {
        let mut cache = cache.borrow_mut();
        if cache.len() >= MAX_ENTRIES {
            cache.clear();
        }
        cache.insert(key, info);
    }
    info
}

pub(crate) fn query(host: &crate::host::Host, desc: &D3D12_RESOURCE_DESC) -> (u64, u64) {
    INFO.with(|cache| cached(cache, desc, || {
        // SAFETY: a plain query on the process's live host device.
        let info = unsafe { host.device.GetResourceAllocationInfo(0, &[*desc]) };
        (info.SizeInBytes, info.Alignment)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn identical_descriptions_query_once_and_failures_are_not_pinned() {
        let cache = RefCell::new(HashMap::new());
        let desc = D3D12_RESOURCE_DESC::default();
        let calls = Cell::new(0);
        let query = || {
            calls.set(calls.get() + 1);
            (65536, 65536)
        };
        assert_eq!(cached(&cache, &desc, query), (65536, 65536));
        assert_eq!(cached(&cache, &desc, query), (65536, 65536));
        assert_eq!(calls.get(), 1);
        let mut different = desc;
        different.Width = 2;
        assert_eq!(cached(&cache, &different, || (u64::MAX, 0)), (u64::MAX, 0));
        assert_eq!(cached(&cache, &different, query), (65536, 65536));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn cache_is_bounded_and_eviction_keeps_results() {
        let cache = RefCell::new(HashMap::new());
        for width in 0..=(MAX_ENTRIES as u64) {
            let desc = D3D12_RESOURCE_DESC { Width: width, ..Default::default() };
            assert_eq!(cached(&cache, &desc, || (width, 65536)), (width, 65536));
        }
        assert!(cache.borrow().len() <= MAX_ENTRIES);
        let desc = D3D12_RESOURCE_DESC::default();
        assert_eq!(cached(&cache, &desc, || (0, 65536)), (0, 65536));
    }
}
