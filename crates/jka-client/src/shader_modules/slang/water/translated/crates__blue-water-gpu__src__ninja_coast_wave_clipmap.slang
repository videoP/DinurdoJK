// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_coast_wave_clipmap.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct NinjaWaveClipmap {
    float4 window;
    float4 detail;
};[[vk::binding(0, 0)]] ConstantBuffer<NinjaWaveClipmap> ninja_wave_bake : register(b0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> ninja_wave_output : register(u1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> ninja_wave_previous_mip : register(t2, space0);

[[vk::binding(0, 5)]] ConstantBuffer<NinjaWaveClipmap> ninja_wave_clip : register(b0, space5);
[[vk::binding(1, 5)]] Texture2DArray<float4> ninja_wave_cache : register(t1, space5);
[[vk::binding(2, 5)]] SamplerState ninja_wave_sampler : register(s2, space5);

float2 ninja_wave_center(float4 window, float cell) {
    return floor(window.xy / cell + 0.5) * cell;
}

float2 ninja_wave_slope(JkaFastWave wp_sample_value) {
    return -wp_sample_value.normal.xz / max(wp_sample_value.normal.y, 0.05);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void ninja_wave_bake_main(uint3 id : SV_DispatchThreadID) {
    let width = float(wp_dims(ninja_wave_output).x);
    let window = ninja_wave_bake.window;
    let levels = uint(window.w);
    let extent = window.z * exp2(float(id.z % levels));
    let cell = extent / width;
    let xz = ninja_wave_center(window, cell) + (float2(id.xy) + 0.5) * cell - 0.5 * extent;
    let dx = float2(cell, 0.0);
    let dy = float2(0.0, cell);
    if (id.z >= levels) {
        let slope = ninja_coast_wave_slope_grad(xz, xz, 0.0, true, 0u, dx, dy, ninja_wave_bake.detail.x);
        wp_store(ninja_wave_output, int2(id.xy), id.z, float4(slope, 0.0, 0.0));
        return;
    }
    let wave = jka_fast_wave_grad(xz, 0.0, dx, dy, ninja_wave_bake.detail.x);
    let slope = ninja_wave_slope(wave);
    
    wp_store(ninja_wave_output, int2(id.xy), id.z, float4(slope, wave.variance + dot(slope, slope), wave.foam));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void ninja_wave_mip(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= wp_dims(ninja_wave_output))) { return; }
    let lo = int2(id.xy * 2u);
    let sum = wp_load(ninja_wave_previous_mip, lo, id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(1, 0), id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(0, 1), id.z, 0)
        + wp_load(ninja_wave_previous_mip, lo + int2(1, 1), id.z, 0);
    wp_store(ninja_wave_output, int2(id.xy), id.z, sum * 0.25);
}

float4 ninja_wave_read(float2 xz, float2 dx, float2 dy, uint layer, uint offset) {
    let window = ninja_wave_clip.window;
    let extent = window.z * exp2(float(layer));
    let width = float(wp_dims(ninja_wave_cache).x);
    let uv = (xz - ninja_wave_center(window, extent / width)) / extent + 0.5;
    return wp_sample_grad(ninja_wave_cache, ninja_wave_sampler, uv, layer + offset, dx / extent, dy / extent);
}

float ninja_wave_bound(float2 xz, float2 dx, float2 dy) {
    let delta = abs(xz - ninja_wave_clip.window.xy);
    return max(delta.x, delta.y) + max(length(dx), length(dy));
}

uint ninja_wave_level(float bound, float extent) {
    return uint(ceil(log2(max(bound / (extent * 0.48), 1.0))));
}

JkaFastWave ninja_cached_wave(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let window = ninja_wave_clip.window;
    let bound = ninja_wave_bound(xz, dx, dy);
    let layer = ninja_wave_level(bound, window.z);
    if (calm > 0.0 || layer >= uint(window.w)) {
        return jka_fast_wave_grad(xz, calm, dx, dy, fft_detail);
    }
    
    
    let extent = window.z * exp2(float(layer));
    let share = smoothstep(0.42, 0.48, bound / extent);
    var packed = ninja_wave_read(xz, dx, dy, layer, 0u);
    if (share > 0.0 && layer + 1u < uint(window.w)) {
        packed = lerp(packed, ninja_wave_read(xz, dx, dy, layer + 1u, 0u), share);
    }
    let normal = normalize(float3(-packed.x, 1.0, -packed.y));
    let variance = max(packed.z - dot(packed.xy, packed.xy), 0.0);
    
    
    if (share > 0.0 && layer + 1u == uint(window.w)) {
        let direct = jka_fast_wave_grad(xz, calm, dx, dy, fft_detail);
        return JkaFastWave(normalize(lerp(normal, direct.normal, share)),
            lerp(packed.w, direct.foam, share), lerp(variance, direct.variance, share),
            lerp(1.0, direct.jacobian, share), 1.0);
    }
    return JkaFastWave(normal, packed.w, variance, 1.0, 1.0);
}

float2 ninja_cached_shore_slope(float2 xz, float2 at, uint probe2, float2 dx, float2 dy) {
    let window = ninja_wave_clip.window;
    let levels = uint(window.w);
    let bound = ninja_wave_bound(xz, dx, dy);
    let layer = ninja_wave_level(bound, window.z);
    let fft_detail = ninja_wave_clip.detail.x;
    if (layer >= levels || (probe2 & 511u) != 0u || hull_sea_active()) {
        return ninja_coast_wave_slope_grad(xz, at, 0.0, true, probe2, dx, dy, fft_detail);
    }
    let slope = ninja_wave_read(xz, dx, dy, layer, levels).xy;
    let extent = window.z * exp2(float(layer));
    let share = smoothstep(0.42, 0.48, bound / extent);
    if (share <= 0.0) { return slope; }
    if (layer + 1u < levels) {
        return lerp(slope, ninja_wave_read(xz, dx, dy, layer + 1u, levels).xy, share);
    }
    return lerp(slope, ninja_coast_wave_slope_grad(xz, at, 0.0, true, probe2, dx, dy, fft_detail), share);
}


