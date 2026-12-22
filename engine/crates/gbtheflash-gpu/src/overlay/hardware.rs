//! Hardware identity for the full performance panel. Queries are cached and
//! never run on the per-frame presentation path.

use std::sync::OnceLock;

pub(super) struct Cpu {
    pub name: String,
    pub logical: usize,
}

pub(super) struct Gpu {
    pub name: String,
    pub dedicated_bytes: u64,
}

#[cfg(target_arch = "x86_64")]
fn cpu_name() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    // SAFETY: CPUID is available on x86-64; check the extended leaf range.
    unsafe {
        if __cpuid(0x8000_0000).eax < 0x8000_0004 {
            return None;
        }
        let mut bytes = Vec::with_capacity(48);
        for leaf in 0x8000_0002..=0x8000_0004 {
            let r = __cpuid(leaf);
            for word in [r.eax, r.ebx, r.ecx, r.edx] {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
        }
        let name = String::from_utf8_lossy(&bytes).trim_matches('\0').split_whitespace().collect::<Vec<_>>().join(" ");
        (!name.is_empty()).then_some(name)
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn cpu_name() -> Option<String> { None }

pub(super) fn cpu() -> &'static Cpu {
    static CPU: OnceLock<Cpu> = OnceLock::new();
    CPU.get_or_init(|| Cpu {
        name: cpu_name().unwrap_or_else(|| std::env::consts::ARCH.to_owned()),
        logical: std::thread::available_parallelism().map_or(0, |n| n.get()),
    })
}

pub(super) fn gpu() -> Option<&'static Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1, IDXGIFactory4};
    static GPU: OnceLock<Gpu> = OnceLock::new();
    if let Some(gpu) = GPU.get() { return Some(gpu); }
    let host = crate::host::host()?;
    // SAFETY: the device and factory are live COM objects. The LUID selects
    // the actual rendering adapter, including on multi-GPU systems.
    let desc = unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
        let adapter: IDXGIAdapter1 = factory.EnumAdapterByLuid(host.device.GetAdapterLuid()).ok()?;
        adapter.GetDesc1().ok()?
    };
    let name = String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').trim().to_owned();
    if name.is_empty() { return None; }
    let _ = GPU.set(Gpu { name, dedicated_bytes: desc.DedicatedVideoMemory as u64 });
    GPU.get()
}

/// Wrap a device name to the panel width, including unusually long words.
pub(super) fn wrap(name: &str, width: usize) -> Vec<String> {
    if width == 0 { return Vec::new(); }
    let mut rows = Vec::new();
    let mut line = String::new();
    for word in name.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            rows.push(std::mem::take(&mut line));
        }
        if !line.is_empty() { line.push(' '); }
        for ch in word.chars() {
            if line.chars().count() == width { rows.push(std::mem::take(&mut line)); }
            line.push(ch);
        }
    }
    if !line.is_empty() { rows.push(line); }
    rows
}

#[cfg(test)]
mod tests {
    use super::wrap;

    #[test]
    fn names_fit_without_losing_characters() {
        assert_eq!(wrap("NVIDIA GeForce RTX 4060", 12), ["NVIDIA", "GeForce RTX", "4060"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert!(wrap("name", 0).is_empty());
    }
}
