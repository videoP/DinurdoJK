// Modern Force Protect (cg_forceProtectStyle 1 and 2): an energy shell over the body.
// 1 Web: a running net of light, after the caustics of gfx/misc/forceprotect.
// 2 Plasma: frayed strands and haze, with the sheen of its environment stage.
// Style 3 works on the finished picture instead: model_dune_shield.slang.
// Absorb uses w > 1, Spectral Grip uses -1 < w < 0 and Bloodlust uses w <= -1.
#include "force_absorb.slang"
#include "force_rage.slang"
//
// The draw colour carries the state (player_presenter/force_protect.rs):
// x: height of the player's origin, w: 1, falling to 0 as the shell dissolves,
// y: how far the shell is raised plus 2 * (seed + 32 * alpha-tested + 64 * style
// + 256 * height of the last hit), z: seconds since that hit (at most 60) plus
// 64 * (how far the power has failed + 32 * surge), both 0 to 31.
struct ProtectVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float3 world_position : TEXCOORD2;
    // Where the energy pattern is sampled, in model units.
    [[vk::location(3)]] float3 domain : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 shell : TEXCOORD4;
};

static const float3 PROTECT_GREEN = float3(0.015, 0.60, 0.035);
static const float3 PROTECT_TEAL = float3(0.0, 0.48, 0.14);
static const float3 PROTECT_HOT = float3(0.34, 1.0, 0.20);
static const float3 PLASMA_GREEN = float3(0.035, 0.42, 0.05);
static const float3 PLASMA_TEAL = float3(0.01, 0.30, 0.09);
static const float3 PLASMA_HOT = float3(0.42, 1.0, 0.46);

struct ProtectState {
    float raised;
    float seed;
    bool cutout;
    uint style;
    // Of the last absorbed hit, from the player's origin.
    float hit_height;
    float since_hit;
    // 1 as the power runs out or the player is badly hurt.
    float failing;
    // 1 as the player uses the Force or lands hard, falling to 0.
    float surge;
};

ProtectState protect_state(float4 shell) {
    let packed_ = uint(shell.y * 0.5);
    ProtectState state;
    state.raised = shell.y - 2.0 * float(packed_);
    state.seed = float(packed_ & 31u);
    state.cutout = ((packed_ >> 5u) & 1u) != 0u;
    state.style = (packed_ >> 6u) & 3u;
    state.hit_height = 1.25 * float(packed_ >> 8u) - 32.0;
    let mood = uint(shell.z / 64.0);
    state.since_hit = shell.z - 64.0 * float(mood);
    state.failing = float(mood & 31u) / 31.0;
    state.surge = float(mood >> 5u) / 31.0;
    return state;
}

float protect_time() { return fmod(camera.camera_pos_time.w, 1000.0); }

float protect_gyroid(float3 p) { return dot(sin(p), cos(p.yzx)); }

// The same drifting patches fill in on activation and burn away on release.
float protect_patch(float3 domain, float drift) {
    return saturate(0.5 + 0.33 * protect_gyroid(0.18 * (domain - float3(0.0, 0.0, 5.0 * drift))));
}

float protect_coverage(float patch_, float progress) {
    return 1.0 - smoothstep(1.1 * progress - 0.1, 1.1 * progress, patch_);
}

// Lifts a body vertex to a shell that breathes and kicks when hit.
ProtectVertexOut protect_vertex(float3 body, float3 normal, float2 uv, float3 domain, float4 shell) {
    if (shell.w < 0.0) {
        let spectral = shell.w > -1.0;
        let scale = spectral ? (-1.0 / shell.w - 1.0) : rage_state(shell.w).scale;
        ProtectVertexOut veins;
        veins.world_position = body + normal * (0.12 * scale);
        veins.clip_position = mul(camera.view_proj, float4(veins.world_position, 1.0));
        veins.uv = uv;
        veins.normal = normal;
        veins.domain = spectral ? (body - shell.xyz) / max(0.01, scale) : domain;
        veins.shell = shell;
        return veins;
    }
    if (shell.w > 1.0) {
        let pulse = absorb_state(shell.w);
        // The held shield lies closer, so a hit's shell stays outside it.
        let lift = pulse.scale * (pulse.age >= ABSORB_HELD ? 0.18
            : pulse.spent ? 0.30 + 0.9 * (1.0 - pulse.age) : 0.22 + 3.8 * exp(-8.0 * pulse.age));
        ProtectVertexOut absorbed;
        absorbed.world_position = body + normal * lift;
        absorbed.clip_position = mul(camera.view_proj, float4(absorbed.world_position, 1.0));
        absorbed.uv = uv;
        absorbed.normal = normal;
        absorbed.domain = (body - shell.xyz) / pulse.scale;
        absorbed.shell = shell;
        return absorbed;
    }
    let state = protect_state(shell);
    let flash = exp(-6.0 * state.since_hit);
    let t = protect_time();
    let breath = sin(6.28318530718 * t + 0.12 * body.y + state.seed);
    var crest = 0.0;
    if (state.raised < 1.0) {
        let shown = protect_coverage(protect_patch(domain, t + 17.0 * state.seed), state.raised);
        crest = 4.0 * shown * (1.0 - shown);
    }
    ProtectVertexOut output;
    output.world_position = body + normal * (0.8 + 0.3 * breath + 1.3 * flash + 0.8 * crest);
    output.clip_position = mul(camera.view_proj, float4(output.world_position, 1.0));
    output.uv = uv;
    output.normal = normal;
    output.domain = domain;
    output.shell = shell;
    return output;
}

#if DJK_MODEL_SKINNED
[shader("vertex")]
ProtectVertexOut vs_force_protect(VertexIn input, uint draw_index : SV_VulkanInstanceID) {
    let draw = skin_draws[draw_index];
    let body = vs_main(input, draw_index);
    // The bind pose, so that the pattern moves with the limbs.
    return protect_vertex(body.world_position, body.normal,
        input.uv * draw.uv_xform.xy + draw.uv_xform.zw, input.position, draw.color);
}
#else
[shader("vertex")]
ProtectVertexOut vs_force_protect(VertexIn input) {
    // No bind pose here. Texture space also moves with the cloth.
    return protect_vertex(input.position, normalize(input.normal), input.uv,
        48.0 * float3(input.uv, input.uv.x + input.uv.y), input.color);
}
#endif

float3 protect_turn(float3 p) {
    return float3(0.80 * p.y + 0.60 * p.z, -0.80 * p.x + 0.36 * p.y - 0.48 * p.z,
        -0.60 * p.x - 0.48 * p.y + 0.64 * p.z);
}

// Where a drifting gyroid cuts the body it leaves a closed, seamless web of lines.
// Lines thinner than a pixel get dimmer instead of flickering.
float protect_web(float3 p, float width, float footprint) {
    let field = protect_gyroid(p);
    let drawn = max(width, footprint);
    let gap = field / drawn;
    return (exp(-gap * gap) + 0.10 * exp(-2.6 * abs(field))) * (width / drawn);
}

// x: strands of every width that split, fray and vanish. y: the haze around them.
// An octave too fine for the pixel fades away instead of flickering.
float2 protect_wisps(float3 start, float drift, float footprint) {
    var p = start;
    var strands = 0.0;
    var haze = 0.0;
    var weight = 0.30;
    var carried = 1.0;
    var pixel = footprint;
    for (int octave = 0; octave < 5; octave += 1) {
        let field = protect_gyroid(p + (drift * (1.0 + 0.35 * float(octave))) * float3(0.31, -0.23, 0.40));
        let visible = weight * saturate(1.5 - 1.2 * pixel);
        let sharp = exp(-2.6 * abs(field));
        strands += visible * sharp * carried;
        haze += visible * (1.0 - saturate(0.8 * abs(field)));
        // Fine strands live on the large ones, not between them.
        carried = saturate(0.3 + 1.1 * sharp);
        let turned = protect_turn(p);
        p = 1.83 * turned + 0.6 * sin(1.7 * field + 2.3 * turned);
        pixel *= 1.83;
        weight *= 0.95;
    }
    return float2(strands, haze);
}

// Light of a style before the shared power-on, hit and burn effects. a: cover.
float4 protect_web_light(float3 domain, float footprint, float facing, float drift, float breath, float flash, float wave) {
    var p = 0.30 * (domain - float3(0.0, 0.0, 5.0 * drift));
    p += 0.70 * sin(0.9 * p.zxy + drift * float3(0.9, -0.7, 0.6));
    p += 0.35 * sin(1.9 * p.yzx + drift * float3(-1.1, 1.3, 0.8));
    let cloud = saturate(0.5 + 0.4 * protect_gyroid(0.45 * p + 0.3 * drift));
    let wide = protect_web(p, 0.13, 0.5 * footprint);
    let fine = protect_web(2.3 * p + float3(0.0, 0.0, 0.8 * drift), 0.16, 1.15 * footprint);
    let web = wide * (0.30 + 0.70 * cloud) + 0.35 * fine * cloud;
    let grazing = 1.0 - facing;
    let fresnel = grazing * grazing * grazing * smoothstep(0.0, 0.25, facing);
    let tint = lerp(PROTECT_GREEN, PROTECT_TEAL, saturate(0.65 * cloud + 0.5 * grazing - 0.25));
    var light = tint * (0.025 + 0.09 * cloud * cloud + 0.95 * web + 1.45 * fresnel);
    light += PROTECT_HOT * (0.45 * wide * fine + 0.35 * fresnel * web);
    // A hit lights up the lines and the rim, not the surface between them.
    light *= breath * (1.0 + 1.8 * flash);
    light += PROTECT_HOT * (wave * (0.12 + 0.9 * web + 0.6 * fresnel)) + tint * (0.08 * flash);
    return float4(light, 0.05 + 0.25 * web + 0.40 * fresnel);
}

float4 protect_plasma_light(float3 domain, float footprint, float3 normal, float3 view, float drift, float breath, float flash, float wave) {
    var p = 0.21 * (domain - float3(0.0, 0.0, 5.0 * drift));
    p += 0.80 * sin(0.7 * p.zxy + drift * float3(0.5, -0.4, 0.3));
    p += 0.22 * sin(3.1 * p.yzx + drift * float3(1.1, 0.8, -0.9));
    p += 0.10 * sin(6.7 * p.zxy - drift * float3(1.3, 1.7, 0.9));
    let cloud = smoothstep(-0.7, 1.1, protect_gyroid(0.55 * p.yzx + 0.25 * drift));
    let wisps = protect_wisps(p, drift, 0.3 * footprint);
    // Dense in some places, all but gone in others.
    let web = 1.5 * wisps.x * wisps.x * (0.2 + 1.6 * cloud);
    let facing = saturate(dot(normal, view));
    let grazing = 1.0 - facing;
    let fresnel = 1.2 * grazing * grazing * grazing * smoothstep(0.0, 0.35, facing) * (0.30 + 0.9 * cloud + 0.8 * wisps.x);
    // Light that slides over the body as it or the camera turns, rippled by the energy.
    let bent = reflect(-view, normalize(normal + 0.35 * (wisps.x - 0.4) * float3(0.6, 1.0, -0.6)));
    let glint = saturate(0.5 + 0.5 * protect_gyroid(1.9 * bent + 0.45 * drift * float3(0.6, 1.0, 0.8)));
    let sheen = glint * glint * glint * glint;
    let tint = lerp(PLASMA_GREEN, PLASMA_TEAL, saturate(0.65 * cloud + 0.5 * grazing - 0.25));
    var light = tint * (0.01 + 0.20 * wisps.y * wisps.y * cloud + 0.8 * web + fresnel + 0.35 * sheen * (0.4 + wisps.y));
    light += PLASMA_HOT * (0.22 * min(web * web, 3.0) + 0.2 * sheen * web);
    light *= breath * (1.0 + 1.8 * flash);
    light += PLASMA_HOT * (wave * (0.06 + 0.9 * web + 0.5 * fresnel)) + tint * (0.10 * flash);
    return float4(light, 0.04 + 0.20 * web + 0.25 * fresnel + 0.10 * sheen);
}

// Spectral Grip. The projected palm is the origin. Moving crests converge
// on it from the fingertips and the forearm dissolves before the elbow.
float4 grip_light(float3 p, float facing, float footprint) {
    let t = protect_time();
    let radius = length(p);
    let rim = pow(1.0 - saturate(facing), 2.5);
    let flow = protect_gyroid(0.65 * p + float3(t, -t, 0.0));
    let phase = 2.25 * radius + 12.56637 * t + 1.3 * flow;
    let crest = pow(saturate(0.5 + 0.5 * cos(phase)), 6.0)
        * (1.0 - smoothstep(0.3, 1.7, footprint));
    let palm = exp(-0.085 * radius * radius) * (0.8 + 0.2 * sin(12.56637 * t));
    let fade = 1.0 - smoothstep(7.0, 18.0, radius + 1.35 * flow);
    var light = float3(0.50, 0.005, 0.025) * (0.28 + 0.75 * crest + palm);
    light += float3(1.0, 0.085, 0.055) * rim * (0.85 + 0.45 * crest);
    if (FORCE_FOG_BLACK) { light *= 0.55 * smoothstep(0.22, 1.0, light.r); }
    return float4(light, 0.16 + 0.42 * rim + 0.12 * crest) * fade;
}

[shader("fragment")]
float4 fs_force_protect(ProtectVertexOut input) : SV_Target0 {
    let body = base_texture.Sample(base_sampler, input.uv);
    // Derivatives before any branch.
    let footprint = length(fwidth(input.domain));
    let shell = input.shell;
    let normal = normalize(input.normal);
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
    if (shell.w < 0.0) {
        if (shell.w > -1.0) {
            let light = grip_light(input.domain, dot(normal, view), footprint);
            return light * fogged(float4(1.0), input.world_position, true).r;
        }
        let rage = rage_state(shell.w);
        if (rage.cutout && body.a < 0.5) { discard; }
        let radius = length(input.world_position - shell.xyz) / rage.scale;
        let light = rage_light(input.domain, footprint, radius, saturate(dot(normal, view)), rage.age, rage.failing, rage.flare);
        return light * fogged(float4(1.0), input.world_position, true).r;
    }
    if (shell.w > 1.0) {
        let pulse = absorb_state(shell.w);
        if (pulse.cutout && body.a < 0.5) { discard; }
        if (pulse.spent) {
            let spent = absorb_spent_light(input.domain, normal, view, 0.5 * footprint, pulse);
            return spent * fogged(float4(1.0), input.world_position, true).r;
        }
        let light = pulse.age >= ABSORB_HELD
            ? absorb_held_light(input.domain, normal, view, 0.5 * footprint, pulse.style,
                saturate((pulse.age - 1.01) / 0.97))
            : absorb_light(input.domain, normal, view, 0.5 * footprint, pulse);
        return light * fogged(float4(1.0), input.world_position, true).r;
    }
    let state = protect_state(shell);
    let t = protect_time();
    let drift = t + 17.0 * state.seed;
    let height = input.world_position.y;
    let patch_ = protect_patch(input.domain, drift);
    let shown = protect_coverage(patch_, state.raised);
    let crest = 4.0 * shown * (1.0 - shown);
    // A failing shell opens the holes it will burn away from, and they flutter.
    let flutter = 0.5 + 0.5 * sin(31.0 * t + 6.0 * patch_ + 2.0 * sin(17.0 * t + state.seed));
    let kept = protect_coverage(patch_, shell.w * (1.0 - state.failing * (0.30 + 0.38 * flutter)));
    let burn = 4.0 * kept * (1.0 - kept);
    let mask = shown * kept;
    if ((state.cutout && body.a < 0.5) || mask < 0.004) { discard; }

    // Absorbed hit: a flash, and a wave that runs up and down from where it struck.
    let flash = exp(-6.0 * state.since_hit);
    let wave_gap = (abs(height - shell.x - state.hit_height) - 150.0 * state.since_hit) / 3.5;
    var wave = exp(-wave_gap * wave_gap - 4.0 * state.since_hit);
    // Using the Force draws a band of light up from the ground.
    let draw_gap = (height - shell.x + 24.0 - 76.0 * (1.0 - state.surge)) / 6.0;
    wave += 1.6 * state.surge * exp(-draw_gap * draw_gap);
    let breath = 1.0 + 0.8 * state.surge + 0.12 * sin(6.28318530718 * t - 0.10 * height + state.seed);

    float4 result_;
    if (state.style == 2u) {
        result_ = protect_plasma_light(input.domain, footprint, normal, view, drift, breath, flash, wave);
    } else {
        result_ = protect_web_light(input.domain, footprint, saturate(dot(normal, view)), drift, breath, flash, wave);
    }
    var light = result_.rgb + PROTECT_HOT * (0.45 * (crest + burn));
    // The bloom source takes the bright parts only, or the whole body would haze over.
    if (FORCE_FOG_BLACK) { light *= 0.5 * smoothstep(0.12, 0.8, light.g); }

    // Premultiplied. Fog has already coloured what is behind, so the shell only
    // has to fade out in it.
    let solid = saturate(result_.a + 0.4 * crest);
    let clear = fogged(float4(1.0), input.world_position, true).r;
    return float4(light, solid) * (mask * clear);
}
