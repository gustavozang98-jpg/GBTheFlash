//! Conservative preflight for neural feature creation.
//! The driver can allocate additional opaque memory; this is an estimate.

const MIB: u64 = 1024 * 1024;

fn pixels([w, h]: [u32; 2]) -> u64 {
    u64::from(w).saturating_mul(u64::from(h))
}

/// Size constraints remain mandatory even when the memory estimate is bypassed.
fn valid_sizes(size: [u32; 2], work: [u32; 2]) -> bool {
    // D3D12_REQ_TEXTURE2D_U_OR_V_DIMENSION. Experimental supersampling is
    // limited to four times the output on either axis.
    (0..2).all(|i| size[i] > 0 && size[i] <= 16384 && work[i] > 0
        && work[i] <= 16384 && work[i] <= size[i].saturating_mul(4))
}

/// Explicit priority bypasses the estimate only. Allocation and NGX errors
/// remain the responsibility of the normal creation/evaluation path.
pub fn permits(memory: Option<[u64; 4]>, size: [u32; 2], work: [u32; 2], priority: bool) -> bool {
    let supersampled = work[0] > size[0] || work[1] > size[1];
    // Priority cannot bypass the estimate for experimental supersampling.
    valid_sizes(size, work) && ((!supersampled && priority) || fits(memory, size, work))
}

/// Require room for the visible textures and a reserve for driver allocations.
/// Unknown budgets and invalid sizes do not permit a new feature allocation.
pub fn fits(memory: Option<[u64; 4]>, size: [u32; 2], work: [u32; 2]) -> bool {
    let Some([budget, used, ..]) = memory else { return false };
    if !valid_sizes(size, work) {
        return false;
    }
    // Include the resampled depth and motion guides (four bytes each).
    // They may be needed even at native neural resolution when the title
    // renders its guides on a smaller grid.
    let surfaces = pixels(size).saturating_mul(4)
        .saturating_add(pixels(work).saturating_mul(24));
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
        assert!(!permits(Some([u64::MAX, 0, 0, 0]), size, [10241, 2880], true));
        assert!(permits(Some([u64::MAX, 0, 0, 0]), size, [5120, 2880], true));
        assert!(permits(Some([u64::MAX, 0, 0, 0]), size, [10240, 5760], true));
        assert!(!permits(Some([u64::MAX, 0, 0, 0]), [8193, 4320], [16386, 8640], true));
    }

    #[test]
    fn rejects_unknown_invalid_and_over_budget() {
        assert!(!fits(None, [2560, 1440], [2560, 1440]));
        assert!(!fits(Some([100, 200, 0, 0]), [2560, 1440], [2560, 1440]));
        assert!(!fits(Some([u64::MAX, 0, 0, 0]), [0, 1440], [0, 1440]));
        assert!(fits(Some([u64::MAX, 0, 0, 0]), [1920, 1080], [3841, 2160]));
        assert!(!fits(Some([u64::MAX, 0, 0, 0]), [1920, 1080], [7681, 2160]));
        assert!(fits(Some([u64::MAX, 0, 0, 0]), [1920, 1080], [3840, 2160]));
    }

    #[test]
    fn reserves_space_and_allows_lower_work_size() {
        let size = [2560, 1440];
        let surface = pixels(size) * 28;
        assert!(!fits(Some([surface, 0, 0, 0]), size, size));
        assert!(fits(Some([surface + 128 * MIB, 0, 0, 0]), size, size));
        let budget = pixels(size) * 4 + pixels([1280, 720]) * 24 + 128 * MIB;
        assert!(fits(Some([budget, 0, 0, 0]), size, [1280, 720]));
        assert!(!fits(Some([budget, 0, 0, 0]), size, size));
    }
}
