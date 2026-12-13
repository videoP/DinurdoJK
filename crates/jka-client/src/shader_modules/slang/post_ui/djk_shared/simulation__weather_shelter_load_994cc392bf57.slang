
float4 weather_shelter_load(Texture2D<float4> field, int2 texel) {
    let dims = djk_dimensions(field, 1);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(field, clamp(texel, int2(0), last), 1);
}

float weather_shelter_window(float4 stats, float cover_y) {
    let beneath_all = smoothstep(6.0, 24.0, stats.y - cover_y);
    let beneath_some = smoothstep(6.0, 24.0, stats.x - cover_y);
    return lerp(stats.z, 1.0, beneath_all) * beneath_some;
}

WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y) {
    var result = weather_default_field();
    let uv = (world.xz - min_xz) * inverse_extent;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return result;
    }
    let dims = float2(djk_dimensions(field));
    let position = uv * dims - float2(0.5);
    let base = int2(floor(position));
    let blend = frac(position);

    let s00 = weather_field_load(field, base);
    let s10 = weather_field_load(field, base + int2(1, 0));
    let s01 = weather_field_load(field, base + int2(0, 1));
    let s11 = weather_field_load(field, base + int2(1, 1));

    let cover_y = world.y + weather_slope_slack(normal_y, 1.0 / max(inverse_extent.x * dims.x, 1.0e-6));
    let e00 = weather_exposure_from_cover(s00.x, cover_y);
    let e10 = weather_exposure_from_cover(s10.x, cover_y);
    let e01 = weather_exposure_from_cover(s01.x, cover_y);
    let e11 = weather_exposure_from_cover(s11.x, cover_y);
    result.exposure = lerp(lerp(e00, e10, blend.x), lerp(e01, e11, blend.x), blend.y);

    if (djk_num_levels(field) > 1u) {

        let soft_cover_y = world.y + weather_slope_slack(normal_y, 32.0);
        let shelter_position = uv * float2(djk_dimensions(field, 1)) - float2(0.5);
        let shelter_base = int2(floor(shelter_position));
        let shelter_blend = frac(shelter_position);
        let w00 = weather_shelter_window(weather_shelter_load(field, shelter_base), soft_cover_y);
        let w10 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 0)), soft_cover_y);
        let w01 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(0, 1)), soft_cover_y);
        let w11 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 1)), soft_cover_y);
        let shelter = lerp(lerp(w00, w10, shelter_blend.x), lerp(w01, w11, shelter_blend.x), shelter_blend.y);
        result.exposure = min(result.exposure, 1.0 - clamp(shelter * WEATHER_SHELTER_GAIN, 0.0, 1.0));
    }

    let m00 = 1.0 - smoothstep(6.0, 20.0, abs(s00.y - world.y));
    let m10 = 1.0 - smoothstep(6.0, 20.0, abs(s10.y - world.y));
    let m01 = 1.0 - smoothstep(6.0, 20.0, abs(s01.y - world.y));
    let m11 = 1.0 - smoothstep(6.0, 20.0, abs(s11.y - world.y));
    result.flat_area = lerp(
        lerp(s00.z * m00, s10.z * m10, blend.x),
        lerp(s01.z * m01, s11.z * m11, blend.x),
        blend.y
    );
    result.basin = lerp(
        lerp(s00.w * m00, s10.w * m10, blend.x),
        lerp(s01.w * m01, s11.w * m11, blend.x),
        blend.y
    );
    return result;
}
