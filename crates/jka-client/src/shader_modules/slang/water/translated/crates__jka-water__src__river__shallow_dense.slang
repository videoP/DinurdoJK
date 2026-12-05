// WP04 translated source fragment: crates/jka-water/src/river/shallow_dense.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(3, 0)]] [vk::image_format("r32f")] RWTexture2DArray<float> output_water : register(u3, space0);
[[vk::binding(11, 0)]] SamplerState grid_sampler : register(s11, space0);

int2 invocation_cell(uint3 id) { return int2(id.xy); }
bool invocation_active(uint3 id, int2 at) { return in_bounds(at); }




bool in_bounds(int2 at) {
    return all(at >= int2(0)) && all(at < int2(params.dimensions.xy));
}
uint index(int2 at) { return uint(at.y) * params.dimensions.x + uint(at.x); }
float4 read_water(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    return float4(wp_load(water, at, 0, 0).x, wp_load(water, at, 1, 0).x,
                     wp_load(water, at, 2, 0).x, wp_load(water, at, 3, 0).x);
}
void write_water(int2 at, float4 value) {
    wp_store(output_water, at, 0, float4(value.x));
    wp_store(output_water, at, 1, float4(value.y));
    wp_store(output_water, at, 2, float4(value.z));
    wp_store(output_water, at, 3, float4(value.w));
}
float4 read_geometry(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    return geometry[index(at)];
}

int2 clamp_cell(int2 at) {
    return clamp(at, int2(0), int2(params.dimensions.xy) - 1);
}

float bilinear(float2 unit, uint channel) {
    
    
    return wp_sample_level(water, grid_sampler, unit, int(channel), 0.0).x;
}


