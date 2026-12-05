// WP04 translated source fragment: vendor/blue-water-sea-and-sky/clouds/shaders/field.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



static const float GOLDEN_RATIO = 0.6180339887498949;




float stbn(uint2 pixel) {
    let level = wp_load(blue_noise, int2(pixel % uint2(128u)), 0).r;
    let frame = float(uint(clouds.frame.x) % 64u);
    return frac((level * 255.0 + 0.5) / 256.0 + frame * GOLDEN_RATIO);
}






float march_jitter(uint2 pixel, uint wp_sample_value) {
    let level = wp_load(blue_noise, int2(pixel % uint2(128u)), 0).r;
    return frac((level * 255.0 + 0.5) / 256.0 + float(wp_sample_value % 256u) * GOLDEN_RATIO);
}



float3 noise_position(float3 position) {
    let world = planet_to_world(position);
    let height = length(position) - clouds.sun.w;
    return float3(world.x - clouds.drift.x, height, world.z - clouds.drift.z);
}


float2 weather_uv(float3 position) {
    let world = planet_to_world(position);
    return (world.xz - clouds.drift.xz) * clouds.repeats.x;
}


bool inside_layer_intervals(float height) {
    let gt = float3(height) > clouds.min_interval_heights.xyz;
    let lt = float3(height) < clouds.max_interval_heights.xyz;
    return any(gt & lt);
}

struct WeatherSample {
    float4 height_fraction;
    float4 density;
};float4 shape_altering(float4 height_fraction, float4 bias) {
    let biased = pow(height_fraction, bias);
    let x = clamp(biased * 2.0 - 1.0, float4(-1.0), float4(1.0));
    return 1.0 - x * x;
}


WeatherSample sample_weather(float2 uv, float height, float mip_level, bool shadow) {
    var weather: WeatherSample = (WeatherSample)0;
    weather.height_fraction = remap_clamped4(float4(height), clouds.min_layer_heights, clouds.max_layer_heights);
    let texel = wp_sample_level(local_weather, repeat_sampler, uv, mip_level);
    let local = pow(texel * clouds.channels, clouds.weather_exponents);
    let height_scale = shape_altering(weather.height_fraction, clouds.shape_altering_biases);
    
    let factor = 1.0 - clouds.layer_coverages * height_scale;
    weather.density = remap_clamped4(
        lerp(local, float4(1.0), clouds.coverage_filter_widths),
        factor,
        factor + clouds.coverage_filter_widths,
    );
    
    
    if (shadow) {
        weather.density *= clouds.shadow_layer_mask;
    }
    return weather;
}

float4 layer_density(float4 height_fraction) {
    return clouds.density_exp_terms * exp(clouds.density_exponents * height_fraction)
        + clouds.density_linear_terms * height_fraction
        + clouds.density_constant_terms;
}

struct MediaSample {
    float density;
    float4 weight;
    float scattering;
    float extinction;
};static const float DETAIL_SIZE = 128.0;



static const float DETAIL_STEP_SHARE = 0.125;
static const float DETAIL_PIXEL_SHARE = 0.5;


static const float DETAIL_COARSE_LOD = 3.0;


static const float WISP_MEAN = 0.17;
static const float BILLOW_MEAN = 0.29;
static const float CARVE_CONTRAST = 0.47;
static const float BUMP_MEAN = 0.35;



float detail_lod(float step, float distance) {
    let texel = 1.0 / (clouds.repeats.z * DETAIL_SIZE);
    let pixel = distance * 2.0 / (clouds.forward.w * clouds.screen.y);
    let lod = log2(max(max(step * DETAIL_STEP_SHARE, pixel * DETAIL_PIXEL_SHARE) / texel, 1.0));
    return max(lod, DETAIL_COARSE_LOD);
}


float4 detail_erosion(float4 wisp_bumps, float4 billow_bumps, float4 billowy) {
    let wisps = WISP_MEAN + (wisp_bumps - BUMP_MEAN) * CARVE_CONTRAST;
    let billows = BILLOW_MEAN + (BUMP_MEAN - billow_bumps) * CARVE_CONTRAST;
    return saturate4(lerp(wisps, billows, billowy));
}



float4 carve_detail(float4 density, float4 height_fraction, float3 at, float lod) {
    let noise = wp_sample_level(detail_volume, repeat_sampler, at * clouds.repeats.z, lod);
    let depth = saturate4(density);
    
    let billowy = remap_clamped4(height_fraction, float4(0.2), float4(0.4));
    
    
    
    let erosion = detail_erosion(
        lerp(float4(noise.r), float4(noise.g), depth * 0.5),
        lerp(float4(noise.b), float4(noise.a), depth * 0.6),
        billowy,
    ) * clouds.shape_detail_amounts;
    return remap_clamped4(density * 2.0, erosion * 0.5, float4(1.0));
}


MediaSample sample_media_at(WeatherSample weather, float3 position, float2 uv, float mip_level, float jitter, float detail_lod) {
    var density = weather.density;
    let at = noise_position(position);
    
    let evolution = float3(0.0, -clouds.drift.w, 0.0);

    var turbulence = float3(0.0);
    if (clouds.switch(es.y > 0.5)) {
        let turbulence_uv = uv * clouds.repeats.w;
        turbulence = clouds.medium.w
            * (wp_sample_level(turbulence_map, repeat_sampler, turbulence_uv, 0.0).rgb * 2.0 - 1.0)
            * dot(density, remap_clamped4(weather.height_fraction, float4(0.3), float4(0.0)));
    }

    let shape_position = (at + evolution + turbulence) * clouds.repeats.y;
    let shape = wp_sample_level(shape_volume, repeat_sampler, shape_position, 0.0).r;
    density = remap_clamped4(density, float4(1.0 - shape) * clouds.shape_amounts, float4(1.0));

    if (clouds.switch(es.x > 0.5 && mip_level * 0.5 + (jitter - 0.5) * 0.5 < 0.5)) {
        density = carve_detail(density, weather.height_fraction, at + turbulence, detail_lod);
    }

    
    density = saturate4(density * clouds.density_scales * layer_density(weather.height_fraction));

    var media: MediaSample = (MediaSample)0;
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



static const float SHAPE_FILL = 0.5;






struct ColumnAbove {
    float optical_depth;
    float closed;
};bool any_deck() {
    return any(clouds.layer_slabs > float4(0.0));
}

ColumnAbove column_above(float2 uv, float height, float mip_level) {
    let texel = wp_sample_level(local_weather, repeat_sampler, uv, mip_level);
    let local = pow(texel * clouds.channels, clouds.weather_exponents);
    let filtered = lerp(local, float4(1.0), clouds.coverage_filter_widths);
    let bottom = max(float4(height), clouds.min_layer_heights);
    let top = clouds.max_layer_heights;
    let extent = max(top - bottom, float4(0.0));
    var density = float4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = bottom + extent * (0.25 + 0.5 * float(i));
        let fraction = remap_clamped4(at, clouds.min_layer_heights, clouds.max_layer_heights);
        let factor = 1.0 - clouds.layer_coverages * shape_altering(fraction, clouds.shape_altering_biases);
        let weather = remap_clamped4(filtered, factor, factor + clouds.coverage_filter_widths);
        density += 0.5 * saturate4(weather * clouds.density_scales * layer_density(fraction));
    }
    let extinction = density * SHAPE_FILL * (clouds.medium.x + clouds.medium.y);
    let closure = select(extent > float4(0.0), clouds.layer_slabs, float4(0.0));
    return ColumnAbove(dot(extinction, extent), max(max(closure.x, closure.y), max(closure.z, closure.w)));
}




float weather_mip_level(float distance, float slant, float pixel_angle) {
    let footprint = distance * pixel_angle / max(slant, 0.05);
    
    let delta = footprint * clouds.repeats.x * clouds.screen.y * 4.0;
    let delta_max_sqr = delta * delta * 0.1;
    return max(0.0, 0.5 * log2(max(1.0, delta_max_sqr)));
}


