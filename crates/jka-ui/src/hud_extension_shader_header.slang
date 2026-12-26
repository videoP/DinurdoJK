// Generic HUD extension Slang contract. This file is owned by the engine.
// Extensions provide a `float4 hud_pixel(float2 uv)` function (and its helpers) only.
// `uv` is local 0..1 quad space, even for clipped/mirrored images.
// `hud.values` holds the four Rhai parameters; `hud.clock.x` is elapsed time.
struct HudShaderParams {
    float4 atlas_rect; // source atlas cell: x, y, width, height
    float4 values;     // four Rhai parameters
    float4 clock;      // elapsed time, gamma, gamma-on, output-srgb
};
[[vk::binding(7, 0)]] Texture2D<float4> hud_atlas;
[[vk::binding(1, 0)]] SamplerState hud_sampler;
[[vk::binding(0, 1)]] ConstantBuffer<HudShaderParams> hud;

struct HudVertexInput {
    [[vk::location(0)]] float2 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD0;
    [[vk::location(2)]] float4 color : COLOR0;
    [[vk::location(3)]] float textured : TEXCOORD1;
};
struct HudVertexOutput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 tint : COLOR0;
};

[shader("vertex")] HudVertexOutput vs_main(HudVertexInput input) {
    HudVertexOutput o;
    o.position = float4(input.position, 0.0, 1.0);
    o.uv = (input.uv - hud.atlas_rect.xy) / hud.atlas_rect.zw;
    o.tint = input.color;
    return o;
}

// All shader textures are the calling image's atlas cell. Repeat inside the
// cell, not across neighbouring extension textures. No new texture bindings.
float4 hud_sample(float2 uv) {
    // The extension images occupy independent atlas cells. Avoid sampling
    // through their bilinear-filter borders when scrolling UVs wrap.
    float2 local_uv = clamp(frac(uv), float2(0.002, 0.002), float2(0.998, 0.998));
    float2 atlas_uv = hud.atlas_rect.xy + local_uv * hud.atlas_rect.zw;
    return hud_atlas.SampleLevel(hud_sampler, atlas_uv, 0.0);
}

float3 hud_encode_srgb(float3 v) {
    float3 c = clamp(v, 0.0, 1.0);
    return select(c > float3(0.0031308), 1.055 * pow(c, float3(1.0 / 2.4)) - 0.055, c * 12.92);
}
float3 hud_decode_srgb(float3 v) {
    return select(v > float3(0.04045), pow((v + 0.055) / 1.055, float3(2.4)), v / 12.92);
}
float4 hud_compensate(float4 v) {
    if (hud.clock.z < 0.5) return v;
    float3 encoded = v.rgb;
    if (hud.clock.w > 0.5) encoded = hud_encode_srgb(v.rgb);
    float3 corrected = pow(clamp(encoded, 0.0, 1.0), float3(hud.clock.y));
    if (hud.clock.w > 0.5) corrected = hud_decode_srgb(corrected);
    return float4(corrected, v.a);
}
#line 1 "hud_shader.slang"
