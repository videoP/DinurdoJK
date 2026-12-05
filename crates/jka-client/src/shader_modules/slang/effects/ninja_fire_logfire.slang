// WP06: runtime-composed source candidate: ninja_fire_logfire
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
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
EmberRecipe djk_make_EmberRecipe(float2 p_lifetime, float2 p_size, float4 p_color_low, float4 p_color_high, float p_separate_alpha, float2 p_launch_speed, float p_gravity, float2 p_drag, float p_curl_strength, float p_aligned, float p_stretch_max, float p_speed_color, float p_inv_hardness, float p_back_face) { EmberRecipe v; v.lifetime = p_lifetime; v.size = p_size; v.color_low = p_color_low; v.color_high = p_color_high; v.separate_alpha = p_separate_alpha; v.launch_speed = p_launch_speed; v.gravity = p_gravity; v.drag = p_drag; v.curl_strength = p_curl_strength; v.aligned = p_aligned; v.stretch_max = p_stretch_max; v.speed_color = p_speed_color; v.inv_hardness = p_inv_hardness; v.back_face = p_back_face; return v; }

EmberRecipe ember_recipe(uint kind) {
    if ((kind == 0u)) {
        
        return djk_make_EmberRecipe(
            float2(1.4, 2.0), float2(2.0, 8.0),
            float4(10.0, 0.0, 0.0, 0.0), float4(80.0, 0.3, 0.0, 1.0),
            1.0, float2(550.0, 850.0), 400.0, float2(0.4, 0.6), 800.0,
            1.0, 2.0, 1.0, 2.0, 0.15);
    }
    if ((kind == 1u)) {
        
        return djk_make_EmberRecipe(
            float2(2.0, 3.0), float2(8.0, 16.0),
            float4(2.0, 0.05, 0.0, 0.0), float4(8.0, 0.2, 0.0, 0.5),
            0.0, float2(320.0, 650.0), 900.0, float2(0.4, 0.6), 1600.0,
            0.0, 1.0, 0.0, 0.2, 1.0);
    }

    return djk_make_EmberRecipe(
        float2(0.5, 1.5), float2(0.5, 2.0),
        float4(10.0, 0.5, 0.0, 1.0), float4(10.0, 0.5, 0.0, 1.0),
        0.0, float2(0.0), 0.0, float2(20.0, 60.0), 1200.0,
        1.0, 4.0, 0.0, 2.0, 0.15);
}

float ember_stretch(float speed, EmberRecipe recipe) {
    return 1.0 + (recipe.stretch_max - 1.0) * clamp(speed, 0.0001, 1000.0) / 1000.0;
}

float ember_age_alpha(float t) {
    if ((t <= -0.003715)) { return 1.413183; }
    if ((t <= 0.266473)) { return lerp(1.413183, 1.004167, (t + 0.003715) / (0.266473 + 0.003715)); }
    return lerp(1.004167, 0.0, clamp((t - 0.266473) / (1.0 - 0.266473), 0.0, 1.0));
}

float4 ember_color(EmberParticle particle, EmberRecipe recipe, uint kind) {
    let color = particle.color;
    if ((recipe.speed_color > 0.5)) {
        let speed = length(particle.velocity_lifetime.xyz);
        return color * clamp(max(speed - 100.0, 0.0001) / 1400.0, 0.0, 1.0);
    }
    if ((kind == 1u)) {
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
};
[[vk::binding(0, 0)]] ConstantBuffer<FlameUniform> flame : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> flame_velocity_density : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> flame_detail : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState flame_clamp : register(s3, space0);
[[vk::binding(4, 0)]] SamplerState flame_wrap : register(s4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> flame_radial_depth : register(t5, space0);

static float flame_view_cosine= 1.0;

struct FlameVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};
FlameVertex djk_make_FlameVertex(float4 p_position, float2 p_uv, float3 p_world) { FlameVertex v; v.position = p_position; v.uv = p_uv; v.world = p_world; return v; }

FlameVertex flame_plane_vertex(float2 plane_uv, float2 uv) {
    let normal = cross(flame.right_extent.xyz, flame.up_extent.xyz);
    let world = flame.centre.xyz
        + flame.right_extent.xyz * ((plane_uv.x - 0.5) * flame.right_extent.w)
        + flame.up_extent.xyz * ((0.5 - plane_uv.y) * flame.up_extent.w)
        + ninja_flame_offset_cm(uv, normalize(normal)) / flame.forward_and_units.w;
    return djk_make_FlameVertex(mul(flame.view_proj, float4(world, 1.0)), uv, world);
}

[shader("vertex")]
FlameVertex flame_vertex(uint vertex : SV_VertexID) {
    float2 uv_values[6] = {
        float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0),
        float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let uv = uv_values[vertex];
    
    let field_uv = float2(0.5) + (uv - float2(0.5)) * flame.crop.xy;
    return flame_plane_vertex(uv, field_uv);
}

[shader("vertex")]
FlameVertex flame_mesh_vertex([[vk::location(0)]] float4 coords : TEXCOORD0) {
    return flame_plane_vertex(coords.xy, coords.zw);
}

float flame_window_fade(float2 uv) {
    let q = abs(uv - float2(0.5)) / max(0.5 * flame.crop.xy, float2(1e-4));
    let fade = float2(1.0) - smoothstep(float2(0.55), float2(1.0), q);
    let windowed = flame.crop.xy < float2(0.999);
    return djk_select(1.0, fade.x, windowed.x) * djk_select(1.0, fade.y, windowed.y);
}

float4 shade_flame(FlameVertex in_vertex, bool occlude) {
    let ray = in_vertex.world - flame.eye_time.xyz;
    let depth_pixel = int2(in_vertex.position.xy);
    let behind = flame_radial_depth.Load(int3(depth_pixel, 0)).r;
    let forward = dot(normalize(ray), flame.forward_and_units.xyz);
    let gap_cm = (behind - length(ray)) * forward * flame.forward_and_units.w;
    let normal = normalize(cross(flame.right_extent.xyz, flame.up_extent.xyz));
    flame_view_cosine = abs(dot(normal, normalize(ray)));
    
    let raw = ninja_flame_shade(in_vertex.uv, flame.eye_time.w, gap_cm);
    let shaded = float4(raw.rgb, raw.a * flame_window_fade(in_vertex.uv));
    if ((occlude && behind < length(ray))) { discard; }
    let exposure = flame.airflow.x;
    let recovery = flame.airflow.y;
    if ((exposure == 0.0 && recovery == 0.0)) {
        return shaded;
    }

    let ember_mask = smoothstep(0.12, 0.55, shaded.a);
    let wind_tint = lerp(float3(0.72), float3(1.65, 0.46, 0.22), ember_mask);
    let emissive = shaded.rgb * lerp(float3(1.0), wind_tint, exposure) * (1.0 + 0.55 * recovery);
    let opacity = shaded.a * (1.0 - 0.65 * exposure * (1.0 - ember_mask));
    return float4(emissive, opacity + 0.35 * recovery * opacity * (1.0 - opacity));
}

[shader("fragment")]
float4 flame_fragment(FlameVertex in_vertex) : SV_Target0 {
    return shade_flame(in_vertex, false);
}

[shader("fragment")]
float4 flame_layer_fragment(FlameVertex in_vertex) : SV_Target0 {
    return shade_flame(in_vertex, true);
}

struct SparkVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 color : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 shape : TEXCOORD3;
};
SparkVertex djk_make_SparkVertex(float4 p_position, float2 p_uv, float3 p_world, float4 p_color, float4 p_shape) { SparkVertex v; v.position = p_position; v.uv = p_uv; v.world = p_world; v.color = p_color; v.shape = p_shape; return v; }

SparkVertex spark_quad(uint vertex, float4 position_size, float4 direction_length, float4 color, float4 shape) {
    float2 uv_values[6] = {
        float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0),
        float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let uv = uv_values[vertex];
    let to_eye = flame.eye_time.xyz - position_size.xyz;
    let face = to_eye * rsqrt(max(dot(to_eye, to_eye), 1e-12));
    let direction = direction_length.xyz;
    let perpendicular = cross(direction, face);
    var right = flame.right_extent.xyz;
    var up = flame.up_extent.xyz;
    if ((dot(perpendicular, perpendicular) > 1e-8)) {
        right = normalize(perpendicular);
        up = cross(face, right);
    }
    let world = position_size.xyz + right * ((uv.x - 0.5) * position_size.w)
        + up * ((0.5 - uv.y) * direction_length.w);
    return djk_make_SparkVertex(mul(flame.view_proj, float4(world, 1.0)), uv, world, color, shape);
}

struct EmberDraw {
    float4 frame_scale;
    float4 sprite;
};
[[vk::binding(0, 1)]] StructuredBuffer<EmberParticle> ember_particles : register(t0, space1);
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
    let stretch = djk_select(1.0, ember_stretch(speed, recipe), aligned);
    let direction = djk_select(float3(0.0), ember_render_axes(velocity) / max(speed, 1e-6), aligned && speed > 1e-6);
    let local = particle.anchor.xyz + particle.position_age.xyz;
    let position = (ember_draw.frame_scale.xyz + ember_render_axes(local) * ember_draw.frame_scale.w)
        / ember_draw.sprite.y;
    
    let fade = djk_select(0.0, 0.5 * width, kind != 2u);
    var quad = spark_quad(vertex, float4(position, width), float4(direction, width * stretch), color,
        float4(recipe.inv_hardness, recipe.back_face, fade, 0.0));
    if ((color.a <= 0.0)) {
        
        quad.position = float4(2.0, 2.0, 0.5, 1.0);
    }
    return quad;
}

float4 shade_spark(SparkVertex in_vertex, bool front) {

    let mask = clamp((1.0 - 2.0 * distance(in_vertex.uv, float2(0.5))) * in_vertex.shape.x, 0.0, 1.0);
    let emissive = in_vertex.color.rgb * djk_select(in_vertex.shape.y, 1.0, front);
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
    if ((gap < 0.0)) { discard; }
    let shaded = shade_spark(in_vertex, front);
    
    let fade = djk_select(1.0, clamp(gap / max(in_vertex.shape.z, 1e-4), 0.0, 1.0), in_vertex.shape.z > 0.0);
    return float4(shaded.rgb, shaded.a * fade);
}

struct HazeUniform {
    float4 params;
    float4 inv_size;
};
[[vk::binding(0, 2)]] ConstantBuffer<HazeUniform> haze : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> haze_source : register(t1, space2);
[[vk::binding(2, 2)]] Texture3D<float4> haze_curl : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState haze_repeat : register(s3, space2);
[[vk::binding(4, 2)]] SamplerState haze_clamp : register(s4, space2);

static const float HAZE_RISE = 0.25;

struct HazeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] float2 quad : TEXCOORD2;
    [[vk::location(3)]] float4 axes : TEXCOORD3;
};
HazeVertex djk_make_HazeVertex(float4 p_position, float2 p_uv, float3 p_world, float2 p_quad, float4 p_axes) { HazeVertex v; v.position = p_position; v.uv = p_uv; v.world = p_world; v.quad = p_quad; v.axes = p_axes; return v; }

float2 haze_screen_uv(float4 clip) {
    let ndc = clip.xy / max(clip.w, 1e-3);
    return float2(0.5 * ndc.x, -0.5 * ndc.y);
}

[shader("vertex")]
HazeVertex haze_vertex(uint vertex : SV_VertexID) {
    float2 quad_values[6] = {
        float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0),
        float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let quad = quad_values[vertex];
    
    let plane = float2(quad.x, lerp(-HAZE_RISE, 1.0, quad.y));
    let field_uv = float2(0.5) + (plane - float2(0.5)) * flame.crop.xy;
    let base = flame_plane_vertex(plane, field_uv);
    let here = haze_screen_uv(base.position);
    let right = haze_screen_uv(mul(flame.view_proj, float4(base.world + flame.right_extent.xyz, 1.0))) - here;
    let up = haze_screen_uv(mul(flame.view_proj, float4(base.world + flame.up_extent.xyz, 1.0))) - here;
    return djk_make_HazeVertex(base.position, field_uv, base.world, quad, float4(right, up));
}

float haze_density(float2 uv) {
    return flame_velocity_density.SampleLevel(flame_clamp, uv, 0.0).b;
}

[shader("fragment")]
float4 haze_gather(HazeVertex in_vertex) : SV_Target0 {
    let pixel = int2(in_vertex.position.xy);
    let eye_distance = length(in_vertex.world - flame.eye_time.xyz);
    
    if ((flame_radial_depth.Load(int3(pixel, 0)).r < eye_distance)) { discard; }
    let vd = flame_velocity_density.SampleLevel(flame_clamp, in_vertex.uv, 0.0);

    let tap = flame.crop.y;
    let heat = max(max(vd.b, 0.85 * haze_density(in_vertex.uv + float2(0.0, 0.06 * tap))),
        max(0.65 * haze_density(in_vertex.uv + float2(0.0, 0.14 * tap)),
            0.45 * haze_density(in_vertex.uv + float2(0.0, 0.25 * tap))));
    let q = in_vertex.quad;
    let edge = smoothstep(0.0, 0.4, q.x) * smoothstep(1.0, 0.6, q.x)
        * smoothstep(0.0, 0.6, q.y) * smoothstep(1.0, 0.8, q.y);
    let mask = smoothstep(0.01, 0.15, heat) * edge;
    if ((mask < 0.004)) { discard; }
    let width = flame.right_extent.w;
    let height = flame.up_extent.w * (1.0 + HAZE_RISE);
    let time = haze.params.x;
    
    let cell = 0.4 * min(width, flame.up_extent.w);
    let p = float3(q.x * width / cell, q.y * height / cell + haze.params.w * time, 0.4 * time);
    let curl = haze_curl.SampleLevel(haze_repeat, p, 0.0).xy * haze.params.z;
    
    let flow = clamp(vd.rg, float2(-2.0), float2(2.0)) * 0.25;
    let wobble = clamp(curl + flow, float2(-2.0), float2(2.0));
    let amplitude = haze.params.y * 0.05 * min(width, flame.up_extent.w) * mask;
    let offset = clamp(
        (in_vertex.axes.xy * wobble.x - in_vertex.axes.zw * wobble.y) * amplitude,
        float2(-0.03), float2(0.03));
    let uv = in_vertex.position.xy * haze.inv_size.xy;
    
    let size = int2(djk_dimensions(flame_radial_depth));
    let moved = clamp(pixel + int2(offset / haze.inv_size.xy), int2(0), size - int2(1));
    let valid = flame_radial_depth.Load(int3(moved, 0)).r >= eye_distance;
    let color = haze_source.SampleLevel(haze_clamp, uv + djk_select(float2(0.0), offset, valid), 0.0).rgb;
    return float4(color, mask);
}

[shader("fragment")]
float4 haze_apply(HazeVertex in_vertex) : SV_Target0 {
    let gathered = haze_source.SampleLevel(haze_clamp, in_vertex.position.xy * haze.inv_size.zw, 0.0);
    if ((gathered.a < 0.004)) { discard; }
    return gathered;
}

struct ClassicFlameMaterial {
    float4 flow;
    float4 detail;
    float4 color;
    float2 alpha;
    float3 hot;
    float3 cold;
};
float4 ninja_flame_shade(float2 uv, float time, float depth_gap_cm) {
    let material = classic_flame_material;
    let vd = flame_velocity_density.Sample(flame_clamp, uv);
    let density = min(vd.b, 1.0);
    let base_uv = (uv + float2(0.0, material.flow.w * time)) * material.flow.z;
    let velocity = clamp(vd.rg, float2(-5.0), float2(5.0));
    let mask = min(max(1.0 - material.detail.w, density), 1.0);
    let shift = -material.flow.x * velocity * mask;
    let phase0 = frac(time * material.flow.y) - 0.5;
    let phase1 = frac(time * material.flow.y + 0.5) - 0.5;
    let a = flame_detail.Sample(flame_wrap, base_uv + shift * phase0).r;
    let b = flame_detail.Sample(flame_wrap, base_uv + shift * phase1).r;
    let detail_value = lerp(a, b, abs(2.0 * phase0));
    let flow = max(pow(detail_value, material.detail.x) * material.detail.y, 0.0)
        * pow(density, material.detail.z);
    let color_weight = pow(density, material.color.x) * material.color.y * flow;
    let emissive = lerp(material.cold, material.hot, color_weight) * material.color.z;
    let sine = sin(3.141592653589793 * uv);
    let edge = max(sine.x * sine.y, 0.0);
    var opacity = pow(min(density * material.color.w, 1.0), material.alpha.x) * edge;
    if ((material.alpha.y > 0.0)) {
        
        opacity *= clamp(abs(depth_gap_cm) / material.alpha.y, 0.0, 1.0);
    }
    return float4(emissive, opacity);
}

static const ClassicFlameMaterial classic_flame_material = { 
                float4(0.4, 2.0, 2.0, 0.3), float4(1.5, 20.0, 1.0, 0.5),
                float4(10.0, 1.2, 0.5, 0.8), float2(2.0, 0.0),
                float3(10.0, 1.0, 0.100001), float3(0.063917, 0.063883, 0.078125) };
float3 ninja_flame_offset_cm(float2 uv, float3 normal) { return float3(0.0); }
