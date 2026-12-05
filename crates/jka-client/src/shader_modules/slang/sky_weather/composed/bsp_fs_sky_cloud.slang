// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp.wgsl.fs_sky_cloud
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];

struct SkyCloudOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
    [[vk::location(2)]] float direction_z : TEXCOORD2;
};

struct Camera {
    row_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    row_major float4x4 unjittered_view_proj;
    row_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;

bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

[[vk::binding(0, 1)]] Texture2D<float4> base_texture;

[[vk::binding(1, 1)]] SamplerState base_sampler;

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
};

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;

#ifndef DJK_MATERIAL_KEY_ALPHA_FUNC
#define DJK_MATERIAL_KEY_ALPHA_FUNC 0u
#endif
static const uint MATERIAL_KEY_ALPHA_FUNC = DJK_MATERIAL_KEY_ALPHA_FUNC;

bool material_alpha_rejects(float alpha) {
    let cutoff = material.params.x;
    if (MATERIAL_KEY_ALPHA_FUNC == 1u) {
        return false;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 2u) {
        return alpha < cutoff;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 3u) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    row_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;

float4 vanilla_sky_night_tone(float4 color) {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}

[shader("fragment")]
float4 fs_sky_cloud(SkyCloudOut input) : SV_Target0 {
    if (ocean_connected_sky_below_horizon(input.direction_z)) { discard; }
    let base = base_texture.Sample(base_sampler, input.uv) * input.color;
    if (material_alpha_rejects(base.a)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}
