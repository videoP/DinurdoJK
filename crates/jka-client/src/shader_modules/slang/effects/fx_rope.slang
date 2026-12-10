// WP06: port of fx_rope.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with fx_rope.wgsl, the other-backend path.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};
struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
};
#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG 0
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG != 0;
#ifndef DJK_FORCE_FOG_BLACK
#define DJK_FORCE_FOG_BLACK 0
#endif
static const bool FORCE_FOG_BLACK = DJK_FORCE_FOG_BLACK != 0;
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);

struct InstanceIn {
    [[vk::location(0)]] float4 origin : TEXCOORD0;
    [[vk::location(1)]] float4 left : TEXCOORD1;
    [[vk::location(2)]] float4 up : TEXCOORD2;
    [[vk::location(3)]] float4 color : TEXCOORD3;
};
struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
    [[vk::location(3)]] float layer : TEXCOORD3;
};

static const float PI = 3.141592653589793;
static const float TAU = 6.283185307179586;
static const float SEGMENTS = 24.0;

float3 rope_point(InstanceIn input, float t) {
    let a = input.origin.xyz;
    let b = input.left.xyz;
    if (t <= 0.0) { return a; }
    if (t >= 1.0) { return b; }
    let ray = b - a;
    let size = max(length(ray), 0.001);
    let direction = ray / size;

    let reference = ((abs(direction.y) > 0.94) ? (float3(0.0, 0.0, -1.0)) : (float3(0.0, 1.0, 0.0)));
    let side = normalize(cross(direction, reference));
    let normal = cross(direction, side);
    let spring = input.up.xyz - direction * dot(input.up.xyz, direction);
    let flight = clamp(input.up.w / 650.0, 0.0, 1.0);
    let wave = (0.12 + 2.8 * flight) * clamp(size / 240.0, 0.0, 1.0);
    let droop = min(size * (0.008 + 0.007 * flight), 12.0);
    let packet = TAU * (2.25 * t) - input.left.w;
    let transverse = side * (wave * sin(packet)) +
        normal * (0.55 * wave * sin(packet * 0.76 + 0.75));
    return a + ray * t + (spring * 0.85 + transverse) * sin(PI * t) -
        float3(0.0, 4.0 * droop * t * (1.0 - t), 0.0);
}

[shader("vertex")]
VertexOut vs_main(InstanceIn input, uint vertex_index : SV_VulkanVertexID) {

    float2 corners[6] = {
        float2(1.0, 1.0), float2(-1.0, 1.0),
        float2(1.0, -1.0), float2(1.0, -1.0),
        float2(-1.0, 1.0), float2(-1.0, -1.0)};
    let corner = corners[vertex_index % 6u];
    let segment = vertex_index / 6u;
    let node = segment + ((corner.y > 0.0) ? (0u) : (1u));
    let t = float(node) / SEGMENTS;
    let center = rope_point(input, t);
    let earlier = rope_point(input, max(0.0, t - 1.0 / SEGMENTS));
    let later = rope_point(input, min(1.0, t + 1.0 / SEGMENTS));
    let tangent = normalize(later - earlier);
    let to_view = camera.camera_pos_time.xyz - center;
    var across = cross(tangent, to_view);
    if (dot(across, across) < 0.0001) {
        let reference = ((abs(tangent.y) > 0.94) ? (float3(0.0, 0.0, -1.0)) : (float3(0.0, 1.0, 0.0)));
        across = cross(tangent, reference);
    }
    across = normalize(across);
    let width = ((input.origin.w < 2.5) ? (2.05) : (0.95));
    let world = center + across * corner.x * width;
    VertexOut djk_out;
    djk_out.clip_position = mul(camera.view_proj, float4(world, 1.0));
    djk_out.uv = float2(((corner.x > 0.0) ? (0.0) : (1.0)), t);
    djk_out.color = input.color;
    djk_out.world_position = world;
    djk_out.layer = input.origin.w;
    return djk_out;
}

float3 rope_fog(float3 rgb, float3 djk_point, bool fog_black) {
    if (!ENABLE_LEGACY_FOG) { return rgb; }
    let mode = entity_lighting.legacy_fog_params.x;
    if (mode < 0.5) { return rgb; }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        let distance = max(dot(djk_point - camera.camera_pos_time.xyz,
            normalize(camera.camera_forward.xyz)), 0.0);
        let scaled = distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(djk_point, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    let fog_color = ((fog_black || FORCE_FOG_BLACK) ? (float3(0.0)) : (entity_lighting.legacy_fog_color_depth.rgb));
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}

float4 rope_color(VertexOut input, bool fog_black) {
    let tex = base_texture.Sample(base_sampler, input.uv);
    let radial = abs(input.uv.x * 2.0 - 1.0);
    let halo = input.layer < 2.5;

    let feather = ((halo) ? (exp(-radial * radial * 3.4) * (1.0 - smoothstep(0.94, 1.0, radial))) : (1.0 - smoothstep(0.76, 1.0, radial)));
    let rgb = rope_fog(tex.rgb * input.color.rgb, input.world_position, fog_black);
    return float4(rgb, tex.a * input.color.a * feather);
}

[shader("fragment")]
float4 fs_unlit(VertexOut input) : SV_Target0 {
    return rope_color(input, false);
}
[shader("fragment")]
float4 fs_unlit_zero_alpha(VertexOut input) : SV_Target0 {
    let color = rope_color(input, false);
    if (color.a <= 0.0) { discard; }
    return color;
}
[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    return rope_color(input, true);
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}
