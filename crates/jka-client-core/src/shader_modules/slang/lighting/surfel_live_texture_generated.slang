// live, texture moments. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct PackedSH { uint v[6]; __subscript(int index) -> uint { get { return v[index]; } } };
#include "djk_shared/helpers__djk_make_PackedSH_0a8b5c489305.slang"
#include "djk_shared/shadows__RayIntersection_9c0064aa7745.slang"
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

struct Cell {
    uint count;
    uint offset;
};
#include "djk_shared/interface__Counters_c81ed348b27f.slang"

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
#include "djk_shared/lighting__SurfelCamera_71d03c462179.slang"

struct LightPick {
    uint index;
    float weight;
    float total;
};

struct PlacementParams {
    float4x4 inverse_vp;
    float4x4 previous_vp;
    float4 depth_row;
    uint4 controls;
    float4 scale;
};

struct RtAlphaVertex {
    float4 position_u;
    float4 normal_v;
    float4 lightmap_alpha;
};

struct RtAlphaGeometry {
    uint4 values;
};
#include "djk_shared/materials__RtAlphaMaterial_eb59f30512a9.slang"

struct RtAlphaTexture {
    uint4 values;
};
#include "djk_shared/helpers__djk_make_State_cb49746b5753.slang"
#include "djk_shared/helpers__djk_make_SH_ada027c4accb.slang"

Receiver djk_make_Receiver(float4 v_position_valid, float4 v_normal) { Receiver r = (Receiver)0; r.position_valid = v_position_valid; r.normal = v_normal; return r; }
#include "djk_shared/helpers__djk_make_Gathered_0d6db645f7e3.slang"
#include "djk_shared/lighting__djk_make_PackedSurfel_612e83c03869.slang"
#include "djk_shared/helpers__djk_make_HitSurface_14d1f6d64494.slang"

LightPick djk_make_LightPick(uint v_index, float v_weight, float v_total) { LightPick r = (LightPick)0; r.index = v_index; r.weight = v_weight; r.total = v_total; return r; }

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const float PI = 3.141592654;

static const uint TABLE_SIZE = 128u * 64u * 128u;

static const uint MOMENT_RES = 4u;

static const float3 LUMA = float3(0.299, 0.587, 0.114);

static const float BASIS_L0 = 0.28209479177387814;

static const float BASIS_L1 = 0.4886025119029199;

[[vk::binding(0, 1)]] ConstantBuffer<Frame> frame : register(b0, space1);

[[vk::binding(1, 1)]] RWStructuredBuffer<PackedSurfel> surfels : register(u1, space1);

uint djk_length_surfels() { uint n, stride; surfels.GetDimensions(n,stride); return n; }

[[vk::binding(3, 1)]] RWStructuredBuffer<Cell> grid : register(u3, space1);

uint djk_length_grid() { uint n, stride; grid.GetDimensions(n,stride); return n; }

[[vk::binding(4, 1)]] RWStructuredBuffer<uint> cell_ids : register(u4, space1);

uint djk_length_cell_ids() { uint n, stride; cell_ids.GetDimensions(n,stride); return n; }

[[vk::binding(5, 1)]] RWStructuredBuffer<Counters> counters : register(u5, space1);

uint djk_length_counters() { uint n, stride; counters.GetDimensions(n,stride); return n; }

[[vk::binding(6, 1)]] RWStructuredBuffer<StateStorage> states : register(u6, space1);

uint djk_length_states() { uint n, stride; states.GetDimensions(n,stride); return n; }

[[vk::binding(7, 1)]] RWStructuredBuffer<uint4> rays : register(u7, space1);

uint djk_length_rays() { uint n, stride; rays.GetDimensions(n,stride); return n; }

[[vk::binding(12, 1)]] StructuredBuffer<Receiver> receivers : register(t12, space1);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(13, 1)]] RWStructuredBuffer<float4> coverage_output : register(u13, space1);

uint djk_length_coverage_output() { uint n, stride; coverage_output.GetDimensions(n,stride); return n; }

[[vk::binding(15, 1)]] RWStructuredBuffer<uint> dead : register(u15, space1);

uint djk_length_dead() { uint n, stride; dead.GetDimensions(n,stride); return n; }

[[vk::binding(16, 1)]] RWStructuredBuffer<Pool> pool : register(u16, space1);

uint djk_length_pool() { uint n, stride; pool.GetDimensions(n,stride); return n; }

[[vk::binding(17, 1)]] RWStructuredBuffer<uint4> attachments : register(u17, space1);

uint djk_length_attachments() { uint n, stride; attachments.GetDimensions(n,stride); return n; }

static const float MAP_UNITS_PER_METRE = 100.0 / 2.54;

static const uint MOMENT_TILES = 317u;

[[vk::binding(9, 1)]] Texture2D<float4> moments_atlas : register(t9, space1);

[[vk::binding(11, 1)]] SamplerState moments_sampler : register(s11, space1);

[[vk::binding(31, 1)]] [[vk::image_format("rg16f")]] RWTexture2D<float2> moments_storage : register(u31, space1);
#include "djk_shared/lighting__djk_length_source_lights_850db63c1145.slang"

static const uint STATIC_OPAQUE_ID = 0x00ffffffu;

static const uint NONE = 0xffffffffu;

static uint trace_cull_mask = 0x03u;

groupshared uint spawn_vote;

static const uint PLACEMENT_LDS_SURFELS = 128u;

static const uint PLACEMENT_REFRESH_PERIOD = 8u;

static const float PLACEMENT_DISOCCLUSION = 0.05;
#include "djk_shared/helpers__djk_length_placement_history_32b4e91f7a83.slang"

groupshared uint placement_refresh;

groupshared uint placement_refresh_uniform;

groupshared uint placement_cell_min;

groupshared uint placement_cell_max;

groupshared uint placement_ids[PLACEMENT_LDS_SURFELS];

groupshared float4 placement_position_radius[PLACEMENT_LDS_SURFELS];

groupshared float4 placement_normals[PLACEMENT_LDS_SURFELS];

groupshared uint placement_seen[4];

[[vk::binding(3, 0)]] RaytracingAccelerationStructure rt_shadow_scene : register(t3, space0);

[[vk::binding(4, 0)]] StructuredBuffer<uint> vertices : register(t4, space0);

uint djk_length_vertices() { uint n, stride; vertices.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] StructuredBuffer<uint> scene : register(t5, space0);
#include "djk_shared/helpers__djk_length_scene_7600475006cf.slang"

uint djk_length_rt_alpha_vertices() { uint n, stride; rt_alpha_vertices.GetDimensions(n,stride); return n; }

[[vk::binding(7, 0)]] StructuredBuffer<uint> rt_alpha_indices : register(t7, space0);

uint djk_length_rt_alpha_indices() { uint n, stride; rt_alpha_indices.GetDimensions(n,stride); return n; }

[[vk::binding(8, 0)]] StructuredBuffer<RtAlphaGeometry> rt_alpha_geometries : register(t8, space0);

uint djk_length_rt_alpha_geometries() { uint n, stride; rt_alpha_geometries.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] StructuredBuffer<RtAlphaMaterial> rt_alpha_materials : register(t9, space0);

uint djk_length_rt_alpha_materials() { uint n, stride; rt_alpha_materials.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] StructuredBuffer<RtAlphaTexture> rt_alpha_textures : register(t10, space0);

uint djk_length_rt_alpha_textures() { uint n, stride; rt_alpha_textures.GetDimensions(n,stride); return n; }

[[vk::binding(11, 0)]] StructuredBuffer<uint> rt_alpha_texels : register(t11, space0);

uint djk_length_rt_alpha_texels() { uint n, stride; rt_alpha_texels.GetDimensions(n,stride); return n; }

[[vk::binding(12, 0)]] Texture2D<float4> sky : register(t12, space0);

float sat(float x);

float sq(float x);

void store_state(uint id, State s);

float cell_size(uint level);

int3 cell_of(float3 p, uint level);

float continuous_level(float3 p);

uint level_at(float3 p);

float spacing(uint level);

uint cell_index(int3 c, uint level);

float radial_weight(float dist2, float radius);

float geometry_weight(float3 delta, float3 n, float radius, float dist2, float dot_n);

float moment_weight(float2 m, float dist);

float3x3 tangent_basis(float3 n);

float2 hemi_encode(float3 v);

float3 cosine_direction(float3 n, float2 random);

float3 sanitize_radiance(float3 v);

float3 sh_irradiance(SH sh, float3 n);

float moment_distance(float distance_map_units);

float2 moment_sample(uint id, float3 n, float3 direction);

float visibility_weight(uint id, float3 n, float3 delta, float dist);

Gathered sample_cache(float3 p, float3 n, bool feedback);

Gathered sample_cache_impl(float3 p, float3 n, bool feedback, bool mark_seen);

uint rng_hash(uint seed);

uint rng_rotl(uint x, uint k);

uint rng_next(inout uint2 r);

uint2 rng_init(uint2 id, uint f);

float rng_float(inout uint2 r);

float2 rng_pair(inout uint2 r);

SH unpack_sh(PackedSH sh);

uint2 pack_normal(float3 n);

float3 unpack_normal(uint2 n);

uint pack_radius(float radius);

float unpack_radius(uint radius);

uint pack_r11g11b10(float3 value);

uint4 pack_ray(float3 direction, float depth, float3 radiance, uint id);

uint2 moment_tile(uint id);

int2 moment_texel(uint id, uint lane);

void store_moment(uint id, uint lane, float2 value);

float2 filter_moment(uint id, float2 pixel);

HitSurface load_static_surface(RayIntersection hit, float3 ray_direction);

float max3(float3 v);

float point_attenuation(float dist2, float range);

float light_weight(uint index, float3 p, float3 n);

LightPick light_offer(LightPick pick, uint index, float weight, float random);

float3 sampled_light(float3 p, float3 n, inout uint2 rng);

float3 light_radiance(uint index, float3 p, float3 n, inout uint2 rng);

float3 surfel_surface_radiance(HitSurface surface, inout uint2 rng);

void spawn_from_coverage(uint2 pixel, uint3 local_id, uint lane, Receiver r, float4 coverage);

float3 decode_prepass_normal(float2 e);

Receiver prepass_receiver(uint2 pixel);

bool placement_history_valid(float3 position);

bool placement_candidate(float3 p, float3 n, float4 position_radius, float3 normal, inout float coverage, inout float nearest);

RayIntersection closest(float3 origin, float3 direction, float t_min, float t_max);

float3 v3(uint base);

float2 v2(uint base);

float3 texture_pixel(uint desc, int2 xy);

float3 sample_material(uint index, float2 uv);

float3 sky_radiance(float3 d);

float rt_tc_stretch_wave(uint kind, float phase);

int rt_alpha_repeat_coord(int value, int size);

float4 rt_rgba_texel(RtAlphaTexture djk_texture, int x, int y);

float4 rt_sample_rgba(uint texture_index, float2 uv);

float rt_sample_alpha(uint texture_index, float2 uv);
#include "djk_shared/materials__rt_alpha_generated_uv_61f7baeb84b4.slang"

bool rt_alpha_candidate_blocks(RayIntersection candidate);


float sat(float x) {
return clamp(x, 0.0, 1.0);
}


float sq(float x) {
return x*x;
}
#include "djk_shared/helpers__store_state_bd4acaf5928e.slang"
#include "djk_shared/helpers__cell_size_7d13c9c0f56b.slang"


uint level_at(float3 p) {
return uint(clamp(floor(continuous_level(p)), 0.0, 7.0));
}


float spacing(uint level) {
return lerp(0.2, 0.5, sat(float(level)/7.0));
}
#include "djk_shared/helpers__cell_index_970fca24ce71.slang"
#include "djk_shared/helpers__moment_weight_19aac4a13b99.slang"
#include "djk_shared/helpers__tangent_basis_9698202cf3cb.slang"


float2 hemi_encode(float3 v) {
let p = v.xy/(abs(v.x)+abs(v.y)+v.z);
    return float2(p.x+p.y,p.x-p.y);
}
#include "djk_shared/helpers__cosine_direction_b18742c68fe2.slang"
#include "djk_shared/lighting__sh_irradiance_94397df8c366.slang"
#include "djk_shared/helpers__moment_distance_a0daec0c13b4.slang"
#include "djk_shared/screen__moment_sample_37efa75980ec.slang"


Gathered sample_cache(float3 p, float3 n, bool feedback) {
return sample_cache_impl(p,n,feedback,!feedback);
}
#include "djk_shared/screen__sample_cache_impl_7ab3daa8aa14.slang"


uint rng_hash(uint seed) {
var x=(seed^61u)^(seed>>16u); x*=9u; x^=x>>4u; x*=0x27d4eb2du; return x^(x>>15u);
}


uint rng_rotl(uint x, uint k) {
return (x<<k)|(x>>(32u-k));
}
#include "djk_shared/helpers__rng_next_1ada9cede97c.slang"


float2 rng_pair(inout uint2 r) {
let x=rng_float(r); let y=rng_float(r); return float2(x,y);
}
#include "djk_shared/helpers__unpack_sh_1f32354b0bf1.slang"


uint2 pack_normal(float3 n) {
return uint2(djk_pack2x16float(n.xy), djk_pack2x16float(float2(n.z, 0)));
}


float3 unpack_normal(uint2 n) {
return float3(djk_unpack2x16float(n.x), djk_unpack2x16float(n.y).x);
}


uint pack_radius(float radius) {
return djk_pack2x16float(float2(radius / frame.camera_scale.w, 0));
}


float unpack_radius(uint radius) {
return djk_unpack2x16float(radius).x * frame.camera_scale.w;
}
#include "djk_shared/helpers__pack_r11g11b10_61a85d9b7944.slang"


uint2 moment_tile(uint id) {
return uint2(id % MOMENT_TILES, id / MOMENT_TILES) * MOMENT_RES;
}


int2 moment_texel(uint id, uint lane) {
return int2(moment_tile(id) + uint2(lane % MOMENT_RES, lane / MOMENT_RES));
}


void store_moment(uint id, uint lane, float2 value) {
textureStore(moments_storage, moment_texel(id, lane), float4(value, 0, 0));
}
#include "djk_shared/screen__filter_moment_1044a117c615.slang"
#include "djk_shared/helpers__load_static_surface_4f4245515fde.slang"


float max3(float3 v) {
return max(v.x,max(v.y,v.z));
}


float point_attenuation(float dist2, float range) {
let ratio=dist2/(range*range);
    let metres2=dist2/sq(camera.settings.z);
    return sat(1.0-ratio*ratio)/max(0.0001,metres2);
}


float lamp_falloff(SurfelLight light, float dist, float range) {
    if (light.outer.x>0.0) { return 1.0/max(256.0,dist*dist+sq(light.outer.x-1.0)); }
    return sq(max(1.0-dist/range,0.0));
}


float light_weight(uint index, float3 p, float3 n) {
let light=source_lights[index];
    let kind=uint(light.color_kind.w);
    let power=max3(light.color_kind.xyz);
    if (kind==2u) { return power*sat(dot(light.direction_inner.xyz,n)+light.start_radius.w); }
    let range=max(light.end_range.w,1.0);
    if (kind==3u) {
        let delta=light.start_radius.xyz-p;
        let d2=dot(delta,delta);
        if (!(d2>1e-12 && d2<range*range)) { return 0.0; }
        let dist=sqrt(d2); let l=delta/dist;
        var facing=1.0;
        let mode=light.direction_inner.w;
        if (mode>0.5) {
            let c=dot(normalize(light.direction_inner.xyz),-l);
            facing=djk_select(max(c,0.0),abs(c),mode>1.5);
        }
        return power*lamp_falloff(light,dist,range)*facing*sat(dot(l,n));
    }
    
    let axis=light.end_range.xyz-light.start_radius.xyz;
    let along=djk_select(0.0,sat(dot(p-light.start_radius.xyz,axis)/max(dot(axis,axis),1e-6)),kind==0u);
    let dist=max(distance(p,light.start_radius.xyz+axis*along)-light.start_radius.w,0.0);
    if (dist>=light.end_range.w) { return 0.0; }
    return power*max(point_attenuation(dist*dist,light.end_range.w),1e-6);
}


LightPick light_offer(LightPick pick, uint index, float weight, float random) {
if (!(weight>0.0)) { return pick; }
    let total=pick.total+weight;
    if (random*total<weight) { return djk_make_LightPick(index,weight,total); }
    return djk_make_LightPick(pick.index,pick.weight,total);
}


float3 sampled_light(float3 p, float3 n, inout uint2 rng) {
let globals=camera.counts.x&0xffffu;
    let lamps=camera.counts.x>>16u;
    var sky=djk_make_LightPick(NONE,0.0,0.0);
    var nearby=djk_make_LightPick(NONE,0.0,0.0);
    for (var i=0u;i<globals;i++) {
        let weight=light_weight(i,p,n);
        let random=rng_float(rng);
        if (uint(source_lights[i].color_kind.w)==2u) { sky=light_offer(sky,i,weight,random); }
        else { nearby=light_offer(nearby,i,weight,random); }
    }
    if (lamps!=0u) {
        let base=globals+lamps;
        let end=djk_length_source_lights()-base;
        var node=0u;
        while (node<end) {
            let low=source_lights[base+node].start_radius;
            let high=source_lights[base+node].end_range;
            if (any(p<low.xyz) || any(p>high.xyz)) { node=asuint(high.w); continue; }
            node+=1u;
            let lamp=asuint(low.w);
            if (lamp!=NONE) { nearby=light_offer(nearby,globals+lamp,light_weight(globals+lamp,p,n),rng_float(rng)); }
        }
    }
    let total=sky.total+nearby.total;
    if (!(total>0.0)) { return float3(0); }
    
    
    var sky_share=sky.total/total;
    if (nearby.total>0.0) { sky_share=min(sky_share,0.5); }
    if (rng_float(rng)<sky_share) {
        return light_radiance(sky.index,p,n,rng)*(sky.total/(sky.weight*sky_share));
    }
    if (!(nearby.total>0.0)) { return float3(0); }
    return light_radiance(nearby.index,p,n,rng)*(nearby.total/(nearby.weight*(1.0-sky_share)));
}


float3 light_radiance(uint index, float3 p, float3 n, inout uint2 rng) {
let light=source_lights[index];
    var l=float3(0);
    var dist=0.0;
    var rgb=light.color_kind.xyz;
    let kind=uint(light.color_kind.w);
    if (kind==2u) {
        l=light.direction_inner.xyz;
        
        
        l+=cosine_direction(l,rng_pair(rng))*light.start_radius.w;
        dist=camera.settings.x;
    } else if (kind==3u) {
        
        
        
        
        let delta=light.start_radius.xyz-p;
        let d2=dot(delta,delta);
        let range=max(light.end_range.w,1.0);
        if (!(d2>1e-12 && d2<range*range)) { return float3(0); }
        dist=sqrt(d2); l=delta/dist;
        rgb*=lamp_falloff(light,dist,range);
        let mode=light.direction_inner.w;
        if (mode>0.5) {
            let facing=dot(normalize(light.direction_inner.xyz),-l);
            rgb*=djk_select(max(facing,0.0),abs(facing),mode>1.5);
        }
    } else {
        var position=light.start_radius.xyz;
        if (kind==0u) {
            position=lerp(position,light.end_range.xyz,rng_float(rng));
        }
        let delta=position-p;
        if (dot(delta,delta)<=1e-12) { return float3(0); }
        let original=normalize(delta);
        position+=cosine_direction(original,rng_pair(rng))*light.start_radius.w;
        l=position-p;
        let d2=dot(l,l);
        let range=light.end_range.w;
        if (!(d2>1e-12 && d2<range*range)) { return float3(0); }
        dist=sqrt(d2); l/=dist;
        rgb*=point_attenuation(d2,range);
        if (kind==1u) {
            let spot=dot(original,-light.direction_inner.xyz);
            let outer=light.outer.x;
            if (spot<=outer) { return float3(0); }
            rgb*=sq(sat((spot-outer)/max(1e-6,light.direction_inner.w-outer)));
        }
    }
    let cosine=sat(dot(l,n));
    
    
    let tmin=0.001*camera.settings.z;
    if (cosine<=0.0 || dist<=tmin) { return float3(0); }
    
    
    let shadow_dist=djk_select(dist,max(tmin,dist-2.0),kind==3u);
    if (closest(p,normalize(l),tmin,shadow_dist).kind!=0u) { return float3(0); }
    return max(float3(0),rgb*cosine/PI);
}


float3 surfel_surface_radiance(HitSurface surface, inout uint2 rng) {
var incoming=sampled_light(surface.position,surface.normal,rng);
    if ((camera.counts.y&32u)!=0u) {
        incoming+=sample_cache(surface.position,surface.normal,true).irradiance_weight.xyz;
    }
    var radiance=incoming*surface.albedo;
    if ((camera.counts.y&8u)!=0u) { radiance+=surface.emission; }
    return radiance;
}
#include "djk_shared/lighting__trace_surfel_rays_b585b3892507.slang"
#include "djk_shared/helpers__closest_4dbed4d1fcea.slang"
#include "djk_shared/water__rt_tc_stretch_wave_0fad81215cf6.slang"
