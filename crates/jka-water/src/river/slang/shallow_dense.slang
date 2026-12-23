// Native addressing for shallow.wgsl: one dense rectangle, as in UE 5.8.1
// Grid2D_SW_River. Water/velocity attributes are R32f array layers with
// hardware bilinear sampling (Niagara SF_Bilinear, AM_Clamp).

[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0);

[[vk::binding(3, 0)]] [[vk::image_format("r32f")]] RWTexture2DArray<float> output_water : register(u3, space0);

[[vk::binding(11, 0)]] SamplerState grid_sampler : register(s11, space0);

int2 invocation_cell(uint3 id) {
    return int2(id.xy);
}

bool invocation_active(uint3 id, int2 at) {
    return in_bounds(at);
}

// Integer Niagara grid loads outside the resource return zero. Sampling and
// extrapolation stages have their own policies and must not reuse this as a
// substitute for filtered texture sampling.
bool in_bounds(int2 at) {
    return all(at >= int2(0)) && all(at < int2(params.dimensions.xy));
}

uint index(int2 at) {
    return uint(at.y) * params.dimensions.x + uint(at.x);
}

float4 read_water(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    return float4(textureLoad(water, at, 0, 0).x, textureLoad(water, at, 1, 0).x,
    textureLoad(water, at, 2, 0).x, textureLoad(water, at, 3, 0).x);
}

void write_water(int2 at, float4 value) {
    textureStore(output_water, at, 0, float4(value.x));
    textureStore(output_water, at, 1, float4(value.y));
    textureStore(output_water, at, 2, float4(value.z));
    textureStore(output_water, at, 3, float4(value.w));
}

float4 read_geometry(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    return geometry[index(at)];
}

int2 clamp_cell(int2 at) {
    return clamp(at, int2(0), int2(params.dimensions.xy) - 1);
}

float bilinear(float2 unit, uint channel) {
    return textureSampleLevel(water, grid_sampler, unit, int(channel), 0.0).x;
}
