// atlas, buffer moments. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
struct PackedSH { uint v[6]; __subscript(int index) -> uint { get { return v[index]; } } };
#include "djk_shared/helpers__djk_make_PackedSH_0a8b5c489305.slang"
uint2 textureDimensions(RWTexture2DArray<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint2(w, h); }
float2 djk_unpack2x16float(uint v) { return unpackHalf2x16ToFloat(v); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
#include "djk_shared/materials__textureStore_876cfb7bae40.slang"
#include "djk_shared/interface__Frame_0eb12c4340d5.slang"

struct SH {
    float4 c0;
    float4 c1;
    float4 c2;
    float4 c3;
};

struct Cell {
    uint count;
    uint offset;
};

struct Gathered {
    float4 irradiance_weight;
    float4 coverage_nearest;
};

struct PackedSurfel {
    PackedSH radiance;
    uint2 normal;
    float3 position;
    uint radius;
};

struct AtlasLuxel {
    float4 position_page;
    float4 normal_xy;
};

struct AtlasUpdate {
    uint start;
    uint count;
    uint total;
    uint hold;
};
#include "djk_shared/helpers__djk_make_SH_ada027c4accb.slang"
#include "djk_shared/helpers__djk_make_Gathered_0d6db645f7e3.slang"

static const float PI = 3.141592654;

static const uint TABLE_SIZE = 128u * 64u * 128u;

static const uint MOMENT_RES = 4u;

static const float BASIS_L0 = 0.28209479177387814;

static const float BASIS_L1 = 0.4886025119029199;

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);

[[vk::binding(1, 0)]] RWStructuredBuffer<PackedSurfel> surfels : register(u1, space0);

uint djk_length_surfels() { uint n, stride; surfels.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<Cell> grid : register(u3, space0);

uint djk_length_grid() { uint n, stride; grid.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<uint> cell_ids : register(u4, space0);

uint djk_length_cell_ids() { uint n, stride; cell_ids.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] RWStructuredBuffer<StateStorage> states : register(u6, space0);

uint djk_length_states() { uint n, stride; states.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] RWStructuredBuffer<uint> moments_buffer : register(u9, space0);

uint djk_length_moments_buffer() { uint n, stride; moments_buffer.GetDimensions(n,stride); return n; }
#include "djk_shared/helpers__djk_length_atlas_luxels_ec39c64c1550.slang"

[[vk::binding(21, 0)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> atlas_out : register(u21, space0);

float sat(float x);

float sq(float x);

float cell_size(uint level);

int3 cell_of(float3 p, uint level);

float continuous_level(float3 p);

uint level_at(float3 p);

uint cell_index(int3 c, uint level);

float radial_weight(float dist2, float radius);

float geometry_weight(float3 delta, float3 n, float radius, float dist2, float dot_n);

float moment_weight(float2 m, float dist);

float3x3 tangent_basis(float3 n);

float2 hemi_encode(float3 v);

float3 sh_irradiance(SH sh, float3 n);

float moment_distance(float distance_map_units);

float2 moment_sample(uint id, float3 n, float3 direction);

float visibility_weight(uint id, float3 n, float3 delta, float dist);

Gathered sample_cache_impl(float3 p, float3 n, bool feedback, bool mark_seen);

SH unpack_sh(PackedSH sh);

float3 unpack_normal(uint2 n);

float unpack_radius(uint radius);

float2 load_moment(uint id, uint lane);

float2 filter_moment(uint id, float2 pixel);


float sat(float x) {
return clamp(x, 0.0, 1.0);
}


float sq(float x) {
return x*x;
}
#include "djk_shared/helpers__cell_size_7d13c9c0f56b.slang"


uint level_at(float3 p) {
return uint(clamp(floor(continuous_level(p)), 0.0, 7.0));
}
#include "djk_shared/helpers__cell_index_970fca24ce71.slang"
#include "djk_shared/helpers__moment_weight_19aac4a13b99.slang"
#include "djk_shared/helpers__tangent_basis_9698202cf3cb.slang"
#include "djk_shared/helpers__hemi_encode_237a4165cd14.slang"
#include "djk_shared/helpers__moment_distance_a0daec0c13b4.slang"
#include "djk_shared/screen__moment_sample_cba1a56458d4.slang"
#include "djk_shared/helpers__unpack_sh_3bb6b36097ef.slang"


float2 load_moment(uint id, uint lane) {
return djk_unpack2x16float(moments_buffer[id * 16u + lane]);
}
#include "djk_shared/screen__filter_moment_24b1e686e6a2.slang"


[shader("compute")]
[numthreads(64, 1, 1)]
void atlas_reconstruct(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=atlas_update.count) { return; }
    let index=atlas_update.start+gid.x;
    if (index>=atlas_update.total) { return; }
    let luxel=atlas_luxels[index];
    
    if (dot(luxel.normal_xy.xyz,luxel.normal_xy.xyz)<0.25) { return; }
    let page=asuint(luxel.position_page.w);
    let xy=asuint(luxel.normal_xy.w);
    
    
    
    let g=sample_cache_impl(luxel.position_page.xyz,luxel.normal_xy.xyz,false,false).irradiance_weight;
    
    
    if (g.w<=0.0 && atlas_update.hold!=0u) { return; }
    
    
    var rgb=float3(0.0);
    if (g.w>0.0) { rgb=min(max(g.xyz*PI,float3(0.0)),float3(65504.0)); }
    textureStore(atlas_out,int2(int(xy&65535u),int(xy>>16u)),int(page),float4(rgb,djk_select(0.0,1.0,g.w>0.0)));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void atlas_clear(uint3 gid : SV_DispatchThreadID) {
if (any(gid.xy>=textureDimensions(atlas_out))) { return; }
    textureStore(atlas_out,int2(gid.xy),int(gid.z),float4(0.0));
}
