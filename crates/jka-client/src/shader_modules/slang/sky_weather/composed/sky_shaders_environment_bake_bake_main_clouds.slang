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

struct DensityProfileLayer {
    float width;
    float exp_term;
    float exp_scale;
    float linear_term;
    float constant_term;
    float padding_a;
    float padding_b;
    float padding_c;
};

struct DensityProfile {
    DensityProfileLayer lower;
    DensityProfileLayer upper;
};

struct AtmosphereParameters {
    float3 solar_irradiance;
    float sun_angular_radius;
    float bottom_radius;
    float top_radius;
    float mie_phase_function_g;
    float mu_s_min;
    float3 rayleigh_scattering;
    float padding_a;
    float3 mie_scattering;
    float padding_b;
    float3 mie_extinction;
    float padding_c;
    float3 absorption_extinction;
    float padding_d;
    float3 ground_albedo;
    float padding_e;
    DensityProfile rayleigh_density;
    DensityProfile mie_density;
    DensityProfile absorption_density;
};

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;

struct SkyUniforms {
    float3 sun_scale;
    float saturation;
    float3 moon_scale;
    float multiple;
    float3 phase_lobe;
    float sun_lift;
    float3 phase_core;
    float camera_height;
    float3 direct_scale;
    float camera_horizon_cosine;
    float3 diffuse_scale;
    float game_scale;
    float3 sun_direction;
    float sun_active;
    float3 sun_irradiance;
    float moon_active;
    float3 moon_direction;
    float moon_phase;
    float3 moon_irradiance;
    float time;
    float3 camera_position;
    float sun_elevation;
    float3 galactic_x;
    float night;
    float3 galactic_y;
    float star_horizon;
    float3 galactic_z;
    float star_limit;
    float3 moon_right;
    float star_gain;
    float3 moon_up;
    float milky_way;
    float3 moon_sun;
    float moon_lit;
    float3 moon_surface;
    float moon_opposition;
    float3 earthshine;
    float moon_glow;
    float3 forward;
    float pixel_angle;
    float3 light_direction;
    float bake_spread;
    float3 light_color;
    float bake_level;
    row_major float4x4 inverse_projection;
    row_major float4x4 view_to_world;
    float4 viewport;
    float3 wind_offset;
    float flash;
    float3 lightning_position;
    float lightning_intensity;
    float4 haze;
    float4 discs;
};

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

static const float SEA_HEIGHT = 0.002;

float3 camera_km() {
    return float3(0.0, air.bottom_radius + max(sky.camera_height, SEA_HEIGHT), 0.0);
}

float3 sea_km() {
    return float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
}

float horizon_cosine(float r) {
    let ratio = air.bottom_radius / r;
    return -sqrt(max(1.0 - ratio * ratio, 0.0));
}

static const float HORIZON_HOLD = 0.002;

float3 held(float3 direction, float r) {
    let lowest = horizon_cosine(r) + HORIZON_HOLD;
    if (direction.y >= lowest) {
        return direction;
    }
    let across = direction.xz * rsqrt(max(dot(direction.xz, direction.xz), 1e-12));
    return float3(across.x * sqrt(1.0 - lowest * lowest), lowest, across.y * sqrt(1.0 - lowest * lowest));
}

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float GRADE_KNEE = 0.45;

static const float GRADE_CEILING = 0.95;

float3 shoulder(float3 exposed) {
    let brightness = max(luminance(exposed), 1e-6);
    let over = max(brightness - GRADE_KNEE, 0.0);
    let rolled = select(brightness > GRADE_KNEE, over / (over / (GRADE_CEILING - GRADE_KNEE) + 1.0) + GRADE_KNEE, brightness);
    return max(lerp(float3(brightness), exposed, sky.saturation), float3(0.0)) * (rolled / brightness);
}

struct Scattered {
    float3 rayleigh;
    float3 multiple;
    float3 mie;
    float3 transmittance;
};
Scattered make_Scattered(float3 a0, float3 a1, float3 a2, float3 a3) { Scattered result; result.rayleigh = a0; result.multiple = a1; result.mie = a2; result.transmittance = a3; return result; }

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

bool naval_sky_bruneton_ray_intersects_ground(AtmosphereParameters atmosphere, float r, float mu) {
    return mu < 0.0 && r * r * (mu * mu - 1.0) + atmosphere.bottom_radius * atmosphere.bottom_radius >= 0.0;
}

float clamp_distance(float d) {
    return max(d, 0.0);
}

float distance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    let discriminant = r * r * (mu * mu - 1.0) + atmosphere.top_radius * atmosphere.top_radius;
    return clamp_distance(-r * mu + safe_sqrt(discriminant));
}

float get_texture_coord_from_unit_range(float x, int texture_size) {
    return 0.5 / float(texture_size) + x * (1.0 - 1.0 / float(texture_size));
}

static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;

static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;

float2 get_transmittance_texture_uv_from_r_mu(AtmosphereParameters atmosphere, float r, float mu) {

    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);

    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);

    let d = distance_to_top_atmosphere_boundary(atmosphere, r, mu);
    let d_min = atmosphere.top_radius - r;
    let d_max = rho + h;
    let x_mu = (d - d_min) / (d_max - d_min);
    let x_r = rho / h;
    return float2(
        get_texture_coord_from_unit_range(x_mu, TRANSMITTANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, TRANSMITTANCE_TEXTURE_HEIGHT));
}

float3 transmittance_texel(Texture2D<float4> transmittance_texture, int2 coord) {
    let top = int2(TRANSMITTANCE_TEXTURE_WIDTH - 1, TRANSMITTANCE_TEXTURE_HEIGHT - 1);
    return djk_load(transmittance_texture, clamp(coord, int2(0), top), 0).rgb;
}

float3 get_optical_depth_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    let uv = get_transmittance_texture_uv_from_r_mu(atmosphere, r, mu);
    let size = float2(float(TRANSMITTANCE_TEXTURE_WIDTH), float(TRANSMITTANCE_TEXTURE_HEIGHT));
    let coord = uv * size - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let i = int2(base);
    let t_a = transmittance_texel(transmittance_texture, i);
    let t_b = transmittance_texel(transmittance_texture, i + int2(1, 0));
    let t_c = transmittance_texel(transmittance_texture, i + int2(0, 1));
    let t_d = transmittance_texel(transmittance_texture, i + int2(1, 1));
    return lerp(lerp(t_a, t_b, f.x), lerp(t_c, t_d, f.x), f.y);
}

float3 get_transmittance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu) {
    return exp(-get_optical_depth_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu));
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

float4 get_scattering_texture_uvwz_from_r_mu_mu_s_nu(AtmosphereParameters atmosphere, float r, float mu, float mu_s, float nu, bool ray_r_mu_intersects_ground) {

    let h = sqrt(atmosphere.top_radius * atmosphere.top_radius - atmosphere.bottom_radius * atmosphere.bottom_radius);

    let rho = safe_sqrt(r * r - atmosphere.bottom_radius * atmosphere.bottom_radius);
    let u_r = get_texture_coord_from_unit_range(rho / h, SCATTERING_TEXTURE_R_SIZE);

    let r_mu = r * mu;
    let discriminant = r_mu * r_mu - r * r + atmosphere.bottom_radius * atmosphere.bottom_radius;
    float u_mu = {};
    if (ray_r_mu_intersects_ground) {

        let d = -r_mu - safe_sqrt(discriminant);
        let d_min = r - atmosphere.bottom_radius;
        let d_max = rho;
        let x = select(d_max == d_min, 0.0, (d - d_min) / (d_max - d_min));
        u_mu = 0.5 - 0.5 * get_texture_coord_from_unit_range(x, SCATTERING_TEXTURE_MU_SIZE / 2);
    } else {

        let d = -r_mu + safe_sqrt(discriminant + h * h);
        let d_min = atmosphere.top_radius - r;
        let d_max = rho + h;
        u_mu = 0.5 + 0.5 * get_texture_coord_from_unit_range((d - d_min) / (d_max - d_min), SCATTERING_TEXTURE_MU_SIZE / 2);
    }

    let d = distance_to_top_atmosphere_boundary(atmosphere, atmosphere.bottom_radius, mu_s);
    let d_min = atmosphere.top_radius - atmosphere.bottom_radius;
    let d_max = h;
    let a = (d - d_min) / (d_max - d_min);
    let big_d = distance_to_top_atmosphere_boundary(atmosphere, atmosphere.bottom_radius, atmosphere.mu_s_min);
    let big_a = (big_d - d_min) / (d_max - d_min);

    let u_mu_s = get_texture_coord_from_unit_range(max(1.0 - a / big_a, 0.0) / (1.0 + a), SCATTERING_TEXTURE_MU_S_SIZE);

    let u_nu = (nu + 1.0) / 2.0;
    return float4(u_nu, u_mu_s, u_mu, u_r);
}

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

float rayleigh_phase_function(float nu) {
    let k = 3.0 / (16.0 * naval_sky_bruneton_PI);
    return k * (1.0 + nu * nu);
}

float aerosol_phase(float nu) {
    let lobe = sky.phase_lobe;
    let core = sky.phase_core;
    let x = rsqrt(max(lobe.y - lobe.z * nu, 1e-4));
    let y = rsqrt(max(core.y - core.z * nu, 1e-4));
    return lobe.x * (nu * nu + 1.0) * (x * x * x) + core.x * (y * y * y);
}

float3 lit(Scattered s, float nu) {
    return (s.rayleigh + s.multiple * (sky.multiple * SUN_TINT)) * rayleigh_phase_function(nu)
        + s.mie * aerosol_phase(nu) * SUN_TINT;
}

float3 scattered_along(float3 origin, float3 direction, float3 phase_direction, float shadow_length) {
    var light = float3(0.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, shadow_length, sky.sun_direction);
        light += lit(s, dot(phase_direction, sky.sun_direction)) * sky.sun_scale;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, 0.0, sky.moon_direction);
        light += lit(s, dot(phase_direction, sky.moon_direction)) * sky.moon_scale;
    }
    return light;
}

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float GRADE_FLOOR_HORIZON = 0.5;

float3 night_floor(float y) {
    let below = 1.0 - abs(y);
    let squared = below * below;
    return GRADE_FLOOR * (squared * squared * GRADE_FLOOR_HORIZON + 1.0);
}

float3 dome_sky(float3 direction, bool from_sea, float shadow_length) {
    let origin = select(from_sea, sea_km(), camera_km());
    let along = held(direction, origin.y);

    let night = select(from_sea, 1.0, sky.haze.z);
    return shoulder(scattered_along(origin, along, direction, shadow_length)) + night_floor(direction.y) * night;
}

float3 sky_radiance(float3 direction, bool from_sea) {
    return dome_sky(direction, from_sea, 0.0);
}

static const float SEA_LIGHT_RADIUS = 1500.0;

struct CloudUniforms {
    row_major float4x4 view;
    row_major float4x4 previous_view_projection;
    float4 camera;
    float4 forward;
    float4 screen;
    float4 viewport;
    float4 frame;
    float4 planes;
    float4 sun;
    float4 drift;
    float4 medium;
    float4 repeats;
    float4 min_layer_heights;
    float4 max_layer_heights;
    float4 min_interval_heights;
    float4 max_interval_heights;
    float4 density_scales;
    float4 shape_amounts;
    float4 shape_detail_amounts;
    float4 weather_exponents;
    float4 shape_altering_biases;
    float4 coverage_filter_widths;
    float4 heights;
    float4 shadow_layer_mask;
    float4 density_exp_terms;
    float4 density_exponents;
    float4 density_linear_terms;
    float4 density_constant_terms;
    row_major float4x4 channels;
    float4 scattering;
    float4 phase;
    float4 march;
    float4 march_limits;
    float4 secondary;
    float4 shafts;
    float4 haze;
    float4 switches;
    float4 state;
    float4 shadow_map;
    float4 shadow_march;
    float4 shadow_limits;
    float4 shadow_intervals[4];
    row_major float4x4 shadow_matrices[4];
    row_major float4x4 inverse_shadow_matrices[4];
    row_major float4x4 shadow_reprojection[4];
    float4 ground;
    float4 bake;
    float4 cascades;
    float4 ground_light;
    float4 layer_coverages;
    float4 layer_slabs;
    float4 drift_step;
    float4 key_light;
    float4 flash;
    float4 experiments;
};

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;

float3 world_to_planet(float3 world) {
    return float3(world.x - clouds.camera.x, world.y + clouds.sun.w, world.z - clouds.camera.z);
}

float ray_sphere_second(float3 origin, float3 direction, float radius) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    return select(discriminant < 0.0, -1.0, (-b + sqrt(max(discriminant, 0.0))) * 0.5);
}

static const int BAKE_SUN_STEPS = 6;

float3 planet_to_world(float3 planet) {
    return float3(planet.x + clouds.camera.x, planet.y - clouds.sun.w, planet.z + clouds.camera.z);
}

float2 weather_uv(float3 position) {
    let world = planet_to_world(position);
    return (world.xz - clouds.drift.xz) * clouds.repeats.x;
}

struct WeatherSample {
    float4 height_fraction;
    float4 density;
};

float4 saturate4(float4 x) {
    return clamp(x, float4(0.0), float4(1.0));
}

float4 remap_clamped4(float4 x, float4 min1, float4 max1) {
    let width = max1 - min1;
    return saturate4((x - min1) / select(abs(width) < float4(1e-7), float4(1e-7), width));
}

[[vk::binding(1, 2)]] Texture2D<float4> local_weather;

[[vk::binding(7, 2)]] SamplerState repeat_sampler;

float4 shape_altering(float4 height_fraction, float4 bias) {
    let biased = pow(height_fraction, bias);
    let x = clamp(biased * 2.0 - 1.0, float4(-1.0), float4(1.0));
    return 1.0 - x * x;
}

WeatherSample sample_weather(float2 uv, float height, float mip_level, bool shadow) {
    WeatherSample weather = {};
    weather.height_fraction = remap_clamped4(float4(height), clouds.min_layer_heights, clouds.max_layer_heights);
    let texel = local_weather.SampleLevel(repeat_sampler, uv, mip_level);
    let local = pow(mul(clouds.channels, texel), clouds.weather_exponents);
    let height_scale = shape_altering(weather.height_fraction, clouds.shape_altering_biases);

    let factor = 1.0 - clouds.layer_coverages * height_scale;
    weather.density = remap_clamped4(
        lerp(local, float4(1.0), clouds.coverage_filter_widths),
        factor,
        factor + clouds.coverage_filter_widths);

    if (shadow) {
        weather.density *= clouds.shadow_layer_mask;
    }
    return weather;
}

struct MediaSample {
    float density;
    float4 weight;
    float scattering;
    float extinction;
};

float3 noise_position(float3 position) {
    let world = planet_to_world(position);
    let height = length(position) - clouds.sun.w;
    return float3(world.x - clouds.drift.x, height, world.z - clouds.drift.z);
}

[[vk::binding(4, 2)]] Texture2D<float4> turbulence_map;

[[vk::binding(2, 2)]] Texture3D<float4> shape_volume;

[[vk::binding(3, 2)]] Texture3D<float4> detail_volume;

static const float WISP_MEAN = 0.17;

static const float BUMP_MEAN = 0.35;

static const float CARVE_CONTRAST = 0.47;

static const float BILLOW_MEAN = 0.29;

float4 detail_erosion(float4 wisp_bumps, float4 billow_bumps, float4 billowy) {
    let wisps = WISP_MEAN + (wisp_bumps - BUMP_MEAN) * CARVE_CONTRAST;
    let billows = BILLOW_MEAN + (BUMP_MEAN - billow_bumps) * CARVE_CONTRAST;
    return saturate4(lerp(wisps, billows, billowy));
}

float4 carve_detail(float4 density, float4 height_fraction, float3 at, float lod) {
    let noise = detail_volume.SampleLevel(repeat_sampler, at * clouds.repeats.z, lod);
    let depth = saturate4(density);

    let billowy = remap_clamped4(height_fraction, float4(0.2), float4(0.4));

    let erosion = detail_erosion(
        lerp(float4(noise.r), float4(noise.g), depth * 0.5),
        lerp(float4(noise.b), float4(noise.a), depth * 0.6),
        billowy) * clouds.shape_detail_amounts;
    return remap_clamped4(density * 2.0, erosion * 0.5, float4(1.0));
}

static const float DETAIL_SIZE = 128.0;

static const float DETAIL_STEP_SHARE = 0.125;

static const float DETAIL_PIXEL_SHARE = 0.5;

static const float DETAIL_COARSE_LOD = 3.0;

float detail_lod(float step, float distance) {
    let texel = 1.0 / (clouds.repeats.z * DETAIL_SIZE);
    let pixel = distance * 2.0 / (clouds.forward.w * clouds.screen.y);
    let lod = log2(max(max(step * DETAIL_STEP_SHARE, pixel * DETAIL_PIXEL_SHARE) / texel, 1.0));
    return max(lod, DETAIL_COARSE_LOD);
}

float4 layer_density(float4 height_fraction) {
    return clouds.density_exp_terms * exp(clouds.density_exponents * height_fraction)
        + clouds.density_linear_terms * height_fraction
        + clouds.density_constant_terms;
}

MediaSample sample_media_at(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter, float detail_lod) {
    var density = weather.density;
    let at = noise_position(position);

    let evolution = float3(0.0, -clouds.drift.w, 0.0);

    var turbulence = float3(0.0);
    if (clouds.switches.y > 0.5) {
        let turbulence_uv = uv * clouds.repeats.w;
        turbulence = clouds.medium.w
            * (turbulence_map.SampleLevel(repeat_sampler, turbulence_uv, 0.0).rgb * 2.0 - 1.0)
            * dot(density, remap_clamped4(weather.height_fraction, float4(0.3), float4(0.0)));
    }

    let shape_position = (at + evolution + turbulence) * clouds.repeats.y;
    let shape = shape_volume.SampleLevel(repeat_sampler, shape_position, 0.0).r;
    density = remap_clamped4(density, float4(1.0 - shape) * clouds.shape_amounts, float4(1.0));

    if (clouds.switches.x > 0.5 && mip_level * 0.5 + (jitter - 0.5) * 0.5 < 0.5) {
        density = carve_detail(density, weather.height_fraction, at + turbulence, detail_lod);
    }

    density = saturate4(density * clouds.density_scales * layer_density(weather.height_fraction));

    MediaSample media = {};
    let sum = density.x + density.y + density.z + density.w;
    media.density = sum;
    media.weight = density / max(sum, 1e-12);
    media.scattering = sum * clouds.medium.x;
    media.extinction = sum * clouds.medium.y + media.scattering;
    return media;
}

MediaSample sample_media(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter) {
    return sample_media_at(weather, position, uv, mip_level, jitter, DETAIL_COARSE_LOD);
}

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

float3 cube_uv_direction(float2 uv_in, float face) {
    let uv = uv_in * 2.0 - 1.0;
    if (face == 0.0) {
        return float3(1.0, uv.y, uv.x);
    } else if (face == 1.0) {
        return float3(-uv.x, 1.0, -uv.y);
    } else if (face == 2.0) {
        return float3(-uv.x, uv.y, 1.0);
    } else if (face == 3.0) {
        return float3(-1.0, uv.y, -uv.x);
    } else if (face == 4.0) {
        return float3(-uv.x, -1.0, uv.y);
    }
    return float3(uv.x, uv.y, -1.0);
}

static const float HORIZON_EDGE = 0.0047;

float3 transmittance_to_space(float3 direction, bool from_sea) {
    let origin = select(from_sea, sea_km(), camera_km());
    let r = origin.y;
    let mu = direction.y;
    let horizon = horizon_cosine(r);
    let above = float3(direction.x, max(mu, horizon + HORIZON_EDGE), direction.z);
    return get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, r, above.y)
        * smoothstep(horizon - HORIZON_EDGE, horizon + HORIZON_EDGE, mu);
}

static const float DISC_RADIUS = 0.01224744871391589;

float3 moon_glow(float3 direction, float spread) {
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    let energy = sky.moon_surface * sky.moon_opposition * sky.moon_lit * (0.8 * DISC_RADIUS * DISC_RADIUS / 2.0) / (spread * spread);
    return energy * exp(angle2 / (spread * spread * -2.0));
}

[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map;

[[vk::binding(10, 1)]] SamplerState milky_way_sampler;

static const float MILKY_WAY_ENCODING = 2.0;

float3 milky_way(float3 g, float level) {
    let at = float2(atan2(g.y, g.x) / (2.0 * naval_sky_common_PI) + 0.5, g.z * 0.5 + 0.5);
    let encoded = milky_way_map.SampleLevel(milky_way_sampler, at, level).rgb;
    return encoded * encoded * MILKY_WAY_ENCODING;
}

float3 to_galactic(float3 direction) {
    return float3(dot(sky.galactic_x, direction), dot(sky.galactic_y, direction), dot(sky.galactic_z, direction));
}

static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);

float3 celestial_diffuse_radiance(float3 direction) {
    var result = moon_glow(direction, sky.bake_spread) * sky.discs.z;
    if (sky.milky_way > 0.0) {
        result += (milky_way(to_galactic(direction), sky.bake_level) + NIGHT_GLOW) * sky.milky_way;
    }
    return result * smoothstep(-0.02, 0.02, direction.y);
}

float3 dome(float3 direction) {
    return sky_radiance(direction, true) + transmittance_to_space(direction, true) * celestial_diffuse_radiance(direction);
}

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
Intersections make_Intersections(float4 a0, float4 a1) { Intersections result; result.first = a0; result.second = a1; return result; }

Intersections ray_spheres(float3 origin, float3 direction, float4 radii) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radii * radii;
    let discriminant = b * b - 4.0 * c;
    let miss = discriminant <= float4(0.0);
    let q = sqrt(max(float4(0.0), discriminant));
    return make_Intersections(
        select(miss, float4(-1.0), (-b - q) * 0.5),
        select(miss, float4(-1.0), (-b + q) * 0.5));
}

struct SunSky {
    float3 sun;
    float3 skylight;
};
SunSky make_SunSky(float3 a0, float3 a1) { SunSky result; result.sun = a0; result.skylight = a1; return result; }

struct FrameLight {
    SunSky ground;
    SunSky lowest;
    SunSky highest;
};
FrameLight make_FrameLight(SunSky a0, SunSky a1, SunSky a2) { FrameLight result; result.ground = a0; result.lowest = a1; result.highest = a2; return result; }

struct SunAndSky {
    float3 sun;
    float3 skylight;
};
SunAndSky make_SunAndSky(float3 a0, float3 a1) { SunAndSky result; result.sun = a0; result.skylight = a1; return result; }

static const int IRRADIANCE_TEXTURE_WIDTH = 64;

static const int IRRADIANCE_TEXTURE_HEIGHT = 16;

float2 get_irradiance_texture_uv_from_r_mu_s(AtmosphereParameters atmosphere, float r, float mu_s) {
    let x_r = (r - atmosphere.bottom_radius) / (atmosphere.top_radius - atmosphere.bottom_radius);
    let x_mu_s = mu_s * 0.5 + 0.5;
    return float2(
        get_texture_coord_from_unit_range(x_mu_s, IRRADIANCE_TEXTURE_WIDTH),
        get_texture_coord_from_unit_range(x_r, IRRADIANCE_TEXTURE_HEIGHT));
}

float3 get_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float r, float mu_s) {
    let uv = get_irradiance_texture_uv_from_r_mu_s(atmosphere, r, mu_s);
    return irradiance_texture.SampleLevel(linear_sampler, uv, 0.0).rgb;
}

float3 get_transmittance_to_sun(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, float r, float mu_s) {
    let sin_theta_h = atmosphere.bottom_radius / r;
    let cos_theta_h = -sqrt(max(1.0 - sin_theta_h * sin_theta_h, 0.0));
    return get_transmittance_to_top_atmosphere_boundary(atmosphere, transmittance_texture, r, mu_s)
        * smoothstep(
            -sin_theta_h * atmosphere.sun_angular_radius,
            sin_theta_h * atmosphere.sun_angular_radius,
            mu_s - cos_theta_h);
}

SunAndSky get_sun_and_sky_scalar_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 djk_point, float3 sun_direction) {
    let r = length(djk_point);
    let mu_s = dot(djk_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * 2.0 * naval_sky_bruneton_PI;
    let sun = atmosphere.solar_irradiance * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s);
    return make_SunAndSky(sun, sky);
}

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;

SunSky sun_sky_scalar_irradiance(float3 point_km) {
    let s = get_sun_and_sky_scalar_irradiance(
        air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction);
    return make_SunSky(s.sun * sky.direct_scale, s.skylight * sky.diffuse_scale + GRADE_FLOOR * (2.0 * naval_sky_common_PI));
}

static const float PI2 = 6.283185307179586;

SunSky key_scalar_irradiance(float3 point_km) {
    if (clouds.key_light.w < 0.5) {
        return sun_sky_scalar_irradiance(point_km);
    }
    let moon = get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.moon_direction);
    var skylight = moon.skylight * sky.moon_scale + GRADE_FLOOR * PI2;
    if (sky.sun_active > 0.5) {
        skylight += get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction).skylight * sky.diffuse_scale;
    }
    return make_SunSky(moon.sun * clouds.key_light.xyz, skylight);
}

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

float2 henyey_greenstein(float2 g, float cos_theta) {
    let g2 = g * g;
    return RECIPROCAL_PI4 * ((1.0 - g2) / max(float2(1e-7), pow(1.0 + g2 - 2.0 * g * cos_theta, float2(1.5))));
}

static const float SILVER_INTENSITY = 0.7;

static const float SILVER_ANISOTROPY = 0.8;

static const float OCTAVE_CONTRIBUTION = 0.8;

static const float OCTAVE_PHASE_ATTENUATION = 0.6;

float phase_function(float cos_theta, float attenuation) {
    let g = clouds.phase.xy;
    let weights = float2(1.0 - clouds.phase.z, clouds.phase.z);
    return dot(henyey_greenstein(g * attenuation, cos_theta), weights);
}

RayLight ray_light(float cos_theta) {
    let lobes = henyey_greenstein(clouds.phase.xy, cos_theta) * float2(1.0 - clouds.phase.z, clouds.phase.z);
    let silver = SILVER_INTENSITY * henyey_greenstein(float2(SILVER_ANISOTROPY), cos_theta).x;
    let octaves = int(clouds.phase.w);
    var later = make_DjkArray_float_3(0.0, 0.0, 0.0);
    var contribution = OCTAVE_CONTRIBUTION;
    var anisotropy = OCTAVE_PHASE_ATTENUATION;
    for (var i = 1; i < 4; i++) {
        if (i >= octaves) {
            break;
        }
        later[i - 1] = contribution * phase_function(cos_theta, anisotropy);
        contribution *= OCTAVE_CONTRIBUTION;
        anisotropy *= OCTAVE_PHASE_ATTENUATION;
    }
    let toward = clamp(cos_theta, 0.0, 1.0);
    let toward2 = toward * toward;
    let toward4 = toward2 * toward2;
    return make_RayLight(
        lobes.x,
        lobes.y + max(silver - lobes.x, 0.0),
        float3(later[0], later[1], later[2]),
        1.0 - toward4 * toward4,
        cos_theta);
}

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

float4 layer_bodies() {
    let thickness = clouds.density_scales * (clouds.max_layer_heights - clouds.min_layer_heights) * (clouds.medium.x + clouds.medium.y);
    return saturate4(thickness / LAYER_BODY_DEPTH);
}

static const float OCTAVE_ATTENUATION = 0.7;

static const float EDGE_ALBEDO = 0.0;

static const float EDGE_DEPTH = 0.8;

float edge_ramp(float2 opacity) {
    let span = opacity.y - opacity.x;
    if (span < 1e-3) {
        return clamp(0.5 * (opacity.x + opacity.y) / EDGE_DEPTH, 0.0, 1.0);
    }

    let below = min(opacity, float2(EDGE_DEPTH));
    let integral = below * below / (2.0 * EDGE_DEPTH) + max(opacity - EDGE_DEPTH, float2(0.0));
    return clamp((integral.y - integral.x) / span, 0.0, 1.0);
}

static const int SLAB_OCTAVES = 8;

float later_slab_octaves(float optical_depth, float cos_theta) {
    var scale = 0.5;
    var scattering = 0.0;
    for (var i = 1; i < SLAB_OCTAVES; i++) {
        scattering += scale * exp(-optical_depth * scale) * phase_function(cos_theta, scale);
        scale *= 0.5;
    }
    return scattering;
}

static const float VEIL_FORWARD = 0.5;

float sun_scattering(float optical_depth, float2 opacity, MediaSample media, RayLight ray) {
    let body = dot(layer_bodies(), media.weight);
    let slab = dot(clouds.layer_slabs, media.weight);
    let a = OCTAVE_ATTENUATION;
    let edge = lerp(EDGE_ALBEDO, 1.0, edge_ramp(opacity));
    var later = lerp(1.0, edge, ray.edge) * dot(ray.later, exp(-optical_depth * float3(a, a * a, a * a * a)));
    if (slab > 0.0) {
        later = lerp(later, later_slab_octaves(optical_depth, ray.cos_theta), slab);
    }
    let first = ray.forward * lerp(VEIL_FORWARD, 1.0, body) + body * ray.body;
    return first * exp(-optical_depth) + body * later;
}

struct ColumnAbove {
    float optical_depth;
    float closed;
};
ColumnAbove make_ColumnAbove(float a0, float a1) { ColumnAbove result; result.optical_depth = a0; result.closed = a1; return result; }

bool any_deck() {
    return any(clouds.layer_slabs > float4(0.0));
}

static const float SHAPE_FILL = 0.5;

ColumnAbove column_above(float2 uv, float height, float mip_level) {
    let texel = local_weather.SampleLevel(repeat_sampler, uv, mip_level);
    let local = pow(mul(clouds.channels, texel), clouds.weather_exponents);
    let filtered = lerp(local, float4(1.0), clouds.coverage_filter_widths);
    let bottom = max(float4(height), clouds.min_layer_heights);
    let top = clouds.max_layer_heights;
    let extent = max(top - bottom, float4(0.0));
    var density = float4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = bottom + extent * (0.25 + 0.5 * float(i));
        let fraction = remap_clamped4(at, clouds.min_layer_heights, clouds.max_layer_heights);
        let factor = 1.0 - clouds.layer_coverages * shape_altering(fraction, clouds.shape_altering_biases);
        let weather = remap_clamped4(filtered, factor, factor + clouds.coverage_filter_widths);
        density += 0.5 * saturate4(weather * clouds.density_scales * layer_density(fraction));
    }
    let extinction = density * SHAPE_FILL * (clouds.medium.x + clouds.medium.y);
    let closure = select(extent > float4(0.0), clouds.layer_slabs, float4(0.0));
    return make_ColumnAbove(dot(extinction, extent), max(max(closure.x, closure.y), max(closure.z, closure.w)));
}

static const float AMBIENT_FLOOR = 0.4;

float sky_occlusion(WeatherSample weather, MediaSample media) {
    let profile = clamp(dot(weather.density * layer_bodies(), media.weight), 0.0, 1.0);
    return lerp(AMBIENT_FLOOR, 1.0, sqrt(1.0 - profile));
}

static const float SLAB_DIFFUSION = 0.1125;

float3 deck_skylight(float3 skylight, float3 sun, ColumnAbove column, float3 surface_normal) {
    let mu = max(dot(clouds.sun.xyz, surface_normal), 0.0);
    let diffused = 1.0 / (1.0 + SLAB_DIFFUSION * column.optical_depth);
    let beam = exp(-column.optical_depth / max(mu, 0.05));
    return max((skylight + sun * mu) * diffused - sun * mu * beam, float3(0.0));
}

float3 sky_light(SunSky irradiance, WeatherSample weather, MediaSample media, ColumnAbove column, float3 surface_normal) {
    let sky_gradient = dot(weather.height_fraction * 0.5 + 0.5, media.weight);
    var skylight = irradiance.skylight * (sky_gradient * sky_occlusion(weather, media));
    if (column.closed > 0.0) {
        skylight = lerp(skylight, deck_skylight(irradiance.skylight, irradiance.sun, column, surface_normal), column.closed);
    }
    return skylight;
}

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

SkyLight sky_radiance_to_point(float3 camera, float3 djk_point, float shadow_length_km) {
    let direction = normalize(djk_point - camera);
    var light = float3(0.0);
    var transmittance = float3(1.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, shadow_length_km, sky.sun_direction);
        light += lit(s, dot(direction, sky.sun_direction)) * sky.sun_scale;
        transmittance = s.transmittance;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, 0.0, sky.moon_direction);
        light += lit(s, dot(direction, sky.moon_direction)) * sky.moon_scale;
        transmittance = s.transmittance;
    }
    if (sky.sun_active <= 0.5 && sky.moon_active <= 0.5) {
        transmittance = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, 0.0, sky.sun_direction).transmittance;
    }
    let opacity = 1.0 - clamp(luminance(transmittance), 0.0, 1.0);
    return make_SkyLight(shoulder(light) + night_floor(direction.y) * opacity, transmittance);
}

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

float smith_lambda(float cosine) {
    let c = clamp(cosine, 1e-4, 1.0);
    let a = c / sqrt(SEA_SLOPE_VARIANCE * max(1.0 - c * c, 1e-8));
    if (a >= 1.6) {
        return 0.0;
    }
    return (1.0 - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a);
}

float glitter(float3 view, float3 toward) {
    let half = normalize(view + toward);
    let c = max(half.y, 1e-4);
    let c2 = c * c;
    let d = exp(-(1.0 - c2) / (c2 * SEA_SLOPE_VARIANCE)) / (naval_sky_common_PI * SEA_SLOPE_VARIANCE * c2 * c2);
    let g = 1.0 / (1.0 + smith_lambda(view.y) + smith_lambda(toward.y));
    return schlick(dot(view, half)) * d * g / (4.0 * max(view.y, 1e-4));
}

static const float GLITTER_HORIZON = 0.26;

float3 sea(float3 direction, float3 sky_irradiance, float through) {
    let view = -direction;
    let fresnel = schlick(view.y);
    let toward = normalize(sky.light_direction);
    let beam = sky.light_color * (through * select(toward.y > 0.0, 1.0, 0.0));

    var color = dome(float3(direction.x, view.y, direction.z)) * fresnel;

    let down = beam * max(toward.y, 0.0) + sky_irradiance;
    color += down * WATER_BODY * ((1.0 - fresnel) / ((1.0 - WATER_F0) * naval_sky_common_PI));

    color += beam * (glitter(view, toward) * smoothstep(0.0, GLITTER_HORIZON, view.y));
    return color;
}

[[vk::binding(0, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> atlas;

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
