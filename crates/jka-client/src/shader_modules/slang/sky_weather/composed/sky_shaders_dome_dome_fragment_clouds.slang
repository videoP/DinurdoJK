// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.dome.wgsl.dome_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float4 DjkArray_float4_14[14];
typedef float DjkArray_float_14[14];
typedef float4 DjkArray_float4_8[8];
DjkArray_float4_14 make_DjkArray_float4_14(float4 a0, float4 a1, float4 a2, float4 a3, float4 a4, float4 a5, float4 a6, float4 a7, float4 a8, float4 a9, float4 a10, float4 a11, float4 a12, float4 a13) { DjkArray_float4_14 result = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13}; return result; }
DjkArray_float_14 make_DjkArray_float_14(float a0, float a1, float a2, float a3, float a4, float a5, float a6, float a7, float a8, float a9, float a10, float a11, float a12, float a13) { DjkArray_float_14 result = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13}; return result; }
DjkArray_float4_8 make_DjkArray_float4_8(float4 a0, float4 a1, float4 a2, float4 a3, float4 a4, float4 a5, float4 a6, float4 a7) { DjkArray_float4_8 result = {a0, a1, a2, a3, a4, a5, a6, a7}; return result; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

struct DomeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 view_ray : TEXCOORD0;
};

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

[[vk::binding(9, 2)]] Texture2D<float4> shadow_length_a;

[[vk::binding(10, 2)]] Texture2D<float4> shadow_length_b;

float clouds_shadow_length(float2 pixel) {
    if (clouds.state.z < 0.5 || clouds.shafts.w < 0.5) {
        return 0.0;
    }
    let size = djk_dimensions(shadow_length_a);
    let at = min(uint2(max(pixel / clouds.viewport.xy * float2(size), float2(0.0))), size - 1u);
    if (clouds.state.w > 0.5) {
        return djk_load(shadow_length_b, at, 0).r;
    }
    return djk_load(shadow_length_a, at, 0).r;
}

static const uint AERIAL_COLUMNS = 32u;

static const uint AERIAL_ROWS = 32u;

[[vk::binding(12, 1)]] StructuredBuffer<uint2> aerial_texels;

float half_value(uint bits) {
    let exponent = (bits >> 10u) & 0x1fu;
    if (exponent == 0u) {
        return 0.0;
    }
    return asfloat(((bits & 0x8000u) << 16u) | ((exponent + 112u) << 23u) | ((bits & 0x3ffu) << 13u));
}

float4 aerial_texel(uint x, uint y, uint layer) {
    let packed = aerial_texels[x + AERIAL_COLUMNS * (y + AERIAL_ROWS * layer)];
    return float4(
        half_value(packed.x & 0xffffu),
        half_value(packed.x >> 16u),
        half_value(packed.y & 0xffffu),
        half_value(packed.y >> 16u));
}

float4 aerial_layer(float2 uv, uint layer) {
    let size = float2(float(AERIAL_COLUMNS), float(AERIAL_ROWS));
    let at = clamp(clamp(uv, float2(0.0), float2(1.0)) * size - 0.5, float2(0.0), size - 1.0);
    let low = uint2(floor(at));
    let high = min(low + 1u, uint2(AERIAL_COLUMNS - 1u, AERIAL_ROWS - 1u));
    let f = at - floor(at);
    let top = lerp(aerial_texel(low.x, low.y, layer), aerial_texel(high.x, low.y, layer), f.x);
    let bottom = lerp(aerial_texel(low.x, high.y, layer), aerial_texel(high.x, high.y, layer), f.x);
    return lerp(top, bottom, f.y);
}

static const float AERIAL_SLICES = 32.0;

float3 aerial_over_sky(float3 color, float2 uv) {
    let haze = aerial_layer(uv, 2u * uint(AERIAL_SLICES));
    return color * (1.0 - haze.a) + haze.rgb;
}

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

float pixel_along(float3 direction) {
    let facing = max(dot(direction, sky.forward), 0.2);
    return sky.pixel_angle * (facing * sqrt(facing));
}

static const float DISC_RADIUS = 0.01224744871391589;

static const float CORONA_WIDTH = 0.003490658503988659;

static const float3 SUN_LIMB = float3(0.5, 0.6, 0.72);

static const float EDGE_PX = 0.8;

static const float CORONA = 0.045;

static const float SUN_DISC = 1.35;

float moon_cover(float3 direction, float3 moon, float pixel) {
    let offset = direction - moon;
    return smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(sqrt(dot(offset, offset)) - DISC_RADIUS * sky.discs.y));
}

float3 sun_disc(float3 direction, float pixel) {

    let radius = DISC_RADIUS * sky.discs.x;
    let corona_width = CORONA_WIDTH * sky.discs.x;
    let reach = radius + corona_width * 9.0;
    let offset = direction - sky.sun_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let r = min(angle / radius, 1.0);
    let mu = sqrt(1.0 - r * r);
    let limb = float3(1.0) - SUN_LIMB * (1.0 - mu);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    let corona = exp(max(angle - radius, 0.0) / -corona_width) * CORONA;
    return sky.sun_irradiance * ((limb * edge + corona) * SUN_DISC) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
}

static const float MOON_HALO_WIDTH = 0.0020943951023931952;

float mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float mx_bilerp(float v0, float v1, float v2, float v3, float s, float t) {
    let s1 = 1.0 - s;
    return (1.0 - t) * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s);
}

float mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float mx_gradient_float2(uint hash, float x, float y) {
    let h = hash & 7u;
    let u = select(h < 4u, x, y);
    let v = 2.0 * select(h < 4u, y, x);
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

uint mx_rotl32(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b; c -= mx_rotl32(b, 14u);
    a ^= c; a -= mx_rotl32(c, 11u);
    b ^= a; b -= mx_rotl32(a, 25u);
    c ^= b; c -= mx_rotl32(b, 16u);
    a ^= c; a -= mx_rotl32(c, 4u);
    b ^= a; b -= mx_rotl32(a, 14u);
    c ^= b; c -= mx_rotl32(b, 24u);
    return c;
}

uint mx_hash_int2(int x, int y) {
    let start = 0xdeadbeefu + (2u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start);
}

float mx_noise_float2(float2 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let u = mx_fade(fx);
    let v = mx_fade(fy);
    let result = mx_bilerp(
        mx_gradient_float2(mx_hash_int2(X, Y), fx, fy),
        mx_gradient_float2(mx_hash_int2(X + 1, Y), fx - 1.0, fy),
        mx_gradient_float2(mx_hash_int2(X, Y + 1), fx, fy - 1.0),
        mx_gradient_float2(mx_hash_int2(X + 1, Y + 1), fx - 1.0, fy - 1.0),
        u, v);
    return 0.6616 * result;
}

static const uint MARIA_COUNT = 14u;

const MARIA = make_DjkArray_float4_14(
    float4(-0.23, 0.54, 0.3, 0.26),
    float4(-0.72, 0.2, 0.19, 0.42),
    float4(-0.52, 0.02, 0.22, 0.28),
    float4(-0.37, -0.17, 0.13, 0.11),
    float4(0.27, 0.47, 0.18, 0.16),
    float4(0.5, 0.15, 0.24, 0.19),
    float4(0.8, 0.29, 0.09, 0.14),
    float4(0.74, -0.15, 0.12, 0.24),
    float4(0.54, -0.27, 0.1, 0.1),
    float4(-0.27, -0.37, 0.2, 0.17),
    float4(-0.57, -0.41, 0.1, 0.1),
    float4(-0.02, 0.82, 0.45, 0.06),
    float4(0.06, 0.24, 0.09, 0.07),
    float4(0.03, 0.04, 0.07, 0.05));

const MARIA_DEPTH = make_DjkArray_float_14(1.0, 0.82, 0.78, 0.7, 0.86, 0.95, 1.0, 0.82, 0.82, 0.76, 0.9, 0.72, 0.8, 0.6);

const CRATERS = make_DjkArray_float4_8(
    float4(-0.14, -0.69, 0.025, 0.75),
    float4(-0.34, 0.17, 0.027, 0.45),
    float4(-0.61, 0.14, 0.016, 0.4),
    float4(-0.67, 0.4, 0.014, 0.85),
    float4(0.86, -0.15, 0.025, 0.3),
    float4(0.7, 0.27, 0.012, 0.5),
    float4(-0.1, 0.78, 0.025, -0.3),
    float4(-0.93, -0.09, 0.04, -0.32));

float mx_trilerp(float v0, float v1, float v2, float v3, float v4, float v5, float v6, float v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}

float mx_gradient_float3(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

uint mx_hash_int3(int x, int y, int z) {
    let start = 0xdeadbeefu + (3u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start + uint(z));
}

float mx_noise_float3(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let f = p - cell;
    let u = mx_fade(f.x);
    let v = mx_fade(f.y);
    let w = mx_fade(f.z);
    let result = mx_trilerp(
        mx_gradient_float3(mx_hash_int3(X, Y, Z), f.x, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z), f.x - 1.0, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z), f.x, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z), f.x - 1.0, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y, Z + 1), f.x, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z + 1), f.x - 1.0, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z + 1), f.x, f.y - 1.0, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z + 1), f.x - 1.0, f.y - 1.0, f.z - 1.0),
        u, v, w);
    return 0.982 * result;
}

float moon_rays(float2 p, float2 centre, float reach, float strength, float seed) {
    let v = p - centre;
    let d = length(v);
    let streak = smoothstep(0.3, 0.85, mx_noise_float3(float3(normalize(v) * 3.9, seed)));
    return streak * exp(d / -reach) * smoothstep(0.02, 0.07, d) * strength;
}

float moon_ejecta(float2 p, float scale, float share, float seed) {
    let grid = p * scale + seed;
    let cell = floor(grid);
    let hash = frac(sin(dot(cell, float2(127.1, 311.7))) * 43758.5453);
    let size = frac(hash * 13.7 + 0.31);
    let centre = cell + frac(float2(hash * 17.3, hash * 29.9)) * 0.6 + 0.2;
    let r = length(grid - centre) / (size * 0.25 + 0.08);
    return exp(r * r * -1.5) * (size * 0.22 + 0.08) * smoothstep(1.0 - share, 1.02 - share, hash);
}

float3 moon_albedo(float2 p, float pixels) {
    let coarse = smoothstep(20.0, 70.0, pixels);
    let detail = smoothstep(60.0, 220.0, pixels);
    let warped = p
        + float2(mx_noise_float2(p * 3.1), mx_noise_float2(p * 3.1 + 17.3)) * 0.09
        + float2(mx_noise_float2(p * 8.3 + 3.7), mx_noise_float2(p * 8.3 + 9.1)) * 0.035;
    let shore = mx_noise_float2(p * 12.7 + 4.1) * 0.1;
    var dark = 0.0;
    for (var i = 0u; i < MARIA_COUNT; i++) {
        let m = MARIA[i];
        let e = length((warped - m.xy) / m.zw) + shore;
        dark = max(dark, smoothstep(1.08, 0.74, e) * MARIA_DEPTH[i]);
    }
    dark *= mx_noise_float2(p * 6.1 + 11.7) * 0.16 + 0.92;
    let mottle = mx_noise_float2(p * 8.3 + 1.3) * 0.09 * coarse + mx_noise_float2(p * 21.5 + 8.2) * 0.05 * detail;
    var albedo = (1.0 - dark * 0.44) * (mottle + 1.0);
    for (var i = 0u; i < 8u; i++) {
        let c = CRATERS[i];
        let d = length(p - c.xy);
        let near = d / c.z;
        let far = d / (c.z * 3.0);
        albedo += exp(-(near * near)) * c.w * coarse + exp(-(far * far)) * (c.w * 0.2);
    }
    albedo += moon_rays(p, float2(-0.14, -0.69), 0.55, 0.26, 1.7) * (coarse * 0.5 + 0.5)
        + moon_rays(p, float2(-0.34, 0.17), 0.22, 0.14, 5.3) * coarse;
    let craters = (moon_ejecta(p, 21.0, 0.22, 0.0) + moon_ejecta(p, 53.0, 0.15, 7.3)) * detail;
    return lerp(float3(1.0, 0.98, 0.95), float3(0.93, 0.95, 1.0), dark) * (albedo + craters);
}

float3 moon_disc(float3 direction, float pixel) {

    let radius = DISC_RADIUS * sky.discs.y;
    let halo_width = MOON_HALO_WIDTH * sky.discs.y;
    let reach = radius + halo_width * 10.0;
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    var result = sky.moon_surface * sky.moon_glow * exp(max(angle - radius, 0.0) / -halo_width) * (1.0 - edge);
    if (edge > 0.0) {
        let p = float2(dot(offset, sky.moon_right), dot(offset, sky.moon_up)) / radius;
        let z = sqrt(max(1.0 - dot(p, p), 0.0));
        let rough = mx_noise_float2(p * 9.3 + 2.2) * 0.03 + mx_noise_float2(p * 23.1) * 0.01;
        let lit = max(dot(float3(p, z), sky.moon_sun) + rough, 0.0);
        let shade = lit / (lit + z + 1e-3) * 1.7 + lit * 0.15;
        let albedo = moon_albedo(p, (1.0 / pixel) * (radius * 2.0));
        result += sky.moon_surface * albedo * (sky.earthshine * pow(z, 0.4) + shade * sky.moon_opposition) * edge;
    }
    return result;
}

float3 to_galactic(float3 direction) {
    return float3(dot(sky.galactic_x, direction), dot(sky.galactic_y, direction), dot(sky.galactic_z, direction));
}

static const float STAR_CELLS = 80.0;

static const float WARP_B = 0.08442;

static const float WARP_A = 0.31157;

float star_warp(float u) {
    let a = abs(u);
    return u * ((1.0 - a) * (a * WARP_B + WARP_A) + 1.0);
}

[[vk::binding(7, 1)]] Texture2D<float4> star_grid;

float star_warp_slope(float u) {
    let a = abs(u);
    return a * (2.0 * (WARP_B - WARP_A)) - a * a * (3.0 * WARP_B) + (1.0 + WARP_A);
}

static const float STAR_MARGIN = 0.003316125578789226;

static const float STAR_FLUX_EXPONENT = 0.7308241808752198;

static const float STAR_PEAK = 1.0;

static const float SPREAD_PX = 0.8;

static const float BRIGHT_SPREAD = 0.3;

static const float STAR_MORE = 10.0;

static const float STAR_MORE_FROM = 5.0;

static const float naval_sky_common_PI = 3.141592653589793;

static const float TWINKLE_ZENITH = 0.1;

static const float TWINKLE_HORIZON = 0.6;

static const float COLOR_INDEX_LOW = -0.3;

static const float COLOR_INDEX_HIGH = 2.0;

[[vk::binding(8, 1)]] Texture2D<float4> star_ramp;

static const float2 COLOR_FADE = float2(1.5, 5.5);

float3 star_of(float4 texel, float2 local, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let limit = sky.star_limit;
    if (texel.z >= limit + 0.5) {
        return float3(0.0);
    }
    let d = (local - texel.xy) * (2.0 / n) / float2(star_warp_slope(uv.x), star_warp_slope(uv.y));
    let u2 = uv.x * uv.x;
    let v2 = uv.y * uv.y;
    let c = u2 + v2 + 1.0;
    let angle2 = ((v2 + 1.0) * d.x * d.x + (u2 + 1.0) * d.y * d.y - uv.x * uv.y * d.x * d.y * 2.0) / (c * c);
    if (angle2 >= STAR_MARGIN * STAR_MARGIN) {
        return float3(0.0);
    }
    let flux = exp2(texel.z * -STAR_FLUX_EXPONENT) * STAR_PEAK * smoothstep(limit + 0.5, limit - 0.5, texel.z);
    let spread = pixel * SPREAD_PX * max(1.0, (1.5 - texel.z) * BRIGHT_SPREAD + 1.0);
    let fall = angle2 / (STAR_MARGIN * STAR_MARGIN);
    let image = exp(angle2 / (spread * spread * -2.0)) * (1.0 - fall * fall);
    let air = 1.0 - smoothstep(0.0, 0.5, direction.y);

    let hue = texel.w - select(texel.w >= STAR_MORE_FROM, STAR_MORE, 0.0);
    let seed = frac(texel.z * float2(71.37, 23.91) + float2(0.37, 0.11));
    let flicker = sin(sky.time * ((seed.x * 2.3 + 1.9) * (2.0 * naval_sky_common_PI)) + seed.y * 40.0) * 0.6
        + sin(sky.time * ((seed.y * 2.9 + 3.1) * (2.0 * naval_sky_common_PI)) + seed.x * 57.0) * 0.4;
    let twinkle = max(flicker * lerp(TWINKLE_ZENITH, TWINKLE_HORIZON, air * air) + 1.0, 0.15);
    let ramp_u = (hue - COLOR_INDEX_LOW) / (COLOR_INDEX_HIGH - COLOR_INDEX_LOW);
    let tint = star_ramp.SampleLevel(linear_clamp, float2(ramp_u, 0.5), 0.0).rgb;
    let color = lerp(tint, float3(1.0), smoothstep(COLOR_FADE.x, COLOR_FADE.y, texel.z) * 0.6);
    return color * flux * image * twinkle;
}

static const int STAR_LAYERS = 4;

static const int STAR_LAYER_ROWS = 324;

float3 star_in_cell(float face, float2 cell, float2 local, float row, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let at = int2(float2(face * (n + 1.0) + cell.x, cell.y + row));
    var texel = djk_load(star_grid, at, 0);
    var result = star_of(texel, local, uv, direction, pixel);
    for (var layer = 1; layer < STAR_LAYERS && texel.w >= STAR_MORE_FROM; layer++) {
        texel = djk_load(star_grid, at + int2(0, layer * STAR_LAYER_ROWS), 0);
        result += star_of(texel, local, uv, direction, pixel);
    }
    return result;
}

float3 stars(float3 galactic, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let g = galactic;
    let a = abs(g);
    let x_major = a.x >= a.y && a.x >= a.z;
    let y_major = !x_major && a.y >= a.z;
    let major = select(x_major, a.x, select(y_major, a.y, a.z));
    let face = select(x_major, select(g.x >= 0.0, 0.0, 1.0), select(y_major, select(g.y >= 0.0, 2.0, 3.0), select(g.z >= 0.0, 4.0, 5.0)));
    let uv = select(x_major, g.yz, select(y_major, g.zx, g.xy)) / major;
    let grid = (float2(star_warp(uv.x), star_warp(uv.y)) + 1.0) * (n / 2.0);

    let whole = min(floor(grid), float2(n - 1.0));
    let in_whole = grid - whole;
    var result = star_in_cell(face, whole, in_whole, 0.0, uv, direction, pixel);
    let shifted = grid + 0.5;
    let half = floor(shifted);
    let in_half = shifted - half;
    result += star_in_cell(face, half, in_half, n + 1.0, uv, direction, pixel);
    result += star_in_cell(face, float2(half.x, whole.y), float2(in_half.x, in_whole.y), (n + 1.0) * 2.0, uv, direction, pixel);
    result += star_in_cell(face, float2(whole.x, half.y), float2(in_whole.x, in_half.y), (n + 1.0) * 3.0, uv, direction, pixel);
    return result * sky.star_gain;
}

[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map;

[[vk::binding(10, 1)]] SamplerState milky_way_sampler;

static const float MILKY_WAY_ENCODING = 2.0;

float3 milky_way(float3 g, float level) {
    let at = float2(atan2(g.y, g.x) / (2.0 * naval_sky_common_PI) + 0.5, g.z * 0.5 + 0.5);
    let encoded = milky_way_map.SampleLevel(milky_way_sampler, at, level).rgb;
    return encoded * encoded * MILKY_WAY_ENCODING;
}

static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);

float3 celestial_radiance(float3 direction) {
    let pixel = pixel_along(direction);
    var result = sun_disc(direction, pixel) + moon_disc(direction, pixel);
    if (sky.night > 0.0 && direction.y > sky.star_horizon) {
        let galactic = to_galactic(direction);
        let s = stars(galactic, direction, pixel);

        result += (s + (milky_way(galactic, 0.0) + NIGHT_GLOW * sky.haze.z) * sky.milky_way) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
    }
    return result;
}

float3 dome_radiance(float3 direction, float shadow_length) {
    return dome_sky(direction, false, shadow_length) + transmittance_to_space(direction, false) * celestial_radiance(direction);
}

static const float FLASH_CORE = 60.0;

static const float RAYLEIGH_HEIGHT_M = 8000.0;

static const float MIE_HEIGHT_M = 1200.0;

static const float3 FLASH_TINT = float3(0.8, 0.87, 1.0);

float3 flash_airlight(float3 direction) {
    let to_flash = sky.lightning_position - sky.camera_position;
    let reach = max(length(to_flash), 1.0);
    let along = dot(to_flash, direction);
    let offset = max(length(to_flash - direction * along), FLASH_CORE);

    let path = (0.5 * naval_sky_common_PI + atan(along / offset)) / offset;
    let nu = dot(to_flash / reach, direction);
    let height = max(sky.camera_position.y + direction.y * max(along, 0.0), 0.0);

    let scattering = air.rayleigh_scattering * (exp(-height / RAYLEIGH_HEIGHT_M) * rayleigh_phase_function(nu))
        + air.mie_scattering * (exp(-height / MIE_HEIGHT_M) * aerosol_phase(nu));
    let depth = (air.rayleigh_scattering + air.mie_extinction + air.absorption_extinction) * (reach * 0.001);
    return FLASH_TINT * (sky.lightning_intensity * 1e6 * path * 0.001) * scattering * exp(-depth);
}

[shader("fragment")]
float4 dome_fragment(DomeVertex djk_in) : SV_Target0 {
    let direction = normalize(djk_in.view_ray);
    var shadow_length = 0.0;
    shadow_length = clouds_shadow_length(djk_in.position.xy);

    var radiance = aerial_over_sky(dome_radiance(direction, shadow_length), djk_in.position.xy * sky.viewport.zw);

    if (sky.lightning_intensity > 0.0) {
        radiance += flash_airlight(direction);
    }
    return float4(radiance, 1.0);
}
