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
#include "djk_shared/helpers__djk_dimensions_65d0cf2daef2.slang"
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
#include "djk_shared/helpers__djk_dimensions_c1f8fde7c756.slang"
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2DArray<float4> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
float4 djk_load(Texture2DArray<float4> tex, int2 coord, int layer, int lod) { return tex.Load(int4(coord,layer,lod)); }
#include "djk_shared/helpers__djk_dimensions_227fbbb808fd.slang"
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }
#include "djk_shared/simulation__CloudUniforms_1d9b6cdf12b9.slang"

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;
#include "djk_shared/interface__Marched_2f15babc14d3.slang"

float3 camera_planet() {
    return float3(0.0, clouds.sun.w + clouds.camera.w, 0.0);
}
#include "djk_shared/interface__RayRanges_4f046ad18e40.slang"

struct Intersections {
    float4 first;
    float4 second;
};
#include "djk_shared/helpers__make_Intersections_1ef3b6a8a91f.slang"
#include "djk_shared/helpers__ray_intersects_ground_6e3e49dfc914.slang"

[[vk::binding(11, 2)]] Texture2D<float> scene_depth;
#include "djk_shared/screen__view_depth_3d3625eeb5bb.slang"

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
#include "djk_shared/lighting__FrameLight_63fc399d5535.slang"
#include "djk_shared/interface__DensityProfileLayer_d7b1c3602195.slang"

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
#include "djk_shared/lighting__get_irradiance_texture_uv_from_r_mu_s_99cff127482c.slang"

static const float naval_sky_bruneton_PI = 3.14159265358979323846;

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}

float clamp_distance(float d) {
    return max(d, 0.0);
}
#include "djk_shared/atmosphere__distance_to_top_atmosphere_boundary_f3497fce265c.slang"

static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;

static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
#include "djk_shared/atmosphere__get_transmittance_texture_uv_from_r_mu_537d495c4e34.slang"
#include "djk_shared/atmosphere__get_transmittance_to_sun_b7cbd7245988.slang"
#include "djk_shared/lighting__get_sun_and_sky_scalar_irradiance_413399c3f72e.slang"

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;

[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table;

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;

[[vk::binding(6, 1)]] SamplerState linear_clamp;
#include "djk_shared/interface__SkyUniforms_b50fcbce01fb.slang"

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float naval_sky_common_PI = 3.141592653589793;
#include "djk_shared/lighting__sun_sky_scalar_irradiance_cdf44508b4ba.slang"

static const float PI2 = 6.283185307179586;
#include "djk_shared/lighting__key_scalar_irradiance_12aa568f645d.slang"

static const float METER_TO_KM = 0.001;
#include "djk_shared/lighting__frame_light_a8727ee5dedd.slang"
#include "djk_shared/simulation__weather_mip_level_e0ef6e54d432.slang"

struct CloudMarch {
    float4 color;
    float front_depth;
};
#include "djk_shared/lighting__RayLight_072dfdc9874a.slang"

static const float RECIPROCAL_PI4 = 0.07957747154594767;
#include "djk_shared/interface__henyey_greenstein_70ca9cce22b5.slang"

static const float SILVER_INTENSITY = 0.7;

static const float SILVER_ANISOTROPY = 0.8;

static const float OCTAVE_CONTRIBUTION = 0.8;

static const float OCTAVE_PHASE_ATTENUATION = 0.6;
#include "djk_shared/helpers__phase_function_b0872d24f0a9.slang"

static const float SHELL_SAMPLES = 16.0;

static const float SURFACE_REACH = 12000.0;
#include "djk_shared/helpers__ray_sphere_second_47f01b24ef6a.slang"
#include "djk_shared/helpers__inside_layer_intervals_a1c285f45407.slang"
#include "djk_shared/helpers__planet_to_world_a6879ea8b11f.slang"

[[vk::binding(1, 2)]] Texture2D<float4> local_weather;

[[vk::binding(7, 2)]] SamplerState repeat_sampler;
#include "djk_shared/helpers__shape_altering_094848bb10c0.slang"

static const float SURFACE_STRIDE = 0.06;
#include "djk_shared/screen__MediaSample_f4969bb2d372.slang"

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
#include "djk_shared/helpers__detail_lod_2c91281929e0.slang"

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
#include "djk_shared/screen__sample_media_a70f5ee22d86.slang"
#include "djk_shared/screen__march_optical_depth_cee551e9c1a6.slang"

[[vk::binding(6, 2)]] Texture2DArray<float4> shadow_maps;
#include "djk_shared/shadows__read_shadow_optical_depth_c3f945ab5596.slang"

float remap_clamped(float x, float min1, float max1) {
    let width = max1 - min1;
    return clamp((x - min1) / select(abs(width) < 1e-7, 1e-7, width), 0.0, 1.0);
}
#include "djk_shared/screen__sun_optical_depth_ac8531be02f1.slang"
#include "djk_shared/lighting__clouds_sun_sky_irradiance_8904d9820559.slang"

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

static const float SPENT_DEPTH = 60.0;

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

static const float GROUND_FILL = 0.1;

static const float RECIPROCAL_PI = 0.3183098861837907;
#include "djk_shared/lighting__radiance_from_ground_88b3c076cb4c.slang"

static const float AMBIENT_FLOOR = 0.4;
#include "djk_shared/helpers__sky_occlusion_b74a991782e7.slang"

static const float SLAB_DIFFUSION = 0.1125;
#include "djk_shared/lighting__deck_skylight_3baa85b26edb.slang"
#include "djk_shared/helpers__world_to_planet_8db5cb57f2e3.slang"

static const int FLASH_STEPS = 3;
#include "djk_shared/helpers__coarse_extinction_043b96d6d3a6.slang"

static const float FLASH_CORE = 60.0;

static const float DROPLET_ASYMMETRY = 0.85;

float approximate_multiple_scattering(float optical_depth, float cos_theta) {
    return exp(-optical_depth) * phase_function(cos_theta, 1.0) + later_slab_octaves(optical_depth, cos_theta);
}

static const float3 FLASH_TINT = float3(0.8, 0.87, 1.0);
#include "djk_shared/lighting__flash_radiance_b641e5e48016.slang"

struct AerialSample {
    float3 inscatter;
    float3 transmittance;
};
AerialSample make_AerialSample(float3 a0, float3 a1) { AerialSample result; result.inscatter = a0; result.transmittance = a1; return result; }

static const float AERIAL_SLICES = 32.0;

static const float AERIAL_NEAR = 20.0;

static const float AERIAL_FAR = 450000.0;
#include "djk_shared/atmosphere__aerial_slice_of_33012dcd478d.slang"

static const uint AERIAL_COLUMNS = 32u;

static const uint AERIAL_ROWS = 32u;

[[vk::binding(12, 1)]] StructuredBuffer<uint2> aerial_texels;
#include "djk_shared/helpers__half_value_dbded5eb9200.slang"

float aerial_near_share(float distance) {
    return clamp(distance / AERIAL_NEAR, 0.0, 1.0);
}
#include "djk_shared/atmosphere__aerial_along_c42a29e3b47a.slang"

float2 clip_to_uv(float4 clip) {
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}
#include "djk_shared/atmosphere__approximate_haze_1112f82e404a.slang"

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
