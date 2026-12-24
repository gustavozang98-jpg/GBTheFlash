// Resample the title's depth and motion guides to the neural model's grid.
// Point sampling keeps foreground and background motion from being averaged.
cbuffer Params : register(b0) {
    uint g_mode;
    uint g_hdr;
    uint g_src_srgb;
    uint g_same_size;
    uint2 g_src;       // valid depth region
    uint2 g_work;      // destination / neural model size
    float g_white;
    float g_max_ratio;
    uint g_direct_sdr;
    float g_gain;
    float g_keep_luma;
    float g_keep_color;
    float g_depth_near;
    float g_depth_ratio;
    float g_distance;
    uint g_depth_inverted;
    uint2 g_vector_size; // valid motion-vector region
};
Texture2D<float> depth_in : register(t0);
Texture2D<float2> vectors_in : register(t1);
RWTexture2D<float> depth_out : register(u0);
RWTexture2D<float2> vectors_out : register(u1);

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= g_work)) return;
    float2 uv = (float2(id.xy) + 0.5) / float2(g_work);
    uint2 d = min(uint2(uv * float2(g_src)), g_src - 1);
    uint2 v = min(uint2(uv * float2(g_vector_size)), g_vector_size - 1);
    float depth = depth_in.Load(int3(d, 0));
    float2 motion = vectors_in.Load(int3(v, 0));
    depth_out[id.xy] = isfinite(depth) ? saturate(depth) : (g_depth_inverted != 0 ? 0.0 : 1.0);
    vectors_out[id.xy] = all(isfinite(motion)) ? motion : float2(0.0, 0.0);
}
