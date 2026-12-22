//! Build-specific viewport handoff for the four gameplay FOV controls.
//!
//! The call site and target were verified against the local 1.0.2.1 image.
//! The original viewport reader accesses the camera frame through +0xA4
//! (including its flags); it requires 16-byte alignment. We pass a private
//! copy to the original function, leaving the title's frame untouched.
//! Adapted from LarpCity PR #3929, PsyX84, GPL-3.0-or-later,
//! commit 4f0b724d297be49fc3e581a52ee7771ea082a8ea.

use std::sync::atomic::{AtomicUsize, Ordering};

use gbtheflash_loader::callhook;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const VIEWPORT_CALL: usize = 0x04a2_4896;
const VIEWPORT_FROM_FRAME: usize = 0x0087_4e80;
const FOV: usize = 0x50;
const FRAME_BYTES: usize = 0xa5;
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

#[repr(align(16))]
struct FrameCopy([u8; 0xb0]);

impl FrameCopy {
    /// # Safety
    /// `frame` points to at least FRAME_BYTES readable bytes of a live frame.
    unsafe fn from_frame(frame: *const u8, fov: f32) -> Self {
        let mut copy = Self([0; 0xb0]);
        // SAFETY: the caller provides the readable frame; copy is private.
        unsafe {
            std::ptr::copy_nonoverlapping(frame, copy.0.as_mut_ptr(), FRAME_BYTES);
            copy.0.as_mut_ptr().add(FOV).cast::<f32>().write_unaligned(fov);
        }
        copy
    }
}

/// The title's viewport constructor takes a destination and camera frame.
/// Only its input FOV is changed and only in our aligned copy.
unsafe extern "C" fn viewport(destination: *mut u8, frame: *const u8) {
    let original = ORIGINAL.load(Ordering::Acquire);
    if original == 0 {
        return;
    }
    // SAFETY: installed only for the exact image and verified call target.
    let call = unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut u8, *const u8)>(original) };
    if frame.is_null() {
        // SAFETY: preserve the original call's handling of its arguments.
        unsafe { call(destination, frame) };
        return;
    }
    // SAFETY: this build's viewport reads the f32 at +0x50 from a live frame.
    let native = unsafe { frame.add(FOV).cast::<f32>().read_unaligned() };
    let adjusted = gbtheflash_hle::camera_fov::adjust(native);
    if adjusted.to_bits() == native.to_bits() {
        // SAFETY: unchanged title frame, as passed to the original call.
        unsafe { call(destination, frame) };
        return;
    }
    // SAFETY: the verified constructor reads through +0xA4. The local copy
    // is 16-byte aligned and outlives the synchronous call.
    unsafe {
        let copy = FrameCopy::from_frame(frame, adjusted);
        call(destination, copy.0.as_ptr());
    }
}

/// Installs before the title starts, only for the exact locally verified build.
///
/// # Safety
/// `base` is the mapped, idle title image identified by `hash`.
pub unsafe fn install(hash: &str, base: usize) {
    if base == 0 || !hash.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("field of view: unsupported title build, F10 controls inactive");
        return;
    }
    ORIGINAL.store(base + VIEWPORT_FROM_FRAME, Ordering::Release);
    // SAFETY: the mapped image is idle and the loader checks the call target.
    match unsafe {
        callhook::redirect_call_to(base + VIEWPORT_CALL, base + VIEWPORT_FROM_FRAME, viewport as *const () as usize)
    } {
        Ok(()) => {
            gbtheflash_hle::camera_fov::set_available();
            tracing::info!("field of view: four-view viewport hook installed");
        }
        Err(error) => {
            ORIGINAL.store(0, Ordering::Release);
            tracing::warn!(%error, "field of view: viewport hook not installed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_copy_is_aligned_and_covers_every_read_field() {
        let frame = FrameCopy([0; 0xb0]);
        assert_eq!(frame.0.as_ptr() as usize % 16, 0);
        assert!(FOV + size_of::<f32>() <= FRAME_BYTES);
        assert!(FRAME_BYTES <= frame.0.len());
        assert_eq!(FRAME_BYTES, 0xa4 + 1);
    }

    #[test]
    fn private_copy_changes_only_the_lens() {
        let input = [0x5au8; FRAME_BYTES];
        // SAFETY: input contains FRAME_BYTES readable bytes.
        let copy = unsafe { FrameCopy::from_frame(input.as_ptr(), 64.0) };
        assert_eq!(copy.0.as_ptr() as usize % 16, 0);
        assert_eq!(&copy.0[..FOV], &input[..FOV]);
        assert_eq!(&copy.0[FOV..FOV + 4], &64.0f32.to_ne_bytes());
        assert_eq!(&copy.0[FOV + 4..FRAME_BYTES], &input[FOV + 4..]);
        assert_eq!(input, [0x5a; FRAME_BYTES]);
    }
}
