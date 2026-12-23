// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/environment.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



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
};static const float PI = 3.141592653589793;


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


float cube_uv_face(float3 direction) {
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


float2 cube_uv_face_uv(float3 direction, float face) {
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



float3 cube_uv_direction(float2 uv_in, float face) {
    let uv = uv_in * 2.0 - 1.0;
    if (face == 0.0) {
        return float3(1.0, uv.y, uv.x);
    } else if (face == 1.0) {
        return float3(-uv.x, 1.0, -uv.y);
    } else if (face == 2.0) {
        return float3(-uv.x, uv.y, 1.0);
    } else if (face == 3.0) {
        return float3(-1.0, uv.y, -uv.x);
    } else if (face == 4.0) {
        return float3(-uv.x, -1.0, uv.y);
    }
    return float3(uv.x, uv.y, -1.0);
}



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


float3 cube_uv_bilinear(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    return cube_uv_bilinear_rgba(atlas, atlas_sampler, texel_size, max_mip, direction, mip_int).rgb;
}



float4 cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
    let uv = cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return wp_sample_level(atlas, atlas_sampler, uv, 0.0);
}




float3 env_radiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 direction, float roughness) {
    return env_radiance_and_clear(atlas, atlas_sampler, env, direction, roughness).rgb;
}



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




float3 env_irradiance(Texture2D<float4> atlas, SamplerState atlas_sampler, SkyEnvironment env, float3 normal) {
    return env_radiance(atlas, atlas_sampler, env, normal, 1.0) * PI;
}




float3 env_reflection_direction(float3 normal, float3 view, float roughness) {
    let mirror = reflect(-view, normal);
    let r2 = roughness * roughness;
    return normalize(lerp(mirror, normal, r2 * r2));
}



