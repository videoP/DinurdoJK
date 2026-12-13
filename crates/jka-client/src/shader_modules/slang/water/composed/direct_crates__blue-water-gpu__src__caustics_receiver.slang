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
#include "djk_shared/interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "djk_shared/interface__ReceiverParams_d638bedfa6fb.slang"
[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);
[[vk::binding(17, 1)]] Texture2DArray<float4> caustic_field : register(t17, space1);
[[vk::binding(18, 1)]] SamplerState caustic_sampler : register(s18, space1);
#include "djk_shared/interface__receiver_vertex_b6a0f9e1608e.slang"
[shader("fragment")]
[[vk::location(0)]] float4 receiver_fragment(float4 pixel : SV_Position) : SV_Target0 {
    let p=int2(pixel.xy);
    let depth=wp_load(scene_depth, p, 0);
    let uv=pixel.xy*wp_naval_camera_camera.viewport.zw;
    let clip=mul(float4(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0), wp_naval_camera_camera.inverse_view_projection);
    var world=clip.xyz/clip.w;
    let across=world.xz-wp_naval_camera_camera.position.xz;
    world.y+=wp_naval_camera_camera.curvature*dot(across,across);
    
    let dx=ddx(world);let dy=ddy(world);
    if (depth<=0.0 || receiver.sun.w<=0.0 || !in_water(world)) { discard; }
    let below=max(wp_naval_ocean_waves_height_at(world.xz)-world.y,0.0);
    if (below<=0.02) {discard;}
    let n=cross(dx,dy);let nlength=length(n);
    if (nlength<1e-7) {discard;}
    let normal=n/nlength;
    let sun=normalize(receiver.sun.xyz);
    let daylight=smoothstep(0.02,0.15,sun.y)*clamp(receiver.light.w/5.0,0.0,1.0);
    let pixel_span=max(length(dx),length(dy));
    let expected=max(distance(world,wp_naval_camera_camera.position)*4.0/min(wp_naval_camera_camera.viewport.x,wp_naval_camera_camera.viewport.y),0.01);
    let edge=1.0-smoothstep(expected*4.0,expected*12.0,pixel_span);
    let down=exp(-wp_naval_ocean_underwater_ray_diffuse_attenuation(receiver.absorption.rgb)*below/max(sun.y,0.2));
    
    let direct=down*(daylight*abs(dot(normal,sun))*receiver.sun.w*receiver.plane.w*edge);
    let multiplier=max(float3(0.05),1.0+(caustic_gain(world,below)-1.0)*direct);
    let color=wp_load(scene_color, p, 0);
    return float4(color.rgb*multiplier,color.a);
}

func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
