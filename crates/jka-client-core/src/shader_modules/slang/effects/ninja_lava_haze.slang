// Ninja lava haze: added to ninja_lava_surface.slang by the renderer.
struct HazeUniform {
    float4 params;
    float4 inv_size;
};
struct Body {
    float4 lo;
    float4 hi;
    float4 grid;
    uint4 dims;
};
struct Params {
    float4x4 inv_view_proj;
    float4 eye_height;
    uint4 count;
    Body bodies[16];
};
[[vk::binding(0, 2)]] ConstantBuffer<HazeUniform> haze : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> haze_source : register(t1, space2);
[[vk::binding(2, 2)]] Texture3D<float4> haze_curl : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState haze_repeat : register(s3, space2);
[[vk::binding(4, 2)]] SamplerState haze_clamp : register(s4, space2);
[[vk::binding(3, 0)]] ConstantBuffer<Params> volume : register(b3, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float> exposure : register(t1, space0);
uint djk_length_exposure() { uint n, stride; exposure.GetDimensions(n,stride); return n; }
[[vk::binding(2, 0)]] Texture2D<float4> radial_depth : register(t2, space0);
float2 ray_interval(float3 eye, float3 ray, Body b);
float cell_weight(Body b, int2 c, float h);
float hot_air(Body b, float3 p);
[shader("vertex")]
float4 vertex_main(uint i : SV_VulkanVertexID) : SV_Position {
float2 p[3] = {float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0)};
    return float4(p[i], 0.0, 1.0);
}
float2 ray_interval(float3 eye, float3 ray, Body b) {
let safe_ray = djk_select(ray, djk_select(float3(-1e-6), float3(1e-6), ray >= float3(0.0)), abs(ray) < float3(1e-6));
    let a = (b.lo.xyz - eye) / safe_ray;
    let z = (b.hi.xyz - eye) / safe_ray;
    let lo = min(a, z);
    let hi = max(a, z);
    return float2(max(max(lo.x, lo.y), lo.z), min(min(hi.x, hi.y), hi.z));
}
float cell_weight(Body b, int2 c, float h) {
let dims = int2(b.dims.xy);
    if ((any(c < int2(0)) || any(c >= dims))) { return 0.0; }
    let ceiling = exposure[b.dims.z + uint(c.y * dims.x + c.x)];
    
    
    if ((ceiling <= 0.0)) { return 0.0; }
    return 1.0 - smoothstep(ceiling - 16.0, ceiling, h);
}
float hot_air(Body b, float3 p) {
let h = p.y - b.grid.w;
    let g = (p.xz - b.grid.xy) / b.grid.z - float2(0.5);
    let c = int2(floor(g));
    let f = frac(g);
    let a = lerp(cell_weight(b, c, h), cell_weight(b, c + int2(1, 0), h), f.x);
    let z = lerp(cell_weight(b, c + int2(0, 1), h), cell_weight(b, c + int2(1, 1), h), f.x);
    
    
    let height = h / max(volume.eye_height.w, 1.0);
    return lerp(a, z, f.y) * smoothstep(0.025, 0.25, height)
        * (1.0 - smoothstep(0.35, 1.0, height));
}
[shader("fragment")]
float4 gather_main(float4 position : SV_Position) : SV_Target0 {
let debug = volume.count.y;
    
    if ((debug == 5u)) { return float4(0.0, 2.0, 2.0, 0.65); }
    let uv = position.xy * haze.inv_size.xy;
    let pixel = int2(position.xy);
    let depth = textureLoad(radial_depth, pixel, 0).r;
    let eye = volume.eye_height.xyz;
    
    let clip = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5, 1.0);
    let world = mul(clip, volume.inv_view_proj);
    let ray = normalize(world.xyz / world.w - eye);
    var strongest = 0.0;
    var sample_distance = 0.0;
    var near_distance = 0.0;
    var source_plane = eye.y;
    for (var i = 0u; i < volume.count.x; i += 1u) {
        let b = volume.bodies[i];
        let interval = ray_interval(eye, ray, b);
        let start = max(interval.x, 0.0);
        let end = min(interval.y, depth);
        if ((end <= start)) { continue; }
        
        
        
        
        
        let span = end - start;
        let step = span / 6.0;
        var weight = 0.0;
        var distance_sum = 0.0;
        var first = end;
        for (var j = 0u; j < 6u; j += 1u) {
            let t = start + (float(j) + 0.5) * step;
            let w = hot_air(b, eye + ray * t);
            weight += w;
            distance_sum += w * t;
            if ((w > 0.01)) { first = min(first, t); }
        }
        
        let mask = clamp((weight / 6.0) * min(span, 96.0) / 40.0, 0.0, 1.0);
        if ((mask > strongest && weight > 0.001)) {
            strongest = mask;
            sample_distance = distance_sum / weight;
            near_distance = first;
            source_plane = b.grid.w;
        }
    }
    if ((debug == 1u)) {
        if ((strongest <= 0.001)) { discard; }
        return float4(0.0, 3.0, 0.0, clamp(0.2 + strongest, 0.0, 0.95));
    }
    let p = eye + ray * sample_distance;
    
    
    
    
    let source = lava_ue_cm(float3(p.x, source_plane, p.z));
    let activity = lava_activity(source);
    let surface = lava_shade_at(source + float3(0.0, 0.0, activity.x),
        activity.yz * 40.0, activity.yz, true);
    let molten = saturate(surface.emissive.r / (NINJA_LAVA_COLOR2.r * NINJA_LAVA_EMISSIVE_MULT));
    
    
    
    
    let heat = smoothstep(0.025, 0.22, molten);
    if ((debug == 2u)) {
        if ((strongest <= 0.001)) { discard; }
        return float4(2.0 * (1.0 - heat), 3.0 * heat, 0.0, 0.8);
    }
    if ((debug != 3u)) { strongest *= heat; }
    if ((strongest < 0.004)) { discard; }
    let t = haze.params.x;
    
    let curl_uv = p / 96.0 - float3(0.0, haze.params.w * t, -0.25 * t);
    let curl = clamp(textureSampleLevel(haze_curl, haze_repeat, curl_uv, 0.0).xy * haze.params.z,
        float2(-1.5), float2(1.5));
    let aspect = haze.inv_size.x / haze.inv_size.y;
    
    
    
    
    let distance_fade = lerp(1.0, 0.45, smoothstep(128.0, 2048.0, sample_distance));
    let amplitude = haze.params.y * 0.005 * distance_fade;
    
    let debug_amplitude = 0.030 * distance_fade;
    let offset = curl * float2(aspect, 1.0)
        * djk_select(amplitude, debug_amplitude, debug == 3u || debug == 4u);
    let size = int2(textureDimensions(radial_depth));
    let moved = clamp(int2((uv + offset) * float2(size)), int2(0), size - int2(1));
    
    let valid = textureLoad(radial_depth, moved, 0).r >= near_distance;
    if ((!valid)) { discard; }
    let color = textureSampleLevel(haze_source, haze_clamp, uv + offset, 0.0).rgb;
    
    
    let opacity = djk_select(strongest * 0.50, min(strongest * 2.0, 1.0), debug == 3u || debug == 4u);
    return float4(color, opacity);
}
[shader("fragment")]
float4 apply_main(float4 position : SV_Position) : SV_Target0 {
let gathered = textureSampleLevel(haze_source, haze_clamp, position.xy * haze.inv_size.zw, 0.0);
    if ((gathered.a < 0.004)) { discard; }
    return gathered;
}
