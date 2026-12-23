// Blue Water cloud shadows on the world, applied in the world pass itself.
// Same map, uniforms and arithmetic as the scene light pass (vendor
// clouds/shaders/shadow.wgsl `cloud_shadow` and blue_water_scene.wgsl
// `mix(1, shade, facing * 0.7)`), but it reads the fragment's own world position
// and smooth normal, so no depth prepass or fullscreen pass is needed.
struct ForwardCloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
    // x: metres per render unit, y: metres added to y (sea plane), z: 1 while active.
    float4 transform;
};
[[vk::binding(18, 3)]] Texture2D<float4> forward_cloud_map : register(t18, space3);
[[vk::binding(19, 3)]] SamplerState forward_cloud_sampler : register(s19, space3);
[[vk::binding(20, 3)]] ConstantBuffer<ForwardCloudShadow> forward_cloud : register(b20, space3);

float forward_cloud_gain(float3 world_position, float3 normal) {
    if (!ENABLE_FORWARD_CLOUD_SHADOWS) { return 1.0; }
    if (forward_cloud.transform.z < 0.5) { return 1.0; }
    let p = world_position * forward_cloud.transform.x + float3(0.0, forward_cloud.transform.y, 0.0);
    let sun = forward_cloud.sun_direction;
    let facing = smoothstep(0.0, 0.3, dot(normal * rsqrt(max(dot(normal, normal), 1e-20)), sun));
    if (facing <= 0.0) { return 1.0; }
    // shadow_uv: down the sun's rays to the sea, into the drifting map frame.
    let ground = p.xz - sun.xz * (p.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - forward_cloud.camera.x), abs(ground.y - forward_cloud.camera.y)) / 20000.0;
    let uv = (ground - forward_cloud.wind_offset) / 40000.0;
    // Cubic B-spline through four bilinear reads (Sigg & Hadwiger 2005).
    let size = forward_cloud.size;
    let coord = uv * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = forward_cloud_map.SampleLevel(forward_cloud_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = forward_cloud_map.SampleLevel(forward_cloud_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = forward_cloud_map.SampleLevel(forward_cloud_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = forward_cloud_map.SampleLevel(forward_cloud_sampler, float2(p0.x, p0.y), 0.0).r;
    let value = lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y);
    let t = clamp((edge - 1.0) / (1.0 - 0.15 - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    var shade = lerp(1.0, value, forward_cloud.strength * fade * forward_cloud.enabled);
    if (forward_cloud.clearing.w > 0.0) {
        let clear = 1.0 - smoothstep(forward_cloud.clearing.z, forward_cloud.clearing.w, distance(p.xz, forward_cloud.clearing.xy));
        shade = lerp(shade, 1.0, clear);
    }
    return lerp(1.0, shade, facing * 0.7);
}
