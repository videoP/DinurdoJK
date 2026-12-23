// The sky's environment lighting as ships and the sea read it.
//
// Ports three.js r185 `src/nodes/pmrem/PMREMUtils.js` (`textureCubeUV`, `bilinearCubeUV`, `getFace`,
// `getUV`, `roughnessToMip`): the sampling side of the PMREM (CubeUV) atlas that
// the web game's `sky/environment/Environment.ts` fills and every `pmremTexture(env, direction, roughness)`
// in the web game reads, and three's `EnvironmentNode` convention for diffuse (irradiance is the
// roughest level along the normal, times π).
//
// Compose with naga_oil (`naval_sky::environment_module`) and import:
//
//     #import naval_sky::environment::{SkyEnvironment, env_radiance, env_irradiance}
//
// The functions take the atlas, its sampler and the uniforms as arguments, so a consumer binds them
// in whatever group it likes (`naval_sky::EnvironmentBindings` gives a ready layout).

// `naval_sky::EnvironmentUniforms` on the Rust side. 80 bytes, std140-compatible.
struct SkyEnvironment {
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
};

static const float PI = 3.141592653589793;

// These must match the prefilter (`prefilter.wgsl`, three's PMREMGenerator).
static const float CUBEUV_R0 = 1.0;

static const float CUBEUV_M0 = -2.0;

static const float CUBEUV_R1 = 0.8;

static const float CUBEUV_M1 = -1.0;

static const float CUBEUV_R4 = 0.4;

static const float CUBEUV_M4 = 2.0;

static const float CUBEUV_R5 = 0.305;

static const float CUBEUV_M5 = 3.0;

static const float CUBEUV_R6 = 0.21;

static const float CUBEUV_M6 = 4.0;

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;

static const float CUBEUV_MIN_TILE_SIZE = 16.0;

// Cube face of a direction: 0 +X, 1 +Y, 2 +Z, 3 −X, 4 −Y, 5 −Z.
float cube_uv_face(float3 direction) {
    let a = abs(direction);
    if (a.x > a.z) {
        if (a.x > a.y) {
            return djk_select(3.0, 0.0, direction.x > 0.0);
        }
        return djk_select(4.0, 1.0, direction.y > 0.0);
    }
    if (a.z > a.y) {
        return djk_select(5.0, 2.0, direction.z > 0.0);
    }
    return djk_select(4.0, 1.0, direction.y > 0.0);
}

// Face-local coordinates in [0, 1] (right-handed, three's PMREM face convention).
float2 cube_uv_face_uv(float3 direction, float face) {
    float2 uv = (float2)0;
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

// Roughness → the atlas's level: log2 of the face size for sharp levels (the max mip is the base),
// 3 … −2 for the six extra blurred levels at 16² (three's `roughnessToMip`).
float cube_uv_roughness_to_mip(float roughness) {
    if (roughness >= CUBEUV_R1) {
        return (CUBEUV_R0 - roughness) * (CUBEUV_M1 - CUBEUV_M0) / (CUBEUV_R0 - CUBEUV_R1) + CUBEUV_M0;
    } else if (roughness >= CUBEUV_R4) {
        return (CUBEUV_R1 - roughness) * (CUBEUV_M4 - CUBEUV_M1) / (CUBEUV_R1 - CUBEUV_R4) + CUBEUV_M1;
    } else if (roughness >= CUBEUV_R5) {
        return (CUBEUV_R4 - roughness) * (CUBEUV_M5 - CUBEUV_M4) / (CUBEUV_R4 - CUBEUV_R5) + CUBEUV_M4;
    } else if (roughness >= CUBEUV_R6) {
        return (CUBEUV_R5 - roughness) * (CUBEUV_M6 - CUBEUV_M5) / (CUBEUV_R5 - CUBEUV_R6) + CUBEUV_M5;
    }
    return -2.0 * log2(1.16 * roughness);
}

// Atlas texel coordinates (not normalised) of a direction at an integer level `mip_int`.
float2 cube_uv_texel(float3 direction, float mip_int_in, float max_mip) {
    var face = cube_uv_face(direction);
    let filter_int = max(CUBEUV_MIN_MIP_LEVEL - mip_int_in, 0.0);
    let mip_int = max(mip_int_in, CUBEUV_MIN_MIP_LEVEL);
    let face_size = exp2(mip_int);
    var uv = cube_uv_face_uv(direction, face) * (face_size - 2.0) + 1.0;
    if (face > 2.0) {
        uv.y += face_size;
        face -= 3.0;
    }
    uv.x += face * face_size;
    uv.x += filter_int * 3.0 * CUBEUV_MIN_TILE_SIZE;
    uv.y += 4.0 * (exp2(max_mip) - face_size);
    return uv;
}

// The same tap with its alpha: the luminance the sky would have there without clouds (the bake's, prefiltered with
// the radiance).
float4 cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    let uv = cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return textureSampleLevel(atlas, atlas_sampler, uv, 0.0);
}

// Prefiltered sky radiance along a world direction for a GGX roughness in [0, 1], linear HDR in the
// sea's units: `pmremTexture(env, direction, roughness)` in the web game. Safe in any shader stage
// (it samples level 0 of the atlas explicitly).
float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    return env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}

// `env_radiance` with, in alpha, the luminance the sky would have along the direction without clouds, prefiltered
// alike: the eye meters the scene against it (`sky_mean.wgsl`).
float4 env_radiance_and_clear(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    let mip = clamp(cube_uv_roughness_to_mip(roughness), CUBEUV_M0, env.max_mip);
    let mip_f = frac(mip);
    let mip_int = floor(mip);
    let color0 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int);
    if (mip_f == 0.0) {
        return color0;
    }
    let color1 = cube_uv_bilinear_rgba(atlas, atlas_sampler, env.texel_size, env.max_mip, direction, mip_int + 1.0);
    return lerp(color0, color1, mip_f);
}

// Diffuse sky light on a surface facing `normal`, as three's `EnvironmentNode` computes it: the roughest
// level along the normal times π. A Lambertian surface reflects `albedo / π` of it, so its diffuse
// image-based light is `albedo * env_radiance(normal, 1)`.
float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
    return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * PI;
}
