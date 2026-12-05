// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.rain.wgsl.rain_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_12[12];
typedef float2 DjkArray_float2_4[4];
typedef uint DjkArray_uint_6[6];
DjkArray_float2_4 make_DjkArray_float2_4(float2 a0, float2 a1, float2 a2, float2 a3) { DjkArray_float2_4 result = {a0, a1, a2, a3}; return result; }
DjkArray_uint_6 make_DjkArray_uint_6(uint a0, uint a1, uint a2, uint a3, uint a4, uint a5) { DjkArray_uint_6 result = {a0, a1, a2, a3, a4, a5}; return result; }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

struct RainVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float half_width : TEXCOORD2;
    [[vk::location(3)]] float pixels : TEXCOORD3;
    [[vk::location(4)]] float alpha : TEXCOORD4;
    [[vk::location(5)]] float3 core : TEXCOORD5;
    [[vk::location(6)]] float3 rim : TEXCOORD6;
    [[vk::location(7)]] float3 glint : TEXCOORD7;
};

struct RainUniforms {
    float4 boxes[12];
    row_major float4x4 view;
    row_major float4x4 projection;
    float3 camera_velocity;
    float opacity;
    float3 wind;
    float density;
    float3 bolt_direction;
    float bolt_irradiance;
    float2 screen;
    float diameter;
    float direct_share;
    float grey;
    float height;
    float camera_altitude;
    float padding;
};

[[vk::binding(0, 2)]] ConstantBuffer<RainUniforms> rain;

static const float SIZE_SPREAD = 1.0;

static const float SMALLEST = 0.45;

static const float SWAY_PER = 8.0;

static const float TAU = 6.283185307179586;

static const float SWAY = 0.07;

float ramp(float e0, float e1, float x) {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

static const float DOWN_FROM = 0.05;

static const float DOWN_TO = 0.8;

static const float DOWN_SHORTEN = 0.45;

static const float HIGH_SHORTEN = 0.5;

static const float MARGIN = 0.35;

float4 streak(RainVertex djk_in) {
    let offset = abs(djk_in.across);
    let profile = 1.0 - ramp(djk_in.half_width - MARGIN, djk_in.half_width + MARGIN, offset);
    let ends = ramp(-djk_in.half_width, djk_in.half_width * 0.5, djk_in.along) * (1.0 - ramp(djk_in.pixels - djk_in.half_width * 0.5, djk_in.pixels + djk_in.half_width, djk_in.along));
    let edge_light = min(offset / max(djk_in.half_width, 0.5), 1.0);
    let radiance = lerp(djk_in.core, djk_in.rim, edge_light * edge_light) + djk_in.glint;
    let alpha = djk_in.alpha * profile * ends;
    return float4(radiance * alpha, alpha);
}

static const float EXPOSURE = 0.016666668;

static const float MAX_STREAK = 1.2;

static const float MAX_PIXELS = 110.0;

static const float NEAR_CULL = 0.6;

static const float MIN_WIDTH = 1.0;

static const float LONG = 24.0;

static const float LONG_POWER = 0.6;

static const float DENSITY_GAIN = 500.0;

static const float MAX_ALPHA = 0.8;

static const float NEAR_FULL = 1.6;

static const float EDGE_FADE = 0.08;

static const float DOWN_FADE = 0.35;

static const float HIGH_FADE = 0.3;

static const float ALPHA_CULL = 0.004;

static const float SKYWARD_FROM = -0.4;

static const float SKYWARD_TO = 0.08;

static const float SEA_SHARE = 0.12;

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

bool ray_intersects_ground(AtmosphereParameters atmosphere, float r, float mu) {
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
    let ray_r_mu_intersects_ground = ray_intersects_ground(atmosphere, r, mu);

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

static const float SKY_ELEVATION = 0.15;

float3 sky_around(float3 view, float grey) {
    let color = sky_radiance(normalize(float3(view.x, max(view.y, SKY_ELEVATION), view.z)), false);
    return lerp(color, float3(dot(color, float3(0.2126, 0.7152, 0.0722))), grey);
}

struct Ambient {
    float3 above;
    float3 below;
};
Ambient make_Ambient(float3 a0, float3 a1) { Ambient result; result.above = a0; result.below = a1; return result; }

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

SunAndSky get_sun_and_sky_irradiance(AtmosphereParameters atmosphere, Texture2D<float4> transmittance_texture, Texture2D<float4> irradiance_texture, SamplerState linear_sampler, float3 djk_point, float3 normal, float3 sun_direction) {
    let r = length(djk_point);
    let mu_s = dot(djk_point, sun_direction) / r;
    let sky = get_irradiance(atmosphere, irradiance_texture, linear_sampler, r, mu_s) * (1.0 + dot(normal, djk_point) / r) * 0.5;
    let sun = atmosphere.solar_irradiance
        * get_transmittance_to_sun(atmosphere, transmittance_texture, r, mu_s)
        * max(dot(normal, sun_direction), 0.0);
    return make_SunAndSky(sun, sky);
}

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;

static const float naval_sky_common_PI = 3.141592653589793;

static const float SEA_ALBEDO = 0.06;

Ambient ambient(float altitude) {
    let r = air.bottom_radius + max(altitude / 1000.0, SEA_HEIGHT);
    let djk_point = float3(0.0, r, 0.0);
    let up = float3(0.0, 1.0, 0.0);
    var above = float3(0.0);
    var sea = float3(0.0);
    let at_sea = float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
    if (sky.sun_active > 0.5) {
        let here = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, djk_point, up, sky.sun_direction);
        above += here.skylight * sky.diffuse_scale;
        let low = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, at_sea, up, sky.sun_direction);
        sea += low.sun * sky.direct_scale + low.skylight * sky.diffuse_scale;
    }
    if (sky.moon_active > 0.5) {

        let here = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, djk_point, up, sky.moon_direction);
        let low = get_sun_and_sky_irradiance(air, transmittance_table, irradiance_table, linear_clamp, at_sea, up, sky.moon_direction);
        above += here.skylight * sky.moon_scale;
        sea += (low.sun + low.skylight) * sky.moon_scale;
    }
    let down = get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, r, 0.0);
    return make_Ambient(
        above / naval_sky_common_PI + GRADE_FLOOR,
        sea * (SEA_ALBEDO / naval_sky_common_PI) * lerp(float3(1.0), down, 0.5) + GRADE_FLOOR * 0.5);
}

static const float RIM_SKY = 0.25;

static const float RIM = 1.4;

float phase(float cosine, float g) {
    return (1.0 - g * g) / (4.0 * 3.141592653589793) / pow(max(1.0 + g * g - cosine * 2.0 * g, 1e-4), 1.5);
}

static const float GLINT_G = 0.8;

static const float GLINT = 1.0;

static const float BOLT_G = 0.7;

static const float BOLT_FLOOR = 0.01;

static const float BOLT_GAIN = 0.08;

[shader("vertex")]
RainVertex rain_vertex(uint index : SV_VertexID, [[vk::location(0)]] float4 drop : TEXCOORD0) {

    var corners = make_DjkArray_float2_4(float2(-1.0, 0.0), float2(1.0, 0.0), float2(-1.0, 1.0), float2(1.0, 1.0));
    var order = make_DjkArray_uint_6(0u, 1u, 2u, 2u, 1u, 3u);
    let corner = corners[order[index % 6u]];
    let k = int(drop.w);
    let seed = frac(drop.w);
    let box = rain.boxes[k * 3];
    let place = rain.boxes[k * 3 + 1];
    let fall = rain.boxes[k * 3 + 2].x;

    let grade = frac(seed * 7.919);
    let tenths = floor(grade * 5.999) + 5.0;
    let size = grade * grade * SIZE_SPREAD + SMALLEST;
    let speed = place.w * tenths * 0.1;
    let q = frac(drop.xyz + box.xyz - float3(0.0, fall * tenths * 0.1, 0.0)) - 0.5;
    let edge = max(abs(q.x), max(abs(q.y), abs(q.z)));
    let cycles = max(1.0, round(box.w / SWAY_PER));
    let turn = (q.y * cycles + seed) * TAU;
    let turn_rate = speed / box.w * cycles * -TAU;
    let sway = float3(sin(turn), 0.0, cos(turn * 2.0 + seed * 5.0)) * SWAY;
    let sway_velocity = float3(cos(turn), 0.0, sin(turn * 2.0 + seed * 5.0) * -2.0) * (turn_rate * SWAY);
    let head = place.xyz + q * box.w + sway;
    let view = normalize(head);
    let down = ramp(DOWN_FROM, DOWN_TO, -view.y);
    let velocity = float3(rain.wind.x, -speed, rain.wind.z) + sway_velocity - rain.camera_velocity;
    let shorten = (1.0 - down * (1.0 - DOWN_SHORTEN)) * (1.0 - rain.height * (1.0 - HIGH_SHORTEN));
    let streak = velocity * (shorten * EXPOSURE);
    let streak_length = length(streak);
    let tail = head - streak * min(1.0, MAX_STREAK / max(streak_length, 1e-5));
    let view_head = (mul(float4(head, 0.0), rain.view)).xyz;
    let view_tail = (mul(float4(tail, 0.0), rain.view)).xyz;
    let depth = -view_head.z;
    let clip_head = mul(float4(view_head, 1.0), rain.projection);
    let clip_full = mul(float4(view_tail, 1.0), rain.projection);
    let half_screen = rain.screen * 0.5;
    let pixel_head = clip_head.xy / clip_head.w * half_screen;
    let cut = min(1.0, MAX_PIXELS / max(length(pixel_head - clip_full.xy / clip_full.w * half_screen), 1e-3));
    let clip_tail = lerp(clip_head, clip_full, cut);
    let tail_depth = clip_tail.w;
    let pixel_tail = clip_tail.xy / clip_tail.w * half_screen;
    let delta = pixel_head - pixel_tail;
    let pixels = length(delta);
    let direction = select(pixels > 1e-3, delta / max(pixels, 1e-3), float2(0.0, 1.0));
    let normal = float2(-direction.y, direction.x);
    let focal = rain.projection[1][1] * rain.screen.y * 0.5;
    let width = rain.diameter * size * focal / max(depth, NEAR_CULL);
    let drawn = max(width, MIN_WIDTH);
    let half_width = drawn * 0.5 + MARGIN;
    let pixel = lerp(pixel_tail, pixel_head, corner.y) + normal * (corner.x * half_width) + direction * ((corner.y * 2.0 - 1.0) * half_width);
    let end = lerp(clip_tail, clip_head, corner.y);

    let coverage = width * width / ((pixels + width) * drawn);
    let longest = pow(LONG / max(pixels, LONG), LONG_POWER);
    let faded = min(coverage * (rain.density * DENSITY_GAIN), longest * (grade * 0.35 + 0.65) * MAX_ALPHA)
        * ramp(NEAR_CULL, NEAR_FULL, depth) * (1.0 - ramp(0.5 - EDGE_FADE / 2.0, 0.5, edge))
        * (1.0 - down * (1.0 - DOWN_FADE)) * (1.0 - rain.height * (1.0 - HIGH_FADE)) * rain.opacity;
    let visible = depth > NEAR_CULL && tail_depth > NEAR_CULL * 0.5 && faded > ALPHA_CULL;
    RainVertex djk_out = {};
    djk_out.across = corner.x * half_width;
    djk_out.along = corner.y * pixels + (corner.y * 2.0 - 1.0) * half_width;
    djk_out.half_width = drawn * 0.5;
    djk_out.pixels = pixels;
    djk_out.alpha = select(visible, faded, 0.0);

    let sky_share = ramp(SKYWARD_FROM, SKYWARD_TO, view.y) * (1.0 - SEA_SHARE) + SEA_SHARE;
    let around = sky_around(view, rain.grey);
    let sea = ambient(max(rain.camera_altitude, 0.0)).below;
    let lift = sky.flash + 1.0;
    djk_out.core = lerp(sea, around, sky_share) * lift;
    djk_out.rim = lerp(sea, around, min(sky_share + RIM_SKY, 1.0)) * RIM * lift;
    djk_out.glint = sky.light_color * rain.direct_share * phase(dot(view, sky.light_direction), GLINT_G) * GLINT
        + float3(0.8, 0.87, 1.0) * (rain.bolt_irradiance * (phase(dot(view, rain.bolt_direction), BOLT_G) + BOLT_FLOOR) * BOLT_GAIN);
    djk_out.position = select(visible, float4(pixel / half_screen * end.w, end.z, end.w), float4(0.0, 0.0, 2.0, 1.0));
    return djk_out;
}
