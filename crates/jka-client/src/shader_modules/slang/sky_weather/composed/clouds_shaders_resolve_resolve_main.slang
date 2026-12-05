// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.resolve.wgsl.resolve_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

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

[[vk::binding(0, 1)]] Texture2D<float> opaque_depth;

float view_depth(float depth) {
    let near = clouds.planes.x;
    let far = clouds.planes.y;
    return far * near / (depth * (far - near) + near);
}

float pixel_scene_view_z(uint2 pixel) {
    let size = djk_dimensions(opaque_depth);
    let uv = (float2(pixel) + 0.5) / clouds.screen.xy;
    let at = min(uint2(uv * float2(size)), size - 1u);
    let depth = djk_load(opaque_depth, at, 0);
    if (depth <= 0.0) {
        return 0.0;
    }
    return view_depth(depth);
}

struct Neighbourhood {
    float4 color;
    float4 color_moment2;
    float shadow_length;
    float length_moment2;
    float2 velocity;
    float parallax;
};
Neighbourhood make_Neighbourhood(float4 a0, float4 a1, float a2, float a3, float2 a4, float a5) { Neighbourhood result; result.color = a0; result.color_moment2 = a1; result.shadow_length = a2; result.length_moment2 = a3; result.velocity = a4; result.parallax = a5; return result; }

struct Moments {
    float weight;
    float4 color;
    float4 color_moment2;
    float shadow_length;
    float length_moment2;
    float2 velocity;
};
Moments make_Moments(float a0, float4 a1, float4 a2, float a3, float a4, float2 a5) { Moments result; result.weight = a0; result.color = a1; result.color_moment2 = a2; result.shadow_length = a3; result.length_moment2 = a4; result.velocity = a5; return result; }

[[vk::binding(1, 3)]] Texture2D<float4> march_depth_velocity;

[[vk::binding(0, 3)]] Texture2D<float4> march_color;

[[vk::binding(2, 3)]] Texture2D<float4> march_shadow_length;

float spline(float t) {
    let a = abs(t);
    if (a < 0.5) {
        return 0.75 - a * a;
    }
    let b = max(1.5 - a, 0.0);
    return 0.5 * b * b;
}

float2 turn_velocity(float2 uv) {
    let size = clouds.screen.xy;
    let ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let tangent = 1.0 / clouds.forward.w;
    let view_ray = float3(ndc.x * tangent * clouds.viewport.x / clouds.viewport.y, ndc.y * tangent, -1.0);
    let rotation = float3x3(clouds.view[0].xyz, clouds.view[1].xyz, clouds.view[2].xyz);
    let previous = mul(float4(mul(view_ray, transpose(rotation)), 0.0), clouds.previous_view_projection);
    let previous_ndc = previous.xy / previous.w;
    return uv - float2(previous_ndc.x * 0.5 + 0.5, 0.5 - previous_ndc.y * 0.5);
}

void add(inout Moments moments, float4 color, float shadow_length, float4 depth_velocity, float weight) {
    moments.weight += weight;
    moments.color += color * weight;
    moments.color_moment2 += color * color * weight;
    moments.shadow_length += shadow_length * weight;
    moments.length_moment2 += shadow_length * shadow_length * weight;
    moments.velocity += depth_velocity.yz * weight;
}

static const float SURFACE_TOLERANCE = 0.2;

bool same_surface(float texel_z, float pixel_z) {
    if (texel_z <= 0.0 || pixel_z <= 0.0) {
        return texel_z <= 0.0 && pixel_z <= 0.0;
    }
    return abs(texel_z - pixel_z) <= SURFACE_TOLERANCE * max(texel_z, pixel_z);
}

Neighbourhood neighbourhood(uint2 pixel, int2 low, float pixel_z) {
    let top = int2(clouds.screen.zw) - 1;

    let position = (float2(pixel) + 0.5) / 4.0 - 0.5;
    let empty = make_Moments(0.0, float4(0.0), float4(0.0), 0.0, 0.0, float2(0.0));
    var every = empty;
    var same = empty;
    var every_parallax = 0.0;
    var same_parallax = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let texel = clamp(low + int2(x, y), int2(0), top);
            let depth_velocity = djk_load(march_depth_velocity, texel, 0);
            let color = djk_load(march_color, texel, 0);
            let shadow_length = djk_load(march_shadow_length, texel, 0).r;
            let offset = float2(low + int2(x, y)) - position;
            let weight = spline(offset.x) * spline(offset.y) + 1e-4;

            let marched = min(uint2(texel) * 4u + uint2(clouds.frame.yz), uint2(clouds.screen.xy) - 1u);
            let turn = turn_velocity((float2(marched) + 0.5) / clouds.screen.xy);
            let parallax = length((depth_velocity.yz - turn) * clouds.screen.xy);
            add( every, color, shadow_length, depth_velocity, weight);
            every_parallax = max(every_parallax, parallax);
            if (same_surface(depth_velocity.a, pixel_z)) {
                add( same, color, shadow_length, depth_velocity, weight);
                same_parallax = max(same_parallax, parallax);
            }
        }
    }
    var chosen = every;
    var parallax = every_parallax;
    if (same.weight > 0.0) {
        chosen = same;
        parallax = same_parallax;
    }
    let scale = 1.0 / chosen.weight;
    return make_Neighbourhood(
        chosen.color * scale,
        chosen.color_moment2 * scale,
        chosen.shadow_length * scale,
        chosen.length_moment2 * scale,
        chosen.velocity * scale,
        parallax);
}

static const float MOST_SAMPLES = 16.0;

static const float STILL_GAMMA = 8.0;

static const float VARIANCE_GAMMA = 2.0;

[[vk::binding(3, 3)]] Texture2D<float4> history_color;

[[vk::binding(8, 2)]] SamplerState clamp_sampler;

float4 history_catmull_rom(float2 uv) {
    let size = clouds.screen.xy;
    let sample_position = uv * size;
    let position1 = floor(sample_position - 0.5) + 0.5;
    let f = sample_position - position1;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let offset12 = w2 / w12;
    let p0 = (position1 - 1.0) / size;
    let p3 = (position1 + 2.0) / size;
    let p12 = (position1 + offset12) / size;
    var result = float4(0.0);
    result += history_color.SampleLevel(clamp_sampler, float2(p0.x, p0.y), 0.0) * w0.x * w0.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p12.x, p0.y), 0.0) * w12.x * w0.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p3.x, p0.y), 0.0) * w3.x * w0.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p0.x, p12.y), 0.0) * w0.x * w12.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p12.x, p12.y), 0.0) * w12.x * w12.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p3.x, p12.y), 0.0) * w3.x * w12.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p0.x, p3.y), 0.0) * w0.x * w3.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p12.x, p3.y), 0.0) * w12.x * w3.y;
    result += history_color.SampleLevel(clamp_sampler, float2(p3.x, p3.y), 0.0) * w3.x * w3.y;

    return max(result, float4(0.0));
}

static const float MOST_MOVED_SAMPLES = 8.0;

[[vk::binding(4, 3)]] Texture2D<float4> history_shadow_length;

static const float METER_TO_KM = 0.001;

struct Clipped {
    float4 value;
    float djk_out;
};
Clipped make_Clipped(float4 a0, float a1) { Clipped result; result.value = a0; result.djk_out = a1; return result; }

Clipped clip_to_variance(float4 mean, float4 moment2, float4 history, float gamma) {
    let deviation = sqrt(max(moment2.rgb - mean.rgb * mean.rgb, float3(0.0)));
    let extent = max(deviation * gamma, abs(mean.rgb) * 0.01) + 1e-7;
    let offset = history - mean;
    let ratios = abs(offset.rgb) / extent;
    let djk_out = max(ratios.x, max(ratios.y, ratios.z));
    if (djk_out > 1.0) {
        return make_Clipped(mean + offset / djk_out, djk_out);
    }
    return make_Clipped(history, djk_out);
}

float clip_length(float mean, float moment2, float history, float gamma) {
    let extent = sqrt(max(moment2 - mean * mean, 0.0)) * gamma + 1e-7;
    return clamp(history, mean - extent, mean + extent);
}

static const float2 SLIDE_PARALLAX = float2(0.25, 1.5);

static const float SLIDE_DEVIATION = 1.25;

float4 march_smooth(uint2 pixel, int2 low, float pixel_z) {
    let top = int2(clouds.screen.zw) - 1;
    let position = (float2(pixel) + 0.5) / 4.0 - 0.5;
    let falloff = -0.5 / (SLIDE_DEVIATION * SLIDE_DEVIATION);
    var every = float4(0.0);
    var every_weight = 0.0;
    var same = float4(0.0);
    var same_weight = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let texel = clamp(low + int2(x, y), int2(0), top);
            let offset = float2(low + int2(x, y)) - position;
            let weight = exp(dot(offset, offset) * falloff);
            let color = djk_load(march_color, texel, 0);
            every += color * weight;
            every_weight += weight;
            if (same_surface(djk_load(march_depth_velocity, texel, 0).a, pixel_z)) {
                same += color * weight;
                same_weight += weight;
            }
        }
    }
    if (same_weight > 0.0) {
        return same / same_weight;
    }
    return every / every_weight;
}

static const float SLIDE_BLEND = 0.25;

static const float SLIDE_SAMPLES = 2.0;

static const float PRIOR_WEIGHT = 2.0;

static const float PRIOR_SAMPLES = 4.0;

float prior_share(float samples) {
    return PRIOR_WEIGHT * max(1.0 - samples / PRIOR_SAMPLES, 0.0);
}

static const float PRIOR_STEP = 0.25;

[[vk::binding(5, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> color_out;

[[vk::binding(6, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> shadow_length_out;

void store(uint2 pixel, float4 color, float shadow_length, float samples, float prior, float pixel_z) {
    djk_store(color_out, pixel, color);
    djk_store(shadow_length_out, pixel, float4(shadow_length, samples, pixel_z * METER_TO_KM, prior));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void resolve_main(uint3 id : SV_DispatchThreadID) {
    let pixel = id.xy;
    if (any(pixel >= uint2(clouds.screen.xy))) {
        return;
    }
    let low = pixel / 4u;
    let uv = (float2(pixel) + 0.5) / clouds.screen.xy;
    let pixel_z = pixel_scene_view_z(pixel);

    let current_frame = all(pixel % 4u == uint2(clouds.frame.yz));
    let near = neighbourhood(pixel, int2(low), pixel_z);

    var history = float4(0.0);
    var history_length = 0.0;
    var samples = 0.0;
    var prior = 0.0;
    var most = MOST_SAMPLES;
    let previous_uv = uv - near.velocity;
    if (clouds.frame.w > 0.5 && all(previous_uv >= float2(0.0)) && all(previous_uv <= float2(1.0))) {

        let motion = length(near.velocity * clouds.screen.xy);

        let gamma = lerp(STILL_GAMMA, VARIANCE_GAMMA, max(smoothstep(0.25, 1.0, motion), clouds.flash.x));

        var reprojected = djk_load(history_color, pixel, 0);
        if (motion >= 0.01) {
            reprojected = history_color.SampleLevel(clamp_sampler, previous_uv, 0.0);
            let sharp = smoothstep(0.3, 0.7, motion);
            if (sharp > 0.0) {
                reprojected = lerp(reprojected, history_catmull_rom(previous_uv), sharp);
            }
            most = MOST_MOVED_SAMPLES;
        }
        let state = history_shadow_length.SampleLevel(clamp_sampler, previous_uv, 0.0);
        if (same_surface(state.b, pixel_z * METER_TO_KM)) {
            let clipped = clip_to_variance(near.color, near.color_moment2, reprojected, gamma);

            let kept = clamp(2.5 - clipped.djk_out, 0.0, 1.0);
            history = clipped.value;
            history_length = clip_length(near.shadow_length, near.length_moment2, state.r, gamma);
            samples = state.g * kept;
            prior = state.a * kept;
        }
    }

    let sliding = smoothstep(SLIDE_PARALLAX.x, SLIDE_PARALLAX.y, near.parallax);
    if (sliding > 0.0) {
        history = lerp(history, march_smooth(pixel, int2(low), pixel_z), SLIDE_BLEND * sliding);
        samples = min(samples, lerp(most, SLIDE_SAMPLES, sliding));
    }

    let fill = clamp(prior_share(samples) - prior, 0.0, PRIOR_STEP);
    if (fill > 0.0) {
        let weight = fill / (samples + prior + fill);
        history = lerp(history, near.color, weight);
        history_length = lerp(history_length, near.shadow_length, weight);
        prior += fill;
    }
    if (current_frame) {

        samples = min(samples + 1.0, most);
        let weight = 1.0 / (samples + prior);
        history = lerp(history, djk_load(march_color, low, 0), weight);
        history_length = lerp(history_length, djk_load(march_shadow_length, low, 0).r, weight);
        prior = min(prior, prior_share(samples));
    }
    store(pixel, history, history_length, samples, prior, pixel_z);
}
