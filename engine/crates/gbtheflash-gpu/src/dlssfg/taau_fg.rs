//! Frame generation from the native temporal upscaler's frame description.
use super::*;

static LAST_NATIVE_STAGE: AtomicU32 = AtomicU32::new(0);

/// Report capture progress separately from requested frame generation.
pub(crate) fn native_status() -> Option<&'static str> {
    if !crate::dlss::taau_active() || (wanted().1 == 0 && generated_each() == 0) {
        return None;
    }
    Some(match LAST_NATIVE_STAGE.load(Relaxed) {
        1 => "Aguardando dimensões",
        2 => "Guias ausentes ou ambíguas",
        3 => match LAST_NATIVE_PRESENT.load(Relaxed) {
            1 => "Guias ainda não chegaram à apresentação",
            2 => "Câmera incompatível",
            3 => "Falha na geração",
            4 => "Interpolação registrada",
            _ => "Guias capturados; aguardando interpolação",
        },
        4 => "Câmera do TAAU não capturada",
        _ => "Aguardando executor do TAAU",
    })
}

pub fn native_capture_wanted() -> bool {
    crate::dlss::taau_active()
        && (wanted().1 != 0 || generated_each() != 0
            || crate::xefg::presents() || crate::framewarp::wants_inputs() || crate::rr::ready()
            || crate::dlss::nr::native_temporal_wanted() || crate::dlss::nr::native_depth_wanted())
}

// The native executor binds the resource at view + 0x28. The view also
// carries native metadata at +8, which need not be a translated resource.
// Wrapped inputs first lead through the surface to the view.
unsafe fn native_candidates(frame: *const u8, offset: usize) -> [usize; 5] {
    let first = unsafe { frame.add(offset).cast::<usize>().read_unaligned() };
    if first == 0 || first % 8 != 0 { return [0; 5]; }
    let word = |p: usize, at: usize| unsafe { ((p + at) as *const usize).read_unaligned() };
    if matches!(offset, 0x70 | 0x88) {
        let metadata = word(first, 8);
        let bound = if metadata != 0 && metadata % 8 == 0 { word(metadata, 0x28) } else { 0 };
        return [first, metadata, bound, 0, 0];
    }
    if matches!(offset, 0x20 | 0x30) {
        return [first, word(first, 8), word(first, 0x28), 0, 0];
    }
    let surface = word(first, 8);
    if surface == 0 || surface % 8 != 0 { return [surface, 0, 0, 0, 0]; }
    let view = word(surface, 0x28);
    let metadata = word(surface, 8);
    if view == 0 || view % 8 != 0 { return [surface, metadata, 0, 0, 0]; }
    [surface, metadata, view, word(view, 8), word(view, 0x28)]
}

fn depth_format(format: i32) -> bool {
    matches!(format, 19 | 20 | 21 | 22 | 39 | 40 | 41 | 44 | 45 | 46 | 47 | 53 | 55 | 56)
}

fn motion_format(format: i32) -> bool {
    matches!(format, 16 | 17 | 18 | 33 | 34 | 35 | 36 | 37 | 38)
}

fn projection_parameters(p: &fgcamera::Pose) -> Option<([f32; 2], f32, bool)> {
    let a = p.projection[2][2];
    let b = p.projection[3][2];
    let sy = p.projection[1][1];
    if !a.is_finite() || !b.is_finite() || !sy.is_finite() || sy <= 0.0 { return None; }
    // A reversed-Z projection can have an infinite far plane (a == 0).
    // SDK consumers still require a finite, positive far distance.
    if a.abs() <= 1e-7 && b > 0.0 {
        let fov = 2.0 * (1.0 / sy).atan();
        return ((0.01..3.1).contains(&fov) && b > 0.0)
            .then_some(([b, 1e30_f32], fov, true));
    }
    let at_zero = (b / a).abs();
    let at_one = (b / (a + 1.0)).abs();
    let (near, far) = (at_zero.min(at_one), at_zero.max(at_one));
    let fov = 2.0 * (1.0 / sy).atan();
    if !near.is_finite() || !far.is_finite() || near <= 0.0 || far <= near
        || !fov.is_finite() || !(0.01..3.1).contains(&fov) { return None; }
    Some(([near, far], fov, at_one < at_zero))
}

pub(crate) unsafe fn native_resources(
    frame: *const u8, render: [u32; 2], output: [u32; 2],
) -> Option<(This, This, Option<This>, Vec<(usize, crate::resource::Held)>)> {
    if frame.is_null() { return None; }
    let mut pins = Vec::new();
    let mut depth = None;
    let mut vectors = None;
    let mut color = None;
    let mut multiple_colors = false;
    for offset in [0, 8, 0x20, 0x28, 0x70, 0x88] {
        for address in unsafe { native_candidates(frame, offset) } {
        let resource = address as This;
        if resource.is_null() { continue; }
        if pins.iter().any(|(r, _)| *r == resource as usize) { continue; }
        let Some(pin) = crate::resource::held_texture(resource as usize) else { continue; };
        let Some(host) = crate::resource::host_resource(resource) else { continue; };
        let (desc, _) = describe(host);
        let size = [desc.Width as u32, desc.Height];
        if depth_format(desc.Format.0) && size == render {
            if depth.replace(resource).is_some() { return None; }
        } else if motion_format(desc.Format.0) && (size == render || size == output) {
            if vectors.replace(resource).is_some() { return None; }
        } else if desc.Format.0 == 10 && size == render {
            multiple_colors |= color.replace(resource).is_some();
        }
        pins.push((resource as usize, pin));
        }
    }
    Some((depth?, vectors?, if multiple_colors { None } else { color }, pins))
}

// Each stage is reported once. The render thread never writes a log per frame.
fn native_stage(bit: u32, reason: &'static str) {
    LAST_NATIVE_STAGE.store(bit, Relaxed);
    static REPORTED: AtomicU32 = AtomicU32::new(0);
    if REPORTED.fetch_or(1 << bit, Relaxed) & (1 << bit) == 0 {
        tracing::info!(reason, "TAAU frame generation: capture status");
    }
}

// Report the registered views once when classification fails. This is
// intentionally outside the normal per-frame capture path.
unsafe fn report_native_views(frame: *const u8, render: [u32; 2], output: [u32; 2]) {
    static REPORTED: std::sync::Once = std::sync::Once::new();
    REPORTED.call_once(|| {
        let mut views = Vec::new();
        let mut paths = Vec::new();
        for offset in [0, 8, 0x20, 0x28, 0x70, 0x88] {
            let candidates = unsafe { native_candidates(frame, offset) };
            paths.push((offset, candidates.map(|p| format!("{p:#x}"))));
            for (index, address) in candidates.into_iter().enumerate() {
                let resource = address as This;
                let Some(_pin) = crate::resource::held_texture(address) else { continue; };
                let Some(host) = crate::resource::host_made(resource) else {
                    views.push((offset, index, 0, 0, -1));
                    continue;
                };
                let (desc, _) = describe(host);
                views.push((offset, index, desc.Width, desc.Height, desc.Format.0));
            }
        }
        tracing::info!(?render, ?output, ?views, ?paths, "TAAU frame generation: registered native views");
    });
}

/// Capture registered textures of the expected shape and format. Reject
/// ambiguous candidates instead of feeding an unrelated texture to a generator.
pub unsafe fn native_dispatched(frame: *const u8, title_list: usize) {
    if !native_capture_wanted() || frame.is_null() || title_list == 0 { return; }
    let Some(("TAAU", [rw, rh, ow, oh])) = crate::dlss::dispatch_sizes() else {
        native_stage(1, "Aguardando dimensões do TAAU.");
        return;
    };
    let Some((depth, vectors, color, _pins)) = (unsafe { native_resources(frame, [rw, rh], [ow, oh]) }) else {
        if crate::rr::ready() {
            crate::rr::native_wait("Profundidade ou vetores do TAAU ausentes ou ambíguos.");
        }
        unsafe { report_native_views(frame, [rw, rh], [ow, oh]) };
        native_stage(2, "Profundidade ou vetores ausentes ou ambíguos.");
        missed_upscale(Some(title_list as This)); return;
    };
    let Some(vector_host) = crate::resource::host_resource(vectors) else { return; };
    let (vd, _) = describe(vector_host);
    let vectors_at_output = [vd.Width as u32, vd.Height] == [ow, oh];
    let title_list = title_list as This;
    let mut recorded = false;
    crate::list::with_state(title_list, |list, state| {
        if crate::resource::host_resource(depth).is_none() { return; }
        let captured = fgcamera::take_native(list, |pose| {
            let (planes, fov, inverted) = projection_parameters(pose)?;
            let d = Dispatched {
                depth, vectors, render: [rw, rh], upscale: [ow, oh],
                vectors_scale: [1.0, 1.0], jitter: pose.jitter_pixels([rw, rh]),
                reset: unsafe { frame.add(0x3d).read() != 0 },
                planes: if inverted { [planes[1], planes[0]] } else { planes },
                fov, depth_inverted: inverted, vectors_jittered: false, vectors_at_output,
            };
            let view = View::synced(pose, &d)?;
            Some((d, view))
        });
        if let Some((d, view)) = captured {
            if crate::rr::ready() {
                // The executor binds the resource at +0x28 of the output view.
                let output = unsafe {
                    let view = frame.add(0x30).cast::<usize>().read_unaligned();
                    if view == 0 { std::ptr::null_mut() } else {
                        ((view + 0x28) as *const This).read_unaligned()
                    }
                };
                crate::dlss::native_reconstruct(list, state, color, output, &d);
            }
            if wants_inputs() {
                SYNCED_HITS.fetch_add(1, Relaxed);
                dispatched_with_view(list, title_list, &d, Some(view));
            }
            recorded = true;
            native_stage(3, "Guias e câmera do TAAU capturados.");
        } else {
            native_stage(4, "Nenhuma câmera única e compatível nesta gravação.");
            SYNCED_MISSES.fetch_add(1, Relaxed);
            if crate::rr::ready() {
                crate::rr::native_wait("Aguardando câmera compatível com o TAAU.");
            }
        }
    });
    if !recorded { missed_upscale(Some(title_list)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_paths_include_the_bound_resource() {
        let mut frame = [0usize; 22];
        let mut wrapper = [0usize; 6];
        let mut surface = [0usize; 6];
        let mut view = [0usize; 6];
        let mut metadata = [0usize; 6];
        let resource = 0x123456usize;
        metadata[5] = resource;
        view[1] = metadata.as_ptr() as usize;
        view[5] = resource;
        wrapper[1] = surface.as_ptr() as usize;
        surface[5] = view.as_ptr() as usize;
        frame[1] = wrapper.as_ptr() as usize;
        frame[4] = view.as_ptr() as usize;
        frame[14] = view.as_ptr() as usize;
        let ptr = frame.as_ptr().cast::<u8>();
        assert!(unsafe { native_candidates(ptr, 8) }.contains(&resource));
        assert!(unsafe { native_candidates(ptr, 0x20) }.contains(&resource));
        assert!(unsafe { native_candidates(ptr, 0x70) }.contains(&resource));
    }

    #[test]
    fn projection_recovers_both_depth_directions() {
        let (near, far) = (0.1_f32, 1000.0_f32);
        for inverted in [false, true] {
            let a = if inverted { near / (far - near) } else { -far / (far - near) };
            let b = if inverted { near * far / (far - near) } else { -near * far / (far - near) };
            let mut projection = [[0.0; 4]; 4];
            projection[1][1] = 1.5;
            projection[2][2] = a;
            projection[3][2] = b;
            let pose = fgcamera::Pose {
                rotation: [[0.0; 4]; 4], inverse: [[0.0; 4]; 4],
                projection, position: [0.0; 3], jitter: [0.0; 2],
            };
            let (planes, fov, actual) = projection_parameters(&pose).unwrap();
            assert_eq!(actual, inverted);
            assert!((planes[0] - near).abs() < 0.0001);
            assert!((planes[1] - far).abs() < 1.0);
            assert!(fov > 0.0 && fov < 3.1);
        }
    }

    #[test]
    fn accepts_infinite_reversed_depth() {
        let mut projection = [[0.0; 4]; 4];
        projection[1][1] = 1.5;
        projection[3][2] = 0.1;
        let pose = fgcamera::Pose {
            rotation: [[0.0; 4]; 4], inverse: [[0.0; 4]; 4],
            projection, position: [0.0; 3], jitter: [0.0; 2],
        };
        let (planes, _, inverted) = projection_parameters(&pose).unwrap();
        assert!(inverted);
        assert_eq!(planes[0], 0.1);
        assert!(planes[1].is_finite() && planes[1] > 1000.0);
    }

    #[test]
    fn rejects_invalid_projection_and_separates_guide_formats() {
        let pose = fgcamera::Pose {
            rotation: [[0.0; 4]; 4], inverse: [[0.0; 4]; 4],
            projection: [[0.0; 4]; 4], position: [0.0; 3], jitter: [0.0; 2],
        };
        assert!(projection_parameters(&pose).is_none());
        assert!(depth_format(40) && !motion_format(40));
        assert!(motion_format(34) && !depth_format(34));
        assert!(!motion_format(10) && !depth_format(10));
    }
}
