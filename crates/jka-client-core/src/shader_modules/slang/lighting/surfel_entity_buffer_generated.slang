// entity, buffer moments. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct PackedSH { uint v[6]; __subscript(int index) -> uint { get { return v[index]; } } };
#include "djk_shared/helpers__djk_make_PackedSH_0a8b5c489305.slang"
#include "djk_shared/shadows__RayIntersection_9c0064aa7745.slang"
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

struct EntityProbeUpdate {
    uint4 dims_count;
};
#include "djk_shared/helpers__djk_make_SH_ada027c4accb.slang"
#include "djk_shared/helpers__djk_make_Gathered_0d6db645f7e3.slang"
#include "djk_shared/helpers__djk_make_HitSurface_14d1f6d64494.slang"

LightPick djk_make_LightPick(uint v_index, float v_weight, float v_total) { LightPick r = (LightPick)0; r.index = v_index; r.weight = v_weight; r.total = v_total; return r; }

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const float PI = 3.141592654;

static const uint TABLE_SIZE = 128u * 64u * 128u;

static const uint MOMENT_RES = 4u;

static const float BASIS_L0 = 0.28209479177387814;

static const float BASIS_L1 = 0.4886025119029199;

[[vk::binding(0, 1)]] ConstantBuffer<Frame> frame : register(b0, space1);

[[vk::binding(1, 1)]] RWStructuredBuffer<PackedSurfel> surfels : register(u1, space1);

uint djk_length_surfels() { uint n, stride; surfels.GetDimensions(n,stride); return n; }

[[vk::binding(3, 1)]] RWStructuredBuffer<Cell> grid : register(u3, space1);

uint djk_length_grid() { uint n, stride; grid.GetDimensions(n,stride); return n; }

[[vk::binding(4, 1)]] RWStructuredBuffer<uint> cell_ids : register(u4, space1);

uint djk_length_cell_ids() { uint n, stride; cell_ids.GetDimensions(n,stride); return n; }

[[vk::binding(6, 1)]] RWStructuredBuffer<StateStorage> states : register(u6, space1);

uint djk_length_states() { uint n, stride; states.GetDimensions(n,stride); return n; }

[[vk::binding(9, 1)]] RWStructuredBuffer<uint> moments_buffer : register(u9, space1);

uint djk_length_moments_buffer() { uint n, stride; moments_buffer.GetDimensions(n,stride); return n; }
#include "djk_shared/lighting__djk_length_source_lights_850db63c1145.slang"

static const uint STATIC_OPAQUE_ID = 0x00ffffffu;

static const uint NONE = 0xffffffffu;

static uint trace_cull_mask = 0x03u;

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
#include "djk_shared/helpers__djk_length_entity_probe_points_f04c2b37f621.slang"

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

float3 unpack_normal(uint2 n);

float unpack_radius(uint radius);

float2 load_moment(uint id, uint lane);

float2 filter_moment(uint id, float2 pixel);

HitSurface load_static_surface(RayIntersection hit, float3 ray_direction);

float max3(float3 v);

float point_attenuation(float dist2, float range);

float light_weight(uint index, float3 p, float3 n);

LightPick light_offer(LightPick pick, uint index, float weight, float random);

float3 sampled_light(float3 p, float3 n, inout uint2 rng);

float3 light_radiance(uint index, float3 p, float3 n, inout uint2 rng);

float3 surfel_surface_radiance(HitSurface surface, inout uint2 rng);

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
#include "djk_shared/helpers__cell_size_7d13c9c0f56b.slang"


uint level_at(float3 p) {
return uint(clamp(floor(continuous_level(p)), 0.0, 7.0));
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
#include "djk_shared/helpers__unpack_sh_3bb6b36097ef.slang"


float2 load_moment(uint id, uint lane) {
return djk_unpack2x16float(moments_buffer[id * 16u + lane]);
}
#include "djk_shared/screen__filter_moment_24b1e686e6a2.slang"


HitSurface load_static_surface(RayIntersection hit, float3 ray_direction) {
var surface=djk_make_HitSurface(float3(0),float3(0),float3(0),float3(0),false,false);
    if (hit.kind==0u || hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0u]) { return surface; }
    let g=scene[1u]+hit.geometry_index*2u;
    if (hit.primitive_index>=scene[g+1u]) { return surface; }
    let t=scene[2u]+(scene[g]+hit.primitive_index)*4u;
    let material=scene[t+3u];
    if (material==NONE || material>=scene[6u]) { return surface; }
    let a=scene[t]*15u; let b=scene[t+1u]*15u; let c=scene[t+2u]*15u;
    let bary=float3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let pa=v3(a); let pb=v3(b); let pc=v3(c);
    surface.position=pa*bary.x+pb*bary.y+pc*bary.z;
    let uv=v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    let n=v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    let gn=cross(pb-pa,pc-pa);
    if (!(dot(n,n)>1e-12 && dot(gn,gn)>1e-12)) { return surface; }
    
    
    surface.normal=normalize(n);
    surface.backface=dot(surface.normal,-ray_direction)<=0.0;
    if (surface.backface) { surface.normal=-surface.normal; }
    let m=scene[3u]+material*8u;
    var albedo=float3(1);
    if (scene[m]!=NONE) { albedo=sample_material(scene[m],uv); }
    surface.albedo=clamp(albedo*float3(asfloat(scene[m+2u]),asfloat(scene[m+3u]),asfloat(scene[m+4u])),float3(0),float3(1));
    if (scene[m+1u]!=NONE) { surface.emission=sample_material(scene[m+1u],uv); }
    surface.emission+=float3(asfloat(scene[m+5u]),asfloat(scene[m+6u]),asfloat(scene[m+7u]));
    surface.valid=true;
    return surface;
}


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
#include "djk_shared/helpers__closest_4dbed4d1fcea.slang"
#include "djk_shared/water__rt_tc_stretch_wave_0fad81215cf6.slang"
#include "djk_shared/helpers__entity_probe_trace_5184141301a3.slang"
