//! The reflection resolve's post-spatial hit distance is transient. Copy it
//! before the title aliases the source, keeping the snapshot on the Direct
//! queue in submission order with the RR conversion.

use std::sync::Mutex;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::HostList;

const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;

struct Snapshot {
    texture: ID3D12Resource,
    size: [u32; 2],
    frame: u64,
}

static SNAPSHOT: Mutex<Option<Snapshot>> = Mutex::new(None);

/// Reject missing or invalid dimensions instead of sampling an inactive part
/// of a half-resolution reflection texture.
fn active_size(source: [u32; 2], dimensions: Option<[f32; 2]>) -> Option<[u32; 2]> {
    let [w, h] = dimensions?;
    if !w.is_finite() || !h.is_finite() || w < 1.0 || h < 1.0
        || w > source[0] as f32 + 0.5 || h > source[1] as f32 + 0.5
    {
        return None;
    }
    Some([(w.round() as u32).min(source[0]), (h.round() as u32).min(source[1])])
}

fn allocate(size: [u32; 2]) -> Option<ID3D12Resource> {
    let host = crate::host::host()?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made = None;
    // SAFETY: The output is a local COM resource and the description is for
    // a single non-MSAA texture in its resting shader-read state.
    unsafe { host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, REST, None, &mut made) }.ok()?;
    let made = made?;
    crate::hostmem::committed(crate::hostmem::Pool::RayReconstruction, &heap, &made);
    Some(made)
}

pub(super) fn snapshot(list: &HostList, source: Option<usize>, dimensions: Option<[f32; 2]>, frame: u64) {
    let mut state = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    if state.as_ref().is_some_and(|s| s.frame > frame) {
        return;
    }
    // A compute queue cannot safely serialize this copy with the Direct-queue
    // RR evaluation. Drop this frame's optional guide in that case.
    if list.compute {
        *state = None;
        return;
    }
    let Some(source) = source else { *state = None; return };
    let Some(texture) = crate::resource::host_resource(source as crate::object::This) else {
        *state = None;
        return;
    };
    let Some(copy) = crate::resource::host_copy(source as crate::object::This) else {
        *state = None;
        return;
    };
    let Some(layout) = list.layout_of_now(&copy, 0) else { *state = None; return };
    // SAFETY: host_resource returns the live resource held by the title copy.
    let desc = unsafe { texture.GetDesc() };
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1
        || desc.SampleDesc.Count != 1 || desc.MipLevels != 1 || desc.Width > u64::from(u32::MAX)
        || !matches!(desc.Format, DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R16G16B16A16_TYPELESS)
    {
        *state = None;
        return;
    }
    let Some(size) = active_size([desc.Width as u32, desc.Height], dimensions) else {
        *state = None;
        return;
    };
    if state.as_ref().is_none_or(|s| s.size != size) {
        let Some(texture) = allocate(size) else { *state = None; return };
        *state = Some(Snapshot { texture, size, frame });
    }
    let snap = &mut state.as_mut().unwrap().texture;
    let [to, back] = crate::barriers::around(texture, crate::barriers::WHOLE, layout, crate::barriers::ACCESS_COPY_SOURCE);
    let region = D3D12_BOX { left: 0, top: 0, front: 0, right: size[0], bottom: size[1], back: 1 };
    // SAFETY: Both textures are live, copy-compatible and held by the list.
    // The source's tracked layout and the snapshot's rest state are restored.
    unsafe {
        let dst = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(snap),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let src = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        list.list.ResourceBarrier(&[crate::host::transition(snap, REST, D3D12_RESOURCE_STATE_COPY_DEST)]);
        crate::barriers::record_textures(&list.list, std::slice::from_ref(&to));
        list.list.CopyTextureRegion(&dst, 0, 0, 0, &src, Some(&region));
        crate::barriers::record_textures(&list.list, std::slice::from_ref(&back));
        list.list.ResourceBarrier(&[crate::host::transition(snap, D3D12_RESOURCE_STATE_COPY_DEST, REST)]);
    }
    list.note_gpu_work();
    list.keep(snap);
    list.hold(Box::new(copy));
    state.as_mut().unwrap().frame = frame;
}

pub(super) fn for_frame(list: &HostList, frame: u64) -> Option<ID3D12Resource> {
    if list.compute {
        return None;
    }
    let state = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    let snap = state.as_ref().filter(|s| s.frame == frame)?;
    list.keep(&snap.texture);
    Some(snap.texture.clone())
}

pub(super) fn reset(keep_frame: Option<u64>) {
    let mut state = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
    if state.as_ref().is_some_and(|s| Some(s.frame) != keep_frame) {
        *state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::active_size;

    #[test]
    fn active_dimensions_cover_half_and_full_resolution() {
        assert_eq!(active_size([3840, 2160], Some([1920.0, 1080.0])), Some([1920, 1080]));
        assert_eq!(active_size([3840, 2160], Some([3840.0, 2160.0])), Some([3840, 2160]));
        for size in [None, Some([f32::NAN, 1.0]), Some([0.0, 1.0]), Some([3841.0, 2160.0])] {
            assert_eq!(active_size([3840, 2160], size), None);
        }
    }
}
