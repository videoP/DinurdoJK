// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"






static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;
#include "djk_shared/lighting__wp_naval_ocean_underwater_ray_water_light_380f7e02f2fd.slang"
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_a324fb0cb68e.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "djk_shared/water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
#include "djk_shared/water__wp_naval_ocean_waves_WaveUniforms_48fe4a444ce3.slang"
#include "djk_shared/helpers__declarations_31d791f6f38b.slang"

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;
#include "djk_shared/water__wp_naval_ocean_waves_field_uv_725645cc83fa.slang"
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;
#include "djk_shared/water__wp_naval_ocean_waves_Scatter_d4360ec9dea8.slang"
#include "djk_shared/water__wp_naval_ocean_waves_scatter_95f14e565a9e.slang"
#include "djk_shared/water__wp_naval_ocean_waves_Copies_c613f5d6c2e5.slang"
static const float wp_naval_ocean_waves_SHORE_DEEP = 1.0e4;
static const float wp_naval_ocean_waves_SHORE_OPEN_KM = 100.0;

static const float wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM = 0.05;
static const float wp_naval_ocean_waves_SHORE_FETCH_LAST = 15.0;


static const float wp_naval_ocean_waves_SURF_GRAVITY = 9.81;
static const float wp_naval_ocean_waves_SURF_GENTLEST = 0.005;
static const float wp_naval_ocean_waves_SURF_TEAR = 22.0;

static const float wp_naval_ocean_waves_SURF_RESIDUE = 0.3;


static const float wp_naval_ocean_waves_SURF_LINE_MEAN = 0.434;
static const float wp_naval_ocean_waves_SURF_TORN_MEAN = 0.65;
#include "djk_shared/water__wp_naval_ocean_waves_shore_inside_50c1314d0d7e.slang"







struct CaptureParams {
    float4 domain;
    float4 eye_time;
    float4 config;
    float4 frame;
    float4 shore;
};
#include "djk_shared/helpers__declarations_0b59abe1ee31.slang"
[[vk::binding(4, 0)]] Texture2D<float4> previous_vd : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> previous_pd : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> previous_painter : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> terrain : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> tile1 : register(t8, space0);
[[vk::binding(9, 0)]] Texture2D<float4> tile2 : register(t9, space0);
[[vk::binding(10, 0)]] SamplerState clamp_sampler : register(s10, space0);
[[vk::binding(11, 0)]] SamplerState repeat_sampler : register(s11, space0);
float2 capture_uv(float2 xz) {
    let d=(xz-capture.domain.xy)/capture.domain.z;
    return float2(d.x,-d.y)+0.5;
}
float3 capture_cm(float3 p) {
    return float3(p.x*100.0,-p.z*100.0,p.y*100.0+capture.frame.x);
}
float3 capture_macro(float2 grid, float spacing) {
    if (capture.config.x < 0.5) { return float3(0.0); }
    let d=wp_naval_ocean_waves_displacement(grid,spacing);
    let scale=jka_crest_scale_from_bounds(jka_crest_bounds,1.0,0.0,3.0);
    return float3(d.x*scale,d.y,d.z*scale)*capture_wet(capture_uv(grid));
}

float capture_wet(float2 uv) {
    let share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    let bed=wp_sample_level(terrain, clamp_sampler, uv, 0.0);
    return lerp(1.0, select(bed.w>0.5, smoothstep(0.0,100.0,-bed.x), 1.0), share);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void crest(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex, uint3 tile : SV_GroupID) {
    let dims=wp_dims(output_crest);
    let h=capture.domain.z/float(max(dims.x,dims.y));
    if (capture.config.x > 0.5) {
        capture_fill_crest_stencil(lane,tile,dims,h);
    }
    GroupMemoryBarrierWithGroupSync();
    if (any(id.xy>=dims)) {return;}
    var density=0.0;
    if (capture.config.x > 0.5) {
        density=capture_crest_density(id,h)*capture_wet((float2(id.xy)+0.5)/float2(dims));
    }
    wp_store(output_crest, int2(id.xy), float4(0.0,0.0,density,0.0));
}

float2 capture_height(float2 world_xz, bool actor_contact) {
    let spacing=capture.config.z;
    
    
    var grid=world_xz;
    for(var i=0;i<12;i++) {grid=lerp(grid, world_xz-capture_macro(grid,spacing).xz, 0.6);}
    let d=capture_macro(grid,spacing);
    let w=float3(grid.x+d.x,d.y,grid.y+d.z);
    let uv=capture_uv(w.xz);
    var share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    
    
    
    if (actor_contact) {
        share *= 1.0 - smoothstep(25.0, 45.0, distance(w, capture.eye_time.xyz));
        if (capture.shore.x > 0.0) {
            let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
            share *= select(bed.w > 0.5, 1.0 - smoothstep(capture.shore.x, capture.shore.x * capture.shore.y, -bed.x), 0.0);
        }
        if (share <= 0.0) { return float2(d.y, length(w.xz-world_xz)); }
    }
    let f=NinjaCoastFrame(capture.frame.x,capture.frame.y,ninja_coast_swell_rotation());
    let mesh=float3(w.x*100.0,-w.z*100.0,capture.frame.z);
    let wpo=ninja_coast_wpo_cm(previous_vd,previous_pd,previous_painter,terrain,tile1,tile2,clamp_sampler,
        repeat_sampler,uv,mesh,capture_cm(capture.eye_time.xyz),capture.eye_time.w,f,!actor_contact || capture.shore.z > 0.5);
    var rise = mesh.z+wpo.z-f.clamp_cm;
    if (actor_contact) {
        let bed = wp_sample_level(terrain, clamp_sampler, uv, 0.0);
        if (bed.w > 0.5 && bed.x > 250.0) { rise = min(rise, -100.0); }
    }
    
    return float2(d.y+rise*0.01*share,length(w.xz-world_xz));
}
[shader("compute")]
[numthreads(64, 1, 1)]
void contacts(uint3 id : SV_DispatchThreadID) {
    if (id.x>=uint(capture.config.y)) {return;}
    let p=contact_points[id.x];
    let h=capture_height(p.xy, true);
    contact_flags[id.x]=select(p.z<=h.x && h.x<=p.w && h.y<=0.2, 1u, 0u);
}
[[vk::binding(0, 3)]] RWStructuredBuffer<float4> eye_result : register(u0, space3);
[shader("compute")]
[numthreads(1, 1, 1)]
void eye_height() {
    let h=capture_height(capture.eye_time.xz, false);
    eye_result[1]=float4(h,1.0,0.0);
}
#include "djk_shared/interface__NinjaProbeParams_c7a5dde7a0b9.slang"


[shader("compute")]
[numthreads(1, 1, 1)]
void underwater_eye_height() {
    let h = capture_height(water_probe.camera.xz, false);
    probe_eye[0] = float4(h, 0.0, 0.0);
}
[shader("compute")]
[numthreads(8, 8, 1)]
void underwater_probe(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(probe_out);
    if (any(id.xy>=size)) {return;}
    if (water_probe.camera.w<=0.0) {
        wp_store(probe_out, id.xy, float4(-1.0,-1.0,0.0,1.0));return;
    }
    let ray=wp_naval_ocean_underwater_ray_screen_ray((float2(id.xy)+0.5)/float2(size),water_probe.inverse_projection,water_probe.camera_world,water_probe.camera.w);
    let eye=water_probe.camera.xyz;
    let h=capture_height(ray.start.xz, false);
    let e=probe_eye[0].xy;
    let depth=select(h.y<=0.2 && jka_water_column_contains(ray.start), h.x-ray.start.y, -1.0);
    let eye_depth=select(e.y<=0.2 && jka_water_column_contains(eye), e.x-eye.y, -1.0);
    wp_store(probe_out, id.xy, float4(depth,eye_depth,0.0,1.0));
}





float2 ninja_coast_swell_rotation() {
    let travel = float2(capture.config.w, capture.frame.w);
    let w = float2(travel.x, -travel.y);
    if (dot(w, w) < 1e-8) { return float2(1.0, 0.0); }
    let s = normalize(w);
    let r = float2(0.70710678, -0.70710678);
    return float2(dot(r, s), r.x * s.y - r.y * s.x);
}


