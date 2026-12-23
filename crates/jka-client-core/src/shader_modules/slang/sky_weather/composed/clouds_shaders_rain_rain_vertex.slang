// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.rain.wgsl.rain_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_12[12];
typedef float2 DjkArray_float2_4[4];
typedef uint DjkArray_uint_6[6];
#include "djk_shared/helpers__make_DjkArray_float2_4_fc28edc6c67d.slang"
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
#include "djk_shared/helpers__ramp_4f9a4e1fd0da.slang"

static const float DOWN_FROM = 0.05;

static const float DOWN_TO = 0.8;

static const float DOWN_SHORTEN = 0.45;

static const float HIGH_SHORTEN = 0.5;

static const float MARGIN = 0.35;
#include "djk_shared/helpers__streak_ea97f7c77728.slang"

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
#include "djk_shared/helpers__ray_intersects_ground_58b66f3a5065.slang"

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
#include "djk_shared/lighting__get_sky_radiance_8a294a514fc2.slang"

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

static const float SKY_ELEVATION = 0.15;
#include "djk_shared/helpers__sky_around_7799f021a110.slang"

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
#include "djk_shared/lighting__get_irradiance_texture_uv_from_r_mu_s_99cff127482c.slang"
#include "djk_shared/atmosphere__get_transmittance_to_sun_b7cbd7245988.slang"
#include "djk_shared/lighting__get_sun_and_sky_irradiance_82dfd03f94d1.slang"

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
        above / naval_sky_common_PI + GRADE_FLOOR * sky.haze.z,
        sea * (SEA_ALBEDO / naval_sky_common_PI) * lerp(float3(1.0), down, 0.5) + GRADE_FLOOR * sky.haze.z * 0.5);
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
