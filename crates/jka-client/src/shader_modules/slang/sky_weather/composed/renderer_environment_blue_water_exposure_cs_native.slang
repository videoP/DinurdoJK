// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_exposure.wgsl.cs_native
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float DjkArray_float_256[256];
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

[[vk::binding(0, 0)]] Texture2D<float4> scene_texture;

float luminance(float3 color) {
    return dot(max(color, float3(0.0)), float3(0.2126, 0.7152, 0.0722));
}

[[vk::binding(0, 1)]] StructuredBuffer<float4> sky_mean;

groupshared DjkArray_float_256 native_samples;

groupshared DjkArray_float_256 native_sum;

struct AutoExposureSettings {
    float4 params;
    float4 adaptation;
};

[[vk::binding(2, 0)]] ConstantBuffer<AutoExposureSettings> settings;

struct AutoExposureState {
    float exposure_ev;
    float average_luminance;
    float target_ev;
    float reserved;
};

[[vk::binding(1, 0)]] RWStructuredBuffer<AutoExposureState> state;

[shader("compute")]
[numthreads(16, 16, 1)]
void cs_native(uint3 local : SV_GroupThreadID, uint index : SV_GroupIndex) {
    let dimensions = djk_dimensions(scene_texture);
    let pixel = min((local.xy * dimensions + dimensions / 2u) / 16u, dimensions - 1u);
    let sample_log = log2(max(luminance(djk_load(scene_texture, int2(pixel), 0).rgb), 1e-6));
    let own_sky = max(luminance(sky_mean[0].rgb), 1e-6);
    let clear_sky = select(sky_mean[0].w > 0.0, sky_mean[0].w, own_sky);
    let sky_log = log2(own_sky);
    let clear_log = log2(max(clear_sky, 1e-6));
    native_samples[index] = sample_log;

    native_sum[index] = min(sample_log, sky_log + 0.5);
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 128u; stride > 0u; stride /= 2u) {
        if (index < stride) { native_sum[index] += native_sum[index + stride]; }
        GroupMemoryBarrierWithGroupSync();
    }

    for (var width = 2u; width <= 256u; width *= 2u) {
        for (var stride = width / 2u; stride > 0u; stride /= 2u) {
            let other = index ^ stride;
            let value = native_samples[index];
            let pair = native_samples[other];
            let ascending = (index & width) == 0u;
            let take_min = (index < other) == ascending;
            let sorted = select(take_min, min(value, pair), max(value, pair));
            GroupMemoryBarrierWithGroupSync();
            native_samples[index] = sorted;
            GroupMemoryBarrierWithGroupSync();
        }
    }
    if (index == 0u) {
        let mean_log = native_sum[0] / 256.0;
        var bright_log = 0.0;
        for (var i = 230u; i < 256u; i++) { bright_log += native_samples[i]; }
        bright_log /= 26.0;
        let day = smoothstep(-5.5, -3.0, clear_log);
        let bright_over_clear = bright_log - clear_log;
        let opening = min(clamp(-0.37 - (mean_log - clear_log), 0.0, 2.0),
            max(1.5 - bright_over_clear, 0.0));
        let closing = clamp(max(mean_log - sky_log, bright_over_clear - 1.5), 0.0, 1.0);
        let available = settings.params.x > 0.5 && luminance(sky_mean[0].rgb) > 0.0;

        let desired_ev = select(available && settings.adaptation.w < 0.5, (opening - closing) * day, 0.0);
        let speed = select(desired_ev < state[0].exposure_ev, settings.adaptation.z, settings.adaptation.y);
        let blend = 1.0 - exp(-max(speed, 0.0) * max(settings.params.y, 0.0));
        state[0].exposure_ev = lerp(state[0].exposure_ev, desired_ev, clamp(blend, 0.0, 1.0));
        state[0].average_luminance = exp2(mean_log);
        state[0].target_ev = desired_ev;

        state[0].reserved = select(available, 1.0 - day, 0.0);
    }
}
