// cg_speedTrail 2 smear and the r_motionBlur object prepass. Separate from
// ghoul2_skin.slang so neither changes the shader cache of ordinary players.
#define DJK_MODEL_SKINNED 1
#define DJK_MODEL_ENCODED 0
#define DJK_MODEL_GLASS 0
#include "djk_shared/model_surface_family.slang"

// params.z: bones of the past pose, already moved into this pose's model space.
// axis1.w: 1 for alpha-tested surfaces. color.a: strength.
static const float SMEAR_MAX_LENGTH = 64.0;

struct SmearVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(4)]] nointerpolation uint draw_index : TEXCOORD4;
    // xyz: bind pose, w: 0 on the body to 1 at the end of the tail.
    [[vk::location(5)]] float4 strand : TEXCOORD5;
    [[vk::location(6)]] float opacity : TEXCOORD6;
};

float smear_hash(float3 cell) {
    var p = frac(cell * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return frac((p.x + p.y) * p.z);
}

float smear_noise(float3 position) {
    let cell = floor(position);
    let f = position - cell;
    let u = f * f * (3.0 - 2.0 * f);
    let low = lerp(
        lerp(smear_hash(cell), smear_hash(cell + float3(1.0, 0.0, 0.0)), u.x),
        lerp(smear_hash(cell + float3(0.0, 1.0, 0.0)), smear_hash(cell + float3(1.0, 1.0, 0.0)), u.x), u.y);
    let high = lerp(
        lerp(smear_hash(cell + float3(0.0, 0.0, 1.0)), smear_hash(cell + float3(1.0, 0.0, 1.0)), u.x),
        lerp(smear_hash(cell + float3(0.0, 1.0, 1.0)), smear_hash(cell + float3(1.0, 1.0, 1.0)), u.x), u.y);
    return lerp(low, high, u.z);
}

[shader("vertex")]
SmearVertexOut vs_speed_smear(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    let draw = skin_draws[draw_index];
    let body = vs_main(input, draw_index);
    let now = skin_position(input.position, input.bone_indices, input.weights, input.weight_count, draw.params.x);
    let past = skin_position(input.position, input.bone_indices, input.weights, input.weight_count, draw.params.z);
    let travel = jka_to_render(model_to_world(draw, past) - model_to_world(draw, now));
    let travelled = length(travel);
    let back = travel / max(travelled, 0.0001);

    // Surfaces facing the movement stay on the body; those facing away trail.
    let tail = smoothstep(-0.25, 0.9, dot(body.normal, back));
    let reach = lerp(0.55, 1.0, smear_noise(input.position * 0.45));
    let drag = min(travelled, SMEAR_MAX_LENGTH) * tail * tail * reach;
    let world_position = body.world_position + back * drag;

    SmearVertexOut output;
    output.clip_position = mul(camera.view_proj, float4(world_position, 1.0));
    output.uv = body.uv;
    output.normal = body.normal;
    output.color = body.color;
    output.world_position = world_position;
    output.draw_index = draw_index;
    output.strand = float4(input.position, tail);
    // A slow or standing player has nothing to smear.
    output.opacity = draw.color.a * smoothstep(4.0, 20.0, travelled);
    return output;
}

[shader("fragment")]
float4 fs_speed_smear(SmearVertexOut input) : SV_Target0 {
    var tex = base_texture.Sample(base_sampler, input.uv);
    if (skin_draws[input.draw_index].axis1.w > 0.5 && tex.a < 0.5) { discard; }
    tex.a = 1.0;
    let tail = saturate(input.strand.w);
    // The mesh is stretched along the movement, so bind-pose noise turns into
    // streaks that thin out toward the end.
    let strand = smear_noise(input.strand.xyz * 1.7);
    let streak = smoothstep(tail * 0.85 - 0.2, tail * 0.85 + 0.2, strand);
    let alpha = input.opacity * streak * smoothstep(0.0, 0.12, tail) * (1.0 - tail) * 0.9;
    if (alpha < 0.004) { discard; }

    VertexOut surface;
    surface.clip_position = input.clip_position;
    surface.uv = input.uv;
    surface.normal = normalize(input.normal);
    surface.color = float4(input.color.rgb, 1.0);
    surface.world_position = input.world_position;
    surface.draw_index = input.draw_index;
    surface.predator_local = float3(0.0);
    surface.predator_grid = float2(60.0, 65.0);
    let lit = model_surface_color(surface, tex);
    return float4(lit.rgb, alpha);
}

// Reflection-policy red value of skinned pixels whose motion vector is their
// own. post_ui/motion_blur.slang tests it; SSR only reads red >= 0.5.
static const float OBJECT_MOTION_POLICY = 16.0 / 255.0;

[shader("fragment")]
PrepassOut fs_prepass_object_blur(PrepassMotionVertexOut input) {
    var result_ = fs_prepass_motion(input);
    result_.reflection_policy.r = OBJECT_MOTION_POLICY;
    return result_;
}

[shader("fragment")]
PrepassOut fs_prepass_object_blur_mask(PrepassMotionVertexOut input) {
    var result_ = fs_prepass_mask_motion(input);
    result_.reflection_policy.r = OBJECT_MOTION_POLICY;
    return result_;
}
