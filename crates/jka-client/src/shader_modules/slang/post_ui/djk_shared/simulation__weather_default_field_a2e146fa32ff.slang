
WeatherField weather_default_field() {
    var field : WeatherField = {};
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}

float weather_exposure_from_cover(float cover_y, float surface_y) {
    if (cover_y <= WEATHER_NO_COVER) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}

float4 weather_field_load(Texture2D<float4> field, int2 texel) {
    let dims = djk_dimensions(field);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(field, clamp(texel, int2(0), last), 0);
}

float weather_slope_slack(float normal_y, float texel_units) {
    let ny = clamp(normal_y, 0.0, 1.0);
    if (ny < 0.25) {
        return 0.0;
    }
    let tangent = sqrt(max(1.0 - ny * ny, 0.0)) / ny;
    return min(tangent * texel_units * 1.5, 40.0);
}
