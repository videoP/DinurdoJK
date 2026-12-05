// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"
























struct wp_naval_ocean_sky_environment_SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};static const float wp_naval_ocean_sky_environment_PI = 3.141592653589793;


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE = 16.0;


float wp_naval_ocean_sky_environment_cube_uv_face(float3 direction) {
    let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return select(direction.x > 0.0, 0.0, 3.0);
        }
        return select(direction.y > 0.0, 1.0, 4.0);
    }
    if (a.z > a.y) {
        return select(direction.z > 0.0, 2.0, 5.0);
    }
    return select(direction.y > 0.0, 1.0, 4.0);
}


float2 wp_naval_ocean_sky_environment_cube_uv_face_uv(float3 direction, float face) {
    var uv: float2 = (float2)0;
    if (face == 0.0) {
        uv = float2(direction.z, direction.y) / abs(direction.x);
    } else if (face == 1.0) {
        uv = float2(-direction.x, -direction.z) / abs(direction.y);
    } else if (face == 2.0) {
        uv = float2(-direction.x, direction.y) / abs(direction.z);
    } else if (face == 3.0) {
        uv = float2(-direction.z, direction.y) / abs(direction.x);
    } else if (face == 4.0) {
        uv = float2(-direction.x, direction.z) / abs(direction.y);
    } else {
        uv = float2(direction.x, direction.y) / abs(direction.z);
    }
    return 0.5 * (uv + 1.0);
}



float wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R1) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R0 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M1 - wp_naval_ocean_sky_environment_CUBEUV_M0) / (wp_naval_ocean_sky_environment_CUBEUV_R0 - wp_naval_ocean_sky_environment_CUBEUV_R1) + wp_naval_ocean_sky_environment_CUBEUV_M0;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R4) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R1 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M4 - wp_naval_ocean_sky_environment_CUBEUV_M1) / (wp_naval_ocean_sky_environment_CUBEUV_R1 - wp_naval_ocean_sky_environment_CUBEUV_R4) + wp_naval_ocean_sky_environment_CUBEUV_M1;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R5) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R4 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M5 - wp_naval_ocean_sky_environment_CUBEUV_M4) / (wp_naval_ocean_sky_environment_CUBEUV_R4 - wp_naval_ocean_sky_environment_CUBEUV_R5) + wp_naval_ocean_sky_environment_CUBEUV_M4;
    } else if (roughness >= wp_naval_ocean_sky_environment_CUBEUV_R6) {
        return (wp_naval_ocean_sky_environment_CUBEUV_R5 - roughness) * (wp_naval_ocean_sky_environment_CUBEUV_M6 - wp_naval_ocean_sky_environment_CUBEUV_M5) / (wp_naval_ocean_sky_environment_CUBEUV_R5 - wp_naval_ocean_sky_environment_CUBEUV_R6) + wp_naval_ocean_sky_environment_CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}



struct wp_naval_ocean_sky_environment_CubeUvPoint {
    float2 uv;
    float face;
};wp_naval_ocean_sky_environment_CubeUvPoint wp_naval_ocean_sky_environment_cube_uv_point(float3 direction) {
    let face = wp_naval_ocean_sky_environment_cube_uv_face(direction);
    return wp_naval_ocean_sky_environment_CubeUvPoint(wp_naval_ocean_sky_environment_cube_uv_face_uv(direction, face), face);
}


float2 wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int_in, float max_mip) {
    var face = wp_point.face;
    let filter_int = max(wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = wp_point.uv * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}


float2 wp_naval_ocean_sky_environment_cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    return wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int_in, max_mip);
}

float3 wp_naval_ocean_sky_environment_cube_uv_point_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, wp_naval_ocean_sky_environment_CubeUvPoint wp_point, float mip_int) {
    let uv = wp_naval_ocean_sky_environment_cube_uv_point_texel(wp_point, mip_int, env.max_mip) * env.texel_size;
    return wp_sample_level(atlas, atlas_sampler, uv, 0.0).rgb;
}

float3 wp_naval_ocean_sky_environment_cube_uv_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float mip_int) {
    return wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_naval_ocean_sky_environment_cube_uv_point(direction), mip_int);
}



float2 wp_naval_ocean_sky_environment_env_level(wp_naval_ocean_sky_environment_SkyEnvironment env, float roughness) {
    let mip = clamp(wp_naval_ocean_sky_environment_cube_uv_roughness_to_mip(roughness), wp_naval_ocean_sky_environment_CUBEUV_M0, env.max_mip);
    return float2(floor(mip), frac(mip));
}


float3 wp_naval_ocean_sky_environment_env_radiance_level(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float2 level) {
    let wp_point = wp_naval_ocean_sky_environment_cube_uv_point(direction);
    let color0 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x);
    if (level.y == 0.0) {
        return color0;
    }
    let color1 = wp_naval_ocean_sky_environment_cube_uv_point_bilinear(atlas, atlas_sampler, env, wp_point, level.x + 1.0);
    return lerp(color0, color1, level.y);
}




float3 wp_naval_ocean_sky_environment_env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 direction, float roughness) {
    return wp_naval_ocean_sky_environment_env_radiance_level(atlas, atlas_sampler, env, direction, wp_naval_ocean_sky_environment_env_level(env, roughness));
}




float3 wp_naval_ocean_sky_environment_env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, wp_naval_ocean_sky_environment_SkyEnvironment env, float3 normal) {
    return wp_naval_ocean_sky_environment_env_radiance(atlas, atlas_sampler, env, normal, 1.0) * wp_naval_ocean_sky_environment_PI;
}




float3 wp_naval_ocean_sky_environment_env_reflection_direction(float3 normal, float3 view, float roughness) {
    let mirror = reflect(-view, normal);
    let r2 = roughness * roughness;
    return normalize(lerp(mirror, normal, r2 * r2));
}








struct wp_naval_camera_Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<wp_naval_camera_Camera> wp_naval_camera_camera : register(b0, space0);





float3 wp_naval_camera_curved(float3 world) {
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return float3(world.x, world.y - wp_naval_camera_camera.curvature * dot(across, across), world.z);
}

float4 wp_naval_camera_world_to_clip(float3 world) {
    return mul(float4(wp_naval_camera_curved(world), 1.0), wp_naval_camera_camera.view_projection);
}



float2 wp_naval_camera_ndc_from_pixel(float2 pixel) {
    let uv = pixel * wp_naval_camera_camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 wp_naval_camera_view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), wp_naval_camera_camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - wp_naval_camera_camera.position);
}




float wp_naval_camera_view_depth(float depth) {
    return wp_naval_camera_camera.far * wp_naval_camera_camera.near / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}











[[vk::binding(0, 1)]] Texture2D<float4> sky_atlas : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState sky_sampler : register(s1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space1);

struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 ndc : TEXCOORD0;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.ndc = uv * 2.0 - 1.0;
    wp_output.clip = float4(wp_output.ndc, 0.0, 1.0);
    return wp_output;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    return float4(wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, wp_naval_camera_view_ray(wp_input.ndc), 0.0), 1.0);
}


