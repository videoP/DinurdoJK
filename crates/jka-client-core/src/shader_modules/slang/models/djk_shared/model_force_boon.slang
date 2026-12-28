// Glass-pass work around a player that carries a powerup, both read off the vertex
// marker in color.a (entity_presenter.rs, player_presenter/force_boon.rs).

// The second half of TaystJK CG_DrawPlayerSphere (RF_DISTORTION, effects/refract_2):
// a 256 pixel copy of the screen around the player, stretched over a smaller half
// shield. Only the share it covers is written, so the rest stays what is on screen.
float4 sphere_refraction_shade(float2 st, float3 origin, float3 tint, float alpha) {
    let dims = float2(djk_dims_glass_scene());
    let clip = mul(camera.view_proj, float4(origin, 1.0));
    if (clip.w <= 0.01) { discard; }
    let centre = (clip.xy / clip.w * float2(0.5, -0.5) + 0.5) * dims;
    let size = min(float2(256.0), dims);
    let start = clamp(floor(centre - size * 0.5), float2(0.0), dims - size);
    let uv = (start + float2(frac(st.x), 1.0 - frac(st.y)) * size) / dims;
    let refracted = glass_scene.SampleLevel(glass_sampler, glass_clamp_uv(uv), 0.0).rgb;
    return float4(refracted * tint * alpha, alpha);
}

// cg_forceBoonStyle 1, Living Force: the art of the stock shells, a glowing core with rays,
// as a star that stands in the player instead of on a half shield before the camera. The
// two layers, their brightness, pulse and turning are the ones of powerups/boonshell,
// enlightenmentshell and endarkenmentshell. New are the streams: along the floor, up the
// body and through the air to the core. No upstream client has those.
//
// base_texture: the shell art. color.rgb: centre, color.a: -10.1 - kind / 4 (0 boon, 1
// light, 2 dark), uv: model scale, how much flows, predator_local: how far it has gathered,
// strength, 2 * seed + 0.01 + 0.98 * surge.
static const float BOON_TAU = 6.28318530718;
// Units from the core to where everything has faded. BOON_REACH in force_boon.rs.
static const float BOON_REACH = 58.0;
// testboom.md3 at scale 2: one picture spans this many units.
static const float BOON_SPAN = 147.0;

float3 boon_encode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.0031308), c * 12.92, 1.055 * pow(c, float3(1.0 / 2.4)) - 0.055);
}

float3 boon_decode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.04045), c / 12.92, pow((c + 0.055) / 1.055, float3(2.4)));
}

// One layer of the shell, turning as `tcMod rotate` does.
float3 boon_layer(float2 place, float degrees, float lod) {
    let angle = -degrees * BOON_TAU / 360.0;
    let c = cos(angle);
    let s = sin(angle);
    let uv = float2(0.5) + float2(c * place.x - s * place.y, s * place.x + c * place.y);
    return boon_encode(base_texture.SampleLevel(base_sampler, uv, lod).rgb) * smoothstep(0.5, 0.42, length(place));
}

// Streams that close in on the core, each with its own place, pace and moment. They
// narrow on the way, with a soft head and a long tail. `way` -1 sends them outwards.
float boon_streams(float angle, float dist, float time, float way, float count, float seed) {
    let around = (angle / BOON_TAU + 0.5) * count + 0.55 * log(max(dist, 2.0) / 12.0) + 0.05 * time;
    let lane = floor(around);
    let wrapped = lane - count * floor(lane / count);
    let dice = frac(sin(float2(wrapped * 127.1 + seed * 311.7, wrapped * 269.5 + seed * 183.3)) * 43758.547);
    let beside = (around - lane - 0.3 - 0.4 * dice.x) * dist * BOON_TAU / count;
    let width = 0.45 + 0.028 * dist;
    let along = frac(way * dist / 52.0 + time * (0.55 + 0.3 * dice.y) + dice.x * 7.3);
    return exp(-beside * beside / (width * width)) * (0.35 + 0.65 * dice.y)
        * smoothstep(0.0, 0.07, along) * exp(-3.0 * along) * smoothstep(1.0, 0.75, along);
}

float boon_flow(float angle, float dist, float time, float way, float seed) {
    return boon_streams(angle, dist, time, way, 19.0, seed)
        + 0.8 * boon_streams(angle + 1.3 - BOON_TAU * floor((angle + 1.3) / BOON_TAU + 0.5), dist, 1.13 * time, way, 11.0, seed + 5.0);
}

float4 boon_shade(VertexOut input) {
    let eye = camera.camera_pos_time.xyz;
    let centre = input.color.rgb;
    let kind = int(round((-input.color.a - 10.1) * 4.0));
    let scale = max(input.uv.x, 0.01);
    let flow = input.uv.y;
    let gathering = 1.0 - input.predator_local.x;
    let seed = floor(0.5 * input.predator_local.z);
    let surge = saturate((input.predator_local.z - 2.0 * seed - 0.01) / 0.98);
    let power = input.predator_local.y * (1.0 + 0.6 * gathering);
    let way = kind == 1 ? -1.0 : 1.0;

    // Everything below is in units of a player of normal size.
    let ray = normalize(input.world_position - eye);
    let gap = centre - eye;
    let near = dot(gap, ray);
    let air = (ray * near - gap) / scale;
    let air_dist = length(air);
    if (near <= 0.0 || air_dist >= BOON_REACH) { discard; }
    let dims = float2(djk_dims_glass_scene());
    let screen = input.clip_position.xy / dims;
    let ahead = max(dot(ray, normalize(camera.camera_forward.xyz)), 0.05);
    let solid = dune_depth(screen) / ahead;
    let place = (ray * solid - gap) / scale;
    let dist = length(place);

    // The star stands behind the front of the body: it shines around the player and
    // only faintly on them. What stands before the player hides it.
    let behind = (solid - near) / scale;
    let open = smoothstep(-4.0, 10.0, behind);
    let seen = smoothstep(-26.0, -15.0, behind) * lerp(0.30, 1.0, open);
    let on_surface = smoothstep(BOON_REACH, 0.30 * BOON_REACH, dist) * smoothstep(3.0, 16.0, dist);
    if (seen <= 0.0 && on_surface <= 0.0) { discard; }

    let row_x = float3(camera.view_proj[0][0], camera.view_proj[0][1], camera.view_proj[0][2]);
    let row_y = float3(camera.view_proj[1][0], camera.view_proj[1][1], camera.view_proj[1][2]);
    let side = float2(dot(air, normalize(row_x)), dot(air, normalize(row_y)));
    let time = fmod(camera.camera_pos_time.w, 3600.0);
    let pulse = sin(BOON_TAU * time);

    // Picked up, it gathers from all around into the player.
    let spread = BOON_SPAN * (1.0 + 0.9 * gathering * gathering * gathering);
    let pixel = 2.0 * near * ahead / (dims.y * length(row_y) * scale);
    let lod = log2(max(256.0 * pixel / spread, 1.0));
    let picture = float2(side.x, -side.y) / spread;
    let shown = seen * smoothstep(BOON_REACH, 0.82 * BOON_REACH, air_dist);
    let first = boon_layer(picture, 10.0 * time, lod);
    let second = boon_layer(picture, -7.0 * time, lod);

    let own = time + 7.3 * seed;
    let in_air = open * smoothstep(BOON_REACH, 0.35 * BOON_REACH, air_dist) * smoothstep(3.0, 13.0, air_dist)
        * boon_flow(atan2(side.y, side.x), air_dist, own, way, 1.0);
    let on_solid = on_surface * boon_flow(atan2(place.z, place.x), dist, own, way, 1.0);

    // Force that the player spends runs out over the ground as one torn ripple.
    var ripple = 0.0;
    if (surge > 0.005) {
        let front = BOON_REACH * (1.0 - surge);
        let ground = (dist - front) / 5.0;
        let sky = (air_dist - front) / 5.0;
        ripple = surge * (exp(-ground * ground) * smoothstep(BOON_REACH, 0.6 * BOON_REACH, dist) * (0.35 + 0.65 * saturate(3.0 * on_solid))
            + 0.5 * exp(-sky * sky) * open * smoothstep(BOON_REACH, 0.6 * BOON_REACH, air_dist) * (0.25 + 0.75 * saturate(3.0 * in_air)));
    }

    // The stock shells blend in display values, so this does too.
    if (kind == 2) {
        // GL_ZERO, GL_ONE_MINUS_SRC_COLOR: it swallows the light.
        let one = 0.7 * max(first.r, max(first.g, first.b)) * shown * power;
        let two = (0.75 + 0.25 * pulse) * max(second.r, max(second.g, second.b)) * shown * power;
        let drawn = saturate((0.45 * flow * in_air + 0.6 * flow * on_solid + 0.4 * ripple) * power);
        let kept = pow(saturate(1.0 - one) * saturate(1.0 - two) * (1.0 - drawn), 2.2);
        if (kept > 0.996) { discard; }
        return float4(0.0, 0.0, 0.0, 1.0 - kept);
    }
    // The streams take their colour from the art.
    let mean = boon_encode(base_texture.SampleLevel(base_sampler, float2(0.5), 16.0).rgb);
    let hue = lerp(mean / max(max(mean.r, max(mean.g, mean.b)), 0.001), float3(1.0), 0.45);
    let star = (first * 0.2 + second * (0.2 + (kind == 0 ? 0.10 : 0.05) * pulse)) * ((1.0 + 0.5 * flow) * shown);
    let added = (star + hue * (0.40 * flow * in_air + 0.46 * flow * on_solid + 0.30 * ripple)) * power;
    if (max(added.r, max(added.g, added.b)) < 0.003) { discard; }
    let under = min(boon_encode(dune_scene(screen)), float3(1.0));
    return float4(max(boon_decode(under + added) - boon_decode(under), float3(0.0)), 0.0);
}
