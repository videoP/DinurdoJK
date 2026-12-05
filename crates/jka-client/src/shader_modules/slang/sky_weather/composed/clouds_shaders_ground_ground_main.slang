// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.ground.wgsl.ground_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }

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

static const float EXTENT = 40000.0;

float3 world_to_planet(float3 world) {
    return float3(world.x - clouds.camera.x, world.y + clouds.sun.w, world.z - clouds.camera.z);
}

float ray_sphere_second(float3 origin, float3 direction, float radius) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    return select(discriminant < 0.0, -1.0, (-b + sqrt(max(discriminant, 0.0))) * 0.5);
}

float3 planet_to_world(float3 planet) {
    return float3(planet.x + clouds.camera.x, planet.y - clouds.sun.w, planet.z + clouds.camera.z);
}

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

float4 shape_altering(float4 height_fraction, float4 bias) {
    let biased = pow(height_fraction, bias);
    let x = clamp(biased * 2.0 - 1.0, float4(-1.0), float4(1.0));
    return 1.0 - x * x;
}

WeatherSample sample_weather(float2 uv, float height, float mip_level, bool shadow) {
    WeatherSample weather = {};
    weather.height_fraction = remap_clamped4(float4(height), clouds.min_layer_heights, clouds.max_layer_heights);
    let texel = local_weather.SampleLevel(repeat_sampler, uv, mip_level);
    let local = pow(mul(clouds.channels, texel), clouds.weather_exponents);
    let height_scale = shape_altering(weather.height_fraction, clouds.shape_altering_biases);

    let factor = 1.0 - clouds.layer_coverages * height_scale;
    weather.density = remap_clamped4(
        lerp(local, float4(1.0), clouds.coverage_filter_widths),
        factor,
        factor + clouds.coverage_filter_widths);

    if (shadow) {
        weather.density *= clouds.shadow_layer_mask;
    }
    return weather;
}

struct MediaSample {
    float density;
    float4 weight;
    float scattering;
    float extinction;
};

float3 noise_position(float3 position) {
    let world = planet_to_world(position);
    let height = length(position) - clouds.sun.w;
    return float3(world.x - clouds.drift.x, height, world.z - clouds.drift.z);
}

[[vk::binding(4, 2)]] Texture2D<float4> turbulence_map;

[[vk::binding(2, 2)]] Texture3D<float4> shape_volume;

[[vk::binding(3, 2)]] Texture3D<float4> detail_volume;

static const float WISP_MEAN = 0.17;

static const float BUMP_MEAN = 0.35;

static const float CARVE_CONTRAST = 0.47;

static const float BILLOW_MEAN = 0.29;

float4 detail_erosion(float4 wisp_bumps, float4 billow_bumps, float4 billowy) {
    let wisps = WISP_MEAN + (wisp_bumps - BUMP_MEAN) * CARVE_CONTRAST;
    let billows = BILLOW_MEAN + (BUMP_MEAN - billow_bumps) * CARVE_CONTRAST;
    return saturate4(lerp(wisps, billows, billowy));
}

float4 carve_detail(float4 density, float4 height_fraction, float3 at, float lod) {
    let noise = detail_volume.SampleLevel(repeat_sampler, at * clouds.repeats.z, lod);
    let depth = saturate4(density);

    let billowy = remap_clamped4(height_fraction, float4(0.2), float4(0.4));

    let erosion = detail_erosion(
        lerp(float4(noise.r), float4(noise.g), depth * 0.5),
        lerp(float4(noise.b), float4(noise.a), depth * 0.6),
        billowy) * clouds.shape_detail_amounts;
    return remap_clamped4(density * 2.0, erosion * 0.5, float4(1.0));
}

static const float DETAIL_SIZE = 128.0;

static const float DETAIL_STEP_SHARE = 0.125;

static const float DETAIL_PIXEL_SHARE = 0.5;

static const float DETAIL_COARSE_LOD = 3.0;

float detail_lod(float step, float distance) {
    let texel = 1.0 / (clouds.repeats.z * DETAIL_SIZE);
    let pixel = distance * 2.0 / (clouds.forward.w * clouds.screen.y);
    let lod = log2(max(max(step * DETAIL_STEP_SHARE, pixel * DETAIL_PIXEL_SHARE) / texel, 1.0));
    return max(lod, DETAIL_COARSE_LOD);
}

float4 layer_density(float4 height_fraction) {
    return clouds.density_exp_terms * exp(clouds.density_exponents * height_fraction)
        + clouds.density_linear_terms * height_fraction
        + clouds.density_constant_terms;
}

MediaSample sample_media_at(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter, float detail_lod) {
    var density = weather.density;
    let at = noise_position(position);

    let evolution = float3(0.0, -clouds.drift.w, 0.0);

    var turbulence = float3(0.0);
    if (clouds.switches.y > 0.5) {
        let turbulence_uv = uv * clouds.repeats.w;
        turbulence = clouds.medium.w
            * (turbulence_map.SampleLevel(repeat_sampler, turbulence_uv, 0.0).rgb * 2.0 - 1.0)
            * dot(density, remap_clamped4(weather.height_fraction, float4(0.3), float4(0.0)));
    }

    let shape_position = (at + evolution + turbulence) * clouds.repeats.y;
    let shape = shape_volume.SampleLevel(repeat_sampler, shape_position, 0.0).r;
    density = remap_clamped4(density, float4(1.0 - shape) * clouds.shape_amounts, float4(1.0));

    if (clouds.switches.x > 0.5 && mip_level * 0.5 + (jitter - 0.5) * 0.5 < 0.5) {
        density = carve_detail(density, weather.height_fraction, at + turbulence, detail_lod);
    }

    density = saturate4(density * clouds.density_scales * layer_density(weather.height_fraction));

    MediaSample media = {};
    let sum = density.x + density.y + density.z + density.w;
    media.density = sum;
    media.weight = density / max(sum, 1e-12);
    media.scattering = sum * clouds.medium.x;
    media.extinction = sum * clouds.medium.y + media.scattering;
    return media;
}

MediaSample sample_media(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter) {
    return sample_media_at(weather, position, uv, mip_level, jitter, DETAIL_COARSE_LOD);
}

[[vk::binding(0, 3)]] [vk::image_format("rgba8")] RWTexture2D<float4> ground_out;

[shader("compute")]
[numthreads(64, 1, 1)]
void ground_main(uint3 id : SV_DispatchThreadID) {
    let size = uint(clouds.ground.x);
    let index = uint(clouds.ground.y) + id.x;
    if (id.x >= uint(clouds.ground.z) || index >= size * size) {
        return;
    }
    let texel = uint2(index % size, index / size);

    let at = (float2(texel) + 0.5) / float(size) * EXTENT;
    let camera = clouds.camera.xz - clouds.drift.xz;
    let nearest = at + EXTENT * round((camera - at) / EXTENT);
    let world = nearest + clouds.drift.xz;
    let ground = world_to_planet(float3(world.x, 0.0, world.y));
    let toward = clouds.ground_light.xyz;

    let enter = max(ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.w), 0.0);
    let leave = ray_sphere_second(ground, toward, clouds.sun.w + clouds.heights.z);
    var optical_depth = 0.0;
    if (toward.y > 0.0 && leave > enter && enter >= 0.0) {
        let steps = int(clouds.ground.w);
        let step_size = (leave - enter) / float(steps);
        for (var i = 0; i < steps; i++) {
            let position = ground + toward * (enter + (float(i) + 0.5) * step_size);
            let height = length(position) - clouds.sun.w;
            let uv = weather_uv(position);
            let weather = sample_weather(uv, height, 0.0, true);
            if (any(weather.density > float4(clouds.shadow_march.w))) {
                let media = sample_media(weather, position, uv, 0.0, 0.5);
                optical_depth += media.extinction * step_size;
            }
        }
    }
    djk_store(ground_out, texel, float4(exp(-optical_depth), 0.0, 0.0, 1.0));
}
