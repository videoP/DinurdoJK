// vertex_sky. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/interface__SkyEnvironment_66e9ff1fee45.slang"
#include "djk_shared/weather_light.slang"

struct SkyVertex {
    uint gpu_index;
    uint packed;
    uint2 reserved;
    float4 authored_color; // w: daylight share, negative while it is not traced
    float4 lamp_flux;
};

struct VertexRelight {
    float4 adjust;
    float4 curve;
    float4 ambient;
    float4 minlight;
    float4 sun;
    WeatherLight weather_light; // hue 0: off
};

struct Settings {
    float4 moon;
    uint4 flags;
    float4 gain;
    VertexRelight relight;
    float4 indirect; // x: r_worldGI strength for the baked probe volume, 0 off
};

static const float PI = 3.141592653589793;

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

[[vk::binding(0, 0)]] StructuredBuffer<SkyVertex> receivers : register(t0, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(1, 0)]] RWStructuredBuffer<uint> world_vertex_words : register(u1, space0);

uint djk_length_world_vertex_words() { uint n, stride; world_vertex_words.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] Texture2D<float4> sky_atlas : register(t2, space0);

[[vk::binding(3, 0)]] SamplerState sky_atlas_sampler : register(s3, space0);

[[vk::binding(4, 0)]] ConstantBuffer<SkyEnvironment> sky_environment : register(b4, space0);

[[vk::binding(5, 0)]] ConstantBuffer<Settings> settings : register(b5, space0);

struct ProbeInfo {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};
[[vk::binding(6, 0)]] Texture3D<float4> indirect_probes : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState indirect_sampler : register(s7, space0);
[[vk::binding(8, 0)]] ConstantBuffer<ProbeInfo> indirect_info : register(b8, space0);

// r_ponlaiMapGrade (map_grade.rs): Ponlai's display grade, as the water takes it.
#include "djk_shared/tw_water_grade.slang"
[[vk::binding(9, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b9, space0);
[[vk::binding(10, 0)]] Texture3D<float4> water_grade_lut : register(t10, space0);
#include "djk_shared/map_grade.slang"

float cube_uv_face(float3 direction);

float2 cube_uv_face_uv(float3 direction, float face);

float cube_uv_roughness_to_mip(float roughness);

float2 cube_uv_texel(float3 direction, float mip_int_in, float max_mip);
#include "djk_shared/materials__cube_uv_bilinear_rgba_9ca93ad19d00.slang"

float3 sky_octahedral_decode(float2 e);

float3 vertex_sky_gain(uint packed, float2 transport);

float3 vertex_cached_sky(uint packed);

float3 vertex_indirect_tone(float3 rgb);

float3 vanilla_sky_gain(float3 _normal, float3 toward_sun, float sky_open, float strength, bool isolate, float4 calibration);

float sky_transport_daylight_share(float2 response);

float3 sky_gain_calibrated(float3 full, float3 neutral, float now_y, float4 params);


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


float4 cube_uv_bilinear_rgba(Texture2D<float4> atlas, SamplerState atlas_sampler, float2 texel_size, float max_mip, float3 direction, float mip_int) {
let uv = cube_uv_texel(direction, mip_int, max_mip) * texel_size;
    return textureSampleLevel(atlas, atlas_sampler, uv, 0.0);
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


float3 sky_octahedral_decode(float2 e) {
var n = float3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return normalize(n);
}


float3 vertex_sky_gain(uint packed, float2 transport) {
if ((settings.flags.x == 0u || (packed & 0x80000000u) == 0u)) { return float3(1.0); }
    let e = float2(float((packed >> 11u) & 1023u), float((packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0;
    let n = sky_octahedral_decode(e);
    let ambient_visibility = float(packed & 63u) / 63.0;
    if ((settings.flags.w & 1u) != 0u) {
        return vanilla_sky_gain(n, settings.moon.xyz, ambient_visibility,
            clamp(asfloat(settings.flags.z), 0.0, 1.0),
            (settings.flags.w & 2u) != 0u, settings.gain);
    }
    let direct_visibility = float((packed >> 6u) & 31u) / 31.0;
    let ambient = env_irradiance(sky_atlas, sky_atlas_sampler, sky_environment, n) / 3.14159265 * ambient_visibility;
    let moon_active = settings.flags.y != 0u;
    let direction = djk_select(sky_environment.light_direction, settings.moon.xyz, moon_active);
    let color = djk_select(sky_environment.light_color, float3(0.70, 0.82, 1.0), moon_active);
    let intensity = djk_select(sky_environment.light_intensity, settings.moon.w, moon_active);
    let direct = color * intensity * max(dot(n, direction), 0.0) * direct_visibility;
    let full_gain = sky_gain_calibrated(clamp(ambient * 0.5 + direct * 0.2, float3(settings.gain.w > 0.5 ? 0.0 : 0.03), float3(4.0)),
        float3(1.0), djk_select(direction.y, -1.0, moon_active), settings.gain);
    let isolation = (settings.flags.w & 2u) != 0u;
    var weight = 1.0;
    if (isolation) {
        let response = djk_select(float2(ambient_visibility, 0.0), transport, all(transport >= float2(0.0)));
        weight = sky_transport_daylight_share(response);
    }
    return lerp(float3(1.0), full_gain,
        clamp(asfloat(settings.flags.z), 0.0, 1.0) * weight);
}


float3 vertex_cached_sky(uint packed) {
let strength = asfloat(settings.flags.z);
    if (strength <= 0.0 || (packed & 0x80000000u) == 0u) { return float3(0.0); }
    let e = float2(float((packed >> 11u) & 1023u), float((packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0;
    let n = sky_octahedral_decode(e);
    let visibility = float(packed & 63u) / 63.0;
    if (visibility <= 0.0) { return float3(0.0); }
    let t = normalize(cross(n, djk_select(float3(0.0,1.0,0.0), float3(1.0,0.0,0.0), abs(n.y)>0.9)));
    let b = cross(n,t);
    var sum = float3(0.0);
    var count = 0.0;
    for (var i=0u; i<16u; i+=1u) {
        let u = (float(i)+0.5)/16.0;
        let phi = float(i)*2.39996323;
        let d = sqrt(u)*(cos(phi)*t+sin(phi)*b)+sqrt(1.0-u)*n;
        if (d.y > 0.0) {
            sum += max(env_radiance(sky_atlas,sky_atlas_sampler,sky_environment,d,0.0),float3(0.0));
            count += 1.0;
        }
    }
    return sum/max(count,1.0)*visibility*strength*0.5;
}


float3 vertex_indirect_tone(float3 rgb) {
let lum = max(dot(rgb,float3(0.2126,0.7152,0.0722)),0.0);
    var curve_gain = 1.0;
    if (settings.relight.curve.x > 1.0001) {
        curve_gain = lerp(pow(clamp(lum,0.0,1.0),settings.relight.curve.x-1.0),1.0,
            smoothstep(0.35,0.85,lum)*settings.relight.curve.y);
    }
    return max(lerp(float3(lum),rgb,settings.relight.adjust.y)*(settings.relight.adjust.x*curve_gain),float3(0.0));
}


// World GI for receivers without a lightmap: the bake's ambient-cube volume
// (E / pi), sampled as model_indirect_probe_light does.
float3 vertex_indirect(uint gpu_index) {
    if (settings.indirect.x <= 0.0 || indirect_info.volume_enabled_pad.x < 0.5) { return float3(0.0); }
    let at = gpu_index * 15u;
    let position = float3(asfloat(world_vertex_words[at]), asfloat(world_vertex_words[at + 1u]), asfloat(world_vertex_words[at + 2u]));
    let raw = float3(asfloat(world_vertex_words[at + 7u]), asfloat(world_vertex_words[at + 8u]), asfloat(world_vertex_words[at + 9u]));
    let probe = mul(float4(position, 1.0), indirect_info.light_from_world).xyz;
    if (dot(raw, raw) < 1e-6 || any(abs(probe) > float3(0.5))) { return float3(0.0); }
    let n = normalize(raw);
    uint width, height, depth;
    indirect_probes.GetDimensions(width, height, depth);
    let atlas = float3(width, height, depth);
    let cells = atlas / float3(1.0, 2.0, 3.0);
    let uvw = clamp((probe + 0.5) * cells, float3(0.5), cells - 0.5) / atlas;
    let neg = select(n < float3(0.0), float3(0.5), float3(0.0));
    let x = indirect_probes.SampleLevel(indirect_sampler, uvw + float3(0.0, neg.x, 0.0), 0.0);
    let y = indirect_probes.SampleLevel(indirect_sampler, uvw + float3(0.0, neg.y, 1.0 / 3.0), 0.0);
    let z = indirect_probes.SampleLevel(indirect_sampler, uvw + float3(0.0, neg.z, 2.0 / 3.0), 0.0);
    let w = n * n;
    return max(x.rgb / max(x.a, 0.05) * w.x + y.rgb / max(y.a, 0.05) * w.y + z.rgb / max(z.a, 0.05) * w.z, float3(0.0)) * settings.indirect.x;
}

// Weather light on a receiver's light before the relit sun, lamps and World GI go on top.
float3 vertex_weather_light(SkyVertex receiver, float3 light, bool holds_map_sun) {
    if (!weather_light_active(settings.relight.weather_light)) { return light; }
    let transport = asfloat(receiver.reserved);
    let known = (receiver.packed & 0x80000000u) != 0u;
    var share = 1.0;
    if (all(transport >= float2(0.0))) { share = sky_transport_daylight_share(transport); }
    else if (known) { share = sky_transport_daylight_share(float2(float(receiver.packed & 63u) / 63.0, 0.0)); }
    var normal = float3(0.0);
    if (known && holds_map_sun) {
        normal = sky_octahedral_decode(float2(float((receiver.packed >> 11u) & 1023u), float((receiver.packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0);
    }
    return weather_light_baked(settings.relight.weather_light, light, share, normal);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
let index = id.x + (settings.flags.w >> 2u);
    if ((index >= djk_length_receivers())) { return; }
    let receiver = receivers[index];
    var rgb = receiver.authored_color.rgb;
    let share = djk_select(1.0, receiver.authored_color.w, receiver.authored_color.w >= 0.0);
    if (settings.flags.x != 0u && settings.relight.ambient.w < -0.5) {
        if (receiver.lamp_flux.w >= 0.0) {
            rgb = vertex_weather_light(receiver, vertex_cached_sky(receiver.packed), false);
            if (settings.relight.minlight.w > 0.5) { rgb += receiver.lamp_flux.rgb; }
            // The live shader adds the graded ambient.
            if (water_grade.mode.x > 0.5) { rgb = max(map_graded_daylight(settings.relight.ambient.rgb + rgb, share, indirect_sampler) - map_graded_light(settings.relight.ambient.rgb, indirect_sampler), float3(0.0)); }
        }
    } else if (settings.flags.x != 0u && settings.relight.ambient.w > 0.5 && receiver.lamp_flux.w >= 0.0) {
        rgb = vertex_indirect_tone(rgb) * vertex_sky_gain(receiver.packed, asfloat(receiver.reserved)) + vertex_cached_sky(receiver.packed) + settings.relight.ambient.rgb;
        rgb = vertex_weather_light(receiver, rgb, true);
        if (settings.relight.sun.w > 0.5) { rgb += settings.relight.sun.rgb * receiver.lamp_flux.w; }
        if (settings.relight.minlight.w > 0.5) { rgb += receiver.lamp_flux.rgb; }
        rgb += vertex_indirect(receiver.gpu_index);
        rgb = max(rgb,settings.relight.minlight.rgb);
    } else {
        rgb *= vertex_sky_gain(receiver.packed, asfloat(receiver.reserved));
        if (settings.flags.x != 0u) { rgb = vertex_weather_light(receiver, rgb, true); }
    }
    if (settings.flags.x != 0u && settings.relight.ambient.w > 0.5) { rgb = map_graded_daylight(rgb, share, indirect_sampler); }
    let offset = receiver.gpu_index * 15u + 10u;
    world_vertex_words[offset] = asuint(rgb.x);
    world_vertex_words[offset + 1u] = asuint(rgb.y);
    world_vertex_words[offset + 2u] = asuint(rgb.z);
}
#include "djk_shared/interface__vanilla_sky_gain_b67afca62c8f.slang"
