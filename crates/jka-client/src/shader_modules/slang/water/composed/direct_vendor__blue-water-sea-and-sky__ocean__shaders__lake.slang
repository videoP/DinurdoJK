// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"










static const float3 wp_naval_ocean_water_body_BACKSCATTER = float3(0.00323, 0.00395, 0.00565);
static const float wp_naval_ocean_water_body_LEE_G0 = 0.089;
static const float wp_naval_ocean_water_body_LEE_G1 = 0.125;
static const float wp_naval_ocean_water_body_INTERNAL_RETURN = 1.7;

static const float wp_naval_ocean_water_body_SKY_FRESNEL = 0.066;
static const float wp_naval_ocean_water_body_REFRACTION_SQUARED = 1.776889;

static const float wp_naval_ocean_water_body_MEAN_COSINE = 0.85;

static const float wp_naval_ocean_water_body_SUBMERGED_LIGHT = 0.97;


float3 wp_naval_ocean_water_body_subsurface_reflectance(float3 absorption, float3 scatter) {
    let ratio = scatter / max(absorption + scatter, float3(1e-6));
    let reflectance = ratio * (ratio * wp_naval_ocean_water_body_LEE_G1 + wp_naval_ocean_water_body_LEE_G0);
    return reflectance / (1.0 - reflectance * wp_naval_ocean_water_body_INTERNAL_RETURN);
}



float3 wp_naval_ocean_water_body_upwelling(float3 reflectance, float3 sun, float3 sun_irradiance, float3 sky, float lit) {
    let height = max(sun.y, 0.0);
    let sunlit = reflectance * sun_irradiance * (height * (1.0 - wp_naval_ocean_reflection_schlick(height)));
    return sunlit * lit + reflectance * sky * (1.0 - wp_naval_ocean_water_body_SKY_FRESNEL);
}


float3 wp_naval_ocean_water_body_column_transmittance(float3 absorption, float3 scatter, float column, float3 view) {
    let attenuation = absorption + scatter;
    return exp(-(attenuation * (column * (1.0 + abs(view.y) / wp_naval_ocean_water_body_MEAN_COSINE))));
}



float3 wp_naval_ocean_water_body_water_body(float3 scene, float3 deep, float3 through) {
    return (scene * through * wp_naval_ocean_water_body_SUBMERGED_LIGHT + deep * (1.0 - through)) / wp_naval_ocean_water_body_REFRACTION_SQUARED;
}











static const float wp_naval_ocean_reflection_WATER_F0 = 0.02;
static const float wp_naval_ocean_reflection_INV_SQRT_2PI = 0.3989422804014327;
static const float wp_naval_ocean_reflection_PI = 3.141592653589793;

static const float wp_naval_ocean_reflection_COX_MUNK_ALONG = 3.16e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS = 1.92e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM = 3e-3;

static const float wp_naval_ocean_reflection_FOOTPRINT = 0.25;
static const float wp_naval_ocean_reflection_FOOTPRINT_LIMIT = 0.1;

static const float wp_naval_ocean_reflection_SUN_DISC_VARIANCE = 9.37890625e-6;

static const float wp_naval_ocean_reflection_TAP_BLUR = 0.5;
static const float wp_naval_ocean_reflection_TAP_SPREAD = 0.3;

static const float wp_naval_ocean_reflection_TRACE_BELOW = 1.0;
#include "djk_shared/water__wp_naval_ocean_reflection_schlick_60a843ce1d03.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_footprint_variance_d76ee04a3397.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_wind_variances_ed431c37610c.slang"


static const float wp_naval_ocean_reflection_GLINT_FACETS = 400.0;

static const float wp_naval_ocean_reflection_GLINT_DISC_SLOPES = 1.17e-4;

static const float wp_naval_ocean_reflection_GLINT_TWINKLE = 4.0;
static const float wp_naval_ocean_reflection_GLINT_HOLD = 0.6;

static const float wp_naval_ocean_reflection_GLINT_DENSE = 4096.0;
static const float wp_naval_ocean_reflection_GLINT_FEWEST = 1e-5;

static const float wp_naval_ocean_reflection_GLINT_FADE_START = 0.1;
static const float wp_naval_ocean_reflection_GLINT_FADE_END = 0.4;
#include "djk_shared/water__wp_naval_ocean_reflection_glint_cell_ec333e9a82e6.slang"
#include "djk_shared/water__wp_naval_ocean_sky_environment_SkyEnvironment_a68f4d5b9ef2.slang"


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/water__wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE_f9d6fb2a706a.slang"
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_a324fb0cb68e.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "djk_shared/water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
#include "djk_shared/shadows__wp_naval_clouds_shadow_CloudShadow_4cb54237c5c4.slang"
static const float wp_naval_clouds_shadow_EDGE = 0.15;

static const float wp_naval_clouds_shadow_FLOOR = 0.0;


float3 wp_naval_clouds_shadow_shadow_uv(wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (wp_naval_clouds_shadow_EXTENT / 2.0);
    return float3((ground - params.wind_offset) / wp_naval_clouds_shadow_EXTENT, edge);
}

float wp_naval_clouds_shadow_shade(wp_naval_clouds_shadow_CloudShadow params, float value, float edge) {
    let t = clamp((edge - 1.0) / (1.0 - wp_naval_clouds_shadow_EDGE - 1.0), 0.0, 1.0);
    let fade = t * t * (3.0 - 2.0 * t);
    return lerp(1.0, lerp(wp_naval_clouds_shadow_FLOOR, 1.0, value), params.strength * fade * params.enabled);
}


float wp_naval_clouds_shadow_clear_berth(wp_naval_clouds_shadow_CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}



float wp_naval_clouds_shadow_cloud_shadow(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    let size = params.size;
    let coord = at.xy * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let one = 1.0 - f;
    let w0 = one * one * one / 6.0;
    let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
    let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let p0 = (base - 0.5 + w1 / g0) / size;
    let p1 = (base + 1.5 + w3 / g1) / size;
    let a = wp_sample_level(map, map_sampler, float2(p1.x, p1.y), 0.0).r;
    let b = wp_sample_level(map, map_sampler, float2(p0.x, p1.y), 0.0).r;
    let c = wp_sample_level(map, map_sampler, float2(p1.x, p0.y), 0.0).r;
    let d = wp_sample_level(map, map_sampler, float2(p0.x, p0.y), 0.0).r;
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z));
}


float wp_naval_clouds_shadow_cloud_shadow_fast(Texture2D<float4> map, SamplerState map_sampler, wp_naval_clouds_shadow_CloudShadow params, float3 position) {
    let at = wp_naval_clouds_shadow_shadow_uv(params, position);
    return wp_naval_clouds_shadow_clear_berth(params, position, wp_naval_clouds_shadow_shade(params, wp_sample_level(map, map_sampler, at.xy, 0.0).r, at.z));
}









static const float wp_naval_aerial_volume_AERIAL_SLICES = 32.0;
static const float wp_naval_aerial_volume_AERIAL_NEAR = 20.0;
static const float wp_naval_aerial_volume_AERIAL_FAR = 450000.0;
#include "djk_shared/atmosphere__wp_naval_aerial_volume_AerialSample_b68794d8c51e.slang"
#include "djk_shared/interface__wp_naval_motion_CameraMotion_9e4df9d411d8.slang"
#include "djk_shared/shadows__wp_naval_shadow_ShadowMap_a34f9d658b22.slang"
static const uint wp_naval_shadow_SHADOW_LAND_FIRST = 5u;



static const let wp_naval_shadow_SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint wp_naval_shadow_SHADOW_HELD = 3u;
#include "djk_shared/shadows__wp_naval_shadow_Shadows_5dbf3c31842b.slang"
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;
#include "djk_shared/shadows__wp_naval_shadow_shadows_enabled_a272ded7fc43.slang"




static const float wp_naval_shadow_SHADOW_FILTER_SCALE = 1.5;
#include "djk_shared/shadows__wp_naval_shadow_shadow_bspline_2c2f54335d9f.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"


































struct Lake {
    float4 offset;
    float4 wind;
    float4 mask;
    float4 land;
    float4 sea;
    float4 fresh_absorption;
    float4 fresh_backscatter;
    float4 salt_absorption;
    float4 salt_backscatter;
    float4 photo;
    float4 photo_haze;
};[[vk::binding(0, 1)]] ConstantBuffer<Lake> lake : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lake_mask : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState mask_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> cloud_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState cloud_sampler : register(s6, space1);
[[vk::binding(7, 1)]] ConstantBuffer<wp_naval_clouds_shadow_CloudShadow> cloud_params : register(b7, space1);

[[vk::binding(8, 1)]] Texture2DArray<float4> photo_map : register(t8, space1);
[[vk::binding(9, 1)]] SamplerState photo_sampler : register(s9, space1);

[[vk::binding(0, 2)]] Texture2D<float4> sky_atlas : register(t0, space2);
[[vk::binding(1, 2)]] SamplerState sky_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space2);

static const float PI = 3.141592653589793;

static const float GLITTER_KNEE = 0.25;

static const float GLINT_REACH = 40.0;





static const float MASK_NEAR = 0.30;
static const float MASK_FAR = 0.42;

static const float MASK_SOFT = 0.06;


static const float MASK_DEPTH = 3.0;


static const float COARSE_RISE = 10.0;
static const float COARSE_SHARE = 0.03;

static const float SHORE_FADE = 0.25;


static const float LAND_SLACK = 0.05;



static const float SEA_BED = 0.1;
static const float SEA_BED_COARSE = -3.0;


static const float PHOTO_TRUST = 0.85;
static const float PHOTO_BIAS = 2.0;
static const float3 PHOTO_GLARE = float3(0.010, 0.013, 0.020);

static const float RIPPLE_CALM = 0.6;

static const float RIPPLE_RESOLVED = 0.6;

static const float GUST_ALONG = 170.0;
static const float GUST_ACROSS = 90.0;
static const float GUST_DRIFT = 0.6;


static const uint SHADOW_QUALITY = 1u;

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float4 lake : TEXCOORD1;
};struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float2 depth : TEXCOORD1;
    [[vk::location(2)]] float4 lake : TEXCOORD2;
};float mask_led(float distance) {
    let pixels_per_radian = wp_naval_camera_camera.viewport.y / (2.0 * wp_naval_camera_camera.tan_half_fov_y);
    let spacing = lake.land.y;
    let range = max(2.0 * spacing * pixels_per_radian / lake.land.z, 8.0 * spacing * 32.0);
    let land = max(lake.land.x, spacing * max(1.0, 2.0 * distance / range));
    return smoothstep(0.75, 1.5, land / lake.land.w);
}

[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let world = float3(wp_input.position.x + lake.offset.x, wp_input.position.y, wp_input.position.z + lake.offset.y);
    let drawn = wp_naval_camera_curved(world);
    let to = drawn - wp_naval_camera_camera.position;
    let distance = max(length(to), 1e-3);
    let share = mask_led(distance);
    
    
    
    let rise = max(abs(to.y) / distance, 0.02);
    let over = max(share * COARSE_RISE, lake.sea.x - wp_input.position.y);
    let pull = min(over / rise, select(lake.sea.x <= wp_input.position.y, COARSE_SHARE, 0.5) * distance);
    let pulled = wp_naval_camera_camera.position + to * (1.0 - pull / distance);
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = mul(float4(pulled, 1.0), wp_naval_camera_camera.view_projection);
    wp_output.world = world;
    wp_output.depth = float2(-(wp_naval_camera_camera.view * float4(drawn, 1.0)).z, share);
    wp_output.lake = wp_input.lake;
    return wp_output;
}


float mask_at(float3 world) {
    let chart = world.xz - lake.offset.xy;
    return wp_sample_level(lake_mask, mask_sampler, (chart - lake.mask.xy) * lake.mask.zw, 0.0).r;
}


float contour(float share) {
    return lerp(MASK_NEAR, MASK_FAR, share);
}

struct Ripples {
    float2 slope;
    float unresolved;
};void wavelet(inout Ripples r, float2 xz, float footprint, float2 wind, float variance, float4 turn, float3 shape) {
    let heading = float2(wind.x * turn.x - wind.y * turn.y, wind.x * turn.y + wind.y * turn.x);
    let phase = turn.z * dot(heading, xz) - turn.w * wp_naval_camera_camera.time + shape.y;
    let shown = 1.0 - smoothstep(0.1, 0.2, footprint / shape.x);
    let share = variance * RIPPLE_RESOLVED * shape.z;
    
    (r).slope += heading * (sqrt(2.0 * share) * cos(phase) * shown);
    (r).unresolved -= share * shown;
}




Ripples ripples(float2 xz, float footprint, float2 wind, float variance) {
    var r = Ripples(float2(0.0), variance);
    wavelet(r, xz, footprint, wind, variance, float4(0.92866, 0.37092, 16.9816, 12.9208), float3(0.37, 0.0, 0.22));
    wavelet(r, xz, footprint, wind, variance, float4(0.86782, -0.49688, 8.8496, 9.3201), float3(0.71, 1.3, 0.24));
    wavelet(r, xz, footprint, wind, variance, float4(0.99281, 0.11971, 4.7963, 6.8600), float3(1.31, 2.9, 0.27));
    wavelet(r, xz, footprint, wind, variance, float4(0.89157, -0.45289, 2.5857, 5.0365), float3(2.43, 4.1, 0.27));
    r.unresolved = max(r.unresolved, variance * 0.05);
    return r;
}


float gusts(float2 xz, float2 wind, float speed) {
    let along = dot(xz, wind) - speed * GUST_DRIFT * wp_naval_camera_camera.time;
    let across = dot(xz, float2(-wind.y, wind.x));
    
    let turned = float2(along * 0.8 - across * 0.6, along * 0.6 + across * 0.8);
    let n = wp_naval_ocean_noise_value_noise(turned / float2(GUST_ALONG, GUST_ACROSS), 911u);
    return lerp(0.45, 1.4, smoothstep(0.1, 0.9, n));
}


struct Behind {
    float in_front;
    float height;
    bool open;
};Behind behind_at(int2 pixel, float3 world, float view_z) {
    let depth = wp_load(scene_depth, pixel, 0);
    let ray = normalize(wp_naval_camera_curved(world) - wp_naval_camera_camera.position);
    let axis = max(-(wp_naval_camera_camera.view * float4(ray, 0.0)).z, 1e-3);
    let behind_view = wp_naval_camera_view_depth(depth);
    let drawn = wp_naval_camera_camera.position + ray * (behind_view / axis);
    let across = drawn.xz - wp_naval_camera_camera.position.xz;
    return Behind((behind_view - view_z) / axis, drawn.y + wp_naval_camera_camera.curvature * dot(across, across), depth <= 0.0);
}



bool cut_away(float mask, float share, Behind behind, float steep) {
    let sea = !behind.open && behind.height < lerp(SEA_BED, SEA_BED_COARSE, share);
    let hidden = !behind.open && behind.in_front * steep < -(share * COARSE_RISE + LAND_SLACK);
    return mask <= contour(share) || sea || hidden;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let share = wp_input.depth.y;
    let to_camera = wp_naval_camera_camera.position - world;
    let distance = length(to_camera);
    let view = to_camera / distance;
    let steep = max(view.y, 0.02);
    
    let pixel = int2(wp_input.clip.xy);
    let behind = behind_at(pixel, world, wp_input.depth.x);
    let mask = mask_at(world);
    if (cut_away(mask, share, behind, steep)) {
        discard;
    }
    let salt = wp_input.lake.y;
    let wind = lake.wind.xy;
    let speed = lake.wind.z;
    
    let footprint = distance * 2.0 * wp_naval_camera_camera.tan_half_fov_y * wp_naval_camera_camera.viewport.w / sqrt(max(view.y, 0.05));
    
    let fetch = clamp(sqrt(wp_input.lake.x / 10000.0), 0.25, 1.0);
    let variance = (0.003 + 0.00512 * speed) * RIPPLE_CALM * fetch * gusts(world.xz, wind, speed);
    let rippled = ripples(world.xz, footprint, wind, variance);
    let up = normalize(float3(-rippled.slope.x, 1.0, -rippled.slope.y));
    let variances = wp_naval_ocean_reflection_wind_variances(rippled.unresolved, speed);

    
    let sun_direction = sky_env.light_direction;
    let sun_intensity = sky_env.light_intensity;
    let sun_radiance = sky_env.light_color * sun_intensity;
    let shadow = wp_naval_shadow_water_sun_shadow(world, min(uint(lake.wind.w), SHADOW_QUALITY))
        * wp_naval_clouds_shadow_cloud_shadow(cloud_map, cloud_sampler, cloud_params, world);
    let lit = lerp(1.0, shadow, clamp(sun_intensity / 2.0, 0.0, 1.0));
    let daylight = wp_naval_ocean_sky_environment_env_irradiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0));

    
    
    let along = select(behind.open, 1.0e4, max(behind.in_front, 0.0));
    let cut = contour(share);
    let below = max(along * steep, share * MASK_DEPTH * smoothstep(cut, 1.0, mask));
    let column = below / steep;
    let bed = wp_load(scene_color, pixel, 0).rgb;

    
    let absorption = lerp(lake.fresh_absorption.rgb, lake.salt_absorption.rgb, salt);
    let backscatter = lerp(lake.fresh_backscatter.rgb, lake.salt_backscatter.rgb, salt);
    var deep = wp_naval_ocean_water_body_upwelling(wp_naval_ocean_water_body_subsurface_reflectance(absorption, backscatter), sun_direction, sun_radiance, daylight, lit);
    
    
    
    
    let chart = world.xz - lake.offset.xy;
    let photo_uv = (chart - lake.photo.xy) * lake.photo.z;
    let photo_inside = all(photo_uv > float2(0.0)) && all(photo_uv < float2(1.0));
    if (photo_inside && mask > 0.55 && lake.photo.w > 0.5) {
        let photo_level = max(log2(footprint * lake.photo.z * lake.photo_haze.w), 0.0) + PHOTO_BIAS;
        let photo = wp_sample_level(photo_map, photo_sampler, photo_uv, 0, photo_level);
        let photo_cover = photo.a * smoothstep(0.55, 1.0, mask) * PHOTO_TRUST;
        let reflectance_photo = max(photo.rgb / max(photo.a, 1e-3) - lake.photo_haze.rgb - PHOTO_GLARE, float3(0.0));
        let irradiance = sun_radiance * max(sun_direction.y, 0.0) * lit + daylight;
        deep = lerp(deep, reflectance_photo * irradiance * (wp_naval_ocean_water_body_REFRACTION_SQUARED / PI), photo_cover);
    }
    let body = wp_naval_ocean_water_body_water_body(bed, deep, wp_naval_ocean_water_body_column_transmittance(absorption, backscatter, column, view));

    
    
    
    let mirrored = reflect(-view, up);
    let spread = sqrt(variances.x + variances.y);
    let roughness = wp_naval_ocean_reflection_pmrem_roughness(2.0 * spread);
    let reflectance = wp_naval_ocean_reflection_mean_fresnel(dot(up, view), spread);
    let sky = wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(mirrored.x, max(mirrored.y, 0.0), mirrored.z)),
        roughness);
    
    let half_vector = normalize(sun_direction + view);
    let facing = max(dot(half_vector, up), 1e-3);
    let needed = (1.0 - facing * facing) / (facing * facing);
    var glint = float3(0.0);
    if (needed < GLINT_REACH * (variances.x + variances.y) && sun_direction.y > -0.02) {
        glint = wp_naval_ocean_reflection_soft_knee(wp_naval_ocean_reflection_sun_glitter(up, view, sun_direction, sun_radiance, variances, wind), sun_intensity * GLITTER_KNEE);
    }
    var water = lerp(body, sky, reflectance) + glint * shadow;

    
    if (below < 0.09 && speed > 2.0) {
        let lapping = smoothstep(2.0, 6.0, speed) * smoothstep(0.0, 0.02, below) * (1.0 - smoothstep(0.02, 0.09, below))
            * smoothstep(0.55, 0.8, wp_naval_ocean_noise_value_noise(world.xz * 0.45, 913u));
        let foam_light = (daylight * (1.0 / PI) + sun_radiance * max(sun_direction.y, 0.0) * lit / PI) * 0.55;
        water = lerp(water, foam_light, lapping * 0.35);
    }

    if (lake.offset.z > 0.5) {
        water = wp_naval_aerial_aerial_apply(water, world);
    }
    
    
    
    let shore = lerp(smoothstep(0.0, SHORE_FADE, along * steep), 1.0, share);
    let edge = smoothstep(cut, cut + MASK_SOFT, mask);
    return float4(lerp(bed, water, min(shore, edge)), 1.0);
}



[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    let world = wp_input.world;
    let steep = max(normalize(wp_naval_camera_camera.position - world).y, 0.02);
    let behind = behind_at(int2(wp_input.clip.xy), world, wp_input.depth.x);
    if (cut_away(mask_at(world), wp_input.depth.y, behind, steep)) {
        discard;
    }
    return wp_naval_motion_motion_response(0.3);
}

func wp_array_b7a4d0e81d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2, a6: float2, a7: float2, a8: float2, a9: float2) -> float2[10] { var a: float2[10] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9}; return a; }
#include "djk_shared/helpers__wp_array_3ae58f7b00_f7df8de479f8.slang"
#include "djk_shared/helpers__wp_array_6e5ea2a2e1_97ce708b6825.slang"
