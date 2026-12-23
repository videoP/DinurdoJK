

float star_nest_display_to_linear(float channel) {
if ((channel <= 0.04045)) {
        return channel / 12.92;
    }
    return pow((channel + 0.055) / 1.055, 2.4);
}


float4 experimental_star_nest_sky(float3 jka_direction) {
let eye = float3(
        camera.camera_pos_time.x,
        -camera.camera_pos_time.z,
        camera.camera_pos_time.y
    ) * 0.00012;
    let t = camera.camera_pos_time.w * 0.003;
    let origin = float3(1.0, 0.5, 0.5) + eye + float3(t * 2.0, t, -0.5);
    let direction = normalize(jka_direction);
    let tile = 0.85;
    let period = tile * 2.0;
    var distance = 0.1;
    var fade = 1.0;
    var radiance = float3(0.0);
    for (var step = 0u; step < 12u; step = step + 1u) {
        var djk_point = origin + distance * direction * 0.5;
        djk_point = abs(float3(tile) - (djk_point - floor(djk_point / period) * period));
        var previous_length = 0.0;
        var accumulated = 0.0;
        for (var i = 0u; i < 10u; i = i + 1u) {
            djk_point = abs(djk_point) / max(dot(djk_point, djk_point), 0.0001) - float3(0.53);
            let current_length = length(djk_point);
            accumulated += abs(current_length - previous_length);
            previous_length = current_length;
        }
        let dark = max(0.0, 0.3 - accumulated * accumulated * 0.001);
        if ((step > 6u)) {
            fade *= 1.0 - dark;
        }
        let contrast = accumulated * accumulated * accumulated;
        radiance += float3(fade);
        radiance += float3(distance, distance * distance,
            distance * distance * distance * distance) * contrast * 0.0015 * fade;
        fade *= 0.73;
        distance += 0.1;
    }
    radiance = lerp(float3(length(radiance)), radiance, 0.85);
    
    
    
    let display_rgb = clamp(radiance * 0.01, float3(0.0), float3(1.0));
    return float4(
        star_nest_display_to_linear(display_rgb.r),
        star_nest_display_to_linear(display_rgb.g),
        star_nest_display_to_linear(display_rgb.b),
        1.0
    );
}
