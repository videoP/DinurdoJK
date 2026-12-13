// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.aerial.wgsl.aerial_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float DjkArray_float_128[128];
typedef float3 DjkArray_float3_128[128];
typedef float2 DjkArray_float2_128[128];
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
uint3 djk_dimensions(RWTexture3D<float4> tex) { uint w,h,d; tex.GetDimensions(w,h,d); return uint3(w,h,d); }
void djk_store(RWTexture3D<float4> tex, int3 coord, float4 val) { tex[coord] = val; }
#include "djk_shared/helpers__djk_dimensions_65d0cf2daef2.slang"
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
#include "djk_shared/helpers__djk_dimensions_227fbbb808fd.slang"
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

static const uint SLICES = 32u;

groupshared DjkArray_float_128 shade_taps;

[[vk::binding(0, 3)]] Texture2D<float4> shadow_map;

[[vk::binding(1, 3)]] SamplerState shadow_sampler;

[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> sky_out;

struct AerialParams {
    row_major float4x4 inverse_view_projection;
    float4 eye;
    float4 haze;
    float4 phase;
    float4 view;
};

[[vk::binding(0, 0)]] ConstantBuffer<AerialParams> params;

float lobe_share(float g, float mu) {
    if (abs(g) < 1e-3) {
        return 0.5 * (1.0 - mu);
    }
    return (1.0 - g * g) / (2.0 * g) * (1.0 / (1.0 - g) - rsqrt(1.0 + g * g - 2.0 * g * mu));
}
#include "djk_shared/interface__SkyEnvironment_66e9ff1fee45.slang"

static const float CUBEUV_R1 = 0.8;

static const float CUBEUV_R0 = 1.0;

static const float CUBEUV_M1 = -1.0;

static const float CUBEUV_M0 = -2.0;

static const float CUBEUV_R4 = 0.4;

static const float CUBEUV_M4 = 2.0;

static const float CUBEUV_R5 = 0.305;

static const float CUBEUV_M5 = 3.0;

static const float CUBEUV_R6 = 0.21;

static const float CUBEUV_M6 = 4.0;
#include "djk_shared/materials__cube_uv_roughness_to_mip_eb4bab556597.slang"
#include "djk_shared/materials__cube_uv_face_70aa88027d7c.slang"

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/materials__cube_uv_face_uv_be678cf44818.slang"

static const float CUBEUV_MIN_TILE_SIZE = 16.0;
#include "djk_shared/materials__cube_uv_texel_6638ad65243a.slang"
#include "djk_shared/lighting__env_radiance_and_clear_15efaca32cbb.slang"
#include "djk_shared/lighting__env_radiance_b2c6753c03dd.slang"

[[vk::binding(0, 2)]] Texture2D<float4> env_atlas;

[[vk::binding(1, 2)]] SamplerState env_sampler;

[[vk::binding(2, 2)]] ConstantBuffer<SkyEnvironment> env;

float3 sky_on_haze(float3 direction) {
    let g = params.phase.x;

    let within_25 = lobe_share(g, 0.9063078);
    let within_75 = lobe_share(g, 0.2588190);
    let within_135 = lobe_share(g, -0.7071068);
    let level = select(abs(direction.y) > 0.999, float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0));
    let across = normalize(cross(direction, level));
    let up = cross(across, direction);

    var near = float3(0.0);
    var far = float3(0.0);
    for (var i = 0u; i < 4u; i++) {
        let angle = float(i) * 1.5707963;
        let side = across * cos(angle) + up * sin(angle);
        near += env_radiance(env_atlas, env_sampler, env, direction * 0.6427876 + side * 0.7660444, 1.0);
        far += env_radiance(env_atlas, env_sampler, env, direction * -0.2588190 + side * 0.9659258, 1.0);
    }
    return within_25 * env_radiance(env_atlas, env_sampler, env, direction, 0.4)
        + (within_75 - within_25) * 0.25 * near
        + (within_135 - within_75) * 0.25 * far
        + (1.0 - within_135) * env_radiance(env_atlas, env_sampler, env, -direction, 1.0);
}

static const float AERIAL_NEAR = 20.0;

static const float AERIAL_FAR = 450000.0;

static const float AERIAL_SLICES = 32.0;

float aerial_slice_distance(float k) {
    return AERIAL_NEAR * pow(AERIAL_FAR / AERIAL_NEAR, k / (AERIAL_SLICES - 1.0));
}
#include "djk_shared/interface__DensityProfileLayer_d7b1c3602195.slang"

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;

float get_layer_density(DensityProfileLayer layer, float altitude) {
    let density = layer.exp_term * exp(layer.exp_scale * altitude) + layer.linear_term * altitude + layer.constant_term;
    return clamp(density, 0.0, 1.0);
}

float get_profile_density(DensityProfile profile, float altitude_in) {

    let altitude = max(altitude_in, 0.0);
    if (altitude < profile.lower.width) {
        return get_layer_density(profile.lower, altitude);
    }
    return get_layer_density(profile.upper, altitude);
}

static const float METER_TO_KM = 0.001;

float haze_extinction() {
    let atmosphere = air.rayleigh_scattering.y * get_profile_density(air.rayleigh_density, 0.0)
        + air.mie_extinction.y * get_profile_density(air.mie_density, 0.0)
        + air.absorption_extinction.y * get_profile_density(air.absorption_density, 0.0);
    return max(params.haze.x - params.view.x * atmosphere * METER_TO_KM, 0.0);
}

struct Stretch {
    float3 scatter;
    float3 transmittance;
    float haze;
    float atmosphere;
    float2 weights;
};
Stretch make_Stretch(float3 a0, float3 a1, float a2, float a3, float2 a4) { Stretch result; result.scatter = a0; result.transmittance = a1; result.haze = a2; result.atmosphere = a3; result.weights = a4; return result; }

Stretch empty_stretch() {
    return make_Stretch(float3(0.0), float3(1.0), 1.0, 1.0, float2(0.0));
}

static const uint STEPS = 4u;
#include "djk_shared/interface__SkyUniforms_b50fcbce01fb.slang"

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

float3 planet_km(float3 position) {
    let camera = sky.camera_position;
    return float3(
        (position.x - camera.x) / 1000.0,
        position.y / 1000.0 + air.bottom_radius,
        (position.z - camera.z) / 1000.0);
}

float haze_density(float height) {
    let h = max(height, 0.0);
    let top = params.haze.y;
    if (h <= top) {
        return exp(-h / params.haze.z);
    }
    return exp(-top / params.haze.z) * exp(-(h - top) / params.haze.w);
}

struct AtmosphereAt {
    float3 extinction;
    float3 scattering_rgb;
    float scattering;
};
AtmosphereAt make_AtmosphereAt(float3 a0, float3 a1, float a2) { AtmosphereAt result; result.extinction = a0; result.scattering_rgb = a1; result.scattering = a2; return result; }

AtmosphereAt atmosphere_at(float height_km) {
    let rayleigh = get_profile_density(air.rayleigh_density, height_km);
    let mie = get_profile_density(air.mie_density, height_km);
    let ozone = get_profile_density(air.absorption_density, height_km);
    let extinction = air.rayleigh_scattering * rayleigh + air.mie_extinction * mie + air.absorption_extinction * ozone;
    let scattering = air.rayleigh_scattering * rayleigh + air.mie_scattering * mie;
    let seen = params.view.x * METER_TO_KM;
    return make_AtmosphereAt(extinction * seen, scattering * seen, scattering.y * seen);
}

struct CloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
};

static const float EXTENT = 40000.0;

float3 shadow_uv(CloudShadow params, float3 position) {
    let sun = params.sun_direction;
    let ground = position.xz - sun.xz * (position.y / max(sun.y, 0.02));
    let edge = max(abs(ground.x - params.camera.x), abs(ground.y - params.camera.y)) / (EXTENT / 2.0);
    return float3((ground - params.wind_offset) / EXTENT, edge);
}

[[vk::binding(2, 3)]] ConstantBuffer<CloudShadow> shadow;

static const float EDGE = 0.15;

float clear_berth(CloudShadow params, float3 position, float shadow) {
    if (params.clearing.w <= 0.0) {
        return shadow;
    }
    let clear = 1.0 - smoothstep(params.clearing.z, params.clearing.w, distance(position.xz, params.clearing.xy));
    return lerp(shadow, 1.0, clear);
}

float cloud_light(float3 position, float mean) {
    let at = shadow_uv(shadow, position);
    let t = clamp((at.z - 1.0) / -EDGE, 0.0, 1.0);
    let inside = t * t * (3.0 - 2.0 * t);
    let raw = shadow_map.SampleLevel(shadow_sampler, at.xy, 0.0).r;
    let shaded = lerp(1.0, lerp(mean, raw, inside), shadow.strength * shadow.enabled);
    return clear_berth(shadow, position, shaded);
}

float air_light(float3 position, float height, float mean) {
    let top = params.phase.w;
    if (height >= top) {
        return 1.0;
    }
    let bottom = params.phase.z;
    return lerp(cloud_light(position, mean), 1.0, clamp((height - bottom) / max(top - bottom, 1.0), 0.0, 1.0));
}

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

float clamp_distance(float d) {
    return max(d, 0.0);
}
#include "djk_shared/atmosphere__distance_to_top_atmosphere_boundary_0505d8530bcd.slang"

static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;

static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
#include "djk_shared/atmosphere__get_transmittance_texture_uv_from_r_mu_537d495c4e34.slang"
#include "djk_shared/atmosphere__get_transmittance_to_sun_b7cbd7245988.slang"

[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table;

static const float naval_sky_common_PI = 3.141592653589793;

float haze_path(float height, float mu) {
    let bottom = air.bottom_radius * 1000.0;
    let h = max(height, 0.0);
    let r = bottom + h;
    let top = params.haze.y;
    let scale = params.haze.z;
    let taper = params.haze.w;
    if (h < top) {
        let r_top = bottom + top;
        let lower = scale * (exp(-h / scale) - exp(-top / scale)) / max(mu, sqrt(2.0 * scale / (naval_sky_common_PI * r)));
        let across = r / r_top * sqrt(max(1.0 - mu * mu, 0.0));
        let mu_top = select(mu > 0.0, sqrt(max(1.0 - across * across, 0.0)), 0.0);
        return lower + exp(-top / scale) * taper / max(mu_top, sqrt(2.0 * taper / (naval_sky_common_PI * r_top)));
    }
    return haze_density(h) * taper / max(mu, sqrt(2.0 * taper / (naval_sky_common_PI * r)));
}

static const float naval_sky_bruneton_PI = 3.14159265358979323846;

float mie_phase_function(float g, float nu) {
    let k = 3.0 / (8.0 * naval_sky_bruneton_PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + nu * nu) / pow(1.0 + g * g - 2.0 * g * nu, 1.5);
}

float3 body_light(float3 djk_point, float height, float3 direction, float3 body, float3 scale, float beam_extinction) {
    let r = max(length(djk_point), air.bottom_radius + 1e-6);
    let mu = dot(djk_point, body) / length(djk_point);
    let through_air = air.solar_irradiance * get_transmittance_to_sun(air, transmittance_table, r, mu) * scale;
    return through_air * exp(-beam_extinction * haze_path(height, mu)) * mie_phase_function(params.phase.x, dot(direction, body));
}

float3 haze_source(float3 position, float3 direction, float extinction, float3 ambient, float lit) {
    let djk_point = planet_km(position);
    let height = (length(djk_point) - air.bottom_radius) * 1000.0;

    let beam = (1.0 - params.phase.y * params.phase.x) * extinction;
    var light = float3(0.0);
    if (sky.sun_active > 0.5) {
        light += body_light(djk_point, height, direction, sky.sun_direction, sky.direct_scale, beam);
    }
    if (sky.moon_active > 0.5) {
        light += body_light(djk_point, height, direction, sky.moon_direction, sky.moon_scale, beam);
    }
    return light * lit + ambient;
}

Stretch step_stretch(Stretch stretch, float3 direction, float distance, float span, float extinction_at_sea, float3 ambient, float shade_mean) {
    let position = params.eye.xyz + direction * distance;
    let height_km = length(planet_km(position)) - air.bottom_radius;
    let haze = extinction_at_sea * haze_density(height_km * 1000.0);
    let atmosphere = atmosphere_at(height_km);
    let extinction = atmosphere.extinction + float3(haze);
    let lit = air_light(position, height_km * 1000.0, shade_mean);

    var source = atmosphere.scattering_rgb * (1.0 - lit) * ambient;

    if (haze * span > 1e-6) {
        source += haze * params.phase.y * haze_source(position, direction, extinction_at_sea, ambient, lit);
    }
    var djk_out = stretch;
    djk_out.scatter += stretch.transmittance * source * (1.0 - exp(-extinction * span)) / max(extinction, float3(1e-12));

    let weight = atmosphere.scattering * stretch.atmosphere * span;
    djk_out.weights += float2(weight * stretch.haze * exp(-0.5 * haze * span) * lit, weight);
    djk_out.transmittance = stretch.transmittance * exp(-extinction * span);
    djk_out.haze = stretch.haze * exp(-haze * span);
    djk_out.atmosphere = stretch.atmosphere * exp(-atmosphere.extinction.y * span);
    return djk_out;
}

Stretch slice_interval(float3 direction, uint slice, float extinction_at_sea, float3 ambient, float shade_mean) {
    let start = select(slice > 0u, aerial_slice_distance(float(slice) - 1.0), 0.0);
    let end = aerial_slice_distance(float(slice));
    let span = (end - start) / float(STEPS);
    var stretch = empty_stretch();
    for (var s = 0u; s < STEPS; s++) {
        stretch = step_stretch(stretch, direction, start + (float(s) + 0.5) * span, span, extinction_at_sea, ambient, shade_mean);
    }
    return stretch;
}

groupshared DjkArray_float3_128 interval_scatter;

groupshared DjkArray_float3_128 interval_transmittance;

groupshared DjkArray_float_128 interval_haze;

groupshared DjkArray_float_128 interval_atmosphere;

groupshared DjkArray_float2_128 interval_weights;

void store_interval(uint cell, Stretch stretch) {
    interval_scatter[cell] = stretch.scatter;
    interval_transmittance[cell] = stretch.transmittance;
    interval_haze[cell] = stretch.haze;
    interval_atmosphere[cell] = stretch.atmosphere;
    interval_weights[cell] = stretch.weights;
}

Stretch join(Stretch earlier, Stretch later) {
    return make_Stretch(
        earlier.scatter + earlier.transmittance * later.scatter,
        earlier.transmittance * later.transmittance,
        earlier.haze * later.haze,
        earlier.atmosphere * later.atmosphere,
        earlier.weights + earlier.atmosphere * float2(earlier.haze * later.weights.x, later.weights.y));
}

[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture3D<float4> volume_out;
#include "djk_shared/helpers__horizon_cosine_0debd69ca110.slang"

static const float HORIZON_HOLD = 0.002;
#include "djk_shared/helpers__held_2b374d017538.slang"

static const float SEA_HEIGHT = 0.002;

float3 camera_km() {
    return float3(0.0, air.bottom_radius + max(sky.camera_height, SEA_HEIGHT), 0.0);
}

float sea_hit(float3 eye, float3 direction) {
    let b = dot(eye, direction);
    let ground = b * b - dot(eye, eye) + air.bottom_radius * air.bottom_radius;
    if (b < 0.0 && ground > 0.0) {
        return (-b - sqrt(ground)) * 1000.0;
    }
    return -1.0;
}

struct SkyLight {
    float3 radiance;
    float3 transmittance;
};
SkyLight make_SkyLight(float3 a0, float3 a1) { SkyLight result; result.radiance = a0; result.transmittance = a1; return result; }
#include "djk_shared/interface__Scattered_7868513c00b3.slang"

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
#include "djk_shared/helpers__ray_intersects_ground_58b66f3a5065.slang"

float clamp_radius(AtmosphereParameters atmosphere, float r) {
    return clamp(r, atmosphere.bottom_radius, atmosphere.top_radius);
}

float clamp_cosine(float mu) {
    return clamp(mu, -1.0, 1.0);
}

float3 get_transmittance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu, float d, bool ray_r_mu_intersects_ground) {
    let r_d = clamp_radius(atmosphere, sqrt(d * d + 2.0 * r * mu * d + r * r));
    let mu_d = clamp_cosine((r * mu + d) / r_d);
    if (ray_r_mu_intersects_ground) {
        return exp(-max(
            get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, -mu_d)
                - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, -mu),
            float3(0.0)));
    }
    return exp(-max(
        get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu)
            - get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r_d, mu_d),
        float3(0.0)));
}

struct Combined {
    float3 scattering;
    float3 single_mie;
    float3 higher_order;
};
Combined make_Combined(float3 a0, float3 a1, float3 a2) { Combined result; result.scattering = a0; result.single_mie = a1; result.higher_order = a2; return result; }

static const int SCATTERING_TEXTURE_R_SIZE = 32;

static const int SCATTERING_TEXTURE_MU_SIZE = 128;

static const int SCATTERING_TEXTURE_MU_S_SIZE = 32;
#include "djk_shared/materials__get_scattering_texture_uvwz_from_r_mu_mu_s_nu_baf05f0f368e.slang"

static const int SCATTERING_TEXTURE_NU_SIZE = 8;

Combined get_combined_scattering(AtmosphereParameters atmosphere, Texture3D<float4> scattering_texture, Texture3D<float4> single_mie_scattering_texture, Texture3D<float4> higher_order_scattering_texture, SamplerState linear_sampler, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {
    let uvwz = get_scattering_texture_uvwz_from_r_mu_mu_s_nu(atmosphere, r, mu, mu_s, nu, ray_r_mu_intersects_ground);
    let tex_coord_x = uvwz.x * float(SCATTERING_TEXTURE_NU_SIZE - 1);
    let tex_x = floor(tex_coord_x);
    let lerp = tex_coord_x - tex_x;
    let uvw_a = float3((tex_x + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let uvw_b = float3((tex_x + 1.0 + uvwz.y) / float(SCATTERING_TEXTURE_NU_SIZE), uvwz.z, uvwz.w);
    let scattering = scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    let single_mie = single_mie_scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + single_mie_scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    let higher_order = higher_order_scattering_texture.SampleLevel(linear_sampler, uvw_a, 0.0).rgb * (1.0 - lerp)
        + higher_order_scattering_texture.SampleLevel(linear_sampler, uvw_b, 0.0).rgb * lerp;
    return make_Combined(scattering, single_mie, higher_order);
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
    let ray_r_mu_intersects_ground = ray_intersects_ground(atmosphere, r, mu);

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

[[vk::binding(2, 1)]] Texture3D<float4> scattering_table;

[[vk::binding(3, 1)]] Texture3D<float4> single_mie_table;

[[vk::binding(4, 1)]] Texture3D<float4> higher_order_table;

[[vk::binding(6, 1)]] SamplerState linear_clamp;

static const float3 SUN_TINT = float3(0.8544714731, 0.9810456685, 1.0178296435);
#include "djk_shared/helpers__rayleigh_phase_function_ec571d7ee847.slang"
#include "djk_shared/helpers__aerosol_phase_8f3e206e85c6.slang"

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float GRADE_KNEE = 0.45;

static const float GRADE_CEILING = 0.95;
#include "djk_shared/helpers__shoulder_99624d4dddaf.slang"

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float GRADE_FLOOR_HORIZON = 0.5;
#include "djk_shared/helpers__night_floor_091a3e0e1c96.slang"
#include "djk_shared/lighting__sky_radiance_to_point_56d1a2e1ec44.slang"

float3 thinned(float3 transmittance) {
    let k = params.view.x;
    let opacity = 1.0 - clamp(transmittance, float3(0.0), float3(1.0));
    let thin = 1.0 - pow(clamp(transmittance, float3(1e-6), float3(1.0)), float3(k));
    return select(opacity < float3(1e-4), float3(k), thin / max(opacity, float3(1e-6)));
}

float sky_share(Stretch stretch) {
    return select(stretch.weights.y > 1e-12, stretch.weights.x / stretch.weights.y, stretch.haze);
}

static const float TAIL_TOP = 40.0;

float tail_top(float3 eye, float3 direction) {
    let b = dot(eye, direction);
    let top = air.bottom_radius + TAIL_TOP;
    return (-b + sqrt(max(b * b - dot(eye, eye) + top * top, 0.0))) * 1000.0;
}

static const float AERIAL_NEAR_M = 20.0;

static const uint TAIL_STEPS = 24u;

[shader("compute")]
[numthreads(2, 2, 32)]
void aerial_main(uint3 id : SV_DispatchThreadID, uint3 local : SV_GroupThreadID, uint index : SV_GroupIndex) {
    let column = local.x + local.y * 2u;
    let slice = local.z;
    let cell = column * SLICES + slice;

    let grid = float2(float(index % 16u) + 0.5, float(index / 16u) + 0.5) / float2(16.0, 8.0);
    shade_taps[index] = shadow_map.SampleLevel(shadow_sampler, grid, 0.0).r;
    GroupMemoryBarrierWithGroupSync();
    var shade_mean = 0.0;
    for (var i = 0u; i < 128u; i++) {
        shade_mean += shade_taps[i];
    }
    shade_mean /= 128.0;

    let size = float2(djk_dimensions(sky_out));
    let uv = (float2(id.xy) + 0.5) / size;
    let ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = mul(float4(ndc, 1.0, 1.0), params.inverse_view_projection);
    let direction = normalize(near.xyz / near.w - params.eye.xyz);
    let on = params.eye.w > 0.5;
    let ambient = sky_on_haze(direction);

    let end = aerial_slice_distance(float(slice));
    let extinction_at_sea = haze_extinction();
    var stretch = empty_stretch();
    if (on) {
        stretch = slice_interval(direction, slice, extinction_at_sea, ambient, shade_mean);
    }
    store_interval(cell, stretch);
    GroupMemoryBarrierWithGroupSync();

    var total = empty_stretch();
    let first = column * SLICES;
    for (var j = 0u; j <= slice; j++) {
        let k = first + j;
        total = join(total, make_Stretch(interval_scatter[k], interval_transmittance[k], interval_haze[k], interval_atmosphere[k], interval_weights[k]));
    }

    let texel = uint3(id.xy, slice);
    let through = uint3(id.xy, SLICES + slice);
    if (!on) {
        djk_store(volume_out, texel, float4(0.0));
        djk_store(volume_out, through, float4(0.0));
        if (slice == SLICES - 1u) {
            djk_store(sky_out, id.xy, float4(0.0));
        }
        return;
    }

    let eye = planet_km(params.eye.xyz);
    let eye_km = float3(0.0, max(eye.y, air.bottom_radius + 0.002), 0.0);
    GroupMemoryBarrierWithGroupSync();
    let dome_direction = held(direction, camera_km().y);
    var dome_ambient = ambient;
    if (any(dome_direction != direction)) {
        dome_ambient = sky_on_haze(dome_direction);
        store_interval(cell, slice_interval(dome_direction, slice, extinction_at_sea, dome_ambient, shade_mean));
    }
    GroupMemoryBarrierWithGroupSync();

    let sea = sea_hit(eye_km, direction);
    let start = select(slice > 0u, aerial_slice_distance(float(slice) - 1.0), 0.0);
    let beyond = sea > 0.0 && start >= sea && any(dome_direction != direction);
    var ray = direction;
    if (beyond) {
        ray = dome_direction;
        total = empty_stretch();
        for (var j = 0u; j <= slice; j++) {
            let k = first + j;
            total = join(total, make_Stretch(interval_scatter[k], interval_transmittance[k], interval_haze[k], interval_atmosphere[k], interval_weights[k]));
        }
    }

    let point_km = planet_km(params.eye.xyz + ray * end);
    let lifted = point_km * max(1.0, (air.bottom_radius + 1e-3) / max(length(point_km), 1e-3));
    let tables = sky_radiance_to_point(eye_km, lifted, 0.0);
    let atmosphere = max(tables.radiance, float3(0.0)) * thinned(tables.transmittance);
    djk_store(volume_out, texel, float4(atmosphere * sky_share(total) + total.scatter, 1.0));
    djk_store(volume_out, through, float4(1.0 - total.transmittance, 1.0));

    if (slice == SLICES - 1u) {
        let last = tail_top(eye_km, dome_direction);
        var dome = empty_stretch();
        var reached = 0.0;
        for (var j = 0u; j < SLICES; j++) {
            let distance = aerial_slice_distance(float(j));
            if (distance > last) {
                break;
            }
            let k = first + j;
            dome = join(dome, make_Stretch(interval_scatter[k], interval_transmittance[k], interval_haze[k], interval_atmosphere[k], interval_weights[k]));
            reached = distance;
        }
        if (last > reached) {
            let start_tail = max(reached, AERIAL_NEAR_M);
            let ratio = pow(last / start_tail, 1.0 / float(TAIL_STEPS));
            var near = start_tail;
            for (var s = 0u; s < TAIL_STEPS; s++) {
                let far = near * ratio;
                dome = step_stretch(dome, dome_direction, 0.5 * (near + far), far - near, extinction_at_sea, dome_ambient, shade_mean);
                near = far;
            }
        }
        djk_store(sky_out, id.xy, float4(dome.scatter, 1.0 - sky_share(dome)));
    }
}
