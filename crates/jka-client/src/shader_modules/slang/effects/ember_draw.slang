// WP06: port of ninja_fire.wgsl ember draw slice + ninja_fire/ember_common.wgsl, including referenced named WGSL sections.
// Candidate only; consult port.json for ABI and compiler status.
struct EmberParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 color;
    float4 size_mass_drag_kind;
    float4 anchor;
};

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

struct FlameUniform {
    column_major float4x4 view_proj;
    float4 centre;
    float4 right_extent;
    float4 up_extent;
    float4 eye_time;
    float4 forward_and_units;
    float4 airflow;
    float4 crop;
};[[vk::binding(0, 0)]] ConstantBuffer<FlameUniform> flame : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> flame_velocity_density : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> flame_detail : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState flame_clamp : register(s3, space0);
[[vk::binding(4, 0)]] SamplerState flame_wrap : register(s4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> flame_radial_depth : register(t5, space0);

struct SparkVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 color : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 shape : TEXCOORD3;
};

SparkVertex spark_quad(uint vertex, float4 position_size, float4 direction_length, float4 color, float4 shape) {
    float2 uv_corners[6] = {
        float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0),
        float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0),
    };
    let uv = uv_corners[vertex];
    let to_eye = flame.eye_time.xyz - position_size.xyz;
    let face = to_eye * rsqrt(max(dot(to_eye, to_eye), 1e-12));
    let direction = direction_length.xyz;
    let perpendicular = cross(direction, face);
    var right = flame.right_extent.xyz;
    var up = flame.up_extent.xyz;
    if (dot(perpendicular, perpendicular) > 1e-8) {
        right = normalize(perpendicular);
        up = cross(face, right);
    }
    let world = position_size.xyz + right * ((uv.x - 0.5) * position_size.w)
        + up * ((0.5 - uv.y) * direction_length.w);
    SparkVertex result;
    result.position = mul(flame.view_proj, float4(world, 1.0));
    result.uv = uv;
    result.world = world;
    result.color = color;
    result.shape = shape;
    return result;
}

struct EmberDraw {
    float4 frame_scale;
    float4 sprite;
};[[vk::binding(0, 1)]] StructuredBuffer<EmberParticle> ember_particles : register(t0, space1);
[[vk::binding(1, 1)]] ConstantBuffer<EmberDraw> ember_draw : register(b1, space1);

float3 ember_render_axes(float3 v) {
    return float3(v.x, v.z, -v.y);
}

[shader("vertex")]
SparkVertex ember_vertex(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    let particle = ember_particles[instance];
    let kind = uint(particle.size_mass_drag_kind.w);
    let recipe = ember_recipe(kind);
    let color = ember_color(particle, recipe, kind);
    let velocity = particle.velocity_lifetime.xyz;
    let aligned = recipe.aligned > 0.5;
    let speed = length(velocity);
    let width = particle.size_mass_drag_kind.x * ember_draw.sprite.x;
    let stretch = ((aligned) ? (ember_stretch(speed, recipe)) : (1.0));
    let direction = ((aligned && speed > 1e-6) ? (ember_render_axes(velocity) / max(speed, 1e-6)) : (float3(0.0)));
    let local = particle.anchor.xyz + particle.position_age.xyz;
    let position = (ember_draw.frame_scale.xyz + ember_render_axes(local) * ember_draw.frame_scale.w)
        / ember_draw.sprite.y;

    let fade = ((kind != 2u) ? (0.5 * width) : (0.0));
    var quad = spark_quad(vertex, float4(position, width), float4(direction, width * stretch), color,
        float4(recipe.inv_hardness, recipe.back_face, fade, 0.0));
    if (color.a <= 0.0) {

        quad.position = float4(2.0, 2.0, 0.5, 1.0);
    }
    return quad;
}

float4 shade_spark(SparkVertex in_vertex, bool front) {

    let mask = clamp((1.0 - 2.0 * distance(in_vertex.uv, float2(0.5))) * in_vertex.shape.x, 0.0, 1.0);
    let emissive = in_vertex.color.rgb * ((front) ? (1.0) : (in_vertex.shape.y));
    return float4(emissive, in_vertex.color.a * mask);
}

[shader("fragment")]
float4 spark_fragment(SparkVertex in_vertex, bool front : SV_IsFrontFace) : SV_Target0 {
    return shade_spark(in_vertex, front);
}

[shader("fragment")]
float4 spark_layer_fragment(SparkVertex in_vertex, bool front : SV_IsFrontFace) : SV_Target0 {
    let behind = flame_radial_depth.Load(int3(int2(in_vertex.position.xy), 0)).r;
    let gap = behind - distance(in_vertex.world, flame.eye_time.xyz);
    if (gap < 0.0) { discard; }
    let shaded = shade_spark(in_vertex, front);

    let fade = ((in_vertex.shape.z > 0.0) ? (clamp(gap / max(in_vertex.shape.z, 1e-4), 0.0, 1.0)) : (1.0));
    return float4(shaded.rgb, shaded.a * fade);
}
