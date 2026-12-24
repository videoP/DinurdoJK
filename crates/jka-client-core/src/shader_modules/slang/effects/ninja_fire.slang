// DJK_ROW_MAJOR
#include "full_compat.slang"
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
struct FlameUniform {
    float4x4 view_proj;
    float4 centre;
    float4 right_extent;
    float4 up_extent;
    float4 eye_time;
    float4 forward_and_units;
    float4 airflow;
    float4 crop;
};
struct FlameVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};
struct SparkVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 color : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 shape : TEXCOORD3;
};
struct EmberDraw {
    float4 frame_scale;
    float4 sprite;
};
struct HazeUniform {
    float4 params;
    float4 inv_size;
};
struct HazeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] float2 quad : TEXCOORD2;
    [[vk::location(3)]] float4 axes : TEXCOORD3;
};
EmberRecipe djk_make_EmberRecipe(float2 v_lifetime, float2 v_size, float4 v_color_low, float4 v_color_high, float v_separate_alpha, float2 v_launch_speed, float v_gravity, float2 v_drag, float v_curl_strength, float v_aligned, float v_stretch_max, float v_speed_color, float v_inv_hardness, float v_back_face) { EmberRecipe r = (EmberRecipe)0; r.lifetime = v_lifetime; r.size = v_size; r.color_low = v_color_low; r.color_high = v_color_high; r.separate_alpha = v_separate_alpha; r.launch_speed = v_launch_speed; r.gravity = v_gravity; r.drag = v_drag; r.curl_strength = v_curl_strength; r.aligned = v_aligned; r.stretch_max = v_stretch_max; r.speed_color = v_speed_color; r.inv_hardness = v_inv_hardness; r.back_face = v_back_face; return r; }
FlameVertex djk_make_FlameVertex(float4 v_position, float2 v_uv, float3 v_world) { FlameVertex r = (FlameVertex)0; r.position = v_position; r.uv = v_uv; r.world = v_world; return r; }
SparkVertex djk_make_SparkVertex(float4 v_position, float2 v_uv, float3 v_world, float4 v_color, float4 v_shape) { SparkVertex r = (SparkVertex)0; r.position = v_position; r.uv = v_uv; r.world = v_world; r.color = v_color; r.shape = v_shape; return r; }
HazeVertex djk_make_HazeVertex(float4 v_position, float2 v_uv, float3 v_world, float2 v_quad, float4 v_axes) { HazeVertex r = (HazeVertex)0; r.position = v_position; r.uv = v_uv; r.world = v_world; r.quad = v_quad; r.axes = v_axes; return r; }
[[vk::binding(0, 0)]] ConstantBuffer<FlameUniform> flame : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> flame_velocity_density : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> flame_detail : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState flame_clamp : register(s3, space0);
[[vk::binding(4, 0)]] SamplerState flame_wrap : register(s4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> flame_radial_depth : register(t5, space0);
static float flame_view_cosine = 1.0;
[[vk::binding(0, 1)]] StructuredBuffer<EmberParticle> ember_particles : register(t0, space1);
uint djk_length_ember_particles() { uint n, stride; ember_particles.GetDimensions(n,stride); return n; }
[[vk::binding(1, 1)]] ConstantBuffer<EmberDraw> ember_draw : register(b1, space1);
[[vk::binding(0, 2)]] ConstantBuffer<HazeUniform> haze : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> haze_source : register(t1, space2);
[[vk::binding(2, 2)]] Texture3D<float4> haze_curl : register(t2, space2);
[[vk::binding(3, 2)]] SamplerState haze_repeat : register(s3, space2);
[[vk::binding(4, 2)]] SamplerState haze_clamp : register(s4, space2);
static const float HAZE_RISE = 0.25;
EmberRecipe ember_recipe(uint kind);
float ember_stretch(float speed, EmberRecipe recipe);
float ember_age_alpha(float t);
float4 ember_color(EmberParticle particle, EmberRecipe recipe, uint kind);
FlameVertex flame_plane_vertex(float2 plane_uv, float2 uv);
float flame_window_fade(float2 uv);
float4 shade_flame(FlameVertex in_vertex, bool occlude);
SparkVertex spark_quad(uint vertex, float4 position_size, float4 direction_length, float4 color, float4 shape);
float3 ember_render_axes(float3 v);
float4 shade_spark(SparkVertex in_vertex, bool front);
float2 haze_screen_uv(float4 clip);
float haze_density(float2 uv);
EmberRecipe ember_recipe(uint kind) {
if ((kind == 0u)) {
        
        return djk_make_EmberRecipe(
            float2(1.4, 2.0), float2(2.0, 8.0),
            float4(10.0, 0.0, 0.0, 0.0), float4(80.0, 0.3, 0.0, 1.0),
            1.0, float2(550.0, 850.0), 400.0, float2(0.4, 0.6), 800.0,
            1.0, 2.0, 1.0, 2.0, 0.15
        );
    }
    if ((kind == 1u)) {
        
        return djk_make_EmberRecipe(
            float2(2.0, 3.0), float2(8.0, 16.0),
            float4(2.0, 0.05, 0.0, 0.0), float4(8.0, 0.2, 0.0, 0.5),
            0.0, float2(320.0, 650.0), 900.0, float2(0.4, 0.6), 1600.0,
            0.0, 1.0, 0.0, 0.2, 1.0
        );
    }
    
    
    return djk_make_EmberRecipe(
        float2(0.5, 1.5), float2(0.5, 2.0),
        float4(10.0, 0.5, 0.0, 1.0), float4(10.0, 0.5, 0.0, 1.0),
        0.0, float2(0.0), 0.0, float2(20.0, 60.0), 1200.0,
        1.0, 4.0, 0.0, 2.0, 0.15
    );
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
FlameVertex flame_plane_vertex(float2 plane_uv, float2 uv) {
let normal = cross(flame.right_extent.xyz, flame.up_extent.xyz);
    let world = flame.centre.xyz
        + flame.right_extent.xyz * ((plane_uv.x - 0.5) * flame.right_extent.w)
        + flame.up_extent.xyz * ((0.5 - plane_uv.y) * flame.up_extent.w)
        + ninja_flame_offset_cm(uv, normalize(normal)) / flame.forward_and_units.w;
    return djk_make_FlameVertex(mul(float4(world, 1.0), flame.view_proj), uv, world);
}
[shader("vertex")]
FlameVertex flame_vertex(uint vertex : SV_VulkanVertexID) {
float2 uv_items[6] = {float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let uv = uv_items[vertex];
    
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
    let behind = textureLoad(flame_radial_depth, depth_pixel, 0).r;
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
SparkVertex spark_quad(uint vertex, float4 position_size, float4 direction_length, float4 color, float4 shape) {
float2 uv_items[6] = {float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let uv = uv_items[vertex];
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
    return djk_make_SparkVertex(mul(float4(world, 1.0), flame.view_proj), uv, world, color, shape);
}
float3 ember_render_axes(float3 v) {
return float3(v.x, v.z, -v.y);
}
[shader("vertex")]
SparkVertex ember_vertex(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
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
let behind = textureLoad(flame_radial_depth, int2(in_vertex.position.xy), 0).r;
    let gap = behind - distance(in_vertex.world, flame.eye_time.xyz);
    if ((gap < 0.0)) { discard; }
    let shaded = shade_spark(in_vertex, front);
    
    let fade = djk_select(1.0, clamp(gap / max(in_vertex.shape.z, 1e-4), 0.0, 1.0), in_vertex.shape.z > 0.0);
    return float4(shaded.rgb, shaded.a * fade);
}
float2 haze_screen_uv(float4 clip) {
let ndc = clip.xy / max(clip.w, 1e-3);
    return float2(0.5 * ndc.x, -0.5 * ndc.y);
}
[shader("vertex")]
HazeVertex haze_vertex(uint vertex : SV_VulkanVertexID) {
float2 quad_items[6] = {float2(0.0, 0.0), float2(0.0, 1.0), float2(1.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0), float2(1.0, 1.0)};
    let quad = quad_items[vertex];
    
    let plane = float2(quad.x, lerp(-HAZE_RISE, 1.0, quad.y));
    let field_uv = float2(0.5) + (plane - float2(0.5)) * flame.crop.xy;
    let base = flame_plane_vertex(plane, field_uv);
    let here = haze_screen_uv(base.position);
    let right = haze_screen_uv(mul(float4(base.world + flame.right_extent.xyz, 1.0), flame.view_proj)) - here;
    let up = haze_screen_uv(mul(float4(base.world + flame.up_extent.xyz, 1.0), flame.view_proj)) - here;
    return djk_make_HazeVertex(base.position, field_uv, base.world, quad, float4(right, up));
}
float haze_density(float2 uv) {
return textureSampleLevel(flame_velocity_density, flame_clamp, uv, 0.0).b;
}
[shader("fragment")]
float4 haze_gather(HazeVertex in_vertex) : SV_Target0 {
let pixel = int2(in_vertex.position.xy);
    let eye_distance = length(in_vertex.world - flame.eye_time.xyz);
    
    if ((textureLoad(flame_radial_depth, pixel, 0).r < eye_distance)) { discard; }
    let vd = textureSampleLevel(flame_velocity_density, flame_clamp, in_vertex.uv, 0.0);
    
    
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
    let curl = textureSampleLevel(haze_curl, haze_repeat, p, 0.0).xy * haze.params.z;
    
    let flow = clamp(vd.rg, float2(-2.0), float2(2.0)) * 0.25;
    let wobble = clamp(curl + flow, float2(-2.0), float2(2.0));
    let amplitude = haze.params.y * 0.05 * min(width, flame.up_extent.w) * mask;
    let offset = clamp(
        (in_vertex.axes.xy * wobble.x - in_vertex.axes.zw * wobble.y) * amplitude,
        float2(-0.03), float2(0.03)
    );
    let uv = in_vertex.position.xy * haze.inv_size.xy;
    
    let size = int2(textureDimensions(flame_radial_depth));
    let moved = clamp(pixel + int2(offset / haze.inv_size.xy), int2(0), size - int2(1));
    let valid = textureLoad(flame_radial_depth, moved, 0).r >= eye_distance;
    let color = textureSampleLevel(haze_source, haze_clamp, uv + djk_select(float2(0.0), offset, valid), 0.0).rgb;
    return float4(color, mask);
}
[shader("fragment")]
float4 haze_apply(HazeVertex in_vertex) : SV_Target0 {
let gathered = textureSampleLevel(haze_source, haze_clamp, in_vertex.position.xy * haze.inv_size.zw, 0.0);
    if ((gathered.a < 0.004)) { discard; }
    return gathered;
}
