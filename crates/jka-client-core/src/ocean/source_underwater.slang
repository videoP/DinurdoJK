// HL2 underwater view for Source lake water, ported from the Source SDK 2013:
//   fog      The lake's Source fog color and distance (shared with the fog
//            seen through the surface from above), applied once to everything
//            drawn, the surface seen from below included: radial eye distance,
//            1 - exp2(-4.32 t), t = d / distance, 95% at the fog distance.
//            (HL2's curve, a squared linear range factor plus the beneath
//            material's own lerp, left a hard waterline where the double-fogged
//            surface met the sand.)
//            Nothing drawn (sky): full fog, as HL2 clears to the fog color.
//   overlay  $underwateroverlay "effects/water_warp01" (water_coast01_beneath
//            only), drawn by DrawUnderwaterOverlay after DisableFog():
//            Refract, $refractamount .04, $bluramount 1 (BLUR=1),
//            $fadeoutonsilhouette undefined -> 0 (blend 1), $refracttint 1,
//            $normalmap water_coast01_normal, TextureScroll .1 at 45 degrees.
//            It samples _rt_PowerOfTwoFB, a stretched copy of the frame.
//            Not HL2: r_lakeShimmer scales the overlay, and
//            r_lakeShimmerDistance keeps it off nearby pixels. Strength 1 at
//            distance 0 is HL2's overlay.

struct Params {
    float4x4 inverse_view_projection;
    float4 camera;    // xyz eye (render units)
    float4 fog_color; // linear
    float4 fog;       // start, end (units), time (s), shimmer strength
    float4 size;      // scene width, height, power-of-two size, full shimmer distance (units, 0 = everywhere)
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
[[vk::binding(1, 0)]] Texture2D<float4> scene_color;
[[vk::binding(2, 0)]] DepthTexture2D scene_depth;
[[vk::binding(3, 0)]] Texture2D<float4> pot_color;
[[vk::binding(4, 0)]] SamplerState clamp_linear;
[[vk::binding(5, 0)]] Texture2DArray<float4> normals;
[[vk::binding(6, 0)]] SamplerState repeat_linear;

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

// The overlay's share at an eye distance: none in the nearer half of the shimmer distance.
float shimmer_ramp(float distance) {
    float end = params.size.w;
    return end > 0.0 ? smoothstep(0.5 * end, end, distance) : 1.0;
}

// The scene texel at `pixel` with the underwater range fog applied; a = its shimmer ramp.
float4 fogged(int2 pixel) {
    int2 p = clamp(pixel, int2(0, 0), int2(params.size.xy) - 1);
    float3 color = scene_color.Load(int3(p, 0)).rgb;
    float depth = scene_depth.Load(int3(p, 0));
    float3 f = float3(1.0, 1.0, 1.0);
    float ramp = 1.0;
    if (depth > 0.0) {
        float2 ndc = (float2(p) + 0.5) / params.size.xy * float2(2.0, -2.0) + float2(-1.0, 1.0);
        float4 world_h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
        float distance = length(world_h.xyz / world_h.w - params.camera.xyz);
        float t = max(distance - params.fog.x, 0.0) / max(params.fog.y - params.fog.x, 1.0);
        // Per-channel absorption from the fog colour, as the lake surface
        // (blue-water-gpu source_water.wgsl source_water_fog_mix).
        float3 c = params.fog_color.rgb;
        float peak = max(max(c.r, c.g), max(c.b, 1e-4));
        float3 rate = 1.0 + 4.0 * (1.0 - clamp(c / peak, 0.0, 1.0));
        f = 1.0 - exp2(-4.321928 * t * rate);
        ramp = shimmer_ramp(distance);
    }
    return float4(lerp(color, params.fog_color.rgb, f), ramp);
}

// `fogged` between texels; `source` is in texels, 0 = the first texel's centre.
float3 fogged_bilinear(float2 source) {
    float2 base = floor(source);
    float2 w = source - base;
    int2 b = int2(base);
    float3 top = lerp(fogged(b).rgb, fogged(b + int2(1, 0)).rgb, w.x);
    float3 bottom = lerp(fogged(b + int2(0, 1)).rgb, fogged(b + int2(1, 1)).rgb, w.x);
    return lerp(top, bottom, w.y);
}

// Weighted by the shimmer ramp, so the blur never spreads a near object's color.
float4 weighted(int2 pixel) {
    float4 texel = fogged(pixel);
    return float4(texel.rgb * texel.a, texel.a);
}

[shader("fragment")]
float4 fog_fragment(float4 clip : SV_Position) : SV_Target0 {
    return float4(fogged(int2(clip.xy)).rgb, 1.0);
}

// _rt_PowerOfTwoFB: the fogged frame stretched (bilinear) to size.z^2, premultiplied by its ramp.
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

static const float BLUR_FRACTION = 1.0 / 512.0;
static const float HALF_BLUR_FRACTION = 0.5 / 512.0;

// refract_ps2x.fxc, BLUR == 1 ("polyphase" 3x3 box in four bilinear taps).
[shader("fragment")]
float4 overlay_fragment(float4 clip : SV_Position) : SV_Target0 {
    float2 uv = clip.xy / params.size.xy;
    // DrawScreenSpaceRectangle texcoords span the screen; TextureScroll on
    // $bumptransform: time * rate * (cos, sin)(angle).
    float2 bump = uv + float2(0.70710678, 0.70710678) * (0.1 * params.fog.z);
    // The coast normal is the source normal array's last layer.
    uint width, height, layers;
    normals.GetDimensions(width, height, layers);
    float4 normal = normals.Sample(repeat_linear, float3(bump, float(layers - 1u)));
    // DecompressNormal (NORM_DECODE_NONE); scale = vNormal.a * $refractamount.
    float2 offset = (normal.xy * 2.0 - 1.0) * (normal.a * 0.04 * params.fog.w);
    float4 here = fogged(int2(clip.xy));
    if (here.a <= 0.0) { return float4(here.rgb, 1.0); }
    // Bend no more than the pixel being bent to: nothing near is pulled over what is behind it.
    float ramp = min(here.a, fogged(int2(floor((uv + offset) * params.size.xy))).a);
    float2 coord = uv + offset * ramp;
    float amount = params.fog.w * ramp;
    float b = BLUR_FRACTION;
    float h = HALF_BLUR_FRACTION;
    float4 blurred = pot_color.SampleLevel(clamp_linear, coord - float2(h, h), 0.0) * 0.4444444;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(b, -h), 0.0) * 0.2222222;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(-h, b), 0.0) * 0.2222222;
    blurred += pot_color.SampleLevel(clamp_linear, coord + float2(b, b), 0.0) * 0.1111111;
    // Too little of the blur lies past the clear range to divide by.
    if (blurred.a < 0.001) { amount = 0.0; }
    float3 result = blurred.rgb / max(blurred.a, 0.001);
    // HL2: lerp(unblurred, result * refractTint, blend) with blend = 1, tint = 1.
    if (amount < 1.0) {
        result = lerp(fogged_bilinear(coord * params.size.xy - 0.5), result, amount);
    }
    return float4(result, 1.0);
}
