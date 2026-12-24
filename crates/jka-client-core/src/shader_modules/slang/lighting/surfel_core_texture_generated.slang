// core, texture moments. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
struct PackedSH { uint v[6]; __subscript(int index) -> uint { get { return v[index]; } } };
#include "djk_shared/helpers__djk_make_PackedSH_0a8b5c489305.slang"
float4 textureLoad(RWTexture2D<float2> tex, int2 p) { return float4(tex[p], 0.0, 1.0); }
uint2 textureDimensions(RWTexture2D<float2> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
uint djk_pack2x16float(float2 v) { return packHalf2x16(v); }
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

struct Frame {
    float4 camera_scale;
    float4 projection;
    uint4 counts;
    uint4 screen;
};

struct Geometry {
    float4 position_radius;
    float4 normal;
};

struct State {
    uint ray_offset;
    uint ray_count;
    uint properties;
    float max_inconsistency;
};

struct StateStorage {
    uint ray_data;
    uint properties;
    float max_inconsistency;
};

struct SH {
    float4 c0;
    float4 c1;
    float4 c2;
    float4 c3;
};

struct Variance {
    float4 mean_vbbr;
    float4 short_mean_inconsistency;
    float4 variance;
};

struct Cell {
    uint count;
    uint offset;
};
#include "djk_shared/interface__Counters_c81ed348b27f.slang"

struct PackedSurfel {
    PackedSH radiance;
    uint2 normal;
    float3 position;
    uint radius;
};

Geometry djk_make_Geometry(float4 v_position_radius, float4 v_normal) { Geometry r = (Geometry)0; r.position_radius = v_position_radius; r.normal = v_normal; return r; }
#include "djk_shared/helpers__djk_make_State_cb49746b5753.slang"
#include "djk_shared/helpers__djk_make_SH_ada027c4accb.slang"
#include "djk_shared/helpers__djk_make_Variance_b33d4004d907.slang"

static const float PI = 3.141592654;

static const uint TABLE_SIZE = 128u * 64u * 128u;

static const uint LEVELS = 8u;

static const uint TOTAL_CELLS = TABLE_SIZE * LEVELS;

static const uint MOMENT_RES = 4u;

static const float WEIGHT_EPSILON = 0.0001;

static const float3 LUMA = float3(0.299, 0.587, 0.114);

static const float BASIS_L0 = 0.28209479177387814;

static const float BASIS_L1 = 0.4886025119029199;

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);

[[vk::binding(1, 0)]] RWStructuredBuffer<PackedSurfel> surfels : register(u1, space0);

uint djk_length_surfels() { uint n, stride; surfels.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> alive : register(u2, space0);

uint djk_length_alive() { uint n, stride; alive.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<Cell> grid : register(u3, space0);

uint djk_length_grid() { uint n, stride; grid.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<uint> cell_ids : register(u4, space0);

uint djk_length_cell_ids() { uint n, stride; cell_ids.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] RWStructuredBuffer<Counters> counters : register(u5, space0);

uint djk_length_counters() { uint n, stride; counters.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] RWStructuredBuffer<StateStorage> states : register(u6, space0);

uint djk_length_states() { uint n, stride; states.GetDimensions(n,stride); return n; }

[[vk::binding(7, 0)]] RWStructuredBuffer<uint4> rays : register(u7, space0);

uint djk_length_rays() { uint n, stride; rays.GetDimensions(n,stride); return n; }
#include "djk_shared/helpers__djk_length_variance_data_a06f70b44e0a.slang"

[[vk::binding(15, 0)]] RWStructuredBuffer<uint> dead : register(u15, space0);

uint djk_length_dead() { uint n, stride; dead.GetDimensions(n,stride); return n; }

[[vk::binding(16, 0)]] RWStructuredBuffer<Pool> pool : register(u16, space0);

uint djk_length_pool() { uint n, stride; pool.GetDimensions(n,stride); return n; }

groupshared uint live_limit;

groupshared SH seed_sh;

groupshared float seed_weight;

groupshared float seed_max_lum;

groupshared float3 texels[16];

groupshared float inconsistencies[16];

static const float MAP_UNITS_PER_METRE = 100.0 / 2.54;

static const uint MOMENT_TILES = 317u;

[[vk::binding(31, 0)]] [[vk::image_format("rg16f")]] RWTexture2D<float2> moments_storage : register(u31, space0);

float sat(float x);

float sq(float x);

Geometry load_geometry(uint id);

State load_state(uint id);

void store_state(uint id, State s);

uint life(State s);

uint recycle(State s);

float cell_size(uint level);

int3 cell_of(float3 p, uint level);

float continuous_level(float3 p);

uint level_from_radius(float r);

float hash01(uint id);

uint stable_level(float3 p, float radius, uint id, bool snap);

float recycle_probability(float3 p, uint surfel_count, State s);

float spacing(uint level);

uint cell_index(int3 c, uint level);

bool cell_intersects(Geometry g, int3 c, uint level);

float radial_weight(float dist2, float radius);

float geometry_weight(float3 delta, float3 n, float radius, float dist2, float dot_n);

float3x3 tangent_basis(float3 n);

float3 hemi_decode(float2 e);

float3 texel_direction(float3 n, uint t);

SH sh_zero();

SH sh_add(SH a, SH b);

SH sh_mul(SH a, float w);

SH sh_project(float3 d, float3 v);

float3 sh_evaluate(SH sh, float3 d);

Variance estimate(float3 input_value, Variance data, float blend);

float moment_distance(float distance_map_units);

uint rng_hash(uint seed);

uint rng_rotl(uint x, uint k);

uint rng_next(inout uint2 r);

uint2 rng_init(uint2 id, uint f);

float rng_float(inout uint2 r);

PackedSH pack_sh(SH sh);

SH unpack_sh(PackedSH sh);

float3 unpack_normal(uint2 n);

uint pack_radius(float radius);

float unpack_radius(uint radius);

uint pack_rgbe(float3 value);

float3 unpack_rgbe(uint value);

float3 unpack_r11g11b10(uint value);

uint4 pack_variance(Variance v);

Variance unpack_variance(uint4 v);

float4 ray_direction_depth(uint4 ray);

uint2 moment_tile(uint id);

int2 moment_texel(uint id, uint lane);

float2 load_moment(uint id, uint lane);

void store_moment(uint id, uint lane, float2 value);


float sat(float x) {
return clamp(x, 0.0, 1.0);
}


float sq(float x) {
return x*x;
}
#include "djk_shared/helpers__load_geometry_f3d3ede95500.slang"
#include "djk_shared/helpers__store_state_bd4acaf5928e.slang"


uint life(State s) {
return s.properties & 255u;
}


uint recycle(State s) {
return (s.properties >> 8u) & 255u;
}
#include "djk_shared/helpers__cell_size_7d13c9c0f56b.slang"
#include "djk_shared/helpers__level_from_radius_68d6539b418d.slang"


float spacing(uint level) {
return lerp(0.2, 0.5, sat(float(level)/7.0));
}


uint cell_index(int3 c, uint level) {
let u = asuint(c);
    let h = (u.x * 73856093u) ^ (u.y * 19349663u) ^ (u.z * 83492791u);
    return level * TABLE_SIZE + h % TABLE_SIZE;
}
#include "djk_shared/helpers__cell_intersects_484c613bf5a4.slang"
#include "djk_shared/helpers__radial_weight_aee347dc7252.slang"
#include "djk_shared/helpers__hemi_decode_5797e1b3b426.slang"
#include "djk_shared/helpers__moment_distance_a0daec0c13b4.slang"
#include "djk_shared/lighting__snapshot_radiance_48b10550956a.slang"


uint rng_hash(uint seed) {
var x=(seed^61u)^(seed>>16u); x*=9u; x^=x>>4u; x*=0x27d4eb2du; return x^(x>>15u);
}


uint rng_rotl(uint x, uint k) {
return (x<<k)|(x>>(32u-k));
}
#include "djk_shared/helpers__rng_next_1ada9cede97c.slang"
#include "djk_shared/helpers__prepare_pool_210484826e3d.slang"
#include "djk_shared/helpers__unpack_sh_f8c3a2cd3b08.slang"


uint pack_radius(float radius) {
return djk_pack2x16float(float2(radius / frame.camera_scale.w, 0));
}


float unpack_radius(uint radius) {
return djk_unpack2x16float(radius).x * frame.camera_scale.w;
}
#include "djk_shared/helpers__pack_rgbe_d8113bbb8a7c.slang"


uint2 moment_tile(uint id) {
return uint2(id % MOMENT_TILES, id / MOMENT_TILES) * MOMENT_RES;
}


int2 moment_texel(uint id, uint lane) {
return int2(moment_tile(id) + uint2(lane % MOMENT_RES, lane / MOMENT_RES));
}


float2 load_moment(uint id, uint lane) {
return textureLoad(moments_storage, moment_texel(id, lane)).xy;
}


void store_moment(uint id, uint lane, float2 value) {
textureStore(moments_storage, moment_texel(id, lane), float4(value, 0, 0));
}
