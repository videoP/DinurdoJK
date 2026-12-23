// Native per-cell storage for shallow.wgsl: the dense rectangle and the sparse
// pool at r_riverStorageMode 0. PreSim bottom history, WaterInfo and FP32
// normals are real buffers, accessed exactly as the stage bodies did inline.

[[vk::binding(4, 0)]] RWStructuredBuffer<float> previous_bottom : register(u4, space0);

uint djk_length_previous_bottom() { uint n, stride; previous_bottom.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] RWStructuredBuffer<float4> output_normals : register(u6, space0);

uint djk_length_output_normals() { uint n, stride; output_normals.GetDimensions(n,stride); return n; }

[[vk::binding(8, 0)]] StructuredBuffer<float4> water_info : register(t8, space0);

uint djk_length_water_info() { uint n, stride; water_info.GetDimensions(n,stride); return n; }

float previous_bottom_at(uint i) {
    return previous_bottom[i];
}

void store_previous_bottom(uint i, float bottom) {
    previous_bottom[i] = bottom;
}

float4 water_info_at(uint i) {
    return water_info[i];
}

void store_normal(uint i, float3 normal) {
    output_normals[i] = float4(normal, 0.0);
}
