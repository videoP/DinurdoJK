// WP04 source candidate, offline assembled before translation.
// Exact concatenation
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













struct wp_naval_ocean_waves_WaveUniforms {
    float4 tile;
    float4 texels;
    float4 longest;
    float4 slopes;
    float4 slope_lengths;
    float4 gates;
    float4 gust_shares;
    float4 groups[3];
    float4 tail;
    float4 info;
    float4 wind;
    float4 gusts;
    float4 sea;
    float4 slick_shares;
    float4 shore_heights;
    float4 shore_exposure;
    float4 shore_waves;
    float4 shore;
    float4 shore_fetch[16];
};struct wp_naval_ocean_waves_HullSea {
    float4 slots[32];
    float4 waves[2];
    float4 swell[16];
    float4 origin;
    float4 count;
    float4 clock;
};[[vk::binding(0, 2)]] Texture2DArray<float4> wp_naval_ocean_waves_field_displacement : register(t0, space2);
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

wp_naval_ocean_waves_Scatter wp_naval_ocean_waves_scatter(float2 xz, int i) {
    let uv = wp_naval_ocean_waves_field_uv(xz, i);
    if (i >= 2) {
        return wp_naval_ocean_waves_Scatter(uv, uv, uv, float3(1.0, 0.0, 0.0));
    }
    let p = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8) / (wp_naval_ocean_waves_waves.tile[i] * wp_naval_ocean_waves_SCATTER_CELL);
    
    let skewed = float2(p.x - p.y * 0.57735027, p.y * 1.15470054);
    let base = floor(skewed);
    let f = skewed - base;
    let z = 1.0 - f.x - f.y;
    var barycentric = float3(-z, 1.0 - f.y, 1.0 - f.x);
    var first = base + float2(1.0, 1.0);
    if (z > 0.0) {
        barycentric = float3(z, f.y, f.x);
        first = base;
    }
    let second = base + select(bool2(z > 0.0), float2(0.0, 1.0), float2(1.0, 0.0));
    let third = base + select(bool2(z > 0.0), float2(1.0, 0.0), float2(0.0, 1.0));
    let squared = barycentric * barycentric;
    let raised = squared * barycentric;
    let kept = select(raised < float3(max(raised.x, max(raised.y, raised.z)) * wp_naval_ocean_waves_SCATTER_FLOOR), float3(0.0), raised);
    return wp_naval_ocean_waves_Scatter(uv + wp_naval_ocean_waves_scatter_shift(first, i), uv + wp_naval_ocean_waves_scatter_shift(second, i), uv + wp_naval_ocean_waves_scatter_shift(third, i),
        kept / length(kept));
}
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
float4 receiver_fragment(float4 pixel : SV_Position) : SV_Target0 {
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
#include "djk_shared/water__JkaWaterBoundary_555c9bde7c66.slang"
#include "djk_shared/water__jka_water_is_admitted_exterior_207b43b5af21.slang"



static const float JKA_WATER_COVER_REACH = 2048.0;
#include "djk_shared/water__jka_water_covered_75cc9664874b.slang"

func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
