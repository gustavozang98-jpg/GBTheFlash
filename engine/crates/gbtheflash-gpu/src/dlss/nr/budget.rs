//! Conservative preflight for neural feature creation.
//! The driver can allocate additional opaque memory; this is an estimate.

const MIB: u64 = 1024 * 1024;

fn pixels([w, h]: [u32; 2]) -> u64 {
    u64::from(w).saturating_mul(u64::from(h))
}

/// Size constraints remain mandatory even when the memory estimate is bypassed.
fn valid_sizes(size: [u32; 2], work: [u32; 2]) -> bool {
    !size.contains(&0) && !work.contains(&0) && work[0] <= size[0] && work[1] <= size[1]
}

/// Explicit priority bypasses the estimate only. Allocation and NGX errors
/// remain the responsibility of the normal creation/evaluation path.
pub fn permits(memory: Option<[u64; 4]>, size: [u32; 2], work: [u32; 2], priority: bool) -> bool {
    valid_sizes(size, work) && (priority || fits(memory, size, work))
}

/// Require room for the visible textures and a reserve for driver allocations.
/// Unknown budgets and invalid sizes do not permit a new feature allocation.
pub fn fits(memory: Option<[u64; 4]>, size: [u32; 2], work: [u32; 2]) -> bool {
    let Some([budget, used, ..]) = memory else { return false };
    if !valid_sizes(size, work) {
        return false;
    }
    let surfaces = pixels(size).saturating_mul(4)
        .saturating_add(pixels(work).saturating_mul(8));
    // Additional neural allocations and concurrent rendering can consume
    // headroom between the DXGI query and NGX feature creation.
    let reserve = (surfaces / 4).max(128 * MIB);
    budget.saturating_sub(used) >= surfaces.saturating_add(reserve)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_bypasses_only_memory_estimate() {
        let size = [2560, 1440];
        assert!(!permits(None, size, size, false));
        assert!(permits(None, size, size, true));
        assert!(permits(Some([1, 2, 0, 0]), size, size, true));
        assert!(!permits(None, size, [0, 1440], true));
        assert!(!permits(None, size, [3840, 2160], true));
    }

    #[test]
    fn rejects_unknown_invalid_and_over_budget() {
        assert!(!fits(None, [2560, 1440], [2560, 1440]));
        assert!(!fits(Some([100, 200, 0, 0]), [2560, 1440], [2560, 1440]));
        assert!(!fits(Some([u64::MAX, 0, 0, 0]), [0, 1440], [0, 1440]));
        assert!(!fits(Some([u64::MAX, 0, 0, 0]), [1920, 1080], [2560, 1440]));
    }

    #[test]
    fn reserves_space_and_allows_lower_work_size() {
        let size = [2560, 1440];
        let surface = pixels(size) * 12;
        assert!(!fits(Some([surface, 0, 0, 0]), size, size));
        assert!(fits(Some([surface + 128 * MIB, 0, 0, 0]), size, size));
        let budget = pixels(size) * 4 + pixels([1280, 720]) * 8 + 128 * MIB;
        assert!(fits(Some([budget, 0, 0, 0]), size, [1280, 720]));
        assert!(!fits(Some([budget, 0, 0, 0]), size, size));
    }
}
