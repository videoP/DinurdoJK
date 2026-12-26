// Hot-air refraction shared by every heat source (lava, flames, saber blades).
//
// Each source adds a screen-space deflection into one half-size vector buffer;
// heat_haze.slang then moves the scene by the sum. The accumulate/apply split
// and the soft depth threshold follow Unreal's distortion pass
// (DistortAccumulatePS.usf, DistortApplyScreenPS.usf, DistortionCommon.ush).
// The deflection is the gradient of a rising temperature field, as in
// schlieren optics, so it bends light smoothly and never folds the image.
struct HeatUniform {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 eye_time;
    // xyz camera right, w height / width.
    float4 right_aspect;
    // xyz camera up, w screen heights spanned by one unit at distance one.
    float4 up_focal;
    // 1 / vector buffer size, 1 / scene size.
    float4 inv_size;
    // x amplification (1 normally), y 1 = show the vectors instead of the scene.
    float4 control;
};
[[vk::binding(0, 2)]] ConstantBuffer<HeatUniform> heat : register(b0, space2);
// Radial distance of the nearest surface, at vector buffer size.
[[vk::binding(1, 2)]] Texture2D<float4> heat_depth : register(t1, space2);
// Tiling temperature noise: xyz its gradient at unit RMS, w its value; 6 features per tile.
[[vk::binding(2, 2)]] Texture3D<float4> heat_noise : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState heat_repeat : register(s3, space2);

static const float HEAT_NOISE_FEATURES = 6.0;
// Deflection, in screen heights, of light from far behind the hot air.
static const float HEAT_DEFLECTION = 0.0042;

// Temperature gradient at `p`. `cell` is the size of the large billows in map
// units and `rise` their speed in cells per second; finer rolls climb faster
// and are carried by the billows. `footprint` is the map distance one pixel
// covers: detail below it would only alias. The clock wraps every 1200 s, which
// is a whole number of tiles for every speed here while `rise` is a multiple of 0.5.
float3 heat_gradient(float3 p, float cell, float rise, float footprint) {
    let t = heat.eye_time.w;
    // Rising air stretches its cells vertically.
    let q = p * float3(1.0, 0.62, 1.0) / cell;
    let k = 1.0 / HEAT_NOISE_FEATURES;
    let billow = heat_noise.SampleLevel(heat_repeat, (q - float3(0.11 * t, rise * t, -0.07 * t)) * k, 0.0).xyz;
    let fine_q = q * 2.23 + 0.22 * billow - float3(-0.17 * t, 1.75 * rise * t, 0.13 * t);
    let roll = heat_noise.SampleLevel(heat_repeat, fine_q * k, 0.0).xyz;
    let broad = saturate(1.5 - 3.0 * footprint / cell);
    let fine = saturate(1.5 - 7.0 * footprint / cell);
    return billow * (0.62 * broad) + roll * (0.55 * fine);
}

// Fragment output of a heat source: deflection in UV, weight, weight * distance.
// `weight` is how much hot air the view ray crosses, 0..1.
float4 heat_vector(float3 p, float3 gradient, float cell, float weight, float strength, float2 pixel) {
    let gap_distance = distance(p, heat.eye_time.xyz);
    let behind = heat_depth.Load(int3(int2(pixel), 0)).r;
    // The same bend moves a distant background further than one just behind the air.
    let gap = max(behind - gap_distance, 0.0);
    let reach = gap / (gap + 0.35 * gap_distance + 24.0);
    // Never displace by more than a fraction of a billow on screen.
    let amplitude = heat.control.x * min(HEAT_DEFLECTION * strength, 0.09 * cell * heat.up_focal.w / max(gap_distance, 1.0));
    let slope = float2(dot(gradient, heat.right_aspect.xyz) * heat.right_aspect.w, -dot(gradient, heat.up_focal.xyz));
    let amount = weight * reach;
    return float4(slope * amplitude * amount, amount, amount * gap_distance);
}
