// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/shadow.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};static const float EXTENT = 40000.0;
static const float EDGE = 0.15;

static const float FLOOR = 0.0;


float3 shadow_uv(CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (EXTENT / 2.0);
    return float3((ground - params.wind_offset) / EXTENT, edge);
}

float shade(CloudShadow params, float value, float edge) {
    let t = clamp((edge - 1.0) / (1.0 - EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(FLOOR, 1.0, value), params.strength * fade * params.enabled);
}


float clear_berth(CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}



float cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, CloudShadow params, float3 position) {
    let at = shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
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
    let a = wp_sample_level(map, map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = wp_sample_level(map, map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = wp_sample_level(map, map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = wp_sample_level(map, map_sampler, float2(p0.x, p0.y), 0.0).r;
    return clear_berth(params, position, shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}


float cloud_shadow_fast(Texture2D<float4> map, SamplerState map_sampler, CloudShadow params, float3 position) {
    let at = shadow_uv(params, position);
    return clear_berth(params, position, shade(params, wp_sample_level(map, map_sampler, at.xy, 0.0).r, at.z));
}


