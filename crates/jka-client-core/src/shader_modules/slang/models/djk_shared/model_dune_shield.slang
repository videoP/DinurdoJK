// cg_forceProtectStyle 3: a shield like the ones in the Dune films, in green.
// It draws nothing of its own. A shell a little larger than the body reads the
// finished picture behind it and blurs, shifts and grades the player's own image:
// barely at rest, strongly around the points that were just struck.
//
// Where the state comes from (player_presenter/force_protect.rs), all in render axes:
// skinned: color.rgb last hit, uv_xform.xyz ghost offset, uv_xform.w its timing,
//   uv_cross the hit before. Other surfaces: color.rgb last hit, uv.x its timing,
//   uv.y ghost strength. color.a: -12 - strength.
// Timing: whole milliseconds since the hit, plus 0.98 * power.
static const float DUNE_GHOST = 4.0;
static const float3 DUNE_LUMA = float3(0.2126, 0.7152, 0.0722);
static const float3 DUNE_DEEP = float3(0.02, 0.80, 0.34);
static const float3 DUNE_PALE = float3(0.72, 1.0, 0.82);

float dune_wave(float3 p) { return dot(sin(p), cos(p.yzx)); }

// A world vector as a step in the scene picture, at view depth `w`.
float2 dune_step(float3 v, float w) {
    return float2(dot(float3(camera.view_proj[0][0], camera.view_proj[0][1], camera.view_proj[0][2]), v),
        -dot(float3(camera.view_proj[1][0], camera.view_proj[1][1], camera.view_proj[1][2]), v)) * (0.5 / w);
}

float3 dune_scene(float2 uv) { return glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv), 0.0).rgb; }

float dune_depth(float2 uv) {
    let dims = int2(djk_dims_glass_scene());
    return glass_depth.Load(int3(clamp(int2(uv * float2(dims)), int2(0), dims - 1), 0)).r;
}

// 1 where the picture shows the body, 0 where it shows the world behind or before it.
float dune_body_at_depth(float there, float depth) {
    return smoothstep(depth - 12.0, depth - 7.0, there) * (1.0 - smoothstep(depth + 13.0, depth + 20.0, there));
}

float dune_body(float2 uv, float depth) { return dune_body_at_depth(dune_depth(uv), depth); }

// Dark cloth stays dark, middle tones take the colour, highlights go pale.
float3 dune_grade(float light) {
    return light * (DUNE_DEEP + DUNE_PALE * smoothstep(0.30, 1.0, light));
}

// x: how hard this place is being struck, y: the wave running away from it.
float2 dune_hit(float3 place, float timing, float3 world, float3 view) {
    let age = 0.001 * floor(timing);
    let power = frac(timing) / 0.98;
    // A blow on the far side shows through: depth counts less than what the eye sees.
    let gap = world - place;
    let away = length(gap - view * (0.6 * dot(gap, view)));
    let core = away / (9.0 + 15.0 * age);
    let ring = (away - 140.0 * age) / 5.0;
    return power * float2(exp(-core * core - 2.6 * age) + 0.08 * exp(-4.5 * age), exp(-ring * ring - 5.0 * age));
}

float4 dune_shade(VertexOut input) {
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
#if DJK_MODEL_SKINNED
    let draw = skin_draws[input.draw_index];
    let struck = dune_hit(draw.color.rgb, draw.uv_xform.w, input.world_position, view)
        + dune_hit(draw.uv_cross.xyz, draw.uv_cross.w, input.world_position, view);
    let ghost = draw.uv_xform.xyz;
    let strength = saturate(-12.0 - draw.color.a);
#else
    let struck = dune_hit(input.color.rgb, input.uv.x, input.world_position, view);
    let ghost = normalize(input.world_position - input.color.rgb + float3(0.001, 0.0, 0.0)) * (DUNE_GHOST * input.uv.y);
    let strength = saturate(-12.0 - input.color.a);
#endif
    let world = input.world_position;
    let time = fmod(camera.camera_pos_time.w, 1000.0);
    let dims = float2(djk_dims_glass_scene());
    let uv = input.clip_position.xy / dims;
    let w = max(mul(camera.view_proj, float4(world, 1.0)).w, 1.0);
    let depth = dot(world - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz));
    let scene_depth = dune_depth(uv);
    let here = dune_body_at_depth(scene_depth, depth);
    // Feather intersections before the depth test cuts through the expanded shell.
    var fade = smoothstep(0.0, 3.0, scene_depth - depth);
#if DJK_MODEL_SKINNED
    // At the boots the floor is close enough to pass the body depth test.
    // Fade both the shell and the visible surface above the scaled sole plane.
    let scale = length(draw.axis2.xyz);
    let sole = draw.origin.z - 24.0 * scale;
    let scene_y = camera.camera_pos_time.y + (world.y - camera.camera_pos_time.y) * scene_depth / max(depth, 0.001);
    let height = lerp(world.y, min(world.y, scene_y), here) - sole;
    fade *= smoothstep(1.0, 9.0, height / max(scale, 0.001));
#endif
    if (fade < 0.004) { discard; }

    // An unsteady field, never an even glow.
    let crackle = dune_wave(0.55 * world + time * float3(19.0, -23.0, 17.0));
    let hit = strength * saturate((struck.x + 0.35 * struck.y) * (0.92 + 0.14 * crackle));
    let burst = strength * saturate(length(ghost) / DUNE_GHOST);
    let drift = dune_wave(0.20 * world + time * float3(1.1, -2.3, 0.7));
    let patchy = strength * smoothstep(0.0, 1.2, drift);

    // The smear runs along the ghost, and in curling streaks around a hit.
    let curl = float3(sin(0.31 * world.y + 7.0 * time), 0.6 * sin(0.27 * world.z - 5.0 * time), cos(0.29 * world.x + 6.0 * time));
    let smear = dune_step(0.45 * ghost + curl * (0.25 * patchy) + (1.2 / DUNE_GHOST * ghost + 0.8 * curl) * (2.8 * hit), w);
    let jitter = frac(52.9829189 * frac(dot(input.clip_position.xy, float2(0.06711056, 0.00583715))));
    let base = dune_scene(uv);
    var soft = float3(0.0);
    var cover = 0.0;
    for (int tap = 0; tap < 8; tap += 1) {
        let place = uv + smear * ((float(tap) + jitter) * 0.25 - 1.0);
        soft += dune_scene(place);
        cover += dune_body(place, depth);
    }
    soft *= 0.125;
    cover *= 0.125;
    let on_body = max(here, cover);
    // The shell ends where it turns away from the eye. Nothing may be left there.
    let facing = saturate(dot(normalize(input.normal), view));
    let beside = (1.0 - here) * smoothstep(0.03, 0.55, facing);

    // `drawn` is premultiplied: what it does not cover keeps what is on screen,
    // with the blades and sparks that the picture does not have yet.
    var share = on_body * saturate(0.35 * patchy + 2.2 * hit + 1.2 * burst);
    var drawn = float4(soft * share, share);
    // Struck, the image itself flares up: its detail against what lies around it, so
    // that black cloth lights up with its own folds and not with a pattern.
    let light = dot(drawn.rgb + base * (1.0 - share), DUNE_LUMA);
    var lit = light;
    if (hit > 0.01) {
        let tall = 3.0 * length(float3(camera.view_proj[1][0], camera.view_proj[1][1], camera.view_proj[1][2])) * 0.5 / w;
        let reach = tall * float2(dims.y / dims.x, 1.0);
        var around = 0.0;
        for (int tap = 0; tap < 6; tap += 1) {
            let angle = 1.0471976 * (float(tap) + jitter);
            around += dot(dune_scene(uv + reach * float2(cos(angle), sin(angle))), DUNE_LUMA) / 6.0;
        }
        let detail = min((light + 0.004) / (around + 0.004), 3.0);
        lit = light * (1.0 + 3.0 * hit) + 0.26 * hit * pow(detail, 1.6);
    }
    share = on_body * saturate(0.07 * strength + 0.23 * patchy + 1.15 * hit + 0.28 * burst);
    drawn = lerp(drawn, float4(dune_grade(lit), 1.0), share);

    // One ghost beside the body, only during a burst.
    if (burst > 0.01) {
        let away = dune_step(ghost, w);
        var echo = float3(0.0);
        var seen = 0.0;
        for (int tap = 0; tap < 4; tap += 1) {
            let place = uv - away * (0.55 + 0.17 * (float(tap) + jitter));
            let shown = dune_body(place, depth);
            echo += dune_scene(place) * shown;
            seen += shown;
        }
        let picture = echo / max(seen, 0.001);
        let ghostly = lerp(picture, dune_grade(dot(picture, DUNE_LUMA) * 1.5), 0.6);
        drawn = lerp(drawn, float4(ghostly, 1.0), beside * seen * 0.25 * 0.75 * burst);
    }

    // The lit edge of the body repeats just outside it as a thin, broken fringe.
    let outward = dune_step(normalize(input.normal), w);
    var fringe = 0.0;
    for (int tap = 0; tap < 4; tap += 1) {
        fringe += dune_body(uv - outward * (0.7 * (float(tap) + jitter) + 0.3), depth) * (0.40 - 0.10 * float(tap));
    }
    fringe *= beside;
    let edge = dot(dune_scene(uv - outward * 3.2), DUNE_LUMA);
    drawn.rgb += lerp(DUNE_DEEP, DUNE_PALE, saturate(1.5 * edge + hit))
        * (fringe * (0.02 + 0.9 * edge) * (1.05 * patchy + 2.5 * hit + 0.7 * burst));

    // Most of a shield at rest leaves the picture as it is.
    drawn *= fade;
    if (max(drawn.a, max(drawn.r, max(drawn.g, drawn.b))) < 0.004) { discard; }
    return drawn;
}
