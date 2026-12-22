//! NVIDIA NGX frame generation, using the same initialized core as DLSS SR.
//! The caller owns the command list and keeps the context and resources alive
//! until its presentation fence completes.

use std::ffi::c_void;
use windows::Win32::Graphics::Direct3D12::{ID3D12GraphicsCommandList, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;
use crate::dlss::{self, Map, Params};

const FEATURE_FRAME_GENERATION: i32 = 11;

pub(crate) fn offered() -> Option<u32> {
    let ngx = dlss::ngx()?;
    let _lock = dlss::lock();
    let mut caps = std::ptr::null_mut();
    // SAFETY: the core writes a newly allocated capability map.
    let result = unsafe { (ngx.capability)(&mut caps) };
    if !dlss::succeeded(result) || caps.is_null() {
        return None;
    }
    let map = Map { params: caps, layout: ngx.layout };
    let available = map.get_i32(c"FrameGeneration.Available") == Some(1)
        && map.get_i32(c"FrameGeneration.NeedsUpdatedDriver").is_none_or(|v| v == 0);
    let most = map.get_u32(c"DLSSG.MultiFrameCountMax").unwrap_or(1).clamp(1, 3);
    // SAFETY: the capability map belongs to this caller.
    unsafe { (ngx.destroy)(caps) };
    available.then_some(most)
}

pub(crate) struct Context {
    handle: usize,
    params: usize,
}

// SAFETY: handles are accessed only while holding dlss::lock.
unsafe impl Send for Context {}
// SAFETY: as above.
unsafe impl Sync for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        let Some(ngx) = dlss::ngx() else { return };
        let _lock = dlss::lock();
        // SAFETY: the context owns the feature and its parameter map.
        unsafe {
            (ngx.release)(self.handle as *mut c_void);
            (ngx.destroy)(self.params as *mut Params);
        }
    }
}

impl Context {
    pub(crate) fn make(list: &ID3D12GraphicsCommandList, size: [u32; 2], format: DXGI_FORMAT, render: [u32; 2]) -> Result<Self, String> {
        let ngx = dlss::ngx().ok_or("NGX is not initialized")?;
        let _lock = dlss::lock();
        let mut params = std::ptr::null_mut();
        // SAFETY: the core writes the parameter map.
        let result = unsafe { (ngx.allocate)(&mut params) };
        if !dlss::succeeded(result) || params.is_null() {
            return Err(format!("NGX parameter allocation failed ({result:#x})"));
        }
        let map = Map { params, layout: ngx.layout };
        map.set_u32(c"CreationNodeMask", 1);
        map.set_u32(c"VisibilityNodeMask", 1);
        map.set_i32(c"FreeMemOnReleaseFeature", 1);
        map.set_u32(c"Width", size[0]);
        map.set_u32(c"Height", size[1]);
        map.set_u32(c"DLSSG.BackbufferFormat", format.0 as u32);
        map.set_u32(c"DLSSG.InternalWidth", render[0]);
        map.set_u32(c"DLSSG.InternalHeight", render[1]);
        map.set_u32(c"DLSSG.DynamicResolution", 1);
        let mut handle = std::ptr::null_mut();
        // SAFETY: the list is open and the parameter map is live.
        let result = unsafe { (ngx.create)(list.as_raw(), FEATURE_FRAME_GENERATION, params, &mut handle) };
        if !dlss::succeeded(result) || handle.is_null() {
            // SAFETY: no feature was created; the map is still ours.
            unsafe { (ngx.destroy)(params) };
            return Err(format!("NGX frame generation creation failed ({result:#x})"));
        }
        Ok(Self { handle: handle as usize, params: params as usize })
    }

    pub(crate) fn generate(&self, list: &ID3D12GraphicsCommandList, frame: &Frame<'_>) -> Result<(), String> {
        let ngx = dlss::ngx().ok_or("NGX is not initialized")?;
        let _lock = dlss::lock();
        let map = Map { params: self.params as *mut Params, layout: ngx.layout };
        map.set_resource(c"DLSSG.Backbuffer", frame.picture.as_raw());
        map.set_resource(c"DLSSG.MVecs", frame.vectors.as_raw());
        map.set_resource(c"DLSSG.Depth", frame.depth.as_raw());
        map.set_resource(c"DLSSG.HUDLess", std::ptr::null_mut());
        map.set_resource(c"DLSSG.UI", std::ptr::null_mut());
        map.set_resource(c"DLSSG.UIAlpha", std::ptr::null_mut());
        map.set_resource(c"DLSSG.BidirectionalDistortionField", std::ptr::null_mut());
        map.set_resource(c"DLSSG.OutputReal", std::ptr::null_mut());
        map.set_resource(c"DLSSG.OutputDisableInterpolation", std::ptr::null_mut());
        for (i, output) in frame.outputs.iter().enumerate() {
            map.set_resource(c"DLSSG.OutputInterpolated", output.as_raw());
            map.set_u32(c"DLSSG.MultiFrameCount", frame.outputs.len() as u32);
            map.set_u32(c"DLSSG.MultiFrameIndex", i as u32 + 1);
            map.set_pointer(c"DLSSG.CameraViewToClip", frame.to_clip.as_ptr().cast());
            map.set_pointer(c"DLSSG.ClipToCameraView", frame.from_clip.as_ptr().cast());
            map.set_pointer(c"DLSSG.ClipToLensClip", IDENTITY.as_ptr().cast());
            map.set_pointer(c"DLSSG.ClipToPrevClip", frame.to_previous.as_ptr().cast());
            map.set_pointer(c"DLSSG.PrevClipToClip", frame.from_previous.as_ptr().cast());
            for (name, value) in [
                (c"DLSSG.JitterOffsetX", frame.jitter[0]),
                (c"DLSSG.JitterOffsetY", frame.jitter[1]),
                (c"DLSSG.MvecScaleX", frame.mvec_scale[0]),
                (c"DLSSG.MvecScaleY", frame.mvec_scale[1]),
                (c"DLSSG.CameraPinholeOffsetX", 0.0),
                (c"DLSSG.CameraPinholeOffsetY", 0.0),
                (c"DLSSG.CameraNear", frame.near),
                (c"DLSSG.CameraFar", frame.far),
                (c"DLSSG.CameraFOV", frame.fov),
                (c"DLSSG.CameraAspectRatio", frame.aspect),
            ] {
                map.set_f32(name, value);
            }
            for (names, vector) in [
                ([c"DLSSG.CameraRightX", c"DLSSG.CameraRightY", c"DLSSG.CameraRightZ"], frame.axes[0]),
                ([c"DLSSG.CameraUpX", c"DLSSG.CameraUpY", c"DLSSG.CameraUpZ"], frame.axes[1]),
                ([c"DLSSG.CameraFwdX", c"DLSSG.CameraFwdY", c"DLSSG.CameraFwdZ"], frame.axes[2]),
                ([c"DLSSG.CameraPosX", c"DLSSG.CameraPosY", c"DLSSG.CameraPosZ"], frame.axes[3]),
            ] {
                for (name, value) in names.into_iter().zip(vector) {
                    map.set_f32(name, value);
                }
            }
            for (name, value) in [
                (c"DLSSG.ColorBuffersHDR", u32::from(frame.hdr)),
                (c"DLSSG.DepthInverted", u32::from(frame.depth_inverted)),
                (c"DLSSG.CameraMotionIncluded", 1),
                (c"DLSSG.Reset", u32::from(frame.reset && i == 0)),
                (c"DLSSG.NotRenderingGameFrames", 0),
                (c"DLSSG.OrthoProjection", 0),
                (c"DLSSG.MvecDilated", 0),
                (c"DLSSG.MvecJittered", u32::from(frame.vectors_jittered)),
                (c"DLSSG.MenuDetectionEnabled", 0),
                (c"DLSSG.MVecsSubrectBaseX", 0),
                (c"DLSSG.MVecsSubrectBaseY", 0),
                (c"DLSSG.MVecsSubrectWidth", frame.vectors_size[0]),
                (c"DLSSG.MVecsSubrectHeight", frame.vectors_size[1]),
                (c"DLSSG.DepthSubrectBaseX", 0),
                (c"DLSSG.DepthSubrectBaseY", 0),
                (c"DLSSG.DepthSubrectWidth", frame.render[0]),
                (c"DLSSG.DepthSubrectHeight", frame.render[1]),
            ] {
                map.set_u32(name, value);
            }
            // SAFETY: the feature, map, matrices and resources remain live
            // during evaluation; the caller retains GPU resources to its fence.
            let result = unsafe { (ngx.evaluate)(list.as_raw(), self.handle as *const c_void, map.params, std::ptr::null()) };
            if !dlss::succeeded(result) {
                return Err(format!("NGX frame generation evaluation failed ({result:#x})"));
            }
        }
        Ok(())
    }
}

const IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0],
];

pub(crate) struct Frame<'a> {
    pub picture: &'a ID3D12Resource,
    pub depth: &'a ID3D12Resource,
    pub vectors: &'a ID3D12Resource,
    pub outputs: &'a [ID3D12Resource],
    pub render: [u32; 2],
    pub vectors_size: [u32; 2],
    pub mvec_scale: [f32; 2],
    pub jitter: [f32; 2],
    pub to_clip: [[f32; 4]; 4],
    pub from_clip: [[f32; 4]; 4],
    pub to_previous: [[f32; 4]; 4],
    pub from_previous: [[f32; 4]; 4],
    pub axes: [[f32; 3]; 4],
    pub near: f32,
    pub far: f32,
    pub fov: f32,
    pub aspect: f32,
    pub hdr: bool,
    pub depth_inverted: bool,
    pub vectors_jittered: bool,
    pub reset: bool,
}
