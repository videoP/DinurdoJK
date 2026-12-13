// WP04 source candidate, offline assembled before translation.
// river/mod.rs sparse storage and dispatch composition
#include "../translated/wp04_compat.slang"
#include "djk_shared/interface__Parameters_3173fb09c737.slang"





[[vk::binding(6, 0)]] RWStructuredBuffer<uint> output_normals : register(u6, space0);

float previous_bottom_at(uint i) { return select(tiles.counts.y != 0u, 0.0, geometry[i].x); }
void store_previous_bottom(uint i, float bottom) {}
float4 water_info_at(uint i) { return float4(0.0); }
void store_normal(uint i, float3 normal) { output_normals[i] = river_pack_normal(normal); }
#include "djk_shared/water__river_pack_normal_91df1ba6f483.slang"
#include "djk_shared/interface__Tiles_aa54eea6d319.slang"
[[vk::binding(12, 0)]] ConstantBuffer<Tiles> tiles : register(b12, space0);
#include "djk_shared/interface__in_bounds_6ccbd857948d.slang"

uint index(int2 at) { return slot_index(slot_of(at), at); }
#include "djk_shared/water__read_water_f9145f28f68b.slang"

int2 clamp_cell(int2 at) {
    return clamp(at, int2(0), int2(params.dimensions.xy) - 1);
}
#include "djk_shared/helpers__bilinear_eb451f56437d.slang"
#include "djk_shared/helpers__invocation_cell_0a0b41d639b6.slang"
#include "djk_shared/helpers__invocation_active_6c333242bbf9.slang"



groupshared Atomic<uint> group_occupied;
#include "djk_shared/helpers__tile_occupancy_a16da49a646f.slang"












static const int SURFACE_LDS_RADIUS = 5;
static const int SURFACE_LDS_SIDE = 18; 



groupshared float2 surface_hd[324];

groupshared float2 surface_velocity[100];
#include "djk_shared/helpers__surface_masked_8730197daa8c.slang"



