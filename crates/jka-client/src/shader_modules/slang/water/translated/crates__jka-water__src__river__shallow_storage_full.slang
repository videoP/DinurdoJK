// WP04 translated source fragment: crates/jka-water/src/river/shallow_storage_full.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(4, 0)]] RWStructuredBuffer<float> previous_bottom : register(u4, space0);
[[vk::binding(6, 0)]] RWStructuredBuffer<float4> output_normals : register(u6, space0);
[[vk::binding(8, 0)]] StructuredBuffer<float4> water_info : register(t8, space0); 

float previous_bottom_at(uint i) { return previous_bottom[i]; }
void store_previous_bottom(uint i, float bottom) { previous_bottom[i] = bottom; }
float4 water_info_at(uint i) { return water_info[i]; }
void store_normal(uint i, float3 normal) { output_normals[i] = float4(normal, 0.0); }


