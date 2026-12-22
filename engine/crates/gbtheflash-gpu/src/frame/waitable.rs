//! Per-thread high-resolution frame waits.
//! Adapted from VODKA v0.9.0-rc.2, frame.rs (GPL-3.0-or-later).

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, SYNCHRONIZATION_SYNCHRONIZE,
    SetWaitableTimer, TIMER_MODIFY_STATE, WaitForSingleObject,
};

// Leave a small spin tail after the kernel wait. The caller owns the deadline.
const MARGIN: Duration = Duration::from_micros(600);

thread_local! {
    static TIMER: Option<OwnedHandle> = open();
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| !std::env::var("GBTHEFLASH_FRAME_WAITABLE_TIMER").ok().is_some_and(|v| {
        let v = v.trim();
        v == "0" || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false")
    }))
}

fn request(coarse: Duration) -> Option<(i64, u32)> {
    let ticks = i64::try_from(coarse.as_nanos().div_ceil(100)).ok()?;
    let timeout = u32::try_from(coarse.as_millis()).ok()?.checked_add(50)?;
    (ticks != 0 && timeout != u32::MAX).then_some((-ticks, timeout))
}

fn open() -> Option<OwnedHandle> {
    // SAFETY: unnamed timer, default security, one owner on this thread.
    let raw = unsafe {
        CreateWaitableTimerExW(
            std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
        )
    };
    if raw.is_null() { None } else { Some(unsafe { OwnedHandle::from_raw_handle(raw) }) }
}

/// Wait until shortly before the deadline. On failure the caller uses its
/// existing sleep path, recomputing the remaining duration from the deadline.
pub(super) fn until(deadline: Instant) -> bool {
    if !enabled() { return false; }
    if deadline.saturating_duration_since(Instant::now()) <= MARGIN { return true; }
    let result = TIMER.try_with(|timer| {
        let Some(timer) = timer else { return false };
        let coarse = deadline.saturating_duration_since(Instant::now()).saturating_sub(MARGIN);
        if coarse.is_zero() { return true; }
        let Some((due, timeout)) = request(coarse) else { return false };
        let handle = timer.as_raw_handle();
        // SAFETY: the private timer stays live through the wait; due is a
        // relative interval copied by the kernel. The timeout bounds failure.
        unsafe {
            if SetWaitableTimer(handle, &due, 0, None, std::ptr::null(), 0) == 0 { return false; }
            let status = WaitForSingleObject(handle, timeout);
            if status == WAIT_TIMEOUT { return false; }
            status == WAIT_OBJECT_0
        }
    }).unwrap_or(false);
    if !result {
        static WARN: Once = Once::new();
        WARN.call_once(|| tracing::warn!("frame waitable timer unavailable; using standard wait"));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_requests_are_bounded_and_never_absolute() {
        assert_eq!(request(Duration::ZERO), None);
        assert_eq!(request(Duration::from_nanos(101)), Some((-2, 50)));
        assert_eq!(request(Duration::from_millis(10)), Some((-100_000, 60)));
        assert_eq!(request(Duration::MAX), None);
    }
}
