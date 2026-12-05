// WP04 translated source fragment: crates/jka-water/src/river/shallow_storage_packed.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




[[vk::binding(6, 0)]] RWStructuredBuffer<uint> output_normals : register(u6, space0);

float previous_bottom_at(uint i) { return select(tiles.counts.y != 0u, 0.0, geometry[i].x); }
void store_previous_bottom(uint i, float bottom) {}
float4 water_info_at(uint i) { return float4(0.0); }
void store_normal(uint i, float3 normal) { output_normals[i] = river_pack_normal(normal); }


