// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.prefilter.wgsl.blur_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_5[5];
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }

struct Blur {
    float4 weights[5];
    float3 pole_axis;
    float d_theta;
    float2 texel_size;
    float max_mip;
    float mip_int;
    uint samples;
    uint latitudinal;
    uint out_size;
    uint padding;
    uint2 out_origin;
    uint2 padding_tail;
};

[[vk::binding(2, 0)]] ConstantBuffer<Blur> blur;
#include "djk_shared/materials__cube_uv_direction_d7afb7253abb.slang"

float weight(uint i) {
    return blur.weights[i / 4u][i % 4u];
}
#include "djk_shared/materials__cube_uv_face_70aa88027d7c.slang"

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/materials__cube_uv_face_uv_be678cf44818.slang"

static const float CUBEUV_MIN_TILE_SIZE = 16.0;
#include "djk_shared/materials__cube_uv_texel_6638ad65243a.slang"

[[vk::binding(0, 0)]] Texture2D<float4> source;

[[vk::binding(1, 0)]] SamplerState source_sampler;

float4 get_sample(float theta, float3 axis, float3 output_direction) {
    let cos_theta = cos(theta);

    let direction = output_direction * cos_theta + cross(axis, output_direction) * sin(theta)
        + axis * (dot(axis, output_direction) * (1.0 - cos_theta));
    return cube_uv_bilinear_rgba(source, source_sampler, blur.texel_size, blur.max_mip, direction, blur.mip_int);
}

static const uint MAX_SAMPLES = 20u;

[[vk::binding(0, 1)]] [vk::image_format("rgba16f")] RWTexture2D<float4> destination;

[shader("compute")]
[numthreads(8, 8, 1)]
void blur_main(uint3 id : SV_DispatchThreadID) {
    let s = blur.out_size;
    if (id.x >= 3u * s || id.y >= 2u * s) {
        return;
    }
    let face = float(id.x / s + 3u * (id.y / s));
    let local = float2(float(id.x % s), float(id.y % s));
    let output_direction = normalize(cube_uv_direction((local - 0.5) / float(s - 2u), face));
    var axis = select(blur.latitudinal == 1u, blur.pole_axis, cross(blur.pole_axis, output_direction));
    if (all(axis == float3(0.0))) {
        axis = float3(output_direction.z, 0.0, -output_direction.x);
    }
    axis = normalize(axis);
    var color = weight(0u) * get_sample(0.0, axis, output_direction);
    for (var i = 1u; i < MAX_SAMPLES; i++) {
        if (i >= blur.samples) {
            break;
        }
        let theta = blur.d_theta * float(i);
        color += weight(i) * (get_sample(-theta, axis, output_direction) + get_sample(theta, axis, output_direction));
    }
    djk_store(destination, blur.out_origin + id.xy, color);
}
