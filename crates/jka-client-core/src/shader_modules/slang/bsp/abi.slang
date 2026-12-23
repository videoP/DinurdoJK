// Source: geometry/world_model_camera.wgsl, materials/world_interface.wgsl, lighting/world_fog.wgsl.
#include "specialization.slang"
struct Camera {
    float4 view_proj[4];
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4 unjittered_view_proj[4];
    float4 previous_unjittered_view_proj[4];
    float4 jump_shade;
    float4 foliage_wind;
};

struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
    float4 deform_ops[6];
};

struct SurfaceFogSettings {
    float4 color_depth;
    float4 flags;
};

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct LegacyFogControl {
    float4 values;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};

struct PbrSettings {
    uint4 values;
    float4 deluxe;
};

struct PlanarReflectionSettings {
    float4 planes[4];
    float4 viewport;
    float4 debug;
};

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    float4 original_sun_shadow_view_proj[4];
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);
[[vk::binding(3, 0)]] Texture2DArray<float4> vanilla_wake_atlas : register(t3, space0);
[[vk::binding(4, 0)]] ConstantBuffer<VanillaWakePlanes> vanilla_wake_planes : register(b4, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> lightmap_texture : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState lightmap_sampler : register(s3, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);
[[vk::binding(14, 1)]] Texture2D<float4> height_texture : register(t14, space1);
[[vk::binding(15, 1)]] ConstantBuffer<SurfaceFogSettings> surface_fog : register(b15, space1);
[[vk::binding(18, 1)]] Texture2D<float4> emissive_texture : register(t18, space1);
[[vk::binding(28, 1)]] SamplerState pbr_sampler : register(s28, space1);
[[vk::binding(30, 1)]] Texture2D<float4> detail_texture : register(t30, space1);
[[vk::binding(31, 1)]] SamplerState detail_sampler : register(s31, space1);
[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);
[[vk::binding(3, 2)]] ConstantBuffer<PbrSettings> pbr_settings : register(b3, space2);
[[vk::binding(3, 3)]] ConstantBuffer<LegacyFogControl> legacy_fog : register(b3, space3);
[[vk::binding(0, 4)]] Texture2DArray<float4> planar_reflection_texture : register(t0, space4);
[[vk::binding(1, 4)]] SamplerState planar_reflection_sampler : register(s1, space4);
[[vk::binding(2, 4)]] ConstantBuffer<PlanarReflectionSettings> planar_reflection : register(b2, space4);

// WGSL select evaluates both value expressions. Keep false/true order at call sites.
float wgsl_select(float a, float b, bool c) { return c ? b : a; }
uint wgsl_select(uint a, uint b, bool c) { return c ? b : a; }
int wgsl_select(int a, int b, bool c) { return c ? b : a; }
float2 wgsl_select(float2 a, float2 b, bool c) { return c ? b : a; }
float3 wgsl_select(float3 a, float3 b, bool c) { return c ? b : a; }
float4 wgsl_select(float4 a, float4 b, bool c) { return c ? b : a; }
bool wgsl_select(bool a, bool b, bool c) { return c ? b : a; }
float3 wgsl_select(float3 a, float3 b, bool3 c) { return float3(c.x ? b.x : a.x, c.y ? b.y : a.y, c.z ? b.z : a.z); }
float4 project_position(float3 p) {
    return camera.view_proj[0] * p.x + camera.view_proj[1] * p.y + camera.view_proj[2] * p.z + camera.view_proj[3];
}
uint2 planar_dimensions() {
    uint w, h, layers; planar_reflection_texture.GetDimensions(w,h,layers); return uint2(w,h);
}
