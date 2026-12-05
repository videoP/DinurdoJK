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

float weight(uint i) {
    return blur.weights[i / 4u][i % 4u];
}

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

static const float CUBEUV_MIN_MIP_LEVEL = 4.0;

float2 cube_uv_face_uv(float3 direction, float face) {
    float2 uv = {};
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

static const float CUBEUV_MIN_TILE_SIZE = 16.0;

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
    return atlas.SampleLevel(atlas_sampler, uv, 0.0);
}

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
