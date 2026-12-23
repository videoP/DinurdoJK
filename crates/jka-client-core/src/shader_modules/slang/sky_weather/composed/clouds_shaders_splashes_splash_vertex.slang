// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.splashes.wgsl.splash_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float3 DjkArray_float3_8[8];
typedef uint DjkArray_uint_12[12];
typedef float DjkArray_float_4[4];
DjkArray_float3_8 make_DjkArray_float3_8(float3 a0, float3 a1, float3 a2, float3 a3, float3 a4, float3 a5, float3 a6, float3 a7) { DjkArray_float3_8 result = {a0, a1, a2, a3, a4, a5, a6, a7}; return result; }
DjkArray_uint_12 make_DjkArray_uint_12(uint a0, uint a1, uint a2, uint a3, uint a4, uint a5, uint a6, uint a7, uint a8, uint a9, uint a10, uint a11) { DjkArray_uint_12 result = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11}; return result; }
DjkArray_float_4 make_DjkArray_float_4(float a0, float a1, float a2, float a3) { DjkArray_float_4 result = {a0, a1, a2, a3}; return result; }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

struct SplashVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float part : TEXCOORD1;
    [[vk::location(2)]] float age : TEXCOORD2;
    [[vk::location(3)]] float fade : TEXCOORD3;
    [[vk::location(4)]] float3 water : TEXCOORD4;
    [[vk::location(5)]] float3 spray : TEXCOORD5;
};

struct SplashUniforms {
    row_major float4x4 view;
    row_major float4x4 projection;
    float4 cycles;
    float4 region;
    float2 camera_xz;
    float camera_height;
    float opacity;
    float size;
    float direct_share;
    float grey;
    float sea_span;
};

[[vk::binding(0, 2)]] ConstantBuffer<SplashUniforms> splashes;

float pcg(float seed) {
    let state = uint(seed) * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return float((word >> 22u) ^ word) * (1.0 / 4294967296.0);
}

static const float REGION = 64.0;

[[vk::binding(1, 2)]] Texture2D<float4> sea_heights;

[[vk::binding(2, 2)]] SamplerState sea_sampler;

static const float LIFT = 0.2;

static const float RING = 0.45;

static const float CROWN_LIFE = 0.25;

static const float CROWN_HEIGHT = 0.26;

static const float CROWN_WIDTH = 0.12;
#include "djk_shared/helpers__ramp_4f9a4e1fd0da.slang"

static const float FAR_FROM = 100.0;

static const float FAR_TO = 140.0;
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

static const float PI = 3.14159265358979323846;

float rayleigh_phase_function(float nu) {
    let k = 3.0 / (16.0 * PI);
    return k * (1.0 + nu * nu);
}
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

static const float RING_LIGHT = 1.15;

static const float CROWN_LIGHT = 1.9;

static const float CROWN_GLINT = 0.15;

[shader("vertex")]
SplashVertex splash_vertex(uint index : SV_VertexID, [[vk::location(0)]] float4 splash : TEXCOORD0) {

    var corners = make_DjkArray_float3_8(
        float3(-1.0, -1.0, 0.0), float3(1.0, -1.0, 0.0), float3(-1.0, 1.0, 0.0), float3(1.0, 1.0, 0.0),
        float3(-1.0, 0.0, 1.0), float3(1.0, 0.0, 1.0), float3(-1.0, 1.0, 1.0), float3(1.0, 1.0, 1.0));
    var order = make_DjkArray_uint_12(0u, 1u, 2u, 2u, 1u, 3u, 4u, 5u, 6u, 6u, 5u, 7u);
    var lives = make_DjkArray_float_4(120.0, 100.0, 80.0, 60.0);
    let corner = corners[order[index % 12u]];
    let k = int(splash.w);
    let seed = frac(splash.w);
    let cycle = splashes.cycles[k] + splash.z;
    let progress = frac(cycle);

    let life = floor(cycle) % lives[k];
    let key = life * 7919.0 + floor(seed * 65536.0);
    let scatter = float2(pcg(key), pcg(key + 104729.0));
    let q = frac(splash.xy + scatter + splashes.region.xy) - 0.5;
    let edge = max(abs(q.x), abs(q.y));
    let xz = splashes.region.zw + q * REGION;

    var sea = 0.0;
    var water = 1.0;
    if (splashes.sea_span > 0.0) {
        let surface = sea_heights.SampleLevel(sea_sampler, (splashes.camera_xz + xz) / splashes.sea_span, 0.0);
        sea = surface.r;

        water = step(0.99, surface.a);
    }
    let base = float3(xz.x, sea + LIFT - splashes.camera_height, xz.y);
    let crown = corner.z > 0.5;
    let radius = (sqrt(progress) * 0.85 + 0.15) * RING * splashes.size;
    let view = normalize(base);
    let side = normalize(float3(-view.z, 0.0, view.x) + float3(1e-5, 0.0, 0.0));
    let rise = sin(min(progress / CROWN_LIFE, 1.0) * 3.141592653589793) * CROWN_HEIGHT * splashes.size;
    let ring = base + float3(corner.x * radius, 0.0, corner.y * radius);
    let standing = base + side * (corner.x * CROWN_WIDTH * splashes.size) + float3(0.0, corner.y * rise, 0.0);
    let position = select(crown, standing, ring);
    SplashVertex djk_out = {};
    djk_out.local = corner.xy;
    djk_out.part = corner.z;
    djk_out.age = progress;
    djk_out.fade = (1.0 - ramp(0.36, 0.5, edge)) * (1.0 - ramp(FAR_FROM, FAR_TO, length(base))) * splashes.opacity * water;

    let around = sky_around(view, splashes.grey) * (sky.flash + 1.0);
    djk_out.water = around * RING_LIGHT;
    djk_out.spray = around * CROWN_LIGHT + sky.light_color * splashes.direct_share * CROWN_GLINT;
    djk_out.position = mul(float4((mul(float4(position, 0.0), splashes.view)).xyz, 1.0), splashes.projection);
    return djk_out;
}
