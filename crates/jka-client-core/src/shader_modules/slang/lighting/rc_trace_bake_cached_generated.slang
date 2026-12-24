// trace_bake_cached. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
#include "djk_shared/shadows__RayIntersection_9c0064aa7745.slang"
uint2 textureDimensions(RWTexture2DArray<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint2(w, h); }
#include "djk_shared/materials__textureDimensions_be64088606c5.slang"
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

struct Params {
    uint2 screen;
    uint2 probes;
    uint2 upper_probes;
    uint ray_dim;
    uint spacing;
    uint ray_count;
    uint dispatch_width;
    float t_min;
    float t_max;
    float normal_bias;
    uint depth_aware;
    uint2 _pad2;
};

struct TraceParams {
    uint4 counts;
    float4 camera_pos_time;
    float4 sun_direction;
    float4 sun_irradiance;
    float4 moon_direction;
    float4 moon_irradiance;
    float4 settings;
    uint4 emitter_counts;
    float4x4 history_vp;
    float4 history_camera;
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

struct Emitter {
    float4 start_radius;
    float4 end_pad;
    float4 radiance;
    float4 quad;
};

struct EmitterHit {
    float distance;
    uint index;
};

struct AreaSample {
    float3 position;
    float3 normal;
    float area;
};

struct BakeParams {
    uint4 counts;
    uint4 page;
    float4 settings;
    uint4 packed;
    uint4 borders;
};

struct BakeTexel {
    float4 position;
    float4 normal;
};

struct BakeWorkRanges {
    uint4 ranges[1024];
};

struct BakeLayers {
    float3 l[4];
};

struct TransportPoint {
    float3 position;
    float2 bary;
};

struct TransportMaterial {
    float3 albedo;
    float3 emission;
};

EmitterHit djk_make_EmitterHit(float v_distance, uint v_index) { EmitterHit r = (EmitterHit)0; r.distance = v_distance; r.index = v_index; return r; }

AreaSample djk_make_AreaSample(float3 v_position, float3 v_normal, float v_area) { AreaSample r = (AreaSample)0; r.position = v_position; r.normal = v_normal; r.area = v_area; return r; }

TransportPoint djk_make_TransportPoint(float3 v_position, float2 v_bary) { TransportPoint r = (TransportPoint)0; r.position = v_position; r.bary = v_bary; return r; }

TransportMaterial djk_make_TransportMaterial(float3 v_albedo, float3 v_emission) { TransportMaterial r = (TransportMaterial)0; r.albedo = v_albedo; r.emission = v_emission; return r; }

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

[[vk::binding(0, 0)]] ConstantBuffer<TraceParams> camera : register(b0, space0);

[[vk::binding(17, 0)]] ConstantBuffer<Params> params : register(b17, space0);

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

[[vk::binding(14, 0)]] StructuredBuffer<uint> rigid : register(t14, space0);

uint djk_length_rigid() { uint n, stride; rigid.GetDimensions(n,stride); return n; }

[[vk::binding(15, 0)]] Texture3D<float4> history_light : register(t15, space0);

[[vk::binding(16, 0)]] Texture3D<float4> history_receiver : register(t16, space0);

static const uint EMISSION = 1u;

static const uint SKY = 2u;

static const uint SUN_BOUNCE = 4u;

static const uint MOON_BOUNCE = 8u;

static const uint SKY_BOUNCE = 64u;

static const uint FEEDBACK = 128u;

static const uint CACHE_SECONDARY = 256u;

static const uint MAP_LAMPS = 512u;

static const uint SECONDARY = MAP_LAMPS| SUN_BOUNCE|MOON_BOUNCE|LOCAL_BOUNCE|SKY_BOUNCE|FEEDBACK|CACHE_SECONDARY;

static const uint STATIC_OPAQUE_ID = 0x00ffffffu;

static const uint RIGID_ID_BASE = 0x00800000u;

static const uint NONE = 0xffffffffu;

static const float PI = 3.141592653589793;

static uint hit_triangle = 0xffffffffu;

static float2 hit_lightmap_uv = (float2)0;

static float2 hit_lightmap_lo = (float2)0;

static float2 hit_lightmap_hi = (float2)0;

static uint trace_cull_mask = 0x03u;

static bool bake_explicit_path = (bool)0;

static bool path_hit_valid = (bool)0;

static float3 path_position = (float3)0;

static float3 path_normal = (float3)0;

static float3 path_geometric_normal = (float3)0;

static float3 path_albedo = (float3)0;

[[vk::binding(13, 0)]] StructuredBuffer<Emitter> emitters : register(t13, space0);

uint djk_length_emitters() { uint n, stride; emitters.GetDimensions(n,stride); return n; }

static const uint LOCAL_BOUNCE = 32u;

static uint map_lamp_seed = (uint)0;


[[vk::binding(0, 1)]] ConstantBuffer<BakeParams> bake : register(b0, space1);

[[vk::binding(1, 1)]] StructuredBuffer<BakeTexel> bake_texels : register(t1, space1);

uint djk_length_bake_texels() { uint n, stride; bake_texels.GetDimensions(n,stride); return n; }

[[vk::binding(2, 1)]] RWStructuredBuffer<float4> bake_accum : register(u2, space1);

uint djk_length_bake_accum() { uint n, stride; bake_accum.GetDimensions(n,stride); return n; }

[[vk::binding(4, 1)]] StructuredBuffer<uint> bake_texel_index : register(t4, space1);

uint djk_length_bake_texel_index() { uint n, stride; bake_texel_index.GetDimensions(n,stride); return n; }

[[vk::binding(5, 1)]] StructuredBuffer<uint> bake_pages : register(t5, space1);

uint djk_length_bake_pages() { uint n, stride; bake_pages.GetDimensions(n,stride); return n; }

[[vk::binding(6, 1)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> bake_output : register(u6, space1);

[[vk::binding(7, 1)]] StructuredBuffer<uint4> bake_dilate : register(t7, space1);

uint djk_length_bake_dilate() { uint n, stride; bake_dilate.GetDimensions(n,stride); return n; }

[[vk::binding(18, 1)]] ConstantBuffer<BakeWorkRanges> bake_work : register(b18, space1);

static const float3 RNM_BASIS[3] = {
    float3(0.81649661064147949, 0.0, 0.57735025882720947),
    float3(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    float3(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947)
};

static bool bake_backface = (bool)0;

static const int BAKE_FILTER_RADIUS = 3;

[[vk::binding(8, 1)]] StructuredBuffer<float4> probe_points : register(t8, space1);

uint djk_length_probe_points() { uint n, stride; probe_points.GetDimensions(n,stride); return n; }

[[vk::binding(9, 1)]] RWStructuredBuffer<float4> probe_accum : register(u9, space1);

uint djk_length_probe_accum() { uint n, stride; probe_accum.GetDimensions(n,stride); return n; }

[[vk::binding(10, 1)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> probe_output : register(u10, space1);

[[vk::binding(15, 1)]] RWStructuredBuffer<uint4> bake_statistics : register(u15, space1);

uint djk_length_bake_statistics() { uint n, stride; bake_statistics.GetDimensions(n,stride); return n; }

[[vk::binding(16, 1)]] Texture2DArray<float4> baked_direct_input : register(t16, space1);

[[vk::binding(11, 1)]] StructuredBuffer<uint4> transport_meta : register(t11, space1);

uint djk_length_transport_meta() { uint n, stride; transport_meta.GetDimensions(n,stride); return n; }

[[vk::binding(12, 1)]] StructuredBuffer<float4> transport_solution : register(t12, space1);

uint djk_length_transport_solution() { uint n, stride; transport_solution.GetDimensions(n,stride); return n; }

[[vk::binding(13, 1)]] RWStructuredBuffer<uint4> transport_edges : register(u13, space1);

uint djk_length_transport_edges() { uint n, stride; transport_edges.GetDimensions(n,stride); return n; }

[[vk::binding(14, 1)]] RWStructuredBuffer<float4> transport_work : register(u14, space1);

uint djk_length_transport_work() { uint n, stride; transport_work.GetDimensions(n,stride); return n; }

static const uint TRANSPORT_TAPS = 64u;

RayIntersection closest(float3 origin, float3 direction, float t_min, float t_max);

float3 v3(uint base);

float2 v2(uint base);

float3 texture_pixel(uint desc, int2 xy);

float3 sample_material(uint index, float2 uv);

float3 sun_or_moon(float3 position, float3 n, float4 source, float3 irradiance);

float3 history_irradiance(float3 position);

float3 reflected(float3 position, float3 n, float3 albedo);

float3 rigid_texel(uint desc, int2 xy);

float3 rigid_sample(uint desc, float2 uv);

float3 rigid_normal(uint i);

float2 rigid_uv(uint i);

float3 shade_rigid(RayIntersection hit, float3 ray_origin, float3 ray_direction);

float3 shade(RayIntersection hit, float3 ray_origin, float3 ray_direction);

float3 sky_radiance(float3 d);

float3 sky_irradiance(float3 position, float3 n);

float sphere_cap_hit(float3 o, float3 d, float3 c, float r, float3 axis, float sign_axis, float lo, float hi);

float capsule_hit(Emitter e, float3 o, float3 d, float lo, float hi);

EmitterHit closest_emitter(float3 o, float3 d, float lo, float hi);

AreaSample sample_capsule(Emitter e, float u, float v);

float3 local_irradiance(float3 position, float3 n);

uint map_lamp_hash(uint v);

float3 map_quad_edge(float3 a, float3 b);

float map_quad_factor(float3 d, float3 ex, float3 ey, float3 n);

float map_lamp_open(Emitter e, float3 position, float3 n);
float3 map_lamp_target(Emitter e, float3 position, float3 n, float u);

float3 map_lamp_irradiance(float3 position, float3 n);

float rt_tc_stretch_wave(uint kind, float phase);

int rt_alpha_repeat_coord(int value, int size);

float4 rt_rgba_texel(RtAlphaTexture djk_texture, int x, int y);

float4 rt_sample_rgba(uint texture_index, float2 uv);

float rt_sample_alpha(uint texture_index, float2 uv);
#include "djk_shared/materials__rt_alpha_generated_uv_61f7baeb84b4.slang"

bool rt_alpha_candidate_blocks(RayIntersection candidate);

uint2 bake_work_range(uint k);

uint bake_work_index(uint w);

float3x3 rnm_frame(float3 n);

float3 secondary_irradiance(float3 position, float3 n);

uint bake_hash(uint v);

bool bake_hit_backface(RayIntersection hit, float3 dir);

float3 bake_cast(float3 origin, float3 dir, uint seed);

void bake_trace_receiver(uint i);

float3 bake_irradiance(uint i, uint layer);

bool bake_valid(uint i);

uint bake_adjacent(uint i, int2 d);

uint bake_reach(uint i, int2 offset, bool through_invalid);

float bake_variance(uint i);

float bake_trust(uint i);

BakeLayers bake_resolved(uint i);

void bake_store(uint page, uint2 xy, BakeLayers layers);

void bake_resolve_receiver(uint i);

void bake_fill_border(uint i);

float4 direct_at(uint tri, float2 uv);

float3 bake_direct_reflected(float3 position, float3 n, float3 albedo);

uint transport_hit_node(RayIntersection hit);

uint transport_lookup_node(RayIntersection hit, uint seed);

uint transport_node_at(RayIntersection hit, float2 offset);

float3 transport_position(uint node);

TransportPoint transport_point(uint node, uint k);

float3 transport_normal(uint node);

TransportMaterial transport_albedo_emission(RayIntersection hit, float3 dir);

uint transport_sky_bin(float3 d);

float3 transport_sky_direction(uint bin);


RayIntersection closest(float3 origin, float3 direction, float t_min, float t_max) {
RayQuery<RAY_FLAG_NONE> query;
    
    
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = direction; djk_ray.TMin = t_min; djk_ray.TMax = t_max; query.TraceRayInline(rt_shadow_scene, 0x200u, trace_cull_mask, djk_ray); };
    while (true) {
        if ((!query.Proceed())) { break; }
        RayIntersection candidate = (RayIntersection)0;
if ((query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { candidate.kind = 1u; candidate.instance_custom_data = query.CandidateInstanceID(); candidate.geometry_index = query.CandidateGeometryIndex(); candidate.primitive_index = query.CandidatePrimitiveIndex(); candidate.barycentrics = query.CandidateTriangleBarycentrics(); candidate.object_to_world = query.CandidateObjectToWorld4x3(); candidate.t = query.CandidateTriangleRayT(); }
        if ((candidate.kind == 1u && rt_alpha_candidate_blocks(candidate))) {
            query.CommitNonOpaqueTriangleHit();
        }
    }
    RayIntersection djk_hit = (RayIntersection)0;
if ((query.CommittedStatus() != COMMITTED_NOTHING)) { djk_hit.kind = uint(query.CommittedStatus()); djk_hit.instance_custom_data = query.CommittedInstanceID(); djk_hit.geometry_index = query.CommittedGeometryIndex(); djk_hit.primitive_index = query.CommittedPrimitiveIndex(); djk_hit.barycentrics = query.CommittedTriangleBarycentrics(); djk_hit.object_to_world = query.CommittedObjectToWorld4x3(); djk_hit.t = query.CommittedRayT(); }
return djk_hit;
}


float3 v3(uint base) {
return float3(asfloat(vertices[base]),asfloat(vertices[base+1u]),asfloat(vertices[base+2u]));
}


float2 v2(uint base) {
return float2(asfloat(vertices[base]),asfloat(vertices[base+1u]));
}


float3 texture_pixel(uint desc, int2 xy) {
let size = int2(int(scene[desc+1u]),int(scene[desc+2u]));
    let flags = scene[desc+3u];
    var p = clamp(xy,int2(0),size-1);
    if (((flags&1u)==0u)) {
        p = ((xy%size)+size)%size;
    }
    let packed = scene[scene[5u]+scene[desc]+(uint(p.x)+uint(p.y)*uint(size.x))];
    let c = float3(float(packed&255u), float((packed>>8u)&255u),float((packed>>16u)&255u))/255.0;
    
    if (((flags&2u)!=0u)) {
        return djk_select(c/12.92,pow((c+0.055)/1.055,float3(2.4)),c>float3(0.04045));
    }
    return c;
}


float3 sample_material(uint index, float2 uv) {
let d = scene[4u]+index*4u;
    let size = float2(float(scene[d+1u]),float(scene[d+2u]));
    let p = djk_select(frac(uv),clamp(uv,float2(0),float2(1)),(scene[d+3u]&1u)!=0u)*size-0.5;
    let q = int2(floor(p)); let f = frac(p);
    return lerp(lerp(texture_pixel(d,q),texture_pixel(d,q+int2(1,0)),f.x),
        lerp(texture_pixel(d,q+int2(0,1)),texture_pixel(d,q+int2(1,1)),f.x),f.y);
}


float3 sun_or_moon(float3 position, float3 n, float4 source, float3 irradiance) {
let d2 = dot(source.xyz,source.xyz);
    if ((d2<1e-12 || source.w<=0.0)) { return float3(0.0); }
    let d = source.xyz*rsqrt(d2);
    let cosine = max(dot(n,d),0.0);
    if ((cosine<=0.0 || all(irradiance<=float3(0)))) { return float3(0); }
    let h = closest(position+n*camera.settings.x,d,0.0,source.w);
    if ((h.kind!=0u)) { return float3(0); }
    return max(irradiance,float3(0))*cosine;
}


float3 history_irradiance(float3 position) {
if ((camera.history_camera.w<=0.0)) { return float3(0); }
    let clip = mul(float4(position,1.0), camera.history_vp);
    if ((clip.w<=1e-6)) { return float3(0); }
    let ndc = clip.xy/clip.w;
    if ((any(abs(ndc)>=float2(1.0)))) { return float3(0); }
    let size = int2(textureDimensions(history_light).xy);
    let pixel = clamp(int2(float2(ndc.x*0.5+0.5,0.5-0.5*ndc.y)*float2(size)),int2(0),size-1);
    let receiver = textureLoad(history_receiver,int3(pixel,0),0);
    let relative = position-camera.history_camera.xyz;
    
    if ((receiver.w<=0.0 || distance(receiver.xyz,relative)>max(1.0,0.01*length(relative)))) { return float3(0); }
    let light = textureLoad(history_light,int3(pixel,0),0);
    return djk_select(float3(0),max(light.rgb,float3(0)),light.w>0.0);
}


float3 reflected(float3 position, float3 n, float3 albedo) {
let flags = camera.counts.w;
    var incoming = float3(0);
    if (((flags&SUN_BOUNCE)!=0u)) { incoming += sun_or_moon(position,n,camera.sun_direction,camera.sun_irradiance.xyz); }
    if (((flags&MOON_BOUNCE)!=0u)) { incoming += sun_or_moon(position,n,camera.moon_direction,camera.moon_irradiance.xyz); }
    if (((flags&LOCAL_BOUNCE)!=0u)) { incoming += local_irradiance(position,n); }
    if (((flags&MAP_LAMPS)!=0u)) { incoming += map_lamp_irradiance(position,n); }
    if ((!bake_explicit_path && (flags&SKY_BOUNCE)!=0u)) { incoming += sky_irradiance(position,n); }
    if ((!bake_explicit_path && (flags&FEEDBACK)!=0u)) { incoming += history_irradiance(position); }
    if ((!bake_explicit_path && (flags&CACHE_SECONDARY)!=0u)) { incoming += secondary_irradiance(position,n); }
    return clamp(albedo,float3(0),float3(1))*incoming/PI;
}


float3 rigid_texel(uint desc, int2 xy) {
let size = int2(int(rigid[desc]),int(rigid[desc+1u]));
    let flags = rigid[desc+2u];
    var p = clamp(xy,int2(0),size-1);
    if (((flags&1u)==0u)) { p = ((xy%size)+size)%size; }
    let packed = rigid[desc+4u+uint(p.x)+uint(p.y)*uint(size.x)];
    let c = float3(float(packed&255u),float((packed>>8u)&255u),float((packed>>16u)&255u))/255.0;
    if (((flags&2u)!=0u)) { return djk_select(c/12.92,pow((c+0.055)/1.055,float3(2.4)),c>float3(0.04045)); }
    return c;
}


float3 rigid_sample(uint desc, float2 uv) {
let size=float2(float(rigid[desc]),float(rigid[desc+1u]));
    let p=djk_select(frac(uv),clamp(uv,float2(0),float2(1)),(rigid[desc+2u]&1u)!=0u)*size-0.5;
    let q=int2(floor(p)); let f=frac(p);
    return lerp(lerp(rigid_texel(desc,q),rigid_texel(desc,q+int2(1,0)),f.x),
        lerp(rigid_texel(desc,q+int2(0,1)),rigid_texel(desc,q+int2(1,1)),f.x),f.y);
}


float3 rigid_normal(uint i) {
return float3(asfloat(rigid[i]),asfloat(rigid[i+1u]),asfloat(rigid[i+2u]));
}


float2 rigid_uv(uint i) {
return float2(asfloat(rigid[i+3u]),asfloat(rigid[i+4u]));
}


float3 shade_rigid(RayIntersection hit, float3 ray_origin, float3 ray_direction) {
let id=hit.instance_custom_data-RIGID_ID_BASE;
    if ((id>=rigid[0u] || hit.geometry_index!=0u)) { return float3(0); }
    if (((camera.counts.w&SECONDARY)==0u)) { return float3(0); }
    let record=4u+id*4u;
    if ((hit.primitive_index>=rigid[record+2u])) { return float3(0); }
    let data=rigid[1u]; let v=data+rigid[record];
    let tri=data+rigid[record+1u]+hit.primitive_index*3u;
    let a=v+rigid[tri]*5u; let b=v+rigid[tri+1u]*5u; let c=v+rigid[tri+2u]*5u;
    let bary=float3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let object_n=rigid_normal(a)*bary.x+rigid_normal(b)*bary.y+rigid_normal(c)*bary.z;
    let world_n=mul(float4(object_n,0), hit.object_to_world);
    let n=world_n*rsqrt(max(dot(world_n,world_n),1e-12));
    if ((dot(n,-ray_direction)<=0.0)) { return float3(0); }
    let uv=rigid_uv(a)*bary.x+rigid_uv(b)*bary.y+rigid_uv(c)*bary.z;
    let albedo=rigid_sample(data+rigid[record+3u],uv);
    return reflected(ray_origin+hit.t*ray_direction,n,albedo);
}


float3 shade(RayIntersection hit, float3 ray_origin, float3 ray_direction) {
hit_triangle = NONE;
    if ((hit.instance_custom_data>=RIGID_ID_BASE && hit.instance_custom_data<STATIC_OPAQUE_ID)) {
        return shade_rigid(hit,ray_origin,ray_direction);
    }
    
    
    if ((hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0u])) { return float3(0); }
    let g = scene[1u]+hit.geometry_index*2u;
    if ((hit.primitive_index>=scene[g+1u])) { return float3(0); }
    let t = scene[2u]+(scene[g]+hit.primitive_index)*4u;
    let material = scene[t+3u];
    if ((material==NONE || material>=scene[6u])) { return float3(0); }
    let a = scene[t]*15u; let b = scene[t+1u]*15u; let c = scene[t+2u]*15u;
    let bary = float3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let pa = v3(a); let pb = v3(b); let pc = v3(c);
    let position = pa*bary.x+pb*bary.y+pc*bary.z;
    let uv = v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    if (((camera.counts.w&CACHE_SECONDARY)!=0u)) {
        hit_triangle = scene[g]+hit.primitive_index;
        let la = v2(a+5u); let lb = v2(b+5u); let lc = v2(c+5u);
        hit_lightmap_uv = la*bary.x+lb*bary.y+lc*bary.z;
        hit_lightmap_lo = min(la,min(lb,lc));
        hit_lightmap_hi = max(la,max(lb,lc));
    }
    let gn = cross(pb-pa,pc-pa);
    let ng = gn*rsqrt(max(dot(gn,gn),1e-12));
    let normal = v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    let n = normal*rsqrt(max(dot(normal,normal),1e-12));
    
    if ((dot(n,-ray_direction)<=0.0 || dot(ng,ng)<0.5)) { return float3(0); }
    let m = scene[3u]+material*8u;
    let flags = camera.counts.w;
    var outgoing = float3(0);
    if (((flags&EMISSION)!=0u)) {
        if ((scene[m+1u]!=NONE)) { outgoing = sample_material(scene[m+1u],uv); }
        
        
        outgoing += float3(asfloat(scene[m+5u]),asfloat(scene[m+6u]),asfloat(scene[m+7u]));
    }
    if (((flags&SECONDARY)!=0u)) {
        var albedo = float3(1);
        if ((scene[m]!=NONE)) { albedo = sample_material(scene[m],uv); }
        albedo *= float3(asfloat(scene[m+2u]),asfloat(scene[m+3u]),asfloat(scene[m+4u]));
        if ((bake_explicit_path)) {
            path_hit_valid = true;
            path_position = position;
            path_normal = n;
            path_geometric_normal = djk_select(-ng, ng, dot(ng,n) >= 0.0);
            path_albedo = clamp(albedo,float3(0.0),float3(1.0));
        }
        outgoing += bake_direct_reflected(position,n,albedo);
    }
    return outgoing;
}


float3 sky_radiance(float3 d) {
let uv = float2(atan2(d.z,d.x)/(2.0*PI)+0.5,acos(clamp(d.y,-1.0,1.0))/PI);
    let size = int2(textureDimensions(sky,0));
    let p = uv*float2(size)-0.5;
    let q = int2(floor(p)); let f = frac(p);
    let x0 = ((q.x%size.x)+size.x)%size.x; let x1 = (x0+1)%size.x;
    let y0 = clamp(q.y,0,size.y-1); let y1 = clamp(q.y+1,0,size.y-1);
    return lerp(lerp(textureLoad(sky,int2(x0,y0),0).rgb,textureLoad(sky,int2(x1,y0),0).rgb,f.x),
        lerp(textureLoad(sky,int2(x0,y1),0).rgb,textureLoad(sky,int2(x1,y1),0).rgb,f.x),f.y)*camera.settings.y;
}


float3 sky_irradiance(float3 position, float3 n) {
let ref_axis=djk_select(float3(0,0,1),float3(1,0,0),abs(n.z)>0.99);
    let tx=normalize(cross(ref_axis,n)); let ty=cross(n,tx);
    let origin=position+n*camera.settings.x;
    let count=camera.emitter_counts.z;
    var sum=float3(0);
    for (var j=0u; j<count; j++) {
        let u=(float(j)+0.5)/float(count);
        let v=min(float(reversebits(j))*2.3283064365386963e-10,0.99999994);
        let phi=2.0*PI*v;
        let d=sqrt(u)*(cos(phi)*tx+sin(phi)*ty)+sqrt(1.0-u)*n;
        if ((closest(origin,d,0.0,camera.settings.z).kind==0u)) {
            sum+=sky_radiance(d);
        }
    }
    return sum*(PI/float(count));
}


float sphere_cap_hit(float3 o, float3 d, float3 c, float r, float3 axis, float sign_axis, float lo, float hi) {
let q = o-c;
    let b = dot(q,d);
    let h = b*b-dot(q,q)+r*r;
    if ((h<0.0)) { return hi; }
    let s = sqrt(h);
    var best = hi;
    for (var j=0u; j<2u; j++) {
        let t = -b+djk_select(-s,s,j==1u);
        if ((t>=lo && t<best && sign_axis*dot(q+d*t,axis)>=0.0)) { best=t; }
    }
    return best;
}


float capsule_hit(Emitter e, float3 o, float3 d, float lo, float hi) {
let a=e.start_radius.xyz; let b=e.end_pad.xyz; let r=e.start_radius.w;
    let delta=b-a; let len=length(delta);
    if ((len<1e-5)) { return sphere_cap_hit(o,d,a,r,float3(0),0.0,lo,hi); }
    let axis=delta/len;
    let q=o-a; let qz=dot(q,axis); let dz=dot(d,axis);
    let dp=d-axis*dz; let qp=q-axis*qz;
    let aa=dot(dp,dp); let bb=dot(dp,qp); let cc=dot(qp,qp)-r*r;
    var best=hi;
    let h=bb*bb-aa*cc;
    if ((aa>1e-10 && h>=0.0)) {
        let s=sqrt(h);
        for (var j=0u; j<2u; j++) {
            let t=(-bb+djk_select(-s,s,j==1u))/aa;
            let z=qz+t*dz;
            if ((t>=lo && t<best && z>=0.0 && z<=len)) { best=t; }
        }
    }
    best=sphere_cap_hit(o,d,a,r,axis,-1.0,lo,best);
    return sphere_cap_hit(o,d,b,r,axis,1.0,lo,best);
}


EmitterHit closest_emitter(float3 o, float3 d, float lo, float hi) {
var best=djk_make_EmitterHit(hi,NONE);
    for (var i=0u; i<camera.emitter_counts.x; i++) {
        let t=capsule_hit(emitters[i],o,d,lo,best.distance);
        if ((t<best.distance)) { best=djk_make_EmitterHit(t,i); }
    }
    return best;
}


AreaSample sample_capsule(Emitter e, float u, float v) {
let a=e.start_radius.xyz; let b=e.end_pad.xyz; let r=e.start_radius.w;
    let len=length(b-a);
    var axis=float3(0,0,1);
    if ((len>1e-5)) { axis=(b-a)/len; }
    let ref_axis=djk_select(float3(0,0,1),float3(1,0,0),abs(axis.z)>0.99);
    let tx=normalize(cross(ref_axis,axis)); let ty=cross(axis,tx);
    let phi=2.0*PI*v; let radial=cos(phi)*tx+sin(phi)*ty;
    let span=len+2.0*r; let q=u*span;
    let area=2.0*PI*r*span;
    if ((q<len)) { return djk_make_AreaSample(a+axis*q+radial*r,radial,area); }
    let z=clamp((q-len)/r-1.0,-1.0,1.0);
    let n=radial*sqrt(max(1.0-z*z,0.0))+axis*z;
    let center=djk_select(a,b,z>=0.0);
    return djk_make_AreaSample(center+n*r,n,area);
}


float3 local_irradiance(float3 position, float3 n) {
let origin=position+n*camera.settings.x;
    let count=camera.emitter_counts.y;
    var sum=float3(0);
    for (var i=0u; i<camera.emitter_counts.x; i++) {
        let e=emitters[i];
        for (var j=0u; j<count; j++) {
            let u=(float(j)+0.5)/float(count);
            
            let v=min(float(reversebits(j))*2.3283064365386963e-10,0.99999994);
            let s=sample_capsule(e,u,v);
            let delta=s.position-origin; let d2=dot(delta,delta);
            if ((d2<=1e-8)) { continue; }
            let dist=sqrt(d2); let d=delta/dist;
            let cr=max(dot(n,d),0.0); let ce=max(dot(s.normal,-d),0.0);
            if ((cr<=0.0 || ce<=0.0)) { continue; }
            
            
            let end=dist-max(1e-4,dist*1e-5);
            if ((end<=0.0 || closest(origin,d,0.0,end).kind!=0u)) { continue; }
            if ((closest_emitter(origin,d,0.0,end).index!=NONE)) { continue; }
            sum+=e.radiance.rgb*(cr*ce*s.area/(d2*float(count)));
        }
    }
    return sum;
}


uint map_lamp_hash(uint v) {
var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}


float3 map_quad_edge(float3 a, float3 b) {
let aa = a * rsqrt(max(dot(a,a),1e-20));
    let bb = b * rsqrt(max(dot(b,b),1e-20));
    let x = clamp(dot(aa,bb),-1.0,1.0); let y = abs(x);
    let v = (0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
    let k = djk_select(0.5*rsqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);
    return cross(aa,bb)*k;
}


float map_quad_factor(float3 d, float3 ex, float3 ey, float3 n) {
float3 corners[4] = {d-ex-ey,d+ex-ey,d+ex+ey,d-ex+ey};
    float3 clipped[8] = {};
    var count = 0u;
    for (var j=0u; j<4u; j++) {
        let a=corners[j]; let b=corners[(j+1u)%4u];
        let da=dot(a,n); let db=dot(b,n);
        if ((da>0.0)) { clipped[count]=a; count+=1u; }
        if (((da>0.0)!=(db>0.0))) { clipped[count]=a+(b-a)*(da/(da-db)); count+=1u; }
    }
    if ((count<3u)) { return 0.0; }
    var sum=float3(0.0);
    for (var j=0u; j<count; j++) { sum+=map_quad_edge(clipped[j],clipped[(j+1u)%count]); }
    return abs(dot(sum,n));
}


float map_lamp_open(Emitter e, float3 position, float3 n) {
    let delta=e.start_radius.xyz-position; let dist=length(delta);
    if (dist>=e.start_radius.w || dist<=0.0001) { return 0.0; }
    if (e.quad.w>0.0) {
        let ln=normalize(e.end_pad.xyz);
        let center=e.start_radius.xyz-ln*8.0;
        if (e.end_pad.w<1.5 && dot(position-center,ln)<=0.0) { return 0.0; }
        let ex=e.quad.xyz;
        let x=dist/e.start_radius.w; let x2=x*x; let x4=x2*x2;
        return map_quad_factor(center-position,ex,cross(ln,ex/length(ex))*e.quad.w,n)*clamp(1.0-x4*x4,0.0,1.0);
    }
    let dir=delta/dist;
    var facing=1.0;
    if (e.end_pad.w>0.5) {
        let c=dot(e.end_pad.xyz,-dir);
        facing=max(c,0.0);
        if (e.end_pad.w>1.5) { facing=abs(c); }
    }


    let atten=1.0-dist/e.start_radius.w;
    var falloff=atten*atten;
    if (e.radiance.w>=0.0) { falloff=1.0/max(256.0,dist*dist+e.radiance.w*e.radiance.w); }
    return falloff*max(dot(n,dir),0.0)*facing;
}



float3 map_lamp_target(Emitter e, float3 position, float3 n, float u) {
    if (e.quad.w<=0.0) { return e.start_radius.xyz; }
    let ln=normalize(e.end_pad.xyz);
    let center=e.start_radius.xyz-ln*8.0;
    let ex=e.quad.xyz; let hx=length(ex); let hy=e.quad.w;
    let ey=cross(ln,ex/hx)*hy;
    var nx=4u; var ny=4u;
    if (hx>=8.0*hy) { nx=16u; ny=1u; }
    else if (hx>=2.0*hy) { nx=8u; ny=2u; }
    else if (hy>=8.0*hx) { nx=1u; ny=16u; }
    else if (hy>=2.0*hx) { nx=2u; ny=8u; }
    let sx=ex/float(nx); let sy=ey/float(ny);
    let corner=center-sx*(float(nx)-1.0)-sy*(float(ny)-1.0);
    float parts[16] = {};
    var total=0.0;
    for (var k=0u; k<16u; k++) {
        let c=corner+sx*(2.0*float(k%nx))+sy*(2.0*float(k/nx));
        parts[k]=map_quad_factor(c-position,sx,sy,n);
        total+=parts[k];
    }
    var left=u*total;
    var part=0u;
    for (var k=0u; k<16u; k++) {
        if (parts[k]<=0.0) { continue; }
        part=k;
        left-=parts[k];
        if (left<0.0) { break; }
    }
    let side=dot(position-center,ln);
    return corner+sx*(2.0*float(part%nx))+sy*(2.0*float(part/nx))+ln*djk_select(-0.1,0.1,side>=0.0);
}



float3 map_lamp_irradiance(float3 position, float3 n) {
    let origin = position + n * camera.settings.x;






    uint chosen[4] = {};
    float open[4] = {};
    uint picked[4] = {};
    var total_weight = 0.0;
    var count = 0u;
    let tree_end = camera.emitter_counts.w;
    var cursor = djk_select(0u,camera.emitter_counts.x,tree_end!=0u);
    let end = djk_select(camera.emitter_counts.x,tree_end,tree_end!=0u);
    for (; cursor<end;) {
        var i = cursor;
        if (tree_end!=0u) {
            let node=emitters[cursor];
            let skip=asuint(node.end_pad.w);
            if (any(position<node.start_radius.xyz) || any(position>node.end_pad.xyz)) {cursor=skip;continue;}
            i=asuint(node.start_radius.w);
            cursor+=1u;
            if (i==NONE) {continue;}
        } else {cursor+=1u;}
        let e=emitters[i];
        let light=map_lamp_open(e,position,n);
        let weight=max(max(e.radiance.r,e.radiance.g),e.radiance.b)*light;
        if (!(weight>0.0)) {continue;}
        if (count<4u) {chosen[count]=i;open[count]=light;}
        count+=1u;
        total_weight+=weight;
        for (var j=0u;j<4u;j++) {
            let rnd = float(map_lamp_hash(map_lamp_seed ^ (count*0x85ebca6bu) ^ ((j+1u)*0xc2b2ae35u)) >> 8u)*(1.0/16777216.0);
            if (count==1u || rnd < weight/total_weight) {picked[j]=i;}
        }
    }
    var sum = float3(0.0);
    for (var j=0u;j<min(count,4u);j++) {
        var i=chosen[j];
        var light=open[j];
        if (count>4u) {i=picked[j];}
        let e=emitters[i];
        let u=float(map_lamp_hash(map_lamp_seed ^ (i*0x9e3779b9u) ^ ((j+1u)*0x27d4eb2fu)) >> 8u)*(1.0/16777216.0);
        let delta=map_lamp_target(e,position,n,u)-origin;
        let len=length(delta);
        if (len>0.1 && closest(origin,delta/len,0.0,len-0.1).kind!=0u) { continue; }
        if (count>4u) {light=total_weight/(4.0*max(max(e.radiance.r,e.radiance.g),e.radiance.b));}
        sum+=e.radiance.rgb*light;
    }
    return sum;
}
#include "djk_shared/water__rt_tc_stretch_wave_0fad81215cf6.slang"


uint2 bake_work_range(uint k) {
let v = bake_work.ranges[k / 2u];
    return djk_select(v.xy, v.zw, (k & 1u) != 0u);
}


uint bake_work_index(uint w) {
var lo = 0u;
    var hi = bake.counts.y;
    for (var step = 0u; step < 12u; step++) {
        if ((lo >= hi)) { break; }
        let mid = (lo + hi) / 2u;
        if ((bake_work_range(mid).y <= w)) { lo = mid + 1u; } else { hi = mid; }
    }
    let begin = djk_select(0u, bake_work_range(max(lo, 1u) - 1u).y, lo > 0u);
    return bake_work_range(lo).x + (w - begin);
}


float3x3 rnm_frame(float3 n) {
let reference = djk_select(float3(0.0, 0.0, 1.0), float3(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return float3x3(t, cross(n, t), n);
}


float3 secondary_irradiance(float3 position, float3 n) {
return float3(0.0);
}


uint bake_hash(uint v) {
var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}


bool bake_hit_backface(RayIntersection hit, float3 dir) {
if ((hit.instance_custom_data != STATIC_OPAQUE_ID || hit.geometry_index >= scene[0u])) { return false; }
    let g = scene[1u] + hit.geometry_index * 2u;
    if ((hit.primitive_index >= scene[g + 1u])) { return false; }
    let t = scene[2u] + (scene[g] + hit.primitive_index) * 4u;
    let bary = float3(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let n = v3(scene[t] * 15u + 7u) * bary.x + v3(scene[t + 1u] * 15u + 7u) * bary.y + v3(scene[t + 2u] * 15u + 7u) * bary.z;
    return dot(n, dir) > 0.0;
}


float3 bake_cast(float3 origin, float3 dir, uint seed) {
bake_backface = false;
    bake_explicit_path = true;
    var o = origin;
    var d = dir;
    var throughput = float3(1.0);
    var result = float3(0.0);
    var rng = seed;
    let depth = uint(clamp(camera.settings.w, 1.0, 16.0));
    for (var bounce = 0u; bounce <= depth; bounce++) {
        let hit = closest(o,d,0.0,bake.settings.y);
        if ((hit.kind == 0u)) {
            
            
            if ((bounce > 0u && (camera.counts.w & SKY) != 0u)) {
                result += throughput * sky_radiance(d);
            }
            break;
        }
        if ((bounce == depth)) { break; }
        if ((bounce == 0u)) { bake_backface = bake_hit_backface(hit,d); }
        path_hit_valid = false;
        map_lamp_seed = bake_hash(rng ^ (bounce*0x9e3779b9u) ^ 0x51ed270bu);
        var local = shade(hit,o,d);
        if ((bounce==0u && bake.packed.w!=0u && path_hit_valid && (camera.counts.w & LOCAL_BOUNCE)==0u)) {
            
            
            
            let node=transport_hit_node(hit);
            if ((node!=NONE && transport_solution[node].w>0.0)) {
                let split=transport_solution[4u*transport_meta[0].y+node];
                local=min(local,path_albedo*split.w)+path_albedo*split.rgb;
            }
        }
        result += throughput * local;
        if ((!path_hit_valid)) { break; }
        
        
        
        if ((bounce==0u && bake.packed.w!=0u)) {
            let node=transport_lookup_node(hit,rng);
            let nodes=transport_meta[0].y;
            
            if ((node!=NONE && transport_solution[node].w>0.0)) {
                let indirect=max(transport_solution[bake.packed.w*nodes+node].rgb-transport_solution[node].rgb,float3(0.0));
                return result+path_albedo*indirect;
            }
        }
        throughput *= path_albedo;
        if ((all(throughput <= float3(0.0)))) { break; }
        rng = bake_hash(rng);
        let u = float(rng >> 8u) * (1.0 / 16777216.0);
        rng = bake_hash(rng);
        let v = float(rng >> 8u) * (1.0 / 16777216.0);
        let n = path_normal;
        let ref_axis = djk_select(float3(0,0,1),float3(1,0,0),abs(n.z)>0.9);
        let tx = normalize(cross(ref_axis,n));
        let ty = cross(n,tx);
        let phi = 2.0*PI*v;
        d = sqrt(u)*(cos(phi)*tx+sin(phi)*ty)+sqrt(1.0-u)*n;
        if ((dot(d,path_geometric_normal)<=0.0)) { break; }
        o = path_position + path_geometric_normal * bake.settings.x;
    }
    return result;
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_trace_packed(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.counts.z)) { return; }
    bake_trace_receiver(bake_work_index(w));
}


void bake_trace_receiver(uint i) {
let texel = bake_texels[i];
    let n = normalize(texel.normal.xyz);
    let frame = rnm_frame(n);
    let basis = float3x3(mul(RNM_BASIS[0], frame), mul(RNM_BASIS[1], frame), mul(RNM_BASIS[2], frame));
    let origin = texel.position.xyz + n * bake.settings.x;
    
    trace_cull_mask = 0x01u;
    var flat_sum = bake_accum[i * 4u];
    var sum1 = bake_accum[i * 4u + 1u];
    var sum2 = bake_accum[i * 4u + 2u];
    var sum3 = bake_accum[i * 4u + 3u];
    
    
    let xy = asuint(texel.normal.w);
    let pixel = (asuint(texel.position.w) & 255u) * bake.page.x * bake.page.y
        + (xy >> 16u) * bake.page.x + (xy & 65535u);
    let offset = float2(float(bake_hash(pixel * 2u + 1u)), float(bake_hash(pixel * 2u + 2u))) * (1.0 / 4294967296.0);
    let first = uint(flat_sum.w);
    for (var r = 0u; r < bake.counts.w; r++) {
        let k = float(first + r + 1u);
        let u = frac(offset + k * float2(0.7548776662466927, 0.5698402909980532));
        
        
        let z = djk_select(2.0*u.x,sqrt(max(2.0*u.x-1.0,0.0)),u.x>=0.5);
        let s = sqrt(max(1.0 - z * z, 0.0));
        let phi = 6.283185307179586 * u.y;
        let dir = mul(float3(s * cos(phi), s * sin(phi), z), frame);
        let l = bake_cast(origin, dir, bake_hash(pixel ^ ((first+r+1u)*0x9e3779b9u))) / (0.5+z);
        flat_sum += float4(l*z, 1.0);
        sum1 += float4(l*max(dot(dir,basis[0]),0.0), djk_select(0.0, 1.0, bake_backface));
        sum2 += float4(l*max(dot(dir,basis[1]),0.0), dot(l,l)*z*z);
        sum3 = float4(sum3.rgb + l*max(dot(dir,basis[2]),0.0), max(sum3.w, dot(l,float3(1.0))*z));
    }
    bake_accum[i * 4u] = flat_sum;
    bake_accum[i * 4u + 1u] = sum1;
    bake_accum[i * 4u + 2u] = sum2;
    bake_accum[i * 4u + 3u] = sum3;
}


float3 bake_irradiance(uint i, uint layer) {
let count = bake_accum[i * 4u].w;
    if ((count <= 0.0)) { return float3(0.0); }
    return bake_accum[i * 4u + layer].rgb * (6.283185307179586 / count);
}


bool bake_valid(uint i) {
let count = bake_accum[i * 4u].w;
    return count > 0.0 && bake_accum[i * 4u + 1u].w <= 0.1 * count;
}


uint bake_adjacent(uint i, int2 d) {
if ((all(d == int2(0)))) { return i; }
    let at = asuint(bake_texels[i].position.w);
    if ((((at >> 8u) & (1u << uint((d.y + 1) * 3 + d.x + 1))) == 0u)) { return NONE; }
    let packed = asuint(bake_texels[i].normal.w);
    let p = int2(int(packed & 0xffffu), int(packed >> 16u)) + d;
    if ((any(p < int2(0)) || any(p >= int2(bake.page.xy)))) { return NONE; }
    let j = bake_texel_index[((at & 0xffu) * bake.page.y + uint(p.y)) * bake.page.x + uint(p.x)];
    
    if ((j == NONE || asuint(bake_texels[j].normal.w) != (uint(p.x) | (uint(p.y) << 16u)))) { return NONE; }
    return j;
}


uint bake_reach(uint i, int2 offset, bool through_invalid) {
let steps = max(abs(offset.x), abs(offset.y));
    var at = i;
    var done = int2(0);
    for (var s = 1; s <= steps; s++) {
        let next = int2(round(float2(offset) * (float(s) / float(steps))));
        at = bake_adjacent(at, next - done);
        if ((at == NONE)) { return NONE; }
        if ((!through_invalid && !bake_valid(at))) { return NONE; }
        done = next;
    }
    return at;
}


float bake_variance(uint i) {
let count = bake_accum[i * 4u].w;
    if ((count <= 1.0)) { return 0.0; }
    let mean = bake_accum[i * 4u].rgb / count;
    return max(bake_accum[i * 4u + 2u].w / count - dot(mean, mean), 0.0) * (39.47841760435743 / count);
}


float bake_trust(uint i) {
let peak = bake_accum[i * 4u + 3u].w;
    let total = dot(bake_accum[i * 4u].rgb, float3(1.0));
    let trust = clamp(0.1 * total / max(peak, 1e-20), 1e-3, 1.0);
    return trust;
}


BakeLayers bake_resolved(uint i) {
BakeLayers djk_out = (BakeLayers)0;
    let valid = bake_valid(i);
    let normal = bake_texels[i].normal.xyz;
    let centre = bake_irradiance(i, 0u);
    var variance = 0.0;
    if ((valid)) {
        var weight = 0.0;
        for (var dy = -1; dy <= 1; dy++) { for (var dx = -1; dx <= 1; dx++) {
            let j = bake_adjacent(i, int2(dx, dy));
            if ((j == NONE || !bake_valid(j))) { continue; }
            let w = float((2 - abs(dx)) * (2 - abs(dy)));
            variance += w * bake_variance(j);
            weight += w;
        }}
        variance /= weight;
    }
    var sum = 0.0;
    for (var dy = -BAKE_FILTER_RADIUS; dy <= BAKE_FILTER_RADIUS; dy++) {
        for (var dx = -BAKE_FILTER_RADIUS; dx <= BAKE_FILTER_RADIUS; dx++) {
            let j = bake_reach(i, int2(dx, dy), !valid);
            if ((j == NONE || !bake_valid(j))) { continue; }
            
            let facing = max(dot(normal, bake_texels[j].normal.xyz), 0.0);
            var w = exp(-float(dx * dx + dy * dy) / 4.5) * pow(facing, 16.0) * bake_trust(j);
            if ((valid)) {
                let delta = bake_irradiance(j, 0u) - centre;
                w *= exp(-dot(delta, delta) / (8.0 * (variance + bake_variance(j)) + 1e-12));
            }
            for (var k = 0u; k < 4u; k++) { djk_out.l[k] += w * bake_irradiance(j, k); }
            sum += w;
        }
    }
    if ((sum > 0.0)) {
        for (var k = 0u; k < 4u; k++) { djk_out.l[k] /= sum; }
    } else {
        for (var k = 0u; k < 4u; k++) { djk_out.l[k] = bake_irradiance(i, k); }
    }
    return djk_out;
}


void bake_store(uint page, uint2 xy, BakeLayers layers) {
for (var layer = 0u; layer < 4u; layer++) {
        let slot=page*4u+layer;
        let value=float4(min(layers.l[layer],float3(65504.0)),1.0);
        let tile=uint2(slot%bake.packed.x,slot/bake.packed.x)*bake.packed.yz;
        textureStore(bake_output,int2(tile+xy),0,value);
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_resolve(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.counts.z)) { return; }
    bake_resolve_receiver((bake.counts.y + w) % bake.counts.x);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_resolve_packed(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.counts.z)) { return; }
    bake_resolve_receiver(bake_work_index(w));
}


void bake_resolve_receiver(uint i) {
let texel = bake_texels[i];
    let layers = bake_resolved(i);
    let packed = asuint(texel.normal.w);
    bake_store(asuint(texel.position.w) & 0xffu, uint2(packed & 0xffffu, packed >> 16u), layers);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_fill_borders(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.borders.y)) { return; }
    bake_fill_border(bake.borders.x+w);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_fill_borders_packed(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.borders.y)) { return; }
    bake_fill_border(bake_work_index(w));
}


void bake_fill_border(uint i) {
let d = bake_dilate[i];
    bake_store(d.x, uint2(d.y & 0xffffu, d.y >> 16u), bake_resolved(d.z));
}


[shader("compute")]
[numthreads(64, 1, 1)]
void probe_trace(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let w = id.x + id.y * nwg.x * 64u;
    if ((w >= bake.counts.z)) { return; }
    let i = (bake.counts.y + w) % bake.counts.x;
    trace_cull_mask = 0x01u;
    let bx = asuint(bake.settings.z);
    let by = asuint(bake.settings.w);
    let bz = bake.counts.x / max(bx * by, 1u);
    let probe = probe_points[i];
    float4 sums[6] = {};
    for (var f = 0u; f < 6u; f++) { sums[f] = probe_accum[i * 6u + f]; }
    if ((probe.w > 0.5)) {
        let offset = float2(float(bake_hash(i * 2u + 1u)), float(bake_hash(i * 2u + 2u))) * (1.0 / 4294967296.0);
        for (var r = 0u; r < bake.counts.w; r++) {
            let k = float(bake.page.w * bake.counts.w + r + 1u);
            let u = frac(offset + k * float2(0.7548776662466927, 0.5698402909980532));
            
            let z = 1.0 - 2.0 * u.x;
            let s = sqrt(max(1.0 - z * z, 0.0));
            let phi = 6.283185307179586 * u.y;
            let dir = float3(s * cos(phi), s * sin(phi), z);
            let l = bake_cast(probe.xyz, dir, bake_hash(i ^ ((bake.page.w*bake.counts.w+r+1u)*0x9e3779b9u)));
            for (var a = 0u; a < 3u; a++) {
                let c = dir[a];
                let f = a * 2u + djk_select(0u, 1u, c < 0.0);
                sums[f] += float4(l * abs(c), abs(c));
            }
        }
    }
    let x = i % bx;
    let y = (i / bx) % by;
    let zc = i / max(bx * by, 1u);
    for (var a = 0u; a < 3u; a++) {
        for (var n = 0u; n < 2u; n++) {
            let f = a * 2u + n;
            probe_accum[i * 6u + f] = sums[f];
            
            
            let valid = sums[f].w > 0.0;
            let v = djk_select(float3(0.0), sums[f].rgb / sums[f].w, valid);
            textureStore(probe_output, int3(int(x), int(y + n * by), int(zc + a * bz)), float4(min(v, float3(65504.0)), djk_select(0.0, 1.0, valid)));
        }
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void bake_stats(uint3 id : SV_DispatchThreadID) {
let nwg = WorkgroupCount();
    let block=id.x+id.y*nwg.x*64u;
    if ((block>=djk_length_bake_statistics())) {return;}
    let start=block*256u;
    let end=min(start+256u,bake.counts.x);
    var rays=0u;var max_samples=0u;var min_samples=0xffffffffu;
    for (var i=start;i<end;i++) {
        let n=uint(bake_accum[4u*i].w);
        rays+=n;max_samples=max(max_samples,n);min_samples=min(min_samples,n);
    }
    bake_statistics[block]=uint4(rays,0u,min_samples,max_samples);
}


float4 direct_at(uint tri, float2 uv) {
let missing=float4(-1.0);
    if ((textureDimensions(baked_direct_input,0).y<=1u || tri==NONE || tri>=djk_length_bake_pages())) {return missing;}
    let layer=bake_pages[tri];
    if ((layer>=textureNumLayers(baked_direct_input))) {return missing;}
    let header=textureLoad(baked_direct_input,int2(0),int(layer),0);
    if ((header.w!=1.0 || header.z==0.0 || any(header.xy<float2(1.0)))) {return missing;}
    if ((any(uv<float2(0.0))||any(uv>=float2(1.0)))) {return missing;}
    let pixel=floor(uv*header.xy);
    
    
    let t=scene[2u]+tri*4u;
    let a=v2(scene[t]*15u+5u);let b=v2(scene[t+1u]*15u+5u);let c=v2(scene[t+2u]*15u+5u);
    let e=b-a;let f=c-a;let d=(pixel+0.5)/header.xy-a;
    let det=e.x*f.y-e.y*f.x;
    if ((abs(det)<1e-12)) {return missing;}
    let u=(d.x*f.y-d.y*f.x)/det;let v=(e.x*d.y-e.y*d.x)/det;
    if ((u<0.0||v<0.0||u+v>1.0)) {return missing;}
    return textureLoad(baked_direct_input,int2(pixel)+int2(0,1),int(layer),0);
}


float3 bake_direct_reflected(float3 position, float3 n, float3 albedo) {
if ((!bake_explicit_path)) {return reflected(position,n,albedo);}
    let cached=direct_at(hit_triangle,hit_lightmap_uv);
    var incoming=float3(0.0);
    let flags=camera.counts.w;
    if (((flags&SUN_BOUNCE)!=0u)) {if ((cached.w>=0.0)) {incoming+=cached.w*camera.sun_irradiance.xyz;}else{incoming+=sun_or_moon(position,n,camera.sun_direction,camera.sun_irradiance.xyz);}}
    if (((flags&MOON_BOUNCE)!=0u)) {if ((cached.w>=0.0)) {incoming+=cached.w*camera.moon_irradiance.xyz;}else{incoming+=sun_or_moon(position,n,camera.moon_direction,camera.moon_irradiance.xyz);}}
    if (((flags&MAP_LAMPS)!=0u)) {if ((all(cached.rgb>=float3(0.0)))) {incoming+=cached.rgb*PI;}else{incoming+=map_lamp_irradiance(position,n);}}
    if (((flags&LOCAL_BOUNCE)!=0u)) {incoming+=local_irradiance(position,n);}
    return clamp(albedo,float3(0.0),float3(1.0))*incoming/PI;
}


uint transport_hit_node(RayIntersection hit) {
return transport_node_at(hit,float2(0.0));
}


uint transport_lookup_node(RayIntersection hit, uint seed) {
let a=bake_hash(seed^0x3c6ef372u);let b=bake_hash(a);
    return transport_node_at(hit,float2(float(a>>8u),float(b>>8u))*(1.0/16777216.0)-0.5);
}


uint transport_node_at(RayIntersection hit, float2 offset) {
if ((hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0])) {return NONE;}
    let g=scene[1]+hit.geometry_index*2u;
    if ((hit.primitive_index>=scene[g+1u])) {return NONE;}
    let tri=scene[g]+hit.primitive_index;
    if ((tri>=transport_meta[0].x)) {return NONE;}
    let info=transport_meta[1u+tri];
    let n=info.y;
    if ((n==0u)) {return NONE;}
    var bary=clamp(hit.barycentrics+offset/float(n),float2(0.0),float2(1.0));
    bary/=max(bary.x+bary.y,1.0);
    let uv=bary*float(n);
    let i=min(uint(uv.x),n-1u);
    let j=min(uint(uv.y),n-1u-i);
    let upper=djk_select(0u,1u,i+j<n-1u && uv.x-float(i)+uv.y-float(j)>1.0);
    return info.x+i*(2u*n-i)+2u*j+upper;
}


float3 transport_position(uint node) {
return asfloat(transport_meta[1u+transport_meta[0].x+node*2u].xyz);
}


TransportPoint transport_point(uint node, uint k) {
let position=transport_position(node);
    let tri=transport_meta[1u+transport_meta[0].x+node*2u].w;
    let n=float(transport_meta[1u+tri].y);
    let t=scene[2u]+tri*4u;
    let a=v3(scene[t]*15u);let e=v3(scene[t+1u]*15u)-a;let f=v3(scene[t+2u]*15u)-a;let d=position-a;
    let ee=dot(e,e);let ff=dot(f,f);let ef=dot(e,f);let det=ee*ff-ef*ef;
    if ((!(det>1e-10))) {return djk_make_TransportPoint(position,float2(-1.0));}
    let centre=float2(dot(d,e)*ff-dot(d,f)*ef,dot(d,f)*ee-dot(d,e)*ef)/det;
    let seed=float2(float(bake_hash(node*2u+1u)),float(bake_hash(node*2u+2u)))*(1.0/4294967296.0);
    var u=frac(seed+float(k+1u)*float2(0.7548776662466927,0.5698402909980532));
    if ((u.x+u.y>1.0)) {u=1.0-u;}
    
    let flipped=frac(centre.x*n)>0.5;
    let bary=centre+djk_select(u-1.0/3.0,1.0/3.0-u,flipped)/n;
    return djk_make_TransportPoint(a+e*bary.x+f*bary.y,bary);
}


float3 transport_normal(uint node) {
return asfloat(transport_meta[2u+transport_meta[0].x+node*2u].xyz);
}


TransportMaterial transport_albedo_emission(RayIntersection hit, float3 dir) {
let zero=djk_make_TransportMaterial(float3(0.0),float3(0.0));
    let g=scene[1]+hit.geometry_index*2u;
    let t=scene[2]+(scene[g]+hit.primitive_index)*4u;
    let material=scene[t+3u];
    if ((material==NONE || material>=scene[6])) {return zero;}
    let a=scene[t]*15u;let b=scene[t+1u]*15u;let c=scene[t+2u]*15u;
    let bary=float3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let normal=v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    if ((dot(normal,-dir)<=0.0)) {return zero;}
    let uv=v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    let m=scene[3]+material*8u;
    var albedo=float3(1.0);
    if ((scene[m]!=NONE)) {albedo=sample_material(scene[m],uv);}
    albedo=clamp(albedo*float3(asfloat(scene[m+2u]),asfloat(scene[m+3u]),asfloat(scene[m+4u])),float3(0.0),float3(1.0));
    var emission=float3(asfloat(scene[m+5u]),asfloat(scene[m+6u]),asfloat(scene[m+7u]));
    if ((scene[m+1u]!=NONE)) {emission+=sample_material(scene[m+1u],uv);}
    return djk_make_TransportMaterial(albedo,emission);
}


uint transport_sky_bin(float3 d) {
let x=min(uint(clamp((atan2(d.z,d.x)+PI)/(2.0*PI),0.0,0.999999)*8.0),7u);
    let y=min(uint(clamp(d.y*0.5+0.5,0.0,0.999999)*4.0),3u);
    return y*8u+x;
}


float3 transport_sky_direction(uint bin) {
let phi=(float(bin%8u)+0.5)*(2.0*PI/8.0)-PI;
    let y=(float(bin/8u)+0.5)*0.5-1.0;
    let r=sqrt(max(0.0,1.0-y*y));
    return float3(r*cos(phi),y,r*sin(phi));
}


[shader("compute")]
[numthreads(64, 1, 1)]
void transport_build(uint3 id : SV_DispatchThreadID) {
if ((id.x>=bake.counts.z)) {return;}
    let node=bake.counts.y+id.x;
    let row=node*transport_meta[0].z;
    for (var j=0u;j<transport_meta[0].z;j++) {transport_edges[row+j]=uint4(0u);}
    let n=transport_normal(node);
    let axis=djk_select(float3(0,0,1),float3(1,0,0),abs(n.z)>0.9);
    let tangent=normalize(cross(axis,n));let bitangent=cross(n,tangent);
    trace_cull_mask=0x01u;
    var count=0u;
    
    
    
    var usable=0u;
    var emission=float3(0.0);
    let rotation=float(bake_hash(node))* (1.0/4294967296.0);
    for (var r=0u;r<transport_meta[0].w;r++) {
        let u=(float(r)+0.5)/float(transport_meta[0].w);
        let phi=2.0*PI*frac(rotation+float(r)*0.61803398875);
        let dir=sqrt(u)*(cos(phi)*tangent+sin(phi)*bitangent)+sqrt(1.0-u)*n;
        let hit=closest(transport_point(node,r).position+n*bake.settings.x,dir,0.0,bake.settings.y);
        if ((hit.kind!=0u && bake_hit_backface(hit,dir))) {continue;}
        usable+=1u;
        if ((hit.kind==0u)) {
            let bin=transport_sky_bin(dir);
            let at=row+1u+bin/4u;
            var bins=transport_edges[at];bins[bin%4u]+=1u;transport_edges[at]=bins;
            continue;
        }
        let dest_node=transport_hit_node(hit);
        if ((dest_node==NONE)) {continue;}
        let material=transport_albedo_emission(hit,dir);
        emission+=material.emission/float(transport_meta[0].w);
        let w=material.albedo/float(transport_meta[0].w);
        if ((all(w<=float3(0.0)))) {continue;}
        var slot=count;
        for (var j=0u;j<count;j++) {if ((transport_edges[row+9u+j].x==dest_node)) {slot=j;break;}}
        let at=row+9u+slot;
        var weight=w;
        if ((slot==count)) {count+=1u;}else {weight+=asfloat(transport_edges[at].yzw);}
        transport_edges[at]=uint4(dest_node,asuint(weight));
    }
    
    if ((usable*4u<transport_meta[0].w)) {
        for (var j=0u;j<transport_meta[0].z;j++) {transport_edges[row+j]=uint4(0u);}
        return;
    }
    let scale=float(transport_meta[0].w)/float(usable);
    for (var j=0u;j<count;j++) {
        let link=transport_edges[row+9u+j];
        transport_edges[row+9u+j]=uint4(link.x,asuint(asfloat(link.yzw)*scale));
    }
    transport_edges[row]=uint4(asuint(emission*scale),count|(usable<<16u));
}


[shader("compute")]
[numthreads(64, 1, 1)]
void transport_propagate(uint3 id : SV_DispatchThreadID) {
if ((id.x>=bake.counts.z)) {return;}
    let node=bake.counts.y+id.x;let nodes=bake.counts.x;
    let row=node*transport_meta[0].z;
    let header=transport_edges[row];
    let src=2u+(bake.counts.w&1u);let dst=5u-src;
    var value=transport_work[nodes+node].rgb;
    if ((bake.borders.x!=0u)) {value+=asfloat(header.xyz);}
    for (var j=0u;j<(header.w&0xffffu);j++) {
        let link=transport_edges[row+9u+j];
        value+=asfloat(link.yzw)*transport_work[src*nodes+link.x].rgb;
    }
    transport_work[dst*nodes+node]=float4(max(value,float3(0.0)),0.0);
}


// Part of a patch can lie inside a wall or trim standing on it. No ray ever
// sees that part, so its darkness must not dilute the light of the visible rest.
// Inside a solid most directions meet the back of a face, as in transport_build.
bool transport_buried(float3 p, float3 n, float bias, float distance) {
    float3 axis = abs(n.z) > 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 0.0, 1.0);
    float3 t = normalize(cross(axis, n));
    float3 b = cross(n, t);
    uint behind = 0u;
    for (uint k = 0u; k < 4u; k++) {
        float3 side = (k < 2u ? t : b) * ((k & 1u) == 0u ? 1.0 : -1.0);
        float3 dir = 0.5 * n + 0.8660254 * side;
        RayIntersection hit = closest(p + n * bias, dir, 0.0, distance);
        if (hit.kind != 0u && bake_hit_backface(hit, dir)) behind += 1u;
    }
    return behind >= 2u;
}
[shader("compute")]
[numthreads(64, 1, 1)]
void transport_inject(uint3 id : SV_DispatchThreadID) {
if ((id.x>=bake.counts.z)) {return;}
    let node=bake.counts.y+id.x;let nodes=bake.counts.x;
    let row=node*transport_meta[0].z;
    let n=transport_normal(node);
    let usable=transport_edges[row].w>>16u;
    if ((usable==0u)) {
        for (var k=0u;k<3u;k++) {transport_work[k*nodes+node]=float4(0.0);}
        transport_work[4u*nodes+node]=float4(0.0);
        return;
    }
    trace_cull_mask=0x01u;
    let flags=camera.counts.w;
    let tri=transport_meta[1u+transport_meta[0].x+node*2u].w;
    let taps=clamp(bake.borders.y*4u,1u,TRANSPORT_TAPS);
    float3 found[TRANSPORT_TAPS] = {};
    let has_cache=textureDimensions(baked_direct_input,0).y>1u && tri<transport_meta[0].x;
    var total=float3(0.0);
    var open=0u;
    for (var j=0u;j<taps;j++) {
    var direct=float3(0.0);
    let djk_point=transport_point(node,j);let p=djk_point.position;
    var cached=float4(-1.0);
    if ((has_cache && djk_point.bary.x>=0.0)) {
        let t=scene[2u]+tri*4u;
        let a=scene[t]*15u;let b=scene[t+1u]*15u;let c=scene[t+2u]*15u;
        cached=direct_at(tri,v2(a+5u)*(1.0-djk_point.bary.x-djk_point.bary.y)+v2(b+5u)*djk_point.bary.x+v2(c+5u)*djk_point.bary.y);
    }
    if (((flags&SUN_BOUNCE)!=0u)) {if ((cached.w>=0.0)) {direct+=cached.w*camera.sun_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.sun_direction,camera.sun_irradiance.xyz)/PI;}}
    if (((flags&MOON_BOUNCE)!=0u)) {if ((cached.w>=0.0)) {direct+=cached.w*camera.moon_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.moon_direction,camera.moon_irradiance.xyz)/PI;}}
    if (((flags&MAP_LAMPS)!=0u)) {
        if ((all(cached.rgb>=float3(0.0)))) {direct+=cached.rgb;}
        else{map_lamp_seed=bake_hash(node*0x9e3779b9u+j);direct+=map_lamp_irradiance(p,n)/PI;}
    }
    found[j]=direct;
    total+=direct;
    // Only a dark point can be buried.
    if (any(direct>float3(0.0)) || !transport_buried(p,n,bake.settings.x,bake.settings.y)) {open+=1u;}
    }
    let points=float(max(open,1u));
    let direct=total/points;
    
    
    let limit=2.0*max(direct.r,max(direct.g,direct.b));
    var excess=float3(0.0);
    for (var j=0u;j<taps;j++) {excess+=max(found[j]-float3(limit),float3(0.0));}
    transport_work[4u*nodes+node]=float4(excess/points,limit);
    var indirect=float3(0.0);
    if (((flags&SKY)!=0u)) {
        for (var j=0u;j<32u;j++) {
            let count=transport_edges[row+1u+j/4u][j%4u];
            if ((count!=0u)) {indirect+=sky_radiance(transport_sky_direction(j))*(float(count)/float(usable));}
        }
    }
    
    
    transport_work[node]=float4(direct,1.0);
    transport_work[nodes+node]=float4(direct+indirect,0.0);
    transport_work[2u*nodes+node]=float4(direct+indirect,0.0);
}
