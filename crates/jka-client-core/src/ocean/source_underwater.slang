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

struct Params {
    float4x4 inverse_view_projection;
    float4 camera;    // xyz eye (render units)
    float4 fog_color; // linear
    float4 fog;       // start, end (units), time (s), unused
    float4 size;      // scene width, height, power-of-two size, 0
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

// The scene texel at `pixel` with the underwater range fog applied.
float3 fogged(int2 pixel) {
    int2 p = clamp(pixel, int2(0, 0), int2(params.size.xy) - 1);
    float3 color = scene_color.Load(int3(p, 0)).rgb;
    float depth = scene_depth.Load(int3(p, 0));
    float3 f = float3(1.0, 1.0, 1.0);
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
    }
    return lerp(color, params.fog_color.rgb, f);
}

[shader("fragment")]
float4 fog_fragment(float4 clip : SV_Position) : SV_Target0 {
    return float4(fogged(int2(clip.xy)), 1.0);
}

// _rt_PowerOfTwoFB: the fogged frame stretched (bilinear) to size.z^2.
[shader("fragment")]
float4 pot_fragment(float4 clip : SV_Position) : SV_Target0 {
    float2 source = clip.xy / params.size.z * params.size.xy - 0.5;
    float2 base = floor(source);
    float2 w = source - base;
    int2 b = int2(base);
    float3 top = lerp(fogged(b), fogged(b + int2(1, 0)), w.x);
    float3 bottom = lerp(fogged(b + int2(0, 1)), fogged(b + int2(1, 1)), w.x);
    return float4(lerp(top, bottom, w.y), 1.0);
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
    float2 coord = uv + (normal.xy * 2.0 - 1.0) * (normal.a * 0.04);
    float b = BLUR_FRACTION;
    float h = HALF_BLUR_FRACTION;
    float3 result = pot_color.Sample(clamp_linear, coord - float2(h, h)).rgb * 0.4444444;
    result += pot_color.Sample(clamp_linear, coord + float2(b, -h)).rgb * 0.2222222;
    result += pot_color.Sample(clamp_linear, coord + float2(-h, b)).rgb * 0.2222222;
    result += pot_color.Sample(clamp_linear, coord + float2(b, b)).rgb * 0.1111111;
    // lerp(unblurred, result * refractTint, blend) with blend = 1, tint = 1.
    return float4(result, 1.0);
}
