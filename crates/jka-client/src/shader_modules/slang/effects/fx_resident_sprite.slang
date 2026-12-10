// WP06: port of fx_resident_sprite.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with fx_resident_sprite.wgsl, the other-backend path.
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
struct ResidentSpark {
    float4 origin_birth;
    float4 velocity_death;
    float4 acceleration_rotation;
    float4 rotation_alpha;
    float4 size_rgb_parm;
    float4 rgb_start_flags;
    float4 rgb_end_class;
};
struct FxClock {
    float now_ms;
    uint show_saber_impact;
    uint2 unused;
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

[[vk::binding(0, 2)]] StructuredBuffer<ResidentSpark> residents : register(t0, space2);
[[vk::binding(1, 2)]] StructuredBuffer<uint> draw_slot_indices : register(t1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<FxClock> fx_clock : register(b2, space2);

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
    [[vk::location(3)]] nointerpolation uint alive : TEXCOORD3;
};

float percent(uint flags, float parm, float birth, float death, float now) {
    let duration = max(death - birth, 1.0);
    var djk_linear = 1.0;
    if ((flags & 1u) != 0u) { djk_linear = 1.0 - (now - birth) / duration; }
    var other = 1.0;
    let curve = flags & 12u;
    if (curve == 4u && now > parm) {
        other = 1.0 - (now - parm) / max(death - parm, 0.001);
    } else if (curve == 12u) {
        if (now < parm) { other = (parm - now) / max(parm - birth, 0.001); }
        else { other = 0.0; }
    } else if (curve != 4u) {
        return djk_linear;
    }
    if ((flags & 1u) != 0u) { return (djk_linear + other) * 0.5; }
    return other;
}

[shader("vertex")]
VertexOut vs_main(uint vi : SV_VulkanVertexID, uint ii : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2( 1.0,  1.0), float2(-1.0,  1.0),
        float2( 1.0, -1.0), float2( 1.0, -1.0),
        float2(-1.0,  1.0), float2(-1.0, -1.0)};
    float2 uvs[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0),
        float2(0.0, 1.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0)};

    let stage_slot = draw_slot_indices[ii];
    let p = residents[stage_slot & 0x3fffffffu];
    let identity_light = (((stage_slot & 0x80000000u) != 0u) ? (0.21404114) : ((((stage_slot & 0x40000000u) != 0u) ? (0.5) : (1.0))));
    let birth = p.origin_birth.w;
    let death = p.velocity_death.w;
    let alive = fx_clock.now_ms >= birth && fx_clock.now_ms <= death &&
        !(p.rgb_end_class.w > 0.5 && fx_clock.show_saber_impact == 0u);
    let dt = max(fx_clock.now_ms - birth, 0.0) * 0.001;

    let center = p.origin_birth.xyz + p.velocity_death.xyz * dt +
        0.5 * p.acceleration_rotation.xyz * dt * dt;
    let flags = asuint(p.rgb_start_flags.w);
    let birth_now = clamp(fx_clock.now_ms, birth, death);
    let size_pct = percent((flags >> 8u) & 15u, p.size_rgb_parm.z, birth, death, birth_now);
    let radius = lerp(p.size_rgb_parm.y, p.size_rgb_parm.x, size_pct);
    let alpha_pct = percent(flags & 15u, p.rotation_alpha.w, birth, death, birth_now);
    let alpha = clamp(lerp(p.rotation_alpha.z, p.rotation_alpha.y, alpha_pct), 0.0, 1.0);
    let rgb_pct = percent((flags >> 4u) & 15u, p.size_rgb_parm.w, birth, death, birth_now);
    let rgb = lerp(p.rgb_end_class.xyz, p.rgb_start_flags.xyz, rgb_pct);

    let angle = radians(p.acceleration_rotation.w +
        p.rotation_alpha.x * (10.0 / 0.7) * (1.0 - exp(-0.7 * dt)));
    let s = sin(angle);
    let c = cos(angle);
    let forward = normalize(camera.camera_forward.xyz);

    let left_axis = normalize(cross(float3(0.0, 1.0, 0.0), forward));
    let up_axis = normalize(cross(forward, left_axis));
    let left = radius * (left_axis * c - up_axis * s);
    let up = radius * (up_axis * c + left_axis * s);
    let world = center + left * corners[vi].x + up * corners[vi].y;
    VertexOut output;
    output.clip_position = mul(camera.view_proj, float4(world, 1.0));
    output.uv = uvs[vi];

    let rgba_rgb = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0);
    let quant_alpha = floor(alpha * 255.0);
    let use_alpha = (flags & 0x08000000u) != 0u;
    let color_rgb = ((use_alpha) ? (rgba_rgb) : (floor(rgba_rgb * quant_alpha / 256.0))) / 255.0;
    output.color = float4(color_rgb * identity_light, ((use_alpha) ? (quant_alpha / 255.0) : (0.0)));
    output.world_position = world;
    output.alive = ((alive) ? (1u) : (0u));
    return output;
}

float3 apply_self_legacy_fog(float3 rgb, float3 world_position, bool fog_to_black) {
    if (!ENABLE_LEGACY_FOG) { return rgb; }
    let mode = entity_lighting.legacy_fog_params.x;
    if (mode < 0.5) { return rgb; }
    let authored_depth = max(entity_lighting.legacy_fog_color_depth.a, 0.001);
    let scale = entity_lighting.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        let forward_distance = max(dot(world_position - camera.camera_pos_time.xyz,
            normalize(camera.camera_forward.xyz)), 0.0);
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    let fog_color = ((fog_to_black) ? (float3(0.0)) : (entity_lighting.legacy_fog_color_depth.rgb));
    return lerp(rgb, fog_color, clamp(amount, 0.0, 1.0));
}

float4 fogged(float4 color, float3 world_position, bool fog_to_black) {
    return float4(apply_self_legacy_fog(color.rgb, world_position, fog_to_black || FORCE_FOG_BLACK), color.a);
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    if (input.alive == 0u) { discard; }
    return fogged(base_texture.Sample(base_sampler, input.uv) * input.color, input.world_position, false);
}
[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
    if (input.alive == 0u) { discard; }
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (tex.a < 0.5) { discard; }
    return fogged(tex * input.color, input.world_position, false);
}
[shader("fragment")]
float4 fs_unlit(VertexOut input) : SV_Target0 {
    if (input.alive == 0u) { discard; }
    return fogged(base_texture.Sample(base_sampler, input.uv) * input.color, input.world_position, false);
}
[shader("fragment")]
float4 fs_unlit_zero_alpha(VertexOut input) : SV_Target0 {
    if (input.alive == 0u) { discard; }
    let color = base_texture.Sample(base_sampler, input.uv) * input.color;
    if (color.a <= 0.0) { discard; }
    return fogged(color, input.world_position, false);
}
[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    if (input.alive == 0u) { discard; }
    return fogged(base_texture.Sample(base_sampler, input.uv) * input.color, input.world_position, true);
}
