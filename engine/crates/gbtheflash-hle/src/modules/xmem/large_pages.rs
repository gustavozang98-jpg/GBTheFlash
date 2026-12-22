//! Optional whole-block large pages for the guest's general allocator.
//! Virtual-memory reservations and partially committed sections keep their
//! existing paths because the guest can remap or decommit individual pages.

use std::collections::HashMap;
use std::ffi::{OsStr, c_void};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, LUID, SetLastError};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::System::Memory::{
    GetLargePageMinimum, MEM_COMMIT, MEM_LARGE_PAGES, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
    VirtualAlloc, VirtualFree,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const PAGE: usize = 2 << 20;
static BLOCKS: LazyLock<Mutex<HashMap<usize, usize>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static AVAILABLE: OnceLock<bool> = OnceLock::new();
static USED: AtomicUsize = AtomicUsize::new(0);
static RETRY_AFTER_MS: AtomicU64 = AtomicU64::new(0);

fn clock_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis().min(u64::MAX as u128) as u64
}

fn budget() -> usize {
    static BUDGET: OnceLock<usize> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let mb = std::env::var("GBTHEFLASH_GUEST_LARGE_PAGES_MB").ok()
            .and_then(|v| v.parse::<usize>().ok()).unwrap_or(256).min(4096);
        mb << 20
    })
}

fn reasonable_rounding(size: usize, rounded: usize) -> bool {
    rounded >= size && rounded - size <= size / 8
}

fn enabled(mode: Option<&OsStr>) -> bool {
    match mode {
        None => true,
        Some(value) => value.to_str().is_some_and(|s| {
            matches!(s.trim().to_ascii_lowercase().as_str(), "auto" | "1" | "on" | "true" | "yes")
        }),
    }
}

fn rounded_size(size: usize) -> Option<usize> {
    (size >= PAGE).then_some(())?;
    size.checked_next_multiple_of(PAGE)
}

fn probe() -> bool {
    if !enabled(std::env::var_os("GBTHEFLASH_GUEST_LARGE_PAGES").as_deref()) {
        return false;
    }
    // SAFETY: this query has no side effects.
    if unsafe { GetLargePageMinimum() } != PAGE {
        tracing::info!("guest large pages: unsupported page size");
        return false;
    }
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the output token is initialized and closed on every success path.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) } == 0 {
        tracing::info!("guest large pages: cannot open process token");
        return false;
    }
    let name: Vec<u16> = "SeLockMemoryPrivilege\0".encode_utf16().collect();
    let mut luid = LUID { LowPart: 0, HighPart: 0 };
    // SAFETY: name is NUL terminated and luid is writable.
    let found = unsafe { LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) } != 0;
    let (ok, error) = if found {
        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
        };
        // SAFETY: the token and privilege structure are valid. Windows may
        // return success with ERROR_NOT_ALL_ASSIGNED if the right is absent.
        unsafe {
            SetLastError(0);
            let ok = AdjustTokenPrivileges(token, 0, &privileges, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0;
            (ok, GetLastError())
        }
    } else {
        // SAFETY: reads the error from LookupPrivilegeValueW.
        (false, unsafe { GetLastError() })
    };
    // SAFETY: token was opened above and has not been closed.
    unsafe { CloseHandle(token) };
    if !ok || error != 0 {
        tracing::info!(error, "guest large pages: memory locking privilege unavailable, using standard pages");
        return false;
    }
    tracing::info!("guest large pages: process privilege enabled");
    true
}

/// Returns the base of an independently owned reservation, or lets the
/// caller use its normal allocator. Never use this for page-level VM calls.
pub(super) fn try_allocate(size: usize, align: usize) -> Option<*mut u8> {
    let rounded = rounded_size(size)?;
    if align > PAGE || rounded > budget() || !reasonable_rounding(size, rounded)
        || clock_ms() < RETRY_AFTER_MS.load(Ordering::Relaxed) || !*AVAILABLE.get_or_init(probe) {
        return None;
    }
    USED.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
        used.checked_add(rounded).filter(|total| *total <= budget())
    }).ok()?;
    // SAFETY: a fresh, fully committed large-page allocation with no requested address.
    let ptr = unsafe { VirtualAlloc(std::ptr::null(), rounded, MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES, PAGE_READWRITE) };
    if ptr.is_null() {
        // SAFETY: reads the error from the allocation above.
        let error = unsafe { GetLastError() };
        USED.fetch_sub(rounded, Ordering::Relaxed);
        RETRY_AFTER_MS.store(clock_ms().saturating_add(30_000), Ordering::Relaxed);
        tracing::info!(error, "guest large pages: allocation failed, using standard pages");
        return None;
    }
    let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if blocks.try_reserve(1).is_err() {
        // SAFETY: the allocation has not been published.
        unsafe { VirtualFree(ptr, 0, MEM_RELEASE) };
        USED.fetch_sub(rounded, Ordering::Relaxed);
        return None;
    }
    blocks.insert(ptr as usize, rounded);
    Some(ptr.cast())
}

/// Claims only exact live bases created by try_allocate.
pub(super) fn release(ptr: *mut c_void) -> bool {
    if !(ptr as usize).is_multiple_of(PAGE) {
        return false;
    }
    let owned = BLOCKS.lock().unwrap_or_else(|e| e.into_inner()).remove(&(ptr as usize));
    if let Some(bytes) = owned {
        // SAFETY: removing the entry claims the whole live reservation once.
        if unsafe { VirtualFree(ptr, 0, MEM_RELEASE) } == 0 {
            tracing::warn!("guest large pages: VirtualFree failed");
        } else {
            USED.fetch_sub(bytes, Ordering::Relaxed);
        }
    }
    owned.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_and_modes() {
        assert_eq!(rounded_size(PAGE - 1), None);
        assert_eq!(rounded_size(PAGE), Some(PAGE));
        assert_eq!(rounded_size(PAGE + 1), Some(2 * PAGE));
        assert_eq!(rounded_size(usize::MAX), None);
        assert!(!reasonable_rounding(PAGE + PAGE / 2, 2 * PAGE));
        assert!(reasonable_rounding(2 * PAGE - 1024, 2 * PAGE));
        assert!(enabled(None));
        assert!(enabled(Some(OsStr::new("auto"))));
        assert!(!enabled(Some(OsStr::new("0"))));
        assert!(!enabled(Some(OsStr::new("invalid"))));
    }

    #[test]
    fn unknown_addresses_are_never_released() {
        assert!(!release(PAGE as *mut c_void));
        assert!(!release(1usize as *mut c_void));
    }
}
