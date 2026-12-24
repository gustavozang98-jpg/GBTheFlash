// DLSS 5 neural rendering's own passes (`crate::dlss::nr`), compiled on demand
// like the sharpener's (`cs_5_1`).
//
// The model is shown an 8-bit, display-encoded picture at its working size:
// the "proxy". The encode pass makes it from the title's picture: an SDR
// picture as it is (or smaller), an HDR10 picture (PQ, BT.2020) brought to
// linear BT.709 relative to the paper white and pressed into [0, 1) by one
// hue-keeping scalar (x / sqrt(x^2 + 1) on the peak channel: midtones stay
// nearly as they are, the paper white lands at 0.71, nothing clips).
//
// The resolve pass lays the model's answer on the title's picture at its
// own size, per channel, in linear light:
//
//     result = (original + K) * (given + K) / (shown + K) - K
//
// with `shown` what the model was shown and `given` what it gave (both
// enlarged where it worked smaller). Where the picture is what the model
// was shown, that is the model's own answer; where the picture is finer
// (the model worked smaller) or brighter (an HDR highlight the proxy
// pressed down), the model's change is carried over as a ratio, which an
// 8-bit step of the proxy cannot blow up. Near black it is the change
// itself.

cbuffer Params : register(b0) {
    uint g_mode;       // 0 encode, 1 resolve
    uint g_hdr;        // the picture is HDR10: PQ over BT.2020
    uint g_src_srgb;   // the picture's view decodes sRGB itself
    uint g_same_size;  // the model works at the picture's size
    uint g_src_w;
    uint g_src_h;
    uint g_work_w;
    uint g_work_h;
    float g_white;     // HDR10: the nits that are 1.0 (paper white)
    float g_max_ratio; // HDR10: the most a pixel's light is raised
    uint g_direct_sdr;
    float g_gain;
    float g_keep_luma;
    float g_keep_color;
    float g_depth_near;
    float g_depth_ratio;
    float g_distance;
    uint g_depth_inverted;
    uint2 g_depth_size;
    float g_detail;
    float g_edge_protection;
    float g_shadow_protection;
    float g_fade_start;
    float g_structure_extra;
    float g_tone_extra;
    float2 g_reserved;
};

Texture2D<float4> g_src : register(t0);   // the title's picture
Texture2D<float4> g_proxy : register(t1); // resolve: what the model was shown
Texture2D<float4> g_model : register(t2);
Texture2D<float> g_depth : register(t3); // resolve: what the model gave
RWTexture2D<float4> g_dst : register(u0); // encode: the proxy. resolve: the picture
SamplerState g_linear : register(s0);

static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
// One 8x8 output tile plus a one-pixel border. Reuse decoded model
// luminance across neighboring pixels in the native-size detail pass.
groupshared float detail_tile[100];
// Original-picture luminance, with a one-pixel border around each tile.
groupshared float source_tile[100];

// Where the resolve goes from a change (below) to a ratio (above), in
// linear light with white (SDR) or the paper white (HDR10) at 1.
static const float K = 0.05;

float3 finite_or_zero(float3 v) {
    return float3(isfinite(v.x) ? v.x : 0.0, isfinite(v.y) ? v.y : 0.0, isfinite(v.z) ? v.z : 0.0);
}

float3 srgb_to_linear(float3 v) {
    v = saturate(v);
    return lerp(v / 12.92, pow((v + 0.055) / 1.055, 2.4), step(0.04045, v));
}

void prepare_detail(uint3 group_id, uint lane) {
    for (uint i = lane; i < 100; i += 64) {
        int2 at = int2(group_id.xy * 8) + int2(i % 10, i / 10) - 1;
        at = clamp(at, int2(0, 0), int2((int)g_work_w - 1, (int)g_work_h - 1));
        detail_tile[i] = dot(srgb_to_linear(g_model.Load(int3(at, 0)).rgb), LUMA);
    }
}

float3 linear_to_srgb(float3 v) {
    v = saturate(v);
    return lerp(v * 12.92, 1.055 * pow(max(v, 1e-8), 1.0 / 2.4) - 0.055, step(0.0031308, v));
}

// SMPTE ST 2084.
static const float PQ_M1 = 0.1593017578125;
static const float PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375;
static const float PQ_C2 = 18.8515625;
static const float PQ_C3 = 18.6875;

float3 pq_to_nits(float3 e) {
    float3 p = pow(saturate(e), 1.0 / PQ_M2);
    return 10000.0 * pow(max(p - PQ_C1, 0.0) / max(PQ_C2 - PQ_C3 * p, 1e-6), 1.0 / PQ_M1);
}

float3 nits_to_pq(float3 nits) {
    float3 y = pow(saturate(nits / 10000.0), PQ_M1);
    return pow((PQ_C1 + PQ_C2 * y) / (1.0 + PQ_C3 * y), PQ_M2);
}

float3 bt2020_to_bt709(float3 c) {
    return float3(
        dot(c, float3(1.6604910, -0.5876411, -0.0728499)),
        dot(c, float3(-0.1245505, 1.1328999, -0.0083494)),
        dot(c, float3(-0.0181508, -0.1005789, 1.1187297)));
}

float3 bt709_to_bt2020(float3 c) {
    return float3(
        dot(c, float3(0.6274040, 0.3292820, 0.0433136)),
        dot(c, float3(0.0690970, 0.9195400, 0.0113612)),
        dot(c, float3(0.0163916, 0.0880132, 0.8955950)));
}

// The picture's value as linear light: SDR in [0, 1], HDR10 in BT.709
// with the paper white at 1 (below zero outside BT.709).
float3 decode(float3 c) {
    if (g_hdr != 0) {
        return finite_or_zero(bt2020_to_bt709(pq_to_nits(c)) / max(g_white, 1.0));
    }
    return g_src_srgb != 0 ? saturate(c) : srgb_to_linear(c);
}

// The inverse of `decode`, in what the picture stores.
void prepare_source(uint3 group_id, uint lane) {
    for (uint i = lane; i < 100; i += 64) {
        int2 at = int2(group_id.xy * 8) + int2(i % 10, i / 10) - 1;
        at = clamp(at, int2(0, 0), int2((int)g_src_w - 1, (int)g_src_h - 1));
        source_tile[i] = dot(max(decode(g_src.Load(int3(at, 0)).rgb), 0.0), LUMA);
    }
}

float3 encode(float3 lin) {
    if (g_hdr != 0) {
        return nits_to_pq(max(bt709_to_bt2020(lin), 0.0) * max(g_white, 1.0));
    }
    return linear_to_srgb(lin);
}

// Linear light into the proxy's range: one scalar on the peak channel, so
// no hue moves and no channel clips.
float3 to_proxy(float3 lin) {
    lin = max(lin, 0.0);
    if (g_hdr == 0) {
        return saturate(lin);
    }
    float m = max(lin.r, max(lin.g, lin.b));
    return m > 1e-6 ? lin * rsqrt(m * m + 1.0) : lin;
}

float4 load_src(int2 at) {
    int2 q = clamp(at, int2(0, 0), int2((int)g_src_w - 1, (int)g_src_h - 1));
    return g_src.Load(int3(q, 0));
}

// Preserve the source's lighting and chromaticity while retaining neural
// detail. This applies to the whole picture because no object mask is supplied.
float3 stabilize(float3 original, float3 result) {
    float before = dot(max(original, 0.0), LUMA);
    float after = dot(max(result, 0.0), LUMA);
    result += (before - after) * clamp(g_keep_luma, 0.0, 2.0);
    float level = dot(max(result, 0.0), LUMA);
    float weight = clamp(g_keep_color, 0.0, 2.0) * smoothstep(0.005, 0.05, before);
    float3 source_color = max(original, 0.0) * (level / max(before, 1e-5));
    return max(lerp(result, source_color, weight), 0.0);
}

// NGX accepts intensity up to one. Above that, extend only the luminance
// correction. A fixed soft limit avoids increasing chroma noise and prevents
// the limit itself from growing with the experimental gain.
float3 extend_neural_correction(float3 original, float3 result) {
    // Blend explicitly below one. Some runtimes ignore their intensity hint.
    if (g_gain <= 1.0) return lerp(original, result, saturate(g_gain));
    float light = max(dot(max(original, 0.0), LUMA), 0.0);
    float level = dot(max(result, 0.0), LUMA);
    if (level <= 1e-6) return result;
    float delta = dot(result - original, LUMA);
    float floor_noise = max(0.00008, 0.003 * light);
    delta *= smoothstep(floor_noise, 3.0 * floor_noise, abs(delta));
    float limit = max(0.0001, 0.20 * light);
    float shadow = smoothstep(0.002, 0.035, light);
    float boost = delta * (g_gain - 1.0) * shadow;
    boost /= 1.0 + abs(boost) / limit;
    return result + max(result, 0.0) * (boost / level);
}

// Above the runtime's maximum intensity, enhance local model detail in
// luminance. Keep the correction bounded to reduce halos and color shifts.
// Bound the added luminance detail, especially on dark surfaces and
// high-contrast edges. Preserve chromaticity and smoothly limit high gains.
float3 apply_bounded_detail(float3 result, float center, float surround) {
    float light = dot(max(result, 0.0), LUMA);
    if (light <= 1e-6) return result;
    float delta = center - surround;
    float contrast = abs(delta) / max(center + surround, 0.015);
    float edge_weight = max(0.0, 1.0 - clamp(g_edge_protection, 0.0, 2.0) * smoothstep(0.15, 0.75, contrast));
    float shadow_weight = max(0.0, 1.0 - clamp(g_shadow_protection, 0.0, 2.0)
        * (1.0 - smoothstep(0.005, 0.05, light)));
    // Detail has its own control. Ramp it in above one without multiplying
    // it by the experimental gain a second time.
    float limit = max(0.0001, min(0.012 + 0.08 * center, 0.12 * light));
    float floor_noise = max(0.00008, 0.003 * max(center, surround));
    float noise_weight = smoothstep(floor_noise, 3.0 * floor_noise, abs(delta));
    float strength = log2(max(g_gain, 1.0)) * g_detail + 0.5 * log2(1.0 + g_structure_extra);
    // A lower-resolution model has less spatial detail. Avoid amplifying
    // its interpolation grid into visible blocks on distant surfaces.
    if (g_work_w < g_src_w && g_work_h < g_src_h) {
        float scale = min(float(g_work_w) / g_src_w, float(g_work_h) / g_src_h);
        strength *= scale * scale;
    }
    float boost = strength * delta
        * edge_weight * shadow_weight * noise_weight;
    boost = boost / (1.0 + abs(boost) / limit);
    return result * (1.0 + boost / light);
}

float3 enhance_detail(float3 result, uint2 tid) {
    if ((g_gain <= 1.0 || g_detail <= 0.0) && g_structure_extra <= 0.0) return result;
    // Above structure four, derive extra microcontrast from the title's
    // source neighborhood, not the neural output that can vary each frame.
    if (g_structure_extra > 0.0) {
        uint at = (tid.y % 8 + 1) * 10 + tid.x % 8 + 1;
        float center = source_tile[at];
        float surround = 0.25 * (source_tile[at - 1] + source_tile[at + 1]
            + source_tile[at - 10] + source_tile[at + 10]);
        return apply_bounded_detail(result, center, surround);
    }
    if (g_same_size != 0) {
        uint at = (tid.y % 8 + 1) * 10 + tid.x % 8 + 1;
        float center = detail_tile[at];
        float surround = 0.25 * (detail_tile[at - 1] + detail_tile[at + 1]
            + detail_tile[at - 10] + detail_tile[at + 10]);
        return apply_bounded_detail(result, center, surround);
    }
    float2 uv = (float2(tid) + 0.5) / float2(g_src_w, g_src_h);
    float2 d = (g_work_w > g_src_w || g_work_h > g_src_h)
        ? 1.0 / float2(g_src_w, g_src_h) : 1.0 / float2(g_work_w, g_work_h);
    float center = dot(srgb_to_linear(g_model.SampleLevel(g_linear, uv, 0).rgb), LUMA);
    float surround = 0.25 * (
        dot(srgb_to_linear(g_model.SampleLevel(g_linear, uv + float2(d.x, 0), 0).rgb), LUMA) +
        dot(srgb_to_linear(g_model.SampleLevel(g_linear, uv - float2(d.x, 0), 0).rgb), LUMA) +
        dot(srgb_to_linear(g_model.SampleLevel(g_linear, uv + float2(0, d.y), 0).rgb), LUMA) +
        dot(srgb_to_linear(g_model.SampleLevel(g_linear, uv - float2(0, d.y), 0).rgb), LUMA));
    return apply_bounded_detail(result, center, surround);
}

// Keep small changes intact and smoothly limit large ones. This is symmetric
// for darkening and brightening, including near-black source pixels.
float soft_limit(float value, float limit) {
    float magnitude = abs(value);
    float knee = 0.5 * limit;
    float excess = max(magnitude - knee, 0.0);
    float limited = min(magnitude, knee) + excess / (1.0 + excess / max(limit - knee, 1e-6));
    return sign(value) * limited;
}

// A spatial evaluation has no reliable previous frame. Limit large changes
// against the current picture without retaining stale pixels during motion.
float3 stabilize_spatial(float3 original, float3 result) {
    if (g_reserved.x < 0.5 || g_gain <= 0.0) return result;
    float3 delta = finite_or_zero(result) - max(original, 0.0);
    float light = dot(max(original, 0.0), LUMA);
    float luma = dot(delta, LUMA);
    float3 chroma = delta - luma;
    float magnitude = max(abs(chroma.r), max(abs(chroma.g), abs(chroma.b)));
    // At structure above four, the model has no reliable history in the
    // spatial path. Narrow the per-frame luminance change as the bounded
    // source-detail extension rises, leaving the established 0-to-4 look intact.
    float limit = lerp(0.22 * light + 0.008, 0.12 * light + 0.004,
                       saturate(g_structure_extra));
    float scale = magnitude > 1e-6 ? soft_limit(magnitude, 0.75 * limit) / magnitude : 1.0;
    return max(original, 0.0) + soft_limit(luma, limit) + chroma * scale;
}

// At high gain, keep the model's changes near the source on locally flat
// surfaces. Use the original neighborhood to allow more change at real
// boundaries. This protects both white fabric and dark fabric from strongly
// inverted luminance or chroma while retaining the underlying source detail.
float3 protect_high_gain(float3 original, float3 result, uint2 tid) {
    float protection = max(smoothstep(3.0, 4.0, g_gain),
                           smoothstep(0.0, 1.0, g_structure_extra));
    if (protection <= 0.0) return result;
    uint at = (tid.y % 8 + 1) * 10 + tid.x % 8 + 1;
    float light = source_tile[at];
    float variation = max(max(abs(source_tile[at - 1] - light), abs(source_tile[at + 1] - light)),
        max(abs(source_tile[at - 10] - light), abs(source_tile[at + 10] - light)));
    float limit = max(0.0015, min(0.055 * light + 0.12 * variation, 0.10 * light + 0.002));
    float3 delta = finite_or_zero(result) - max(original, 0.0);
    float luma_delta = dot(delta, LUMA);
    float3 chroma_delta = delta - luma_delta;
    float chroma_size = max(abs(chroma_delta.r), max(abs(chroma_delta.g), abs(chroma_delta.b)));
    float chroma_scale = chroma_size > 1e-6
        ? soft_limit(chroma_size, 0.65 * limit + 0.0005) / chroma_size : 1.0;
    float3 protected_color = max(original, 0.0) + soft_limit(luma_delta, limit) + chroma_delta * chroma_scale;
    return lerp(result, max(protected_color, 0.0), protection);
}

// Extend local tone beyond the driver's requested range using a bounded
// luminance curve. Preserve chromaticity and leave HDR highlights alone.
float3 extend_tone(float3 result) {
    if (abs(g_tone_extra) < 1e-5) return result;
    float light = dot(max(result, 0.0), LUMA);
    if (light <= 1e-6 || light >= 1.0) return result;
    float amount = g_tone_extra / (1.0 + abs(g_tone_extra));
    float delta = light * (1.0 - light) * amount * 0.25;
    return max(result * (1.0 + delta / light), 0.0);
}

void encode_pass(uint2 tid) {
    if (tid.x >= g_work_w || tid.y >= g_work_h) {
        return;
    }
    // At native size the four footprint taps all address the same texel.
    // SDR stored in a non-sRGB view is already display encoded, so the
    // decode/encode round trip also cancels. HDR still needs the full path.
    if (g_same_size != 0) {
        float3 c = g_src.Load(int3(tid, 0)).rgb;
        if (g_hdr == 0 && g_src_srgb == 0) {
            g_dst[tid] = float4(c, 1.0);
        } else {
            g_dst[tid] = float4(linear_to_srgb(to_proxy(decode(c))), 1.0);
        }
        return;
    }
    // Supersampling interpolates the source in linear light before encoding.
    if (g_work_w > g_src_w || g_work_h > g_src_h) {
        float2 at = (float2(tid) + 0.5) * float2(g_src_w, g_src_h)
            / float2(g_work_w, g_work_h) - 0.5;
        int2 p = int2(floor(at));
        float2 t = frac(at);
        float3 a = lerp(decode(load_src(p).rgb), decode(load_src(p + int2(1, 0)).rgb), t.x);
        float3 b = lerp(decode(load_src(p + int2(0, 1)).rgb), decode(load_src(p + int2(1, 1)).rgb), t.x);
        g_dst[tid] = float4(linear_to_srgb(to_proxy(lerp(a, b, t.y))), 1.0);
        return;
    }
    // Integrate the exact source footprint. Nearest-texel taps jump as the
    // camera moves, especially at fractional scales, and can cause flicker.
    // Each texel contributes in proportion to its covered area in linear light.
    float2 span = float2(g_src_w, g_src_h) / float2(g_work_w, g_work_h);
    float2 lo = float2(tid) * span;
    float2 hi = (float2(tid) + 1.0) * span;
    int2 first = int2(floor(lo));
    int2 end = int2(ceil(hi));
    float3 sum = 0.0;
    float total = 0.0;
    [loop] for (int y = first.y; y < end.y; ++y) {
        [loop] for (int x = first.x; x < end.x; ++x) {
            int2 p = int2(x, y);
            float2 overlap = max(min(hi, float2(p) + 1.0) - max(lo, float2(p)), 0.0);
            float weight = overlap.x * overlap.y;
            sum += to_proxy(decode(load_src(p).rgb)) * weight;
            total += weight;
        }
    }
    g_dst[tid] = float4(linear_to_srgb(sum / max(total, 1e-6)), 1.0);
}

// Decode each texel before interpolation. Filtering encoded RGB first gives
// different values at moving edges in the model and the input proxy.
void sample_work_linear(float2 uv, out float3 shown, out float3 given) {
    float2 at = uv * float2(g_work_w, g_work_h) - 0.5;
    int2 base = int2(floor(at));
    float2 f = frac(at);
    shown = 0.0;
    given = 0.0;
    [unroll] for (int y = 0; y < 2; ++y) {
        [unroll] for (int x = 0; x < 2; ++x) {
            int2 p = clamp(base + int2(x, y), int2(0, 0), int2((int)g_work_w - 1, (int)g_work_h - 1));
            float weight = (x == 0 ? 1.0 - f.x : f.x) * (y == 0 ? 1.0 - f.y : f.y);
            shown += srgb_to_linear(g_proxy.Load(int3(p, 0)).rgb) * weight;
            given += srgb_to_linear(g_model.Load(int3(p, 0)).rgb) * weight;
        }
    }
}

// Reconstruct the model's change using the original picture as a guide.
// Samples across a silhouette must not transfer their shadows or colors to
// the other surface. Soft weights preserve smooth transitions on flat areas.
void sample_work_guided(float2 uv, float3 original, out float3 shown,
                        out float3 given, out float confidence) {
    float2 at = uv * float2(g_work_w, g_work_h) - 0.5;
    int2 base = int2(floor(at));
    float2 f = frac(at);
    float3 guide = linear_to_srgb(to_proxy(max(original, 0.0)));
    float total = 0.0;
    float agreement = 0.0;
    shown = 0.0;
    given = 0.0;
    [unroll] for (int y = 0; y < 2; ++y) {
        [unroll] for (int x = 0; x < 2; ++x) {
            int2 p = clamp(base + int2(x, y), int2(0, 0),
                           int2((int)g_work_w - 1, (int)g_work_h - 1));
            float spatial = (x == 0 ? 1.0 - f.x : f.x) * (y == 0 ? 1.0 - f.y : f.y);
            float3 proxy = g_proxy.Load(int3(p, 0)).rgb;
            float3 difference = proxy - guide;
            float similarity = rcp(1.0 + 100.0 * dot(difference * difference, LUMA));
            float weight = spatial * (0.001 + similarity * similarity);
            shown += srgb_to_linear(proxy) * weight;
            given += srgb_to_linear(g_model.Load(int3(p, 0)).rgb) * weight;
            total += weight;
            agreement += spatial * similarity;
        }
    }
    shown /= max(total, 1e-6);
    given /= max(total, 1e-6);
    // If no nearby model sample represents this surface, retain more of
    // the original instead of assigning a neighbor's dark correction.
    confidence = smoothstep(0.04, 0.55, agreement);
}

// Integrate the model and proxy over each output pixel's footprint in linear
// light. At up to 4x per axis this intersects at most five texels per axis.
float3 filter_supersampled(uint2 tid, out float3 shown) {
    float2 ratio = float2(g_work_w, g_work_h) / float2(g_src_w, g_src_h);
    float2 lo = float2(tid) * ratio;
    float2 hi = (float2(tid) + 1.0) * ratio;
    int2 origin = int2(floor(lo));
    float3 model_sum = 0.0;
    float3 proxy_sum = 0.0;
    float total = 0.0;
    int taps = min((int)ceil(max(ratio.x, ratio.y)) + 1, 5);
    [loop] for (int y = 0; y < taps; ++y) {
        [loop] for (int x = 0; x < taps; ++x) {
            int2 p = origin + int2(x, y);
            float2 overlap = max(min(hi, float2(p) + 1.0) - max(lo, float2(p)), 0.0);
            float weight = overlap.x * overlap.y;
            int2 q = clamp(p, int2(0, 0), int2((int)g_work_w - 1, (int)g_work_h - 1));
            model_sum += srgb_to_linear(g_model.Load(int3(q, 0)).rgb) * weight;
            proxy_sum += srgb_to_linear(g_proxy.Load(int3(q, 0)).rgb) * weight;
            total += weight;
        }
    }
    shown = proxy_sum / max(total, 1e-6);
    return model_sum / max(total, 1e-6);
}

// Fade only when a valid scene depth view and projection were supplied.
float effect_weight(uint2 tid) {
    if (g_distance <= 0.0) return 1.0;
    uint2 p = min(uint2((float2(tid) + 0.5) / float2(g_src_w, g_src_h) * float2(g_depth_size)), g_depth_size - 1);
    float d = g_depth.Load(int3(p, 0));
    if (!isfinite(d) || d < 0.0 || d > 1.0) return 1.0;
    float denominator = g_depth_inverted != 0 ? d + (1.0 - d) * g_depth_ratio : 1.0 - d * (1.0 - g_depth_ratio);
    float z = g_depth_near / max(denominator, 1e-8);
    return 1.0 - smoothstep(g_distance * g_fade_start, g_distance, z);
}

void resolve_pass(uint2 tid) {
    if (tid.x >= g_src_w || tid.y >= g_src_h) {
        return;
    }
    float4 source = g_src.Load(int3(tid, 0));
    // At native size in 8-bit SDR, the proxy is exactly the source's RGB.
    // The resolve ratio cancels its source term, leaving the model's RGB
    // before the optional lighting and color preservation.
    if (g_direct_sdr != 0) {
        float3 model = g_model.Load(int3(tid, 0)).rgb;
        float3 original = srgb_to_linear(source.rgb);
        float3 color = stabilize(original, srgb_to_linear(model));
        color = stabilize_spatial(original, extend_tone(extend_neural_correction(original, color)));
        color = lerp(original, protect_high_gain(original, enhance_detail(color, tid), tid), effect_weight(tid));
        color = linear_to_srgb(color);
        g_dst[tid] = float4(saturate(color), source.a);
        return;
    }
    float3 original = decode(source.rgb);
    float3 shown_linear;
    float3 given_linear;
    float confidence = 1.0;
    if (g_work_w > g_src_w || g_work_h > g_src_h) {
        given_linear = filter_supersampled(tid, shown_linear);
    } else if (g_same_size != 0) {
        shown_linear = srgb_to_linear(g_proxy.Load(int3(tid, 0)).rgb);
        given_linear = srgb_to_linear(g_model.Load(int3(tid, 0)).rgb);
    } else {
        float2 uv = (float2(tid) + 0.5) / float2(g_src_w, g_src_h);
        if (g_work_w < g_src_w && g_work_h < g_src_h) {
            sample_work_guided(uv, original, shown_linear, given_linear, confidence);
        } else {
            sample_work_linear(uv, shown_linear, given_linear);
        }
    }
    float3 before = max(original, 0.0);
    float3 result =
        (before + K) * (given_linear + K) / (shown_linear + K) - K;
    result = stabilize(before, result);
    result = stabilize_spatial(before, extend_tone(extend_neural_correction(before, result)));
    result = lerp(original, protect_high_gain(before, enhance_detail(result, tid), tid),
                  effect_weight(tid) * confidence);
    if (g_hdr != 0) {
        // Brightening is held to `g_max_ratio` of the pixel's light (plus
        // a floor): a highlight in a part the model brightened as a whole.
        float was = dot(before, LUMA);
        float now = dot(max(result, 0.0), LUMA);
        float most = was * g_max_ratio + 0.02;
        if (now > most) {
            result *= most / now;
        }
    }
    // Colour outside BT.709, which the proxy cannot hold, is kept as it was.
    result += min(original, 0.0);
    g_dst[tid] = float4(encode(finite_or_zero(result)), source.a);
}

[numthreads(8, 8, 1)]
void main(uint3 tid : SV_DispatchThreadID, uint3 group_id : SV_GroupID, uint lane : SV_GroupIndex) {
    // All lanes, including those outside the image, reach the barrier.
    bool need_detail = g_mode == 1 && (g_gain > 1.0 || g_structure_extra > 0.0) && g_same_size != 0;
    bool need_source = g_mode == 1 && (g_gain > 3.0 || g_structure_extra > 0.0);
    if (need_detail) prepare_detail(group_id, lane);
    if (need_source) prepare_source(group_id, lane);
    if (need_detail || need_source) GroupMemoryBarrierWithGroupSync();
    if (g_mode == 0) {
        encode_pass(tid.xy);
    } else {
        resolve_pass(tid.xy);
    }
}
