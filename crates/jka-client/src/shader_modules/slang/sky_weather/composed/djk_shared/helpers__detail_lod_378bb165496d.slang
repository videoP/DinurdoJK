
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
