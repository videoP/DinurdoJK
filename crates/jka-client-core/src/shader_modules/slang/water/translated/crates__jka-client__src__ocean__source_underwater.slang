// WP04 translated source fragment: crates/jka-client-core/src/ocean/source_underwater.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

















struct Params {
    float4x4 inverse_view_projection;
    float4 camera;
    float4 forward;
    float4 fog_color;
    float4 fog;
    float4 size;
    float4 caustics;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> scene_color : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float> scene_depth : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> pot_color : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState clamp_linear : register(s4, space0);
[[vk::binding(5, 0)]] Texture2DArray<float4> normals : register(t5, space0);
[[vk::binding(6, 0)]] SamplerState repeat_linear : register(s6, space0);

[[vk::binding(7, 0)]] Texture3D<float4> caustics_volume : register(t7, space0);

struct VertexOut {
    float4 clip : SV_Position;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return VertexOut(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0));
}


float3 fogged(int2 pixel) {
    let size = int2(params.size.xy);
    let p = clamp(pixel, int2(0), size - 1);
    var color = wp_load(scene_color, p, 0).rgb;
    let depth = wp_load(scene_depth, p, 0);
    var f = float3(1.0);
    if (depth > 0.0) {
        let ndc = (float2(p) + 0.5) / params.size.xy * float2(2.0, -2.0) + float2(-1.0, 1.0);
        let world_h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
        let world = world_h.xyz / world_h.w;
        let distance = length(world - params.camera.xyz);
        
        
        
        if (params.caustics.y > 0.5 && world.y < params.caustics.x) {
            let footprint = distance * 2.5 * 2.0 / params.size.y;
            color = color * ninja_lake_caustics(caustics_volume, repeat_linear, scene_color, pot_color,
                clamp_linear, float2(0.5), false, float2(world.x, -world.z) * 2.5,
                (params.caustics.x - world.y) * 2.5, distance * 2.5, params.fog.z,
                float2(footprint, 0.0), float2(0.0, footprint));
        }
        let t = max(distance - params.fog.x, 0.0) / max(params.fog.y - params.fog.x, 1.0);
        
        
        let c = params.fog_color.rgb;
        let peak = max(max(c.r, c.g), max(c.b, 1e-4));
        let rate = float3(1.0) + 4.0 * (float3(1.0) - saturate(c / peak));
        f = float3(1.0) - exp2(-4.321928 * t * rate);
    }
    return lerp(color, params.fog_color.rgb, f);
}

[shader("fragment")]
[[vk::location(0)]] float4 fog_fragment(VertexOut wp_input) : SV_Target0 {
    return float4(fogged(int2(wp_input.clip.xy)), 1.0);
}


[shader("fragment")]
[[vk::location(0)]] float4 pot_fragment(VertexOut wp_input) : SV_Target0 {
    let source = wp_input.clip.xy / params.size.z * params.size.xy - 0.5;
    let base = floor(source);
    let w = source - base;
    let b = int2(base);
    let top = lerp(fogged(b), fogged(b + int2(1, 0)), w.x);
    let bottom = lerp(fogged(b + int2(0, 1)), fogged(b + int2(1, 1)), w.x);
    return float4(lerp(top, bottom, w.y), 1.0);
}

static const float BLUR_FRACTION = 1.0 / 512.0;
static const float HALF_BLUR_FRACTION = 0.5 / 512.0;


[shader("fragment")]
[[vk::location(0)]] float4 overlay_fragment(VertexOut wp_input) : SV_Target0 {
    let uv = wp_input.clip.xy / params.size.xy;
    
    
    let bump = uv + float2(0.70710678, 0.70710678) * (0.1 * params.fog.z);
    
    let normal = wp_sample(normals, repeat_linear, bump, wp_layers(normals) - 1u);
    
    let n = normal.xyz * 2.0 - 1.0;
    let coord = uv + n.xy * (normal.a * 0.04);
    var result = wp_sample(pot_color, clamp_linear, coord - float2(HALF_BLUR_FRACTION)).rgb * 0.4444444;
    result += wp_sample(pot_color, clamp_linear, coord + float2(BLUR_FRACTION, -HALF_BLUR_FRACTION)).rgb * 0.2222222;
    result += wp_sample(pot_color, clamp_linear, coord + float2(-HALF_BLUR_FRACTION, BLUR_FRACTION)).rgb * 0.2222222;
    result += wp_sample(pot_color, clamp_linear, coord + float2(BLUR_FRACTION)).rgb * 0.1111111;
    
    return float4(result, 1.0);
}


