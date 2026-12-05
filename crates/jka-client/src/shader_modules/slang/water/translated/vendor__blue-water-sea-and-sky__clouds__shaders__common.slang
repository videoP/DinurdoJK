// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/common.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct CloudUniforms {
    float4x4 view;
    float4x4 previous_view_projection;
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
    float4x4 channels;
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
    float4x4 shadow_matrices[4];
    float4x4 inverse_shadow_matrices[4];
    float4x4 shadow_reprojection[4];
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
};[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds : register(b0, space2);


[[vk::binding(1, 2)]] Texture2D<float4> local_weather : register(t1, space2);
[[vk::binding(2, 2)]] Texture3D<float4> shape_volume : register(t2, space2);
[[vk::binding(3, 2)]] Texture3D<float4> detail_volume : register(t3, space2);
[[vk::binding(4, 2)]] Texture2D<float4> turbulence_map : register(t4, space2);

[[vk::binding(5, 2)]] Texture2D<float4> blue_noise : register(t5, space2);

[[vk::binding(6, 2)]] Texture2DArray<float4> shadow_maps : register(t6, space2);
[[vk::binding(7, 2)]] SamplerState repeat_sampler : register(s7, space2);
[[vk::binding(8, 2)]] SamplerState clamp_sampler : register(s8, space2);

[[vk::binding(9, 2)]] Texture2D<float4> shadow_length_a : register(t9, space2);
[[vk::binding(10, 2)]] Texture2D<float4> shadow_length_b : register(t10, space2);

[[vk::binding(11, 2)]] Texture2D<float> scene_depth : register(t11, space2);

static const float PI = 3.141592653589793;
static const float PI2 = 6.283185307179586;
static const float RECIPROCAL_PI = 0.3183098861837907;
static const float RECIPROCAL_PI4 = 0.07957747154594767;
static const float METER_TO_KM = 0.001;

float4 saturate4(float4 x) {
    return clamp(x, float4(0.0), float4(1.0));
}



float remap_clamped(float x, float min1, float max1) {
    let width = max1 - min1;
    return clamp((x - min1) / select(abs(width) < 1e-7, 1e-7, width), 0.0, 1.0);
}

float4 remap_clamped4(float4 x, float4 min1, float4 max1) {
    let width = max1 - min1;
    return saturate4((x - min1) / select(abs(width) < float4(1e-7), float4(1e-7), width));
}


float remap(float x, float min1, float max1, float min2, float max2) {
    return min2 + (x - min1) / (max1 - min1) * (max2 - min2);
}


float interleaved_gradient_noise(float2 coord) {
    return frac(52.9829189 * frac(dot(coord, float2(0.06711056, 0.00583715))));
}


float3 world_to_planet(float3 world) {
    return float3(world.x - clouds.camera.x, world.y + clouds.sun.w, world.z - clouds.camera.z);
}


float3 planet_to_world(float3 planet) {
    return float3(planet.x + clouds.camera.x, planet.y - clouds.sun.w, planet.z + clouds.camera.z);
}


float3 camera_planet() {
    return float3(0.0, clouds.sun.w + clouds.camera.w, 0.0);
}






bool ray_starts_under_water(Texture2D<float4> probe, float2 uv) {
    return wp_sample_level(probe, clamp_sampler, uv, 0.0).r > 0.0;
}


float ray_sphere_second(float3 origin, float3 direction, float radius) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    return select(discriminant < 0.0, -1.0, (-b + sqrt(max(discriminant, 0.0))) * 0.5);
}


