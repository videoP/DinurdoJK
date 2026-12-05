// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.shadow_resolve.wgsl.shadow_resolve_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
void djk_store(RWTexture2DArray<float4> tex, int2 coord, int layer, float4 val) { tex[int3(coord,layer)] = val; }
float4 djk_load(Texture2DArray<float4> tex, int2 coord, int layer, int lod) { return tex.Load(int4(coord,layer,lod)); }

struct CloudUniforms {
    row_major float4x4 view;
    row_major float4x4 previous_view_projection;
    float4 camera;
    float4 forward;
    float4 screen;
    float4 viewport;
    float4 frame;
    float4 planes;
    float4 sun;
    float4 drift;
    float4 medium;
    float4 repeats;
    float4 min_layer_heights;
    float4 max_layer_heights;
    float4 min_interval_heights;
    float4 max_interval_heights;
    float4 density_scales;
    float4 shape_amounts;
    float4 shape_detail_amounts;
    float4 weather_exponents;
    float4 shape_altering_biases;
    float4 coverage_filter_widths;
    float4 heights;
    float4 shadow_layer_mask;
    float4 density_exp_terms;
    float4 density_exponents;
    float4 density_linear_terms;
    float4 density_constant_terms;
    row_major float4x4 channels;
    float4 scattering;
    float4 phase;
    float4 march;
    float4 march_limits;
    float4 secondary;
    float4 shafts;
    float4 haze;
    float4 switches;
    float4 state;
    float4 shadow_map;
    float4 shadow_march;
    float4 shadow_limits;
    float4 shadow_intervals[4];
    row_major float4x4 shadow_matrices[4];
    row_major float4x4 inverse_shadow_matrices[4];
    row_major float4x4 shadow_reprojection[4];
    float4 ground;
    float4 bake;
    float4 cascades;
    float4 ground_light;
    float4 layer_coverages;
    float4 layer_slabs;
    float4 drift_step;
    float4 key_light;
    float4 flash;
    float4 experiments;
};

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;

[[vk::binding(3, 3)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> shadow_out;

[[vk::binding(2, 3)]] Texture2DArray<float4> history_shadow;

[[vk::binding(0, 3)]] Texture2DArray<float4> current_shadow;

float4 load(Texture2DArray<float4> djk_texture, int2 coord, int cascade) {
    let top = int2(int(clouds.shadow_map.y) - 1);
    return djk_load(djk_texture, clamp(coord, int2(0), top), cascade, 0);
}

[[vk::binding(1, 3)]] Texture2DArray<float4> current_depth_velocity;

float4 closest_fragment(int2 coord, int cascade) {
    var result = float4(1e7, 0.0, 0.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let neighbor = load(current_depth_velocity, coord + int2(x, y), cascade);
            if (neighbor.r < result.r) {
                result = neighbor;
            }
        }
    }
    return result;
}

[[vk::binding(8, 2)]] SamplerState clamp_sampler;

static const float VARIANCE_GAMMA = 1.0;

float4 clip_aabb(float4 current, float4 history, float4 min_color, float4 max_color) {
    let p_clip = 0.5 * (max_color.rgb + min_color.rgb);
    let e_clip = 0.5 * (max_color.rgb - min_color.rgb) + 1e-7;
    let v_clip = history - float4(p_clip, current.a);
    let v_unit = v_clip.xyz / e_clip;
    let a_unit = abs(v_unit);
    let ma_unit = max(a_unit.x, max(a_unit.y, a_unit.z));
    if (ma_unit > 1.0) {
        return float4(p_clip, current.a) + v_clip / ma_unit;
    }
    return history;
}

float4 variance_clipping(int2 coord, int cascade, float4 current, float4 history) {
    var moment1 = current;
    var moment2 = current * current;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) {
                continue;
            }
            let neighbor = load(current_shadow, coord + int2(x, y), cascade);
            moment1 += neighbor;
            moment2 += neighbor * neighbor;
        }
    }
    let n = 9.0;
    let mean = moment1 / n;
    let variance = sqrt(max(moment2 / n - mean * mean, float4(0.0))) * VARIANCE_GAMMA;
    let min_color = mean - variance;
    let max_color = mean + variance;
    return clip_aabb(clamp(mean, min_color, max_color), history, min_color, max_color);
}

static const float TEMPORAL_ALPHA = 0.01;

[shader("compute")]
[numthreads(8, 8, 1)]
void shadow_resolve_main(uint3 id : SV_DispatchThreadID) {
    let size = uint(clouds.shadow_map.y);
    let cascade = int(id.z);
    if (id.x >= size || id.y >= size || cascade >= int(clouds.shadow_map.x)) {
        return;
    }
    let coord = int2(id.xy);

    let marched = (uint(clouds.cascades.x) >> uint(cascade) & 1u) == 1u;
    if (clouds.shadow_limits.w > 0.5 && !marched) {
        djk_store(shadow_out, id.xy, cascade, djk_load(history_shadow, coord, cascade, 0));
        return;
    }
    let current = djk_load(current_shadow, coord, cascade, 0);
    if (clouds.shadow_limits.w < 0.5) {
        djk_store(shadow_out, id.xy, cascade, current);
        return;
    }
    let uv = (float2(id.xy) + 0.5) / float(size);
    let velocity = closest_fragment(coord, cascade).yz / float(size);
    let previous_uv = uv - velocity;
    if (any(previous_uv < float2(0.0)) || any(previous_uv > float2(1.0))) {
        djk_store(shadow_out, id.xy, cascade, current);
        return;
    }
    let history = history_shadow.SampleLevel(clamp_sampler, float3(previous_uv, float(cascade)), 0.0);
    let clipped = variance_clipping(coord, cascade, current, history);
    djk_store(shadow_out, id.xy, cascade, lerp(clipped, current, TEMPORAL_ALPHA));
}
