// Hot air over exposed lava, as a source of the shared heat haze.
#include "djk_shared/heat_refraction.slang"
struct Body {
    float4 lo;
    float4 hi;
    float4 grid;
    uint4 dims;
};
struct Params {
    // x height of the hot layer, y body count.
    float4 control;
    Body bodies[16];
};
[[vk::binding(3, 0)]] ConstantBuffer<Params> volume : register(b3, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float> exposure : register(t1, space0);

static const int LAVA_AIR_STEPS = 5;

[shader("vertex")]
float4 vertex_main(uint i : SV_VulkanVertexID) : SV_Position {
    const float2 p[3] = { float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0) };
    return float4(p[i], 0.0, 1.0);
}

float2 ray_interval(float3 eye, float3 ray, Body b) {
    let safe_ray = select(abs(ray) < float3(1e-6), float3(1e-6), ray);
    let a = (b.lo.xyz - eye) / safe_ray;
    let z = (b.hi.xyz - eye) / safe_ray;
    let lo = min(a, z);
    let hi = max(a, z);
    return float2(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
}

float cell_weight(Body b, int2 c, float h) {
    let dims = int2(b.dims.xy);
    if (any(c < int2(0)) || any(c >= dims)) { return 0.0; }
    let ceiling = exposure[b.dims.z + uint(c.y * dims.x + c.x)];
    if (ceiling <= 0.0) { return 0.0; }
    return 1.0 - smoothstep(ceiling - 24.0, ceiling, h);
}

// Hot air at `p`, 0..1: densest just over the melt, thinning out upwards.
float hot_air(Body b, float3 p) {
    let h = p.y - b.grid.w;
    let g = (p.xz - b.grid.xy) / b.grid.z - float2(0.5);
    let c = int2(floor(g));
    let f = smoothstep(float2(0.0), float2(1.0), frac(g));
    let a = lerp(cell_weight(b, c, h), cell_weight(b, c + int2(1, 0), h), f.x);
    let z = lerp(cell_weight(b, c + int2(0, 1), h), cell_weight(b, c + int2(1, 1), h), f.x);
    let height = saturate(h / max(volume.control.x, 1.0));
    // A level ray at the authored plane still crosses hot air. Taper only
    // below the usual displacement troughs, down to the shared steam floor.
    let base = smoothstep(b.lo.y, b.grid.w - 12.0, p.y);
    return lerp(a, z, f.y) * base * (1.0 - height) * (1.0 - height * height);
}

[shader("fragment")]
float4 gather_main(float4 position : SV_Position) : SV_Target0 {
    let uv = position.xy * heat.inv_size.xy;
    let behind = heat_depth.Load(int3(int2(position.xy), 0)).r;
    let eye = heat.eye_time.xyz;
    let far = mul(heat.inv_view_proj, float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0));
    let ray = normalize(far.xyz / far.w - eye);
    // Hot air crossed by the ray, over all bodies.
    var column = 0.0;
    var centre = 0.0;
    let count = uint(volume.control.y);
    for (uint i = 0u; i < count; i += 1u) {
        let b = volume.bodies[i];
        let interval = ray_interval(eye, ray, b);
        let start = max(interval.x, 0.0);
        let end = min(interval.y, behind);
        if (end <= start) { continue; }
        let step_length = (end - start) / float(LAVA_AIR_STEPS);
        for (int j = 0; j < LAVA_AIR_STEPS; j += 1) {
            let t = start + (float(j) + 0.5) * step_length;
            let w = hot_air(b, eye + ray * t) * step_length;
            column += w;
            centre += w * t;
        }
    }
    if (column < 0.02) { discard; }
    let t = centre / column;
    let p = eye + ray * t;
    var weight = 1.0 - exp(-column / 48.0);
    // The air rises in slow, wide patches, not as one even sheet.
    let patch_uv = (p / 190.0 + float3(0.05, -0.14, 0.03) * heat.eye_time.w) / HEAT_NOISE_FEATURES;
    let patches = heat_noise.SampleLevel(heat_repeat, patch_uv, 0.0).w;
    weight *= 0.35 + 0.65 * smoothstep(-0.35, 0.35, patches);
    const float cell = 20.0;
    let footprint = t * heat.inv_size.y / heat.up_focal.w;
    return heat_vector(p, heat_gradient(p, cell, 2.0, footprint), cell, weight, 1.0, position.xy);
}
