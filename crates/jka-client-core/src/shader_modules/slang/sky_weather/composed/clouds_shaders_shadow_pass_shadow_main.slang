// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.shadow_pass.wgsl.shadow_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float3 DjkArray_float3_3[3];
typedef float DjkArray_float_4[4];
DjkArray_float3_3 make_DjkArray_float3_3(float3 a0, float3 a1, float3 a2) { DjkArray_float3_3 result = {a0, a1, a2}; return result; }
DjkArray_float_4 make_DjkArray_float_4(float a0, float a1, float a2, float a3) { DjkArray_float_4 result = {a0, a1, a2, a3}; return result; }
void djk_store(RWTexture2DArray<float4> tex, int2 coord, int layer, float4 val) { tex[int3(coord,layer)] = val; }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }
#include "djk_shared/simulation__CloudUniforms_1d9b6cdf12b9.slang"

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;
#include "djk_shared/helpers__world_to_planet_8db5cb57f2e3.slang"

[[vk::binding(5, 2)]] Texture2D<float4> blue_noise;

static const float GOLDEN_RATIO = 0.6180339887498949;

float stbn(uint2 pixel) {
    let level = djk_load(blue_noise, int2(pixel % uint2(128u)), 0).r;
    let frame = float(uint(clouds.frame.x) % 64u);
    return frac((level * 255.0 + 0.5) / 256.0 + frame * GOLDEN_RATIO);
}

float3 planet_to_world(float3 planet) {
    return float3(planet.x + clouds.camera.x, planet.y - clouds.sun.w, planet.z + clouds.camera.z);
}

DjkArray_float3_3 icosahedral_vertices(float3 direction) {

    let a = 0.85065080835204;
    let b = 0.5257311121191336;
    let k_t = 0.6180339887498948;
    let k_t2 = 0.38196601125010515;
    let abs_d = abs(direction);
    let selector1 = dot(abs_d, float3(1.0, k_t2, -k_t));
    let selector2 = dot(abs_d, float3(-k_t, 1.0, k_t2));
    let selector3 = dot(abs_d, float3(k_t2, -k_t, 1.0));
    let octant = sign(direction);
    let v1 = select(selector1 > 0.0, float3(a, b, 0.0), float3(-b, 0.0, a)) * octant;
    let v2 = select(selector2 > 0.0, float3(0.0, a, b), float3(a, -b, 0.0)) * octant;
    let v3 = select(selector3 > 0.0, float3(b, 0.0, a), float3(0.0, a, -b)) * octant;
    return make_DjkArray_float3_3(v1, v2, v3);
}

float3 pentagonal_weights(float3 direction, float3 v1, float3 v2, float3 v3) {
    let w = exp(float3(dot(v1, direction), dot(v2, direction), dot(v3, direction)) * 40.0);
    return w / (w.x + w.y + w.z);
}

float3 structure_normal(float3 direction, float jitter) {
    let vertices = icosahedral_vertices(direction);

    let base = float3(0.5, 0.5, 1.0);
    var a = float4(vertices[0], dot(vertices[0], base));
    var b = float4(vertices[1], dot(vertices[1], base));
    var c = float4(vertices[2], dot(vertices[2], base));
    if (a.w > b.w) {
        let t = a;
        a = b;
        b = t;
    }
    if (b.w > c.w) {
        let t = b;
        b = c;
        c = t;
    }
    if (a.w > b.w) {
        let t = a;
        a = b;
        b = t;
    }
    let weights = pentagonal_weights(direction, a.xyz, b.xyz, c.xyz);
    return select(jitter < weights.x, a.xyz, select(jitter < weights.x + weights.y, b.xyz, c.xyz));
}

float modulo(float x, float y) {
    return x - y * floor(x / y);
}
#include "djk_shared/helpers__inside_layer_intervals_a1c285f45407.slang"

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
#include "djk_shared/helpers__shape_altering_b7b49e405d4d.slang"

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
#include "djk_shared/helpers__detail_lod_378bb165496d.slang"

float4 march_shadow(float3 ray_origin, float3 ray_direction, float max_ray_distance, float jitter, float mip_level, float3 fixed_origin) {
    let max_iterations = int(clouds.shadow_march.x);
    let normal = structure_normal(ray_direction, jitter);
    let sample_period = clamp(max_ray_distance / float(max_iterations), clouds.shadow_march.y, clouds.shadow_march.z);
    let n_dot_d = dot(ray_direction, normal);
    let step_size = sample_period / abs(n_dot_d);

    var ray_distance = -modulo(dot(fixed_origin, normal), sample_period) / n_dot_d;
    if (ray_distance < 0.0) {
        ray_distance += step_size;
    }

    ray_distance -= step_size * jitter;

    var extinction_sum = 0.0;
    var max_optical_depth = 0.0;
    var max_optical_depth_tail = 0.0;
    var transmittance_integral = 1.0;
    var weighted_distance_sum = 0.0;
    var transmittance_sum = 0.0;
    var sample_count = 0;
    for (var i = 0; i < max_iterations; i++) {
        if (ray_distance > max_ray_distance) {
            break;
        }
        let position = ray_distance * ray_direction + ray_origin;
        let height = length(position) - clouds.sun.w;
        if (inside_layer_intervals(height)) {
            ray_distance += step_size;
            continue;
        }
        let uv = weather_uv(position);
        let weather = sample_weather(uv, height, mip_level, true);
        if (any(weather.density > float4(clouds.shadow_march.w))) {

            let media = sample_media(weather, position, uv, mip_level, jitter);
            if (media.extinction > clouds.shadow_limits.x) {
                extinction_sum += media.extinction;
                max_optical_depth += media.extinction * step_size;
                transmittance_integral *= exp(-media.extinction * step_size);
                weighted_distance_sum += ray_distance * transmittance_integral;
                transmittance_sum += transmittance_integral;
                sample_count += 1;
            }
        }
        if (transmittance_integral <= clouds.shadow_limits.y) {

            max_optical_depth_tail = min(clouds.shadow_limits.z * step_size * exp(float(1 - sample_count)), step_size * 0.5);
            break;
        }
        ray_distance += step_size;
    }
    if (sample_count == 0) {
        return float4(max_ray_distance, 0.0, 0.0, 0.0);
    }
    let front_depth = min(weighted_distance_sum / transmittance_sum, max_ray_distance);
    let mean_extinction = extinction_sum / float(sample_count);
    return float4(front_depth, mean_extinction, max_optical_depth, max_optical_depth_tail);
}

[[vk::binding(0, 3)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> shadow_out;

float2 clip_to_uv(float4 clip) {
    let ndc = clip.xy / clip.w;
    return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> depth_velocity_out;

[shader("compute")]
[numthreads(8, 8, 1)]
void shadow_main(uint3 id : SV_DispatchThreadID) {
    let size = uint(clouds.shadow_map.y);

    let mask = uint(clouds.cascades.x);
    var cascade = -1;
    var seen = 0u;
    for (var bit = 0u; bit < 4u; bit++) {
        if ((mask >> bit & 1u) == 1u) {
            if (seen == id.z) {
                cascade = int(bit);
            }
            seen += 1u;
        }
    }
    if (id.x >= size || id.y >= size || cascade < 0 || cascade >= int(clouds.shadow_map.x)) {
        return;
    }
    let uv = (float2(id.xy) + 0.5) / float(size);
    let clip = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);

    let near = mul(float4(clip, 0.0, 1.0), clouds.inverse_shadow_matrices[cascade]);
    let light_world = near.xyz / near.w;
    let light_position = world_to_planet(light_world);
    let ray_direction = -clouds.sun.xyz;

    let top = clouds.sun.w + clouds.heights.z;
    let bottom = clouds.sun.w + clouds.heights.w;
    let b = 2.0 * dot(ray_direction, light_position);
    let top_discriminant = b * b - 4.0 * (dot(light_position, light_position) - top * top);
    let bottom_discriminant = b * b - 4.0 * (dot(light_position, light_position) - bottom * bottom);
    var color = float4(0.0);
    var ray_origin = light_position;
    if (top_discriminant > 0.0) {
        let ray_near = (-b - sqrt(top_discriminant)) * 0.5;
        let ray_far = select(bottom_discriminant > 0.0, (-b - sqrt(bottom_discriminant)) * 0.5, (-b + sqrt(top_discriminant)) * 0.5);
        ray_origin = light_position + ray_direction * ray_near;
        if (ray_far > ray_near) {
            let mip_levels = make_DjkArray_float_4(0.0, 0.5, 1.0, 2.0);
            let jitter = stbn(id.xy);
            let fixed_origin = planet_to_world(ray_origin) - clouds.drift.xyz;
            color = march_shadow(ray_origin, ray_direction, ray_far - ray_near, jitter, mip_levels[cascade], fixed_origin);
        }
    }

    djk_store(shadow_out, id.xy, cascade, float4(color.x * 0.001, color.yzw));

    let front = planet_to_world(ray_origin + ray_direction * color.x);
    let previous = clip_to_uv(mul(float4(front, 1.0), clouds.shadow_reprojection[cascade]));
    djk_store(depth_velocity_out, id.xy, cascade, float4(color.x * 0.001, (uv - previous) * float(size), 0.0));
}
