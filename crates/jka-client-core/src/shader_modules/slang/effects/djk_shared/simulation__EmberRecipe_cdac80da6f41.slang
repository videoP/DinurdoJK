
struct EmberRecipe {
    float2 lifetime;
    float2 size;
    float4 color_low;
    float4 color_high;
    float separate_alpha;
    float2 launch_speed;
    float gravity;
    float2 drag;
    float curl_strength;
    float aligned;
    float stretch_max;
    float speed_color;
    float inv_hardness;
    float back_face;
};

EmberRecipe ember_recipe(uint kind) {
    if (kind == 0u) {

        EmberRecipe result;
    result.lifetime = float2(1.4, 2.0);
    result.size = float2(2.0, 8.0);
    result.color_low = float4(10.0, 0.0, 0.0, 0.0);
    result.color_high = float4(80.0, 0.3, 0.0, 1.0);
    result.separate_alpha = 1.0;
    result.launch_speed = float2(550.0, 850.0);
    result.gravity = 400.0;
    result.drag = float2(0.4, 0.6);
    result.curl_strength = 800.0;
    result.aligned = 1.0;
    result.stretch_max = 2.0;
    result.speed_color = 1.0;
    result.inv_hardness = 2.0;
    result.back_face = 0.15;
    return result;
    }
    if (kind == 1u) {

        EmberRecipe result;
    result.lifetime = float2(2.0, 3.0);
    result.size = float2(8.0, 16.0);
    result.color_low = float4(2.0, 0.05, 0.0, 0.0);
    result.color_high = float4(8.0, 0.2, 0.0, 0.5);
    result.separate_alpha = 0.0;
    result.launch_speed = float2(320.0, 650.0);
    result.gravity = 900.0;
    result.drag = float2(0.4, 0.6);
    result.curl_strength = 1600.0;
    result.aligned = 0.0;
    result.stretch_max = 1.0;
    result.speed_color = 0.0;
    result.inv_hardness = 0.2;
    result.back_face = 1.0;
    return result;
    }

    EmberRecipe result;
    result.lifetime = float2(0.5, 1.5);
    result.size = float2(0.5, 2.0);
    result.color_low = float4(10.0, 0.5, 0.0, 1.0);
    result.color_high = float4(10.0, 0.5, 0.0, 1.0);
    result.separate_alpha = 0.0;
    result.launch_speed = float2(0.0);
    result.gravity = 0.0;
    result.drag = float2(20.0, 60.0);
    result.curl_strength = 1200.0;
    result.aligned = 1.0;
    result.stretch_max = 4.0;
    result.speed_color = 0.0;
    result.inv_hardness = 2.0;
    result.back_face = 0.15;
    return result;
}

float ember_stretch(float speed, EmberRecipe recipe) {
    return 1.0 + (recipe.stretch_max - 1.0) * clamp(speed, 0.0001, 1000.0) / 1000.0;
}

float ember_age_alpha(float t) {
    if (t <= -0.003715) { return 1.413183; }
    if (t <= 0.266473) { return lerp(1.413183, 1.004167, (t + 0.003715) / (0.266473 + 0.003715)); }
    return lerp(1.004167, 0.0, clamp((t - 0.266473) / (1.0 - 0.266473), 0.0, 1.0));
}

float4 ember_color(EmberParticle particle, EmberRecipe recipe, uint kind) {
    let color = particle.color;
    if (recipe.speed_color > 0.5) {
        let speed = length(particle.velocity_lifetime.xyz);
        return color * clamp(max(speed - 100.0, 0.0001) / 1400.0, 0.0, 1.0);
    }
    if (kind == 1u) {
        let age = particle.position_age.w / max(particle.velocity_lifetime.w, 1e-4);
        return float4(color.rgb, color.a * ember_age_alpha(age));
    }
    return color;
}
