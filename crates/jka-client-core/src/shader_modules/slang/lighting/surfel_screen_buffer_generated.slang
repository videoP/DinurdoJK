// screen, buffer moments. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#ifndef DJK_GI_FORMAT
#define DJK_GI_FORMAT "r11f_g11f_b10f"
#endif
#include "full_compat.slang"
struct PackedSH { uint v[6]; __subscript(int index) -> uint { get { return v[index]; } } };
#include "djk_shared/helpers__djk_make_PackedSH_0a8b5c489305.slang"
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
#include "djk_shared/materials__textureDimensions_be64088606c5.slang"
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

struct Receiver {
    float4 position_valid;
    float4 normal;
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
#include "djk_shared/screen__ScreenParams_386ae35ffb39.slang"
#include "djk_shared/helpers__djk_make_SH_ada027c4accb.slang"
#include "djk_shared/helpers__djk_make_Gathered_0d6db645f7e3.slang"
#include "djk_shared/helpers__djk_make_CoverageResult_74ca78b11298.slang"

static const float PI = 3.141592654;

static const uint TABLE_SIZE = 128u * 64u * 128u;

static const uint MOMENT_RES = 4u;

static const float WEIGHT_EPSILON = 0.0001;

static const float3 LUMA = float3(0.299, 0.587, 0.114);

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

[[vk::binding(12, 0)]] StructuredBuffer<Receiver> receivers : register(t12, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(13, 0)]] RWStructuredBuffer<float4> coverage_output : register(u13, space0);

uint djk_length_coverage_output() { uint n, stride; coverage_output.GetDimensions(n,stride); return n; }

[[vk::binding(18, 0)]] RWStructuredBuffer<float4> resolved : register(u18, space0);

uint djk_length_resolved() { uint n, stride; resolved.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] RWStructuredBuffer<uint> moments_buffer : register(u9, space0);

uint djk_length_moments_buffer() { uint n, stride; moments_buffer.GetDimensions(n,stride); return n; }

static const uint COVERAGE_SUBTILE_SIZE = 8u;

static const uint COVERAGE_LDS_SURFELS = 128u;

static const uint COVERAGE_REFRESH_PERIOD = 8u;

static const float COVERAGE_SKIP_MIN_DEPTH = 100.0;

static const float COVERAGE_DISOCCLUSION = 0.05;

static const float COVERAGE_TEMPORAL_BLEND = 0.2;

static const float COVERAGE_TEMPORAL_REJECT = 4.0;

static const float ATROUS_KERNEL[5] = {0.0625, 0.25, 0.375, 0.25, 0.0625};

static const float DENOISE_NORMAL_POWER = 32.0;

static const float DENOISE_DEPTH_SCALE = 0.05;

[[vk::binding(19, 0)]] Texture2D<float4> history_src : register(t19, space0);
#include "djk_shared/screen__djk_length_history_depth_b8fcb4a6b203.slang"

[[vk::binding(23, 0)]] Texture2D<float4> filter_src : register(t23, space0);
#include "djk_shared/screen__djk_length_filter_guides_845feda20ae3.slang"

[[vk::binding(27, 0)]] SamplerState history_sampler : register(s27, space0);
#include "djk_shared/helpers__declarations_63cb9568caaf.slang"

groupshared uint subtile_refresh[4];

groupshared uint base_cell_min;

groupshared uint base_cell_max;

groupshared uint cached_ids[COVERAGE_LDS_SURFELS];

groupshared PackedSurfel cached_surfels[COVERAGE_LDS_SURFELS];
#include "djk_shared/helpers__djk_length_coverage_stats_7180b52223df.slang"

groupshared uint stats_totals[10];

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

Gathered sample_cache(float3 p, float3 n, bool feedback);

Gathered sample_cache_impl(float3 p, float3 n, bool feedback, bool mark_seen);

SH unpack_sh(PackedSH sh);

float3 unpack_normal(uint2 n);

float unpack_radius(uint radius);

float2 load_moment(uint id, uint lane);

float2 filter_moment(uint id, float2 pixel);

uint half_index(uint2 pixel);

uint full_index(uint2 pixel);

float linear_depth(Receiver receiver);

float4 reproject_history(float3 position);

float history_blend_alpha(float3 fresh, float4 history);

uint gather_surfel(float3 p, float3 n, uint id, PackedSurfel surfel, inout Gathered accum);

CoverageResult gather_coverage(uint3 gid, uint3 local, uint lane);

float4 resolve_pixel(uint2 pixel, uint index, Receiver receiver);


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
#include "djk_shared/screen__moment_sample_37efa75980ec.slang"


Gathered sample_cache(float3 p, float3 n, bool feedback) {
return sample_cache_impl(p,n,feedback,!feedback);
}
#include "djk_shared/screen__sample_cache_impl_7ab3daa8aa14.slang"
#include "djk_shared/helpers__unpack_sh_3bb6b36097ef.slang"


float2 load_moment(uint id, uint lane) {
return djk_unpack2x16float(moments_buffer[id * 16u + lane]);
}
#include "djk_shared/screen__filter_moment_24b1e686e6a2.slang"


uint half_index(uint2 pixel) {
return pixel.x + pixel.y * frame.screen.z;
}


uint full_index(uint2 pixel) {
return pixel.x + pixel.y * frame.screen.x;
}
#include "djk_shared/screen__linear_depth_d7fe1452cbab.slang"
