// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.march_pass.wgsl.march_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float DjkArray_float_3[3];
typedef float3 DjkArray_float3_4[4];
DjkArray_float_3 make_DjkArray_float_3(float a0, float a1, float a2) { DjkArray_float_3 result = {a0, a1, a2}; return result; }
DjkArray_float3_4 make_DjkArray_float3_4(float3 a0, float3 a1, float3 a2, float3 a3) { DjkArray_float3_4 result = {a0, a1, a2, a3}; return result; }
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2DArray<float4> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
float4 djk_load(Texture2DArray<float4> tex, int2 coord, int layer, int lod) { return tex.Load(int4(coord,layer,lod)); }
uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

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

struct Marched {
    float4 color;
    float front_depth;
    float2 velocity;
    float scene_view_z;
    float shadow_length;
};
Marched make_Marched(float4 a0, float a1, float2 a2, float a3, float a4) { Marched result; result.color = a0; result.front_depth = a1; result.velocity = a2; result.scene_view_z = a3; result.shadow_length = a4; return result; }

float3 camera_planet() {
    return float3(0.0, clouds.sun.w + clouds.camera.w, 0.0);
}

struct RayRanges {
    bool ground;
    float4 first;
    float4 second;
};
RayRanges make_RayRanges(bool a0, float4 a1, float4 a2) { RayRanges result; result.ground = a0; result.first = a1; result.second = a2; return result; }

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

bool ray_intersects_ground(float3 origin, float3 direction) {
    let r = length(origin);
    let mu = dot(origin, direction) / r;
    let bottom = clouds.sun.w;
    return mu < 0.0 && r * r * (mu * mu - 1.0) + bottom * bottom >= 0.0;
}

RayRanges ray_ranges(float3 camera, float3 direction) {
    let spheres = ray_spheres(camera, direction, clouds.sun.w + float4(0.0, clouds.heights.x, clouds.heights.y, clouds.heights.z));
    return make_RayRanges(ray_intersects_ground(camera, direction), spheres.first, spheres.second);
}

float layers_floor(RayRanges ranges) {
    let to_sea = ranges.first.x;
    return min(select(ranges.first.y < 0.0, to_sea, ranges.first.y), to_sea);
}

float2 clouds_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    float2 near_far = {};
    if (camera_height < clouds.heights.x) {

        if (ranges.ground) {
            near_far = float2(-1.0);
        } else {
            near_far = float2(ranges.second.y, min(ranges.second.z, clouds.march.w));
        }
    } else if (camera_height < clouds.heights.y) {

        near_far = float2(clouds.planes.x, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    } else {

        near_far = float2(ranges.first.z, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    }
    return near_far;
}

float2 shadow_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    float2 near_far = {};
    if (camera_height < clouds.heights.z) {
        near_far = float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.w));
    } else {
        near_far = float2(ranges.first.w, select(ranges.ground, ranges.first.x, ranges.second.w));
    }
    near_far.y = min(near_far.y, clouds.shafts.z);
    return near_far;
}

float2 haze_near_far(RayRanges ranges) {
    return float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.z));
}

[[vk::binding(11, 2)]] Texture2D<float> scene_depth;

float view_depth(float depth) {
    let near = clouds.planes.x;
    let far = clouds.planes.y;
    return far * near / (depth * (far - near) + near);
}

[[vk::binding(8, 2)]] SamplerState clamp_sampler;

bool ray_starts_under_water(Texture2D<float4> probe, float2 uv) {
    return probe.SampleLevel(clamp_sampler, uv, 0.0).r > 0.0;
}

[[vk::binding(12, 2)]] Texture2D<float4> underwater_probe;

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

struct SunAndSky {
    float3 sun;
    float3 skylight;
};
SunAndSky make_SunAndSky(float3 a0, float3 a1) { SunAndSky result; result.sun = a0; result.skylight = a1; return result; }

float get_texture_coord_from_unit_range(float x, int texture_size) {
    return 0.5 / float(texture_size) + x * (1.0 - 1.0 / float(texture_size));
}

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

static const float naval_sky_bruneton_PI = 3.14159265358979323846;

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

float clamp_distance(float d) {
    return max(d, 0.0);
}

float distance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    let discriminant = r * r * (mu * mu - 1.0) + atmosphere.top_radius * atmosphere.top_radius;
    return clamp_distance(-r * mu + safe_sqrt(discriminant));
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

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;

[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table;

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;

[[vk::binding(6, 1)]] SamplerState linear_clamp;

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

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float naval_sky_common_PI = 3.141592653589793;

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

float weather_mip_level(float distance, float slant, float pixel_angle) {
    let footprint = distance * pixel_angle / max(slant, 0.05);

    let delta = footprint * clouds.repeats.x * clouds.screen.y * 4.0;
    let delta_max_sqr = delta * delta * 0.1;
    return max(0.0, 0.5 * log2(max(1.0, delta_max_sqr)));
}

struct CloudMarch {
    float4 color;
    float front_depth;
};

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

static const float SHELL_SAMPLES = 16.0;

static const float SURFACE_REACH = 12000.0;

float ray_sphere_second(float3 origin, float3 direction, float radius) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    return select(discriminant < 0.0, -1.0, (-b + sqrt(max(discriminant, 0.0))) * 0.5);
}

bool inside_layer_intervals(float height) {
    let gt = float3(height) > clouds.min_interval_heights.xyz;
    let lt = float3(height) < clouds.max_interval_heights.xyz;
    return any(gt & lt);
}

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

static const float SURFACE_STRIDE = 0.06;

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

static const float NEAR_STEP = 20.0;

static const float2 NEAR_STEP_REACH = float2(800.0, 1500.0);

static const float FINE_DEPTH = 0.35;

static const float FINE_REACH = 600.0;

static const float FINE_STEP = 8.0;

struct OpticalDepth {
    float value;
    float ray_distance;
};
OpticalDepth make_OpticalDepth(float a0, float a1) { OpticalDepth result; result.value = a0; result.ray_distance = a1; return result; }

MediaSample sample_media(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter) {
    return sample_media_at(weather, position, uv, mip_level, jitter, DETAIL_COARSE_LOD);
}

OpticalDepth march_optical_depth(float3 origin, float3 direction, int max_iterations, float mip_level, float jitter) {
    let iterations = int(max(0.0, lerp(float(max_iterations + 1), 1.0, mip_level) - jitter));
    if (iterations == 0) {

        return make_OpticalDepth(0.5, 0.0);
    }
    var step_size = clouds.secondary.z / float(iterations);
    var next_distance = step_size * jitter;
    var optical_depth = 0.0;
    var ray_distance = 0.0;
    for (var i = 0; i < iterations; i++) {
        ray_distance = next_distance;
        let position = ray_distance * direction + origin;
        let uv = weather_uv(position);
        let height = length(position) - clouds.sun.w;
        let weather = sample_weather(uv, height, mip_level, false);
        let media = sample_media(weather, position, uv, mip_level, jitter);
        optical_depth += media.extinction * step_size;
        next_distance += step_size;
        step_size *= clouds.secondary.w;
    }
    return make_OpticalDepth(optical_depth, ray_distance);
}

float distance_to_shadow_top(float3 position) {
    return ray_sphere_second(position, clouds.sun.xyz, clouds.sun.w + clouds.heights.z);
}

float cascade_depth(float3 world) {
    let view = mul(float4(world, 1.0), clouds.view);
    let near = clouds.planes.x;
    let far = clouds.planes.z;
    return (view.z + near) / (near - far);
}

int faded_cascade_index(float3 world, float jitter) {
    let depth = cascade_depth(world);
    let count = int(clouds.shadow_map.x);
    var next = -1;
    var previous = -1;
    var alpha = 0.0;
    for (var i = 0; i < 4; i++) {
        if (i >= count) {
            break;
        }
        var interval = clouds.shadow_intervals[i].xy;
        let center = (interval.x + interval.y) * 0.5;
        let edge = select(depth < center, interval.x, interval.y);
        let margin = edge * edge * 0.5;
        interval += margin * float2(-0.5, 0.5);
        if (i < count - 1) {
            if (depth >= interval.x && depth < interval.y) {
                previous = next;
                next = i;
                alpha = clamp(min(depth - interval.x, interval.y - depth) / margin, 0.0, 1.0);
            }
        } else if (depth >= interval.x) {

            previous = next;
            next = i;
            alpha = clamp((depth - interval.x) / margin, 0.0, 1.0);
        }
    }
    return select(jitter <= alpha, next, previous);
}

float2 shadow_uv(float3 world, int cascade) {
    let clip = mul(float4(world, 1.0), clouds.shadow_matrices[cascade]);
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

[[vk::binding(6, 2)]] Texture2DArray<float4> shadow_maps;

float read_shadow_optical_depth(float2 uv, float distance_to_top, float distance_offset, int cascade) {

    let shadow = shadow_maps.SampleLevel(clamp_sampler, float3(uv, float(cascade)), 0.0);
    let distance_to_front = max(0.0, distance_to_top - distance_offset - shadow.r * 1000.0);
    return min(shadow.b + shadow.a, shadow.g * distance_to_front);
}

float interleaved_gradient_noise(float2 coord) {
    return frac(52.9829189 * frac(dot(coord, float2(0.06711056, 0.00583715))));
}

float2 vogel_disk(int index, int count, float phi) {
    let golden_angle = 2.39996322972865332;
    let r = sqrt(float(index) + 0.5) / sqrt(float(count));
    let theta = float(index) * golden_angle + phi;
    return r * float2(cos(theta), sin(theta));
}

float shadow_optical_depth_pcf(float3 world, float distance_to_top, float distance_offset, float radius, int cascade, float2 pixel) {
    let uv = shadow_uv(world, cascade);
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return 0.0;
    }
    if (radius < 0.1) {
        return read_shadow_optical_depth(uv, distance_to_top, distance_offset, cascade);
    }
    let count = int(clouds.shadow_map.w);
    let texel = 1.0 / clouds.shadow_map.y;
    let phi = interleaved_gradient_noise(pixel) * PI2;
    var sum = 0.0;
    for (var i = 0; i < 16; i++) {
        if (i >= count) {
            break;
        }
        let offset = vogel_disk(i, count, phi);
        sum += read_shadow_optical_depth(uv + offset * radius * texel, distance_to_top, distance_offset, cascade);
    }
    return sum / float(count);
}

float shadow_optical_depth(float3 position, float distance_offset, float radius, float jitter, float2 pixel) {
    if (clouds.experiments.y > 0.5) {
        return 0.0;
    }
    let distance_to_top = distance_to_shadow_top(position);
    if (distance_to_top <= 0.0) {
        return 0.0;
    }
    let world = planet_to_world(position);
    let cascade = faded_cascade_index(world, jitter);
    if (cascade < 0) {
        return 0.0;
    }
    return shadow_optical_depth_pcf(world, distance_to_top, distance_offset, radius, cascade, pixel);
}

float remap_clamped(float x, float min1, float max1) {
    let width = max1 - min1;
    return clamp((x - min1) / select(abs(width) < 1e-7, 1e-7, width), 0.0, 1.0);
}

float sun_optical_depth(float3 position, float height, float3 surface_normal, float mip_level, float jitter, float2 pixel) {

    var toward_sun = make_OpticalDepth(0.5, 0.0);
    if (clouds.experiments.w < 0.5) {
        toward_sun = march_optical_depth(position, clouds.sun.xyz, int(clouds.secondary.x), mip_level, jitter);
    }
    var optical_depth = toward_sun.value;
    if (height < clouds.heights.z) {
        optical_depth += shadow_optical_depth(
            position,
            toward_sun.ray_distance,
            clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, surface_normal), 0.1, 0.0),
            jitter,
            pixel);
    }
    return optical_depth;
}

float3 cloud_debug_color(float3 position, float height, float mip_level, float jitter, float2 pixel) {
    let mode = int(clouds.experiments.x);
    if (mode == 1) { return float3(1.0); }
    if (mode == 2) {
        let tau = sun_optical_depth(position, height, normalize(position), mip_level, jitter, pixel);
        return float3(exp(-tau));
    }
    let world = planet_to_world(position);
    let cascade = faded_cascade_index(world, jitter);
    if (cascade < 0) { return float3(1.0, 0.0, 1.0); }
    if (mode == 3) {
        let palette = make_DjkArray_float3_4(float3(0.1, 1.0, 0.15), float3(0.15, 0.4, 1.0),
            float3(1.0, 0.8, 0.1), float3(0.8, 0.1, 1.0));
        return palette[cascade];
    }
    let uv = shadow_uv(world, cascade);
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return float3(1.0, 0.03, 0.0);
    }
    let radius = clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, normalize(position)), 0.1, 0.0);

    let border = (radius + 0.5) / clouds.shadow_map.y;
    if (any(uv < float2(border)) || any(uv > float2(1.0 - border))) {
        return float3(1.0, 0.4, 0.0);
    }
    return float3(0.03, 1.0, 0.1);
}

SunSky clouds_sun_sky_irradiance(float3 position, float height, FrameLight light) {
    if (clouds.switches.w > 0.5) {
        return key_scalar_irradiance(position * METER_TO_KM);
    }
    let alpha = remap_clamped(height, clouds.heights.x, clouds.heights.y);
    return make_SunSky(lerp(light.lowest.sun, light.highest.sun, alpha), lerp(light.lowest.skylight, light.highest.skylight, alpha));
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

static const float SPENT_DEPTH = 60.0;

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

static const float GROUND_FILL = 0.1;

static const float RECIPROCAL_PI = 0.3183098861837907;

float3 radiance_from_ground(float3 position, float3 surface_normal, WeatherSample weather, float mip_level, float jitter, FrameLight light) {
    var optical_depth = 0.0;
    let iterations = int(clouds.secondary.y);
    if (iterations > 0) {
        optical_depth = march_optical_depth(position, -surface_normal, iterations, mip_level, jitter).value;
    } else {
        let extinction = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction)) * (clouds.medium.x + clouds.medium.y);
        let below = weather.height_fraction * (clouds.max_layer_heights - clouds.min_layer_heights);
        optical_depth = GROUND_FILL * dot(extinction, below);
    }
    let ground_albedo = 0.3;
    let ground_irradiance = light.ground.skylight + (1.0 - clouds.medium.z) * light.ground.sun;
    let bounced = ground_albedo * RECIPROCAL_PI * ground_irradiance;
    return bounced * exp(-optical_depth);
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

float3 world_to_planet(float3 world) {
    return float3(world.x - clouds.camera.x, world.y + clouds.sun.w, world.z - clouds.camera.z);
}

static const int FLASH_STEPS = 3;

float coarse_extinction(float3 position, float mip_level) {
    let weather = sample_weather(weather_uv(position), length(position) - clouds.sun.w, mip_level, false);
    let density = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction));
    return dot(density, float4(1.0)) * (clouds.medium.x + clouds.medium.y);
}

static const float FLASH_CORE = 60.0;

static const float DROPLET_ASYMMETRY = 0.85;

float approximate_multiple_scattering(float optical_depth, float cos_theta) {
    return exp(-optical_depth) * phase_function(cos_theta, 1.0) + later_slab_octaves(optical_depth, cos_theta);
}

static const float3 FLASH_TINT = float3(0.8, 0.87, 1.0);

float3 flash_radiance(float3 position, float3 ray_direction, float mip_level, float jitter) {
    let to_flash = world_to_planet(sky.lightning_position) - position;
    let reach = length(to_flash);
    let direction = to_flash / max(reach, 1e-3);
    let step = reach / float(FLASH_STEPS);
    var optical_depth = 0.0;
    for (var i = 0; i < FLASH_STEPS; i++) {
        optical_depth += coarse_extinction(position + direction * ((float(i) + jitter) * step), mip_level + 1.0) * step;
    }
    let distance = max(reach, FLASH_CORE);
    let irradiance = sky.lightning_intensity * 1e6 / (distance * distance);
    let diffused = RECIPROCAL_PI4 / (1.0 + 0.75 * (1.0 - DROPLET_ASYMMETRY) * optical_depth);
    let scattered = approximate_multiple_scattering(optical_depth, dot(direction, ray_direction));
    return FLASH_TINT * (irradiance * max(scattered, diffused));
}

float3 sample_radiance(float3 position, float height, float2 uv, WeatherSample weather, MediaSample media, float mip_level, float jitter, float3 ray_direction, float2 opacity, RayLight ray, FrameLight light, float2 pixel) {
    let irradiance = clouds_sun_sky_irradiance(position, height, light);
    let surface_normal = normalize(position);
    var column = make_ColumnAbove(0.0, 0.0);
    if (any_deck()) {
        column = column_above(uv, height, mip_level);
    }

    var radiance = float3(0.0);
    if (column.closed < 1.0 || column.optical_depth < SPENT_DEPTH) {
        let optical_depth = sun_optical_depth(position, height, surface_normal, mip_level, jitter, pixel);
        radiance = irradiance.sun * sun_scattering(optical_depth, opacity, media, ray);
    }

    if (clouds.state.x > 0.5 && height < clouds.heights.z && mip_level < 0.5) {
        let ground = radiance_from_ground(position, surface_normal, weather, mip_level, jitter, light);
        radiance += ground * RECIPROCAL_PI4 * clouds.scattering.y;
    }

    radiance += sky_light(irradiance, weather, media, column, surface_normal) * RECIPROCAL_PI4 * clouds.scattering.x;

    if (sky.lightning_intensity > 0.0) {
        radiance += flash_radiance(position, ray_direction, mip_level, jitter);
    }
    radiance *= media.scattering;

    let slab = dot(clouds.layer_slabs, media.weight);
    if (clouds.state.y > 0.5 && slab > 0.0) {
        radiance *= 1.0 - slab * clouds.scattering.z * exp(-media.extinction * clouds.scattering.w);
    }
    return radiance;
}

CloudMarch march_clouds(float3 ray_origin, float3 ray_direction, float2 ray_near_far, float cos_theta, float jitter, float ray_start_texels_per_pixel, FrameLight light, float2 pixel) {
    var radiance_integral = float3(0.0);
    var transmittance_integral = 1.0;
    var weighted_distance_sum = 0.0;
    var transmittance_sum = 0.0;
    let ray = ray_light(cos_theta);

    let max_ray_distance = ray_near_far.y - ray_near_far.x;
    let perspective = clouds.march_limits.x;

    let far_scale = lerp(1.0, clouds.experiments.z, smoothstep(1500.0, 5000.0, ray_near_far.x));
    let min_step = clouds.march.y * far_scale;
    let max_step = clouds.march.z * far_scale;
    var step_size = (clouds.march.y + (perspective - 1.0) * ray_near_far.x) * far_scale;

    let vertical = max(abs(dot(normalize(ray_origin), ray_direction)), 1e-3);
    let shell = max(clouds.heights.z - clouds.heights.w, min_step);
    step_size = min(step_size, max(min_step, shell / (SHELL_SAMPLES * vertical)));

    var ray_distance = step_size * jitter * 2.0;
    let max_iterations = int(clouds.march.x);

    let surface_top = select(clouds.min_layer_heights.w < 0.0, clouds.max_layer_heights.w, -1e9);

    for (var i = 0; i < max_iterations; i++) {
        if (ray_distance > max_ray_distance) {
            break;
        }
        let position = ray_distance * ray_direction + ray_origin;
        let height = length(position) - clouds.sun.w;
        let mip_level = log2(max(1.0, ray_start_texels_per_pixel + ray_distance * 1e-5));
        let in_band = height < surface_top;

        if (in_band && ray_distance > SURFACE_REACH) {

            let exit = ray_sphere_second(ray_origin, ray_direction, clouds.sun.w + surface_top);
            step_size *= perspective;
            ray_distance = max(exit, ray_distance + step_size);
            continue;
        }

        if (inside_layer_intervals(height)) {
            step_size *= perspective;
            ray_distance += lerp(step_size, max_step, min(1.0, mip_level));
            continue;
        }

        let uv = weather_uv(position);
        let weather = sample_weather(uv, height, mip_level, false);
        if (!any(weather.density > float4(clouds.march_limits.y))) {

            step_size *= perspective;
            let stride = select(in_band, SURFACE_STRIDE * ray_distance, 0.0);
            ray_distance += max(lerp(step_size, max_step, min(1.0, mip_level)), stride);
            continue;
        }

        let camera_distance = ray_near_far.x + ray_distance;
        let media = sample_media_at(weather, position, uv, mip_level, jitter, detail_lod(step_size, camera_distance));

        var segment = step_size;
        var fine = false;
        let slab = in_band || dot(media.weight, clouds.layer_slabs) > 0.5;
        let near_step = lerp(min(step_size, NEAR_STEP), step_size, smoothstep(NEAR_STEP_REACH.x, NEAR_STEP_REACH.y, camera_distance));
        if ((slab || near_step < step_size) && media.extinction > clouds.march_limits.z) {
            let even = FINE_DEPTH / media.extinction;
            let near = ray_distance < FINE_REACH;

            var most = select(slab, select(in_band, 4.0, 2.0), 1.0) * step_size;
            if (!slab) {
                most = min(most, near_step);
            }
            let least = min(min(select(slab && near, FINE_STEP, step_size), step_size), most);
            segment = clamp(even, least, most);
            fine = segment != step_size;
        }
        if (media.extinction > clouds.march_limits.z) {

            let transmittance = exp(-media.extinction * segment);
            float3 radiance = {};
            if (clouds.experiments.x >= 1.0 && clouds.experiments.x <= 4.0) {
                radiance = cloud_debug_color(position, height, mip_level, jitter, pixel) * media.extinction;
            } else {
                radiance = sample_radiance(
                position,
                height,
                uv,
                weather,
                media,
                mip_level,
                jitter,
                ray_direction,
                1.0 - transmittance_integral * float2(1.0, transmittance),
                ray,
                light,
                pixel);
            }

            let clamped_extinction = max(media.extinction, 1e-7);
            let scattering_integral = (radiance - radiance * transmittance) / clamped_extinction;
            radiance_integral += transmittance_integral * scattering_integral;
            transmittance_integral *= transmittance;

            weighted_distance_sum += ray_distance * transmittance_integral;
            transmittance_sum += transmittance_integral;
        }

        if (transmittance_integral <= clouds.march_limits.w) {
            break;
        }

        step_size *= perspective;
        ray_distance += select(fine, segment, step_size);
    }

    CloudMarch result = {};
    result.front_depth = select(transmittance_sum > 0.0, weighted_distance_sum / transmittance_sum, -1.0);
    result.color = float4(radiance_integral, remap_clamped(transmittance_integral, 1.0, clouds.march_limits.w));
    return result;
}

float march_shadow_length(float3 ray_origin, float3 ray_direction, float2 ray_near_far, float jitter, float2 pixel) {
    var shadow_length = 0.0;
    let max_ray_distance = ray_near_far.y - ray_near_far.x;
    var step_size = clouds.shafts.y;
    var ray_distance = step_size * jitter;
    let attenuation = 1.0;
    let max_iterations = int(clouds.shafts.x);
    for (var i = 0; i < max_iterations; i++) {
        if (ray_distance > max_ray_distance) {
            break;
        }
        let position = ray_distance * ray_direction + ray_origin;
        let optical_depth = shadow_optical_depth(position, 0.0, 0.0, jitter, pixel);
        shadow_length += (1.0 - exp(-optical_depth)) * step_size * attenuation;
        step_size *= clouds.march_limits.x;
        ray_distance += step_size;
    }
    return shadow_length;
}

struct AerialSample {
    float3 inscatter;
    float3 transmittance;
};
AerialSample make_AerialSample(float3 a0, float3 a1) { AerialSample result; result.inscatter = a0; result.transmittance = a1; return result; }

static const float AERIAL_SLICES = 32.0;

static const float AERIAL_NEAR = 20.0;

static const float AERIAL_FAR = 450000.0;

float aerial_slice_of(float distance) {
    let k = log(max(distance, AERIAL_NEAR) / AERIAL_NEAR) / log(AERIAL_FAR / AERIAL_NEAR) * (AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, AERIAL_SLICES - 1.0);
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

float aerial_near_share(float distance) {
    return clamp(distance / AERIAL_NEAR, 0.0, 1.0);
}

AerialSample aerial_along(float2 uv, float distance) {
    let slices = uint(AERIAL_SLICES);
    let k = aerial_slice_of(distance);
    let near = uint(floor(k));
    let far = min(near + 1u, slices - 1u);
    let f = k - floor(k);
    let inscatter = lerp(aerial_layer(uv, near), aerial_layer(uv, far), f).rgb;
    let opacity = lerp(aerial_layer(uv, slices + near), aerial_layer(uv, slices + far), f).rgb;
    let share = aerial_near_share(distance);
    return make_AerialSample(inscatter * share, 1.0 - opacity * share);
}

float2 clip_to_uv(float4 clip) {
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

float4 approximate_haze(float3 ray_origin, float3 ray_direction, float max_ray_distance, float cos_theta, float shadow_length, FrameLight light) {
    let camera_height = clouds.camera.w;
    let modulation = remap_clamped(clouds.medium.z, 0.2, 0.4);
    if (camera_height * modulation < 0.0) {
        return float4(0.0);
    }
    let density = modulation * clouds.haze.x * exp(-camera_height * clouds.haze.y);
    if (density < 1e-7) {
        return float4(0.0);
    }

    let bottom = clouds.sun.w;
    let normal_at_origin = normalize(ray_origin);
    let normal_at_horizon = (ray_origin - dot(ray_origin, ray_direction) * ray_direction) / bottom;
    let alpha = remap_clamped(dot(normal_at_origin, normal_at_horizon), 0.9, 1.0);
    let normal = lerp(normal_at_origin, normal_at_horizon, alpha);

    let angle = max(dot(normal, ray_direction), 1e-5);
    let exponent = angle * clouds.haze.y;
    let linear_term = density / clouds.haze.y / angle;

    let exp_term = 1.0 - exp(-max_ray_distance * exponent);
    let shadow_exp_term = 1.0 - exp(-min(max_ray_distance, shadow_length) * exponent);
    let optical_depth = exp_term * linear_term;
    let shadow_optical_depth = max((exp_term - shadow_exp_term) * linear_term, 0.0);
    let transmittance = clamp(1.0 - exp(-optical_depth), 0.0, 1.0);
    let shadow_transmittance = clamp(1.0 - exp(-shadow_optical_depth), 0.0, 1.0);

    var inscatter = light.ground.sun * phase_function(cos_theta, 1.0) * shadow_transmittance;
    inscatter += light.ground.skylight * RECIPROCAL_PI4 * clouds.scattering.x * transmittance;
    inscatter *= clouds.haze.z / (clouds.haze.w + clouds.haze.z);
    return float4(inscatter, transmittance);
}

Marched march_pixel(uint2 pixel, float jitter) {
    let size = clouds.screen.xy;
    let uv = (float2(pixel) + 0.5) / size;
    let ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);

    let tangent = 1.0 / clouds.forward.w;
    let view_ray = float3(ndc.x * tangent * clouds.viewport.x / clouds.viewport.y, ndc.y * tangent, -1.0);
    let rotation = float3x3(clouds.view[0].xyz, clouds.view[1].xyz, clouds.view[2].xyz);
    let ray_direction = normalize(mul(view_ray, transpose(rotation)));
    let camera = camera_planet();
    let cos_theta = dot(clouds.sun.xyz, ray_direction);

    let ranges = ray_ranges(camera, ray_direction);
    var ray_near_far = clouds_near_far(ranges);
    var shadow_ray_near_far = shadow_near_far(ranges);
    var haze_ray_near_far = haze_near_far(ranges);

    let depth_size = djk_dimensions(scene_depth);
    let depth_pixel = min(uint2(uv * float2(depth_size)), depth_size - 1u);
    let depth = djk_load(scene_depth, depth_pixel, 0);
    var scene_view_z = 0.0;
    var ray_distance_to_scene = 0.0;
    if (depth > 0.0) {
        scene_view_z = view_depth(depth);
        ray_distance_to_scene = scene_view_z / max(dot(ray_direction, clouds.forward.xyz), 1e-4);
        ray_near_far.y = min(ray_near_far.y, ray_distance_to_scene);
        shadow_ray_near_far.y = min(shadow_ray_near_far.y, ray_distance_to_scene);
        haze_ray_near_far.y = min(haze_ray_near_far.y, ray_distance_to_scene);
    }

    let submerged = ray_starts_under_water(underwater_probe, uv);
    let intersects_ground = submerged || any(ray_near_far < float2(0.0));
    let intersects_scene = ray_near_far.y < ray_near_far.x;

    let light = frame_light(camera);
    let pixel_position = float2(pixel);

    let pixel_angle = 2.0 / (clouds.forward.w * size.y);

    var color = float4(0.0);
    var front_depth = ray_near_far.y;
    var velocity = float2(0.0);
    var shadow_length = 0.0;
    var hit_clouds = false;

    if (!intersects_ground && !intersects_scene) {
        let ray_origin = ray_near_far.x * ray_direction + camera;
        let slant = abs(dot(normalize(ray_origin), ray_direction));
        var mip_level = weather_mip_level(ray_near_far.x, slant, pixel_angle) * clouds.planes.w;
        mip_level = lerp(0.0, mip_level, min(1.0, 0.2 * clouds.camera.w / clouds.heights.y));
        let marched = march_clouds(ray_origin, ray_direction, ray_near_far, cos_theta, jitter, pow(2.0, mip_level), light, pixel_position);
        color = marched.color;

        hit_clouds = marched.front_depth >= 0.0;
        if (hit_clouds) {
            front_depth = ray_near_far.x + marched.front_depth;
            if (clouds.shafts.w > 0.5) {

                shadow_ray_near_far.y = lerp(shadow_ray_near_far.y, min(front_depth, shadow_ray_near_far.y), color.a);

                if (all(shadow_ray_near_far >= float2(0.0))) {
                    shadow_length = march_shadow_length(
                        shadow_ray_near_far.x * ray_direction + camera,
                        ray_direction,
                        shadow_ray_near_far,
                        jitter,
                        pixel_position);
                }
            }
            if (clouds.switches.z > 0.5) {
                haze_ray_near_far.y = lerp(haze_ray_near_far.y, min(front_depth, haze_ray_near_far.y), color.a);
            }

            if (clouds.experiments.x < 0.5 || clouds.experiments.x > 4.5) {
                let air = aerial_along(uv, front_depth);
                color = float4(color.rgb * air.transmittance + air.inscatter * color.a, color.a);
            }

            let front_world = clouds.camera.xyz + ray_direction * front_depth;
            let previous = mul(float4(front_world - clouds.drift_step.xyz, 1.0), clouds.previous_view_projection);
            velocity = uv - clip_to_uv(previous);
        }
    }

    if (!hit_clouds) {
        if (clouds.shafts.w > 0.5 && !submerged && all(shadow_ray_near_far >= float2(0.0))) {
            shadow_length = march_shadow_length(
                shadow_ray_near_far.x * ray_direction + camera,
                ray_direction,
                shadow_ray_near_far,
                jitter,
                pixel_position);
        }

        float4 previous = {};
        if (scene_view_z > 0.0) {
            front_depth = scene_view_z;
            previous = mul(float4(clouds.camera.xyz + ray_direction * ray_distance_to_scene, 1.0), clouds.previous_view_projection);
        } else {
            front_depth = clouds.planes.y;
            previous = mul(float4(ray_direction, 0.0), clouds.previous_view_projection);
        }
        velocity = uv - clip_to_uv(previous);
    }

    if (clouds.switches.z > 0.5 && !submerged && (clouds.experiments.x < 0.5 || clouds.experiments.x > 4.5)) {
        let haze = approximate_haze(
            clouds.planes.x * ray_direction + camera,
            ray_direction,
            haze_ray_near_far.y - haze_ray_near_far.x,
            cos_theta,
            shadow_length,
            light);
        color = float4(lerp(color.rgb, haze.rgb, haze.a), color.a * (1.0 - haze.a) + haze.a);
    }
    return make_Marched(color, front_depth, velocity, scene_view_z, shadow_length);
}

[[vk::binding(5, 2)]] Texture2D<float4> blue_noise;

static const float GOLDEN_RATIO = 0.6180339887498949;

float march_jitter(uint2 pixel, uint djk_sample) {
    let level = djk_load(blue_noise, int2(pixel % uint2(128u)), 0).r;
    return frac((level * 255.0 + 0.5) / 256.0 + float(djk_sample % 256u) * GOLDEN_RATIO);
}

[[vk::binding(0, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> color_out;

[[vk::binding(1, 3)]] [vk::image_format("rgba32f")] RWTexture2D<float4> depth_velocity_out;

[[vk::binding(2, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> shadow_length_out;

[shader("compute")]
[numthreads(8, 8, 1)]
void march_main(uint3 id : SV_DispatchThreadID) {
    let low = id.xy;
    if (any(low >= uint2(clouds.screen.zw))) {
        return;
    }
    let pixel = min(low * 4u + uint2(clouds.frame.yz), uint2(clouds.screen.xy) - 1u);

    let marched = march_pixel(pixel, march_jitter(pixel, uint(clouds.frame.x) / 16u));
    djk_store(color_out, low, marched.color);
    djk_store(depth_velocity_out, low, float4(marched.front_depth, marched.velocity, marched.scene_view_z));
    djk_store(shadow_length_out, low, float4(marched.shadow_length * METER_TO_KM, 0.0, 0.0, 1.0));
}
