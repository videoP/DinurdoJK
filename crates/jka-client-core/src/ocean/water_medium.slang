// Tidewater's underwater view for water without Tidewater's own simulation: lakes and stock JKA water.
//   medium   Underwater__tidewater_composite.slang's sun and sky light scattered along the view ray, over the
//            finished scene. The CPU packs the light with the coefficients (water_medium.rs `Medium`).
//   shimmer  Underwater__shimmer.slang's wobble and blur (r_tidewaterShimmer).
// Shafts, drifting haze, caustics, marine snow and the waterline need the ocean's simulation and are not here.

struct Params {
    float4x4 inverse_view_projection;
    float4 camera;     // xyz eye (render units), w height of the surface above it
    float4 extinction; // rgb per metre, w metres per render unit
    float4 downwelling; // rgb per metre: how fast the light fades with depth, w time (s)
    float4 to_sun;     // xyz toward the sun under water, w shimmer strength
    float4 sun_lobe;   // rgb per metre, times the phase function; w full shimmer distance (m, 0 = everywhere)
    float4 sun_even;   // rgb per metre
    float4 sky_even;   // rgb per metre
    float4 size;       // scene width, height, power-of-two size
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
[[vk::binding(1, 0)]] Texture2D<float4> scene_color;
[[vk::binding(2, 0)]] DepthTexture2D scene_depth;
[[vk::binding(3, 0)]] Texture2D<float4> pot_color;
[[vk::binding(4, 0)]] SamplerState clamp_linear;
[[vk::binding(5, 0)]] Texture2DArray<float4> normals;
[[vk::binding(6, 0)]] SamplerState repeat_linear;

static const float PI = 3.14159265;
static const float FAR_METRES = 600.0; // Tidewater's own path limit
// This picture has no tonemap of its own: the forward lobe would clip around the sun.
static const float PHASE_MAX = 0.5;

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

// Light fading with depth as exp(-downwelling z / m), seen through exp(-extinction s), integrated over the ray.
float3 lit(float m, float eye_depth, float up, float distance) {
    float3 a = params.downwelling.rgb * eye_depth / m;
    float3 k = params.extinction.rgb - params.downwelling.rgb * up / m;
    float3 e0 = exp(-a);
    float3 e1 = exp(-max(a + k * distance, 0.0));
    float3 level = step(abs(k), float3(1e-4, 1e-4, 1e-4));
    return lerp((e0 - e1) / lerp(k, float3(1.0, 1.0, 1.0), level), e0 * distance, level);
}

float shimmer_ramp(float metres) {
    float end = params.sun_lobe.w;
    return end > 0.0 ? smoothstep(0.5 * end, end, metres) : 1.0;
}

// The scene texel at `pixel` through the water; a = its shimmer ramp (none in the nearer half of the distance).
float4 submerged(int2 pixel) {
    int2 p = clamp(pixel, int2(0, 0), int2(params.size.xy) - 1);
    float3 color = scene_color.Load(int3(p, 0)).rgb;
    float depth = scene_depth.Load(int3(p, 0));
    float2 ndc = (float2(p) + 0.5) / params.size.xy * float2(2.0, -2.0) + float2(-1.0, 1.0);
    // Reversed depth: nothing drawn is 0, which only gives the direction.
    float4 world_h = mul(float4(ndc, max(depth, 1e-6), 1.0), params.inverse_view_projection);
    float3 offset = (world_h.xyz / world_h.w - params.camera.xyz) * params.extinction.w;
    float seen = depth > 0.0 ? length(offset) : FAR_METRES;
    float3 dir = normalize(offset);
    float eye_depth = max(params.camera.w - params.camera.y, 0.0) * params.extinction.w;
    // The water ends at its surface: stock water does not write depth.
    float path = min(seen, FAR_METRES);
    if (dir.y > 1e-4) { path = min(path, eye_depth / dir.y); }

    float mu = max(params.to_sun.y, 0.15);
    const float g = 0.85;
    float phase = (1.0 - g * g) / (4.0 * PI) / pow(max(1.0 + g * g - dot(dir, params.to_sun.xyz) * 2.0 * g, 1e-4), 1.5) * 0.75
        + 0.25 / (4.0 * PI);
    float3 light = (params.sun_lobe.rgb * min(phase, PHASE_MAX) + params.sun_even.rgb) * lit(mu, eye_depth, dir.y, path)
        + params.sky_even.rgb * lit(0.8, eye_depth, dir.y, path);
    return float4(max(color * exp(-params.extinction.rgb * path) + light, 0.0), shimmer_ramp(seen));
}

// `submerged` between texels; `source` is in texels, 0 = the first texel's centre.
float3 submerged_bilinear(float2 source) {
    float2 base = floor(source);
    float2 w = source - base;
    int2 b = int2(base);
    float3 top = lerp(submerged(b).rgb, submerged(b + int2(1, 0)).rgb, w.x);
    float3 bottom = lerp(submerged(b + int2(0, 1)).rgb, submerged(b + int2(1, 1)).rgb, w.x);
    return lerp(top, bottom, w.y);
}

// Weighted by the shimmer ramp, so the blur never spreads a near object's color.
float4 weighted(int2 pixel) {
    float4 texel = submerged(pixel);
    return float4(texel.rgb * texel.a, texel.a);
}

[shader("fragment")]
float4 medium_fragment(float4 clip : SV_Position) : SV_Target0 {
    return float4(submerged(int2(clip.xy)).rgb, 1.0);
}

// The finished picture stretched (bilinear) to size.z^2, premultiplied by its ramp.
[shader("fragment")]
float4 pot_fragment(float4 clip : SV_Position) : SV_Target0 {
    float2 source = clip.xy / params.size.z * params.size.xy - 0.5;
    float2 base = floor(source);
    float2 w = source - base;
    int2 b = int2(base);
    float4 top = lerp(weighted(b), weighted(b + int2(1, 0)), w.x);
    float4 bottom = lerp(weighted(b + int2(0, 1)), weighted(b + int2(1, 1)), w.x);
    return lerp(top, bottom, w.y);
}

[shader("fragment")]
float4 shimmer_fragment(float4 clip : SV_Position) : SV_Target0 {
    float2 uv = clip.xy / params.size.xy;
    float strength = params.to_sun.w;
    float4 here = submerged(int2(clip.xy));
    if (here.a <= 0.0) { return float4(here.rgb, 1.0); }
    float2 bump = uv + float2(0.70710678, 0.70710678) * (0.1 * params.downwelling.w);
    uint width, height, layers;
    normals.GetDimensions(width, height, layers);
    float4 normal = normals.SampleLevel(repeat_linear, float3(bump, float(layers - 1u)), 0.0);
    float2 offset = (normal.xy * 2.0 - 1.0) * (normal.a * 0.04 * strength);
    // Bend no more than the pixel being bent to: nothing near is pulled over what is behind it.
    float ramp = min(here.a, submerged(int2(floor((uv + offset) * params.size.xy))).a);
    float2 coord = uv + offset * ramp;
    float amount = strength * ramp;
    const float b = 1.0 / 512.0;
    const float h = 0.5 / 512.0;
    float4 blurred = pot_color.SampleLevel(clamp_linear, coord - float2(h, h), 0.0) * 0.4444444;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(b, -h), 0.0) * 0.2222222;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(-h, b), 0.0) * 0.2222222;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(b, b), 0.0) * 0.1111111;
    // Too little of the blur lies past the clear range to divide by.
    if (blurred.a < 0.001) { amount = 0.0; }
    float3 result = blurred.rgb / max(blurred.a, 0.001);
    if (amount < 1.0) {
        result = lerp(submerged_bilinear(coord * params.size.xy - 0.5), result, amount);
    }
    return float4(result, 1.0);
}
