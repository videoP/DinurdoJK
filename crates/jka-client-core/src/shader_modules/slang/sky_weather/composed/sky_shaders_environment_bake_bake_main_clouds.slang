// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.environment_bake.wgsl.bake_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float DjkArray_float_3[3];
DjkArray_float_3 make_DjkArray_float_3(float a0, float a1, float a2) { DjkArray_float_3 result = {a0, a1, a2}; return result; }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

static const uint SEA_SAMPLES = 64u;
typedef float4 DjkArray_float4_SEA_SAMPLES[SEA_SAMPLES];

groupshared DjkArray_float4_SEA_SAMPLES sea_light;

static const float naval_sky_common_PI = 3.141592653589793;
#include "djk_shared/interface__DensityProfileLayer_d7b1c3602195.slang"

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;
#include "djk_shared/interface__SkyUniforms_b50fcbce01fb.slang"

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

static const float SEA_HEIGHT = 0.002;

float3 camera_km() {
    return float3(0.0, air.bottom_radius + max(sky.camera_height, SEA_HEIGHT), 0.0);
}

float3 sea_km() {
    return float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
}
#include "djk_shared/helpers__horizon_cosine_0debd69ca110.slang"

static const float HORIZON_HOLD = 0.002;
#include "djk_shared/helpers__held_2b374d017538.slang"

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float GRADE_KNEE = 0.45;

static const float GRADE_CEILING = 0.95;
#include "djk_shared/helpers__shoulder_99624d4dddaf.slang"
#include "djk_shared/interface__Scattered_7868513c00b3.slang"

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

bool naval_sky_bruneton_ray_intersects_ground(AtmosphereParameters atmosphere, float r, float mu) {
    return mu < 0.0 && r * r * (mu * mu - 1.0) + atmosphere.bottom_radius * atmosphere.bottom_radius >= 0.0;
}

float clamp_distance(float d) {
    return max(d, 0.0);
}
#include "djk_shared/atmosphere__distance_to_top_atmosphere_boundary_0505d8530bcd.slang"

static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;

static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
#include "djk_shared/atmosphere__get_transmittance_texture_uv_from_r_mu_537d495c4e34.slang"
#include "djk_shared/interface__Combined_9d523e9c5f61.slang"

static const int SCATTERING_TEXTURE_R_SIZE = 32;

static const int SCATTERING_TEXTURE_MU_SIZE = 128;

static const int SCATTERING_TEXTURE_MU_S_SIZE = 32;
#include "djk_shared/materials__get_scattering_texture_uvwz_from_r_mu_mu_s_nu_baf05f0f368e.slang"

static const int SCATTERING_TEXTURE_NU_SIZE = 8;
#include "djk_shared/helpers__get_combined_scattering_cac380a6911f.slang"

float clamp_cosine(float mu) {
    return clamp(mu, -1.0, 1.0);
}
#include "djk_shared/atmosphere__get_transmittance_720980207714.slang"

Scattered get_sky_radiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float3 camera_in, float3 view_ray, float shadow_length, float3 sun_direction) {
    var camera = camera_in;

    var r = length(camera);
    var rmu = dot(camera, view_ray);

    let distance_to_top = -rmu - safe_sqrt(rmu * rmu - r * r + atmosphere.top_radius * atmosphere.top_radius);

    if (distance_to_top > 0.0) {
        camera = camera + view_ray * distance_to_top;
        r = atmosphere.top_radius;
        rmu += distance_to_top;
    } else if (r > atmosphere.top_radius) {

        return make_Scattered(float3(0.0), float3(0.0), float3(0.0), float3(1.0));
    }
    let mu = rmu / r;
    let mu_s = dot(camera, sun_direction) / r;
    let nu = dot(view_ray, sun_direction);
    let ray_r_mu_intersects_ground = naval_sky_bruneton_ray_intersects_ground(atmosphere, r, mu);

    let transmittance = select(ray_r_mu_intersects_ground, float3(0.0), get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
    if (shadow_length == 0.0) {
        let c = get_combined_scattering(
            atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
            linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
        return make_Scattered(max(c.scattering - c.higher_order, float3(0.0)), c.higher_order, c.single_mie, transmittance);
    }

    let d = shadow_length;
    let r_p = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_p = (r * mu + d) / r_p;
    let mu_s_p = (r * mu_s + d * nu) / r_p;
    let c = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r_p, mu_p, mu_s_p, nu, ray_r_mu_intersects_ground);
    let shadow_transmittance = get_transmittance(
        atmosphere, transmittance_texture, r, mu, shadow_length, ray_r_mu_intersects_ground);
    let single = max(c.scattering - c.higher_order, float3(0.0));
    return make_Scattered(single * shadow_transmittance, c.higher_order, c.single_mie * shadow_transmittance, transmittance);
}

[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table;

[[vk::binding(2, 1)]] Texture3D<float4> scattering_table;

[[vk::binding(3, 1)]] Texture3D<float4> single_mie_table;

[[vk::binding(4, 1)]] Texture3D<float4> higher_order_table;

[[vk::binding(6, 1)]] SamplerState linear_clamp;

static const float3 SUN_TINT = float3(0.8544714731, 0.9810456685, 1.0178296435);

static const float naval_sky_bruneton_PI = 3.14159265358979323846;
#include "djk_shared/helpers__rayleigh_phase_function_ec571d7ee847.slang"
#include "djk_shared/helpers__aerosol_phase_8f3e206e85c6.slang"
#include "djk_shared/helpers__scattered_along_75bd2a93de12.slang"

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float GRADE_FLOOR_HORIZON = 0.5;
#include "djk_shared/helpers__night_floor_091a3e0e1c96.slang"
#include "djk_shared/helpers__dome_sky_1c7caa7a5bf9.slang"

float3 sky_radiance(float3 direction, bool from_sea) {
    return dome_sky(direction, from_sea, 0.0);
}

static const float SEA_LIGHT_RADIUS = 1500.0;
#include "djk_shared/simulation__CloudUniforms_1d9b6cdf12b9.slang"

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;
#include "djk_shared/helpers__world_to_planet_8db5cb57f2e3.slang"
#include "djk_shared/helpers__ray_sphere_second_47f01b24ef6a.slang"

static const int BAKE_SUN_STEPS = 6;
#include "djk_shared/helpers__planet_to_world_a6879ea8b11f.slang"

[[vk::binding(1, 2)]] Texture2D<float4> local_weather;

[[vk::binding(7, 2)]] SamplerState repeat_sampler;
#include "djk_shared/helpers__shape_altering_b7b49e405d4d.slang"

[[vk::binding(4, 2)]] Texture2D<float4> turbulence_map;

[[vk::binding(2, 2)]] Texture3D<float4> shape_volume;

[[vk::binding(3, 2)]] Texture3D<float4> detail_volume;

static const float WISP_MEAN = 0.17;

static const float BUMP_MEAN = 0.35;

static const float CARVE_CONTRAST = 0.47;

static const float BILLOW_MEAN = 0.29;
#include "djk_shared/helpers__detail_erosion_6a23c561ac8c.slang"

static const float DETAIL_SIZE = 128.0;

static const float DETAIL_STEP_SHARE = 0.125;

static const float DETAIL_PIXEL_SHARE = 0.5;

static const float DETAIL_COARSE_LOD = 3.0;
#include "djk_shared/helpers__detail_lod_378bb165496d.slang"

float clouds_bake_light(float3 origin, float3 toward) {
    if (clouds.state.z < 0.5 || toward.y <= 0.0) {
        return 1.0;
    }
    let ground = world_to_planet(origin);
    let enter = max(ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.w), 0.0);
    let leave = ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.z);
    var optical_depth = 0.0;
    if (leave > enter) {
        let step_size = (leave - enter) / float(BAKE_SUN_STEPS);
        for (var i = 0; i < BAKE_SUN_STEPS; i++) {
            let position = ground + toward * (enter + (float(i) + 0.5) * step_size);
            let uv = weather_uv(position);
            let weather = sample_weather(uv, length(position) - clouds.sun.w, 0.0, true);
            if (any(weather.density > float4(clouds.shadow_march.w))) {
                optical_depth += sample_media(weather, position, uv, 0.0, 0.5).extinction * step_size;
            }
        }
    }
    return lerp(1.0, exp(-optical_depth), clouds.bake.y);
}

float4 sea_light_sample(uint index) {
    let u = float2((float(index) + 0.5) / float(SEA_SAMPLES), float(reversebits(index)) * 2.3283064365386963e-10);
    let angle = 2.0 * naval_sky_common_PI * u.y;
    let across = float2(cos(angle), sin(angle));
    let sine = sqrt(u.x);
    let sky_light = sky_radiance(float3(across.x * sine, sqrt(1.0 - u.x), across.y * sine), true);
    var through = 1.0;
    let at = sky.camera_position.xz + across * (SEA_LIGHT_RADIUS * sine);
    through = clouds_bake_light(float3(at.x, 0.0, at.y), normalize(sky.light_direction));
    return float4(sky_light, through);
}

struct BakeParams {
    uint face_size;
    uint first_row;
    uint last_row;
    float texel_angle;
};

[[vk::binding(1, 3)]] ConstantBuffer<BakeParams> bake;
#include "djk_shared/materials__cube_uv_direction_d7afb7253abb.slang"

static const float HORIZON_EDGE = 0.0047;
#include "djk_shared/atmosphere__transmittance_to_space_bb64906ae031.slang"

static const float DISC_RADIUS = 0.01224744871391589;
#include "djk_shared/helpers__moon_glow_81bed8ee15e3.slang"

[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map;

[[vk::binding(10, 1)]] SamplerState milky_way_sampler;

static const float MILKY_WAY_ENCODING = 2.0;
#include "djk_shared/helpers__milky_way_ecad5cfd0fba.slang"

static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);
#include "djk_shared/lighting__celestial_diffuse_radiance_914c298f5f5a.slang"

static const float3 REC709 = float3(0.2126, 0.7152, 0.0722);

bool naval_clouds_march_ray_intersects_ground(float3 origin, float3 direction) {
    let r = length(origin);
    let mu = dot(origin, direction) / r;
    let bottom = clouds.sun.w;
    return mu < 0.0 && r * r * (mu * mu - 1.0) + bottom * bottom >= 0.0;
}

struct Intersections {
    float4 first;
    float4 second;
};
#include "djk_shared/helpers__make_Intersections_1ef3b6a8a91f.slang"

struct SunSky {
    float3 sun;
    float3 skylight;
};
SunSky make_SunSky(float3 a0, float3 a1) { SunSky result; result.sun = a0; result.skylight = a1; return result; }
#include "djk_shared/lighting__FrameLight_63fc399d5535.slang"

struct SunAndSky {
    float3 sun;
    float3 skylight;
};
SunAndSky make_SunAndSky(float3 a0, float3 a1) { SunAndSky result; result.sun = a0; result.skylight = a1; return result; }

static const int IRRADIANCE_TEXTURE_WIDTH = 64;

static const int IRRADIANCE_TEXTURE_HEIGHT = 16;
#include "djk_shared/lighting__get_irradiance_texture_uv_from_r_mu_s_99cff127482c.slang"
#include "djk_shared/atmosphere__get_transmittance_to_sun_b7cbd7245988.slang"
#include "djk_shared/lighting__get_sun_and_sky_scalar_irradiance_413399c3f72e.slang"

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;
#include "djk_shared/lighting__sun_sky_scalar_irradiance_cdf44508b4ba.slang"

static const float PI2 = 6.283185307179586;
#include "djk_shared/lighting__key_scalar_irradiance_12aa568f645d.slang"

static const float METER_TO_KM = 0.001;

FrameLight frame_light(float3 camera) {
    let up = normalize(camera);

    let radii = clouds.sun.w + max(clouds.heights.xy, float2(0.0));
    return make_FrameLight(
        key_scalar_irradiance(camera * METER_TO_KM),
        key_scalar_irradiance(up * radii.x * METER_TO_KM),
        key_scalar_irradiance(up * radii.y * METER_TO_KM));
}

struct RayLight {
    float forward;
    float body;
    float3 later;
    float edge;
    float cos_theta;
};
RayLight make_RayLight(float a0, float a1, float3 a2, float a3, float a4) { RayLight result; result.forward = a0; result.body = a1; result.later = a2; result.edge = a3; result.cos_theta = a4; return result; }

static const float RECIPROCAL_PI4 = 0.07957747154594767;
#include "djk_shared/interface__henyey_greenstein_70ca9cce22b5.slang"

static const float SILVER_INTENSITY = 0.7;

static const float SILVER_ANISOTROPY = 0.8;

static const float OCTAVE_CONTRIBUTION = 0.8;

static const float OCTAVE_PHASE_ATTENUATION = 0.6;
#include "djk_shared/helpers__phase_function_b0872d24f0a9.slang"

float light_depth(float extinction, float stretch) {
    let depth = extinction * stretch;
    if (depth < 0.05) {
        return stretch * (0.5 - depth / 12.0);
    }
    let through = exp(-depth);
    return (1.0 - (1.0 + depth) * through) / ((1.0 - through) * extinction);
}

float remap_clamped(float x, float min1, float max1) {
    let width = max1 - min1;
    return clamp((x - min1) / select(abs(width) < 1e-7, 1e-7, width), 0.0, 1.0);
}

SunSky clouds_sun_sky_irradiance(float3 position, float height, FrameLight light) {
    if (clouds.switches.w > 0.5) {
        return key_scalar_irradiance(position * METER_TO_KM);
    }
    let alpha = remap_clamped(height, clouds.heights.x, clouds.heights.y);
    return make_SunSky(lerp(light.lowest.sun, light.highest.sun, alpha), lerp(light.lowest.skylight, light.highest.skylight, alpha));
}

float bake_sun_optical_depth(float3 position, float mip_level) {
    let sun = clouds.sun.xyz;
    let top = clouds.sun.w + clouds.heights.z;
    let b = dot(position, sun);
    let reach = -b + sqrt(max(b * b - dot(position, position) + top * top, 0.0));
    if (reach <= 0.0) {
        return 0.0;
    }
    let step_size = reach / float(BAKE_SUN_STEPS);
    var depth = 0.0;
    for (var i = 0; i < BAKE_SUN_STEPS; i++) {
        let djk_point = position + sun * ((float(i) + 0.5) * step_size);
        let uv = weather_uv(djk_point);
        let weather = sample_weather(uv, length(djk_point) - clouds.sun.w, mip_level, true);
        if (!any(weather.density > float4(clouds.march_limits.y))) {
            continue;
        }
        depth += sample_media(weather, djk_point, uv, mip_level, 0.5).extinction * step_size;
    }
    return depth;
}

static const float LAYER_BODY_DEPTH = 8.0;
#include "djk_shared/helpers__layer_bodies_0fec7c042442.slang"

static const float OCTAVE_ATTENUATION = 0.7;

static const float EDGE_ALBEDO = 0.0;

static const float EDGE_DEPTH = 0.8;
#include "djk_shared/helpers__edge_ramp_34e3206759e5.slang"

static const int SLAB_OCTAVES = 8;
#include "djk_shared/helpers__later_slab_octaves_327cd198a614.slang"

static const float VEIL_FORWARD = 0.5;
#include "djk_shared/helpers__sun_scattering_8357e24846d3.slang"

struct ColumnAbove {
    float optical_depth;
    float closed;
};
ColumnAbove make_ColumnAbove(float a0, float a1) { ColumnAbove result; result.optical_depth = a0; result.closed = a1; return result; }

bool any_deck() {
    return any(clouds.layer_slabs > float4(0.0));
}

static const float SHAPE_FILL = 0.5;
#include "djk_shared/helpers__column_above_6c305e774a32.slang"

static const float AMBIENT_FLOOR = 0.4;
#include "djk_shared/helpers__sky_occlusion_b74a991782e7.slang"

static const float SLAB_DIFFUSION = 0.1125;
#include "djk_shared/lighting__deck_skylight_3baa85b26edb.slang"

struct SkyLight {
    float3 radiance;
    float3 transmittance;
};
SkyLight make_SkyLight(float3 a0, float3 a1) { SkyLight result; result.radiance = a0; result.transmittance = a1; return result; }

float3 closest_point_on_ray(float3 camera, float3 djk_point) {
    let ray = djk_point - camera;
    let t = clamp(-dot(camera, ray) / dot(ray, ray), 0.0, 1.0);
    return camera + t * ray;
}

struct Clipped {
    float3 camera;
    float3 djk_point;
    bool below;
};
Clipped make_Clipped(float3 a0, float3 a1, bool a2) { Clipped result; result.camera = a0; result.djk_point = a1; result.below = a2; return result; }

float2 ray_sphere_intersections(float3 camera, float3 direction, float radius) {
    let b = 2.0 * dot(direction, camera);
    let c = dot(camera, camera) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    let q = sqrt(discriminant);
    return float2(-b - q, -b + q) * 0.5;
}

Clipped clip_at_bottom_atmosphere(AtmosphereParameters atmosphere, float3 view_ray, float3 camera, float3 djk_point) {
    let bottom_radius = atmosphere.bottom_radius;
    let camera_below = length(camera) < bottom_radius;
    let point_below = length(djk_point) < bottom_radius;
    let t = ray_sphere_intersections(camera, view_ray, bottom_radius);
    let intersection = camera + view_ray * select(camera_below, t.y, t.x);
    return make_Clipped(
        select(camera_below, intersection, camera),
        select(point_below, intersection, djk_point),
        camera_below && point_below);
}

Scattered get_sky_radiance_to_point(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float3 camera_in, float3 point_in, float shadow_length, float3 sun_direction) {
    let none = make_Scattered(float3(0.0), float3(0.0), float3(0.0), float3(1.0));

    if (length(closest_point_on_ray(camera_in, point_in)) > atmosphere.top_radius) {
        return none;
    }
    let view_ray = normalize(point_in - camera_in);
    let clipped = clip_at_bottom_atmosphere(atmosphere, view_ray, camera_in, point_in);
    if (clipped.below) {
        return none;
    }
    var camera = clipped.camera;
    let djk_point = clipped.djk_point;

    var r = length(camera);
    var rmu = dot(camera, view_ray);
    let distance_to_top = -rmu - safe_sqrt(rmu * rmu - r * r + atmosphere.top_radius * atmosphere.top_radius);
    if (distance_to_top > 0.0) {
        camera = camera + view_ray * distance_to_top;
        r = atmosphere.top_radius;
        rmu += distance_to_top;
    }

    var mu = rmu / r;
    let mu_s = dot(camera, sun_direction) / r;
    let nu = dot(view_ray, sun_direction);
    var d = length(djk_point - camera);
    let ray_r_mu_intersects_ground = naval_sky_bruneton_ray_intersects_ground(atmosphere, r, mu);

    if (!ray_r_mu_intersects_ground) {
        let mu_horizon = -safe_sqrt(1.0 - (atmosphere.bottom_radius * atmosphere.bottom_radius) / (r * r));
        mu = max(mu, mu_horizon + 0.004);
    }

    let transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground);
    let c = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r, mu, mu_s, nu, ray_r_mu_intersects_ground);

    d = max(d - shadow_length, 0.0);
    let r_p = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_p = (r * mu + d) / r_p;
    let mu_s_p = (r * mu_s + d * nu) / r_p;
    let c_p = get_combined_scattering(
        atmosphere, scattering_texture, single_mie_scattering_texture, higher_order_scattering_texture,
        linear_sampler, r_p, mu_p, mu_s_p, nu, ray_r_mu_intersects_ground);

    var shadow_transmittance = transmittance;
    if (shadow_length > 0.0) {

        shadow_transmittance = get_transmittance(atmosphere, transmittance_texture, r, mu, d, ray_r_mu_intersects_ground);
    }

    let single = max(c.scattering - c.higher_order, float3(0.0));
    let single_p = max(c_p.scattering - c_p.higher_order, float3(0.0));
    var single_mie = c.single_mie - shadow_transmittance * c_p.single_mie;

    single_mie = single_mie * smoothstep(0.0, 0.01, mu_s);
    return make_Scattered(
        single - shadow_transmittance * single_p,
        c.higher_order - transmittance * c_p.higher_order,
        single_mie,
        transmittance);
}
#include "djk_shared/lighting__sky_radiance_to_point_56d1a2e1ec44.slang"

float4 apply_aerial_perspective(float3 camera, float3 front, float shadow_length, float4 color) {
    let air = sky_radiance_to_point(camera * METER_TO_KM, front * METER_TO_KM, shadow_length * METER_TO_KM);
    return float4(color.rgb * air.transmittance + air.radiance * color.a, color.a);
}

float4 clouds_bake(float3 origin, float3 direction) {
    if (clouds.state.z < 0.5) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let start = world_to_planet(origin);
    if (naval_clouds_march_ray_intersects_ground(start, direction)) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let spheres = ray_spheres(start, direction, clouds.sun.w + float4(0.0, clouds.heights.x, clouds.heights.y, 0.0));
    let near = max(spheres.second.y, 0.0);
    let far = min(spheres.second.z, clouds.march.w);
    if (far <= near) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let steps = max(int(clouds.bake.x), 1);
    let step_size = (far - near) / float(steps);
    let light = frame_light(start);
    let ray = ray_light(dot(clouds.sun.xyz, direction));
    var radiance = float3(0.0);
    var transmittance = 1.0;
    var weighted_distance_sum = 0.0;
    var transmittance_sum = 0.0;
    for (var i = 0; i < steps; i++) {
        let distance = near + (float(i) + 0.5) * step_size;
        let position = start + direction * distance;
        let height = length(position) - clouds.sun.w;
        let uv = weather_uv(position);
        let mip_level = log2(1.0 + distance * 1e-5);
        let weather = sample_weather(uv, height, mip_level, false);
        if (!any(weather.density > float4(clouds.march_limits.y))) {
            continue;
        }
        let media = sample_media(weather, position, uv, mip_level, 0.5);
        if (media.extinction <= clouds.march_limits.z) {
            continue;
        }
        let step_transmittance = exp(-media.extinction * step_size);
        let opacity = 1.0 - transmittance * float2(1.0, step_transmittance);

        var lit = position;
        var lit_height = height;
        var lit_uv = uv;
        let slab = dot(clouds.layer_slabs, media.weight);
        if (slab > 0.0) {
            let from_start = lerp(0.5 * step_size, light_depth(media.extinction, step_size), slab);
            lit = start + direction * (near + float(i) * step_size + from_start);
            lit_height = length(lit) - clouds.sun.w;
            lit_uv = weather_uv(lit);
        }

        let irradiance = clouds_sun_sky_irradiance(lit, lit_height, light);
        let toward_sun = bake_sun_optical_depth(lit, mip_level);
        var source = irradiance.sun * sun_scattering(toward_sun, opacity, media, ray);
        var column = make_ColumnAbove(0.0, 0.0);
        if (any_deck()) {
            column = column_above(lit_uv, lit_height, mip_level);
        }
        source += sky_light(irradiance, weather, media, column, normalize(lit)) * RECIPROCAL_PI4 * clouds.scattering.x;
        source *= media.scattering;
        radiance += transmittance * (source - source * step_transmittance) / max(media.extinction, 1e-7);
        transmittance *= step_transmittance;
        weighted_distance_sum += distance * transmittance;
        transmittance_sum += transmittance;
        if (transmittance <= clouds.march_limits.w) {
            break;
        }
    }
    if (transmittance_sum <= 0.0) {
        return float4(radiance, transmittance);
    }
    let front = start + direction * (weighted_distance_sum / transmittance_sum);
    let color = apply_aerial_perspective(start, front, 0.0, float4(radiance, 1.0 - transmittance));
    return float4(color.rgb, transmittance);
}

static const float WATER_F0 = 0.02;

float schlick(float cosine) {
    let grazing = 1.0 - clamp(cosine, 0.0, 1.0);
    let grazing2 = grazing * grazing;
    return WATER_F0 + grazing2 * grazing2 * grazing * (1.0 - WATER_F0);
}

static const float3 WATER_BODY = float3(0.003, 0.015, 0.035);

static const float SEA_SLOPE_VARIANCE = 0.039;
#include "djk_shared/helpers__smith_lambda_01c0d84df0b3.slang"

static const float GLITTER_HORIZON = 0.26;
#include "djk_shared/helpers__sea_fcde17ae297c.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void bake_main(uint3 id : SV_DispatchThreadID, uint index : SV_GroupIndex) {
    sea_light[index] = sea_light_sample(index);
    GroupMemoryBarrierWithGroupSync();
    let s = bake.face_size;
    let row = id.y + bake.first_row;
    if (id.x >= 3u * s || row >= min(2u * s, bake.last_row)) {
        return;
    }
    let face = float(id.x / s + 3u * (row / s));
    let local = float2(float(id.x % s), float(row % s));

    let uv = (local - 0.5) / float(s - 2u);
    let direction = normalize(cube_uv_direction(uv, face));
    float3 color = {};

    float clear = {};
    if (direction.y >= 0.0) {
        let sky_light = dome(direction);
        clear = dot(sky_light, REC709);
        let origin = float3(sky.camera_position.x, 0.0, sky.camera_position.z);
        let clouds = clouds_bake(origin, direction);
        color = sky_light * clouds.a + clouds.rgb;
    } else {
        var mean = float4(0.0);
        for (var i = 0u; i < SEA_SAMPLES; i++) {
            mean += sea_light[i];
        }
        mean /= float(SEA_SAMPLES);
        let sky_irradiance = mean.rgb * naval_sky_common_PI;
        color = sea(direction, sky_irradiance, mean.a);
        clear = dot(sea(direction, sky_irradiance, 1.0), REC709);
    }
    djk_store(atlas, uint2(id.x, row), float4(color, clear));
}
