// WP04 translated source fragment: DinurdoJK-ninja/src/river_distance.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct DistanceParams {
    uint4 step;
    float4 cell_cm;
};[[vk::binding(0, 0)]] ConstantBuffer<DistanceParams> dp : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> mask : register(t1, space0);            
[[vk::binding(2, 0)]] Texture2D<float4> seeds_in : register(t2, space0);        
[[vk::binding(3, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> seeds_out : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> distance_out : register(u4, space0);

float jfa_cm(float2 a, float2 b) { return length((a - b) * dp.cell_cm.xy); }

[shader("compute")]
[numthreads(8, 8, 1)]
void jfa_init(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(seeds_out);
    if (any(id.xy >= size)) { return; }
    let blocked = wp_load(mask, int2(id.xy), 0).r < 0.5;
    wp_store(seeds_out, int2(id.xy), select(blocked, float4(float2(id.xy), 1.0, 0.0), float4(0.0)));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void jfa_step(uint3 id : SV_DispatchThreadID) {
    let size = int2(wp_dims(seeds_out));
    let p = int2(id.xy);
    if (any(p >= size)) { return; }
    let k = int(dp.step.x);
    var best = wp_load(seeds_in, p, 0);
    var best_d = select(best.z > 0.5, jfa_cm(best.xy, float2(p)), 3.0e38);
    for (var dy = -1; dy <= 1; dy += 1) {
        for (var dx = -1; dx <= 1; dx += 1) {
            let q = p + int2(dx, dy) * k;
            if (any(q < int2(0)) || any(q >= size)) { continue; }
            let s = wp_load(seeds_in, q, 0);
            if (s.z > 0.5) {
                let d = jfa_cm(s.xy, float2(p));
                if (d < best_d) { best = s; best_d = d; }
            }
        }
    }
    wp_store(seeds_out, p, best);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void jfa_resolve(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(distance_out);
    if (any(id.xy >= size)) { return; }
    let p = int2(id.xy);
    let s = wp_load(seeds_in, p, 0);
    let horizontal = select(s.z > 0.5, jfa_cm(s.xy, float2(p)), 3.0e38);
    let depth = max(wp_load(mask, p, 0).g, 0.0);
    
    wp_store(distance_out, p, float4(min(min(horizontal, depth), 65000.0), 0.0, 0.0, 0.0));
}


