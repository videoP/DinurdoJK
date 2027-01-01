// The tornado's picture (tornado.rs), marched at half the screen's size each way. Ported with the storm itself
// (tornado_storm.slang) from "Tornado (three.js)", Copyright (c) 2026 crossps, MIT. With DJK_FAST the storm and its
// light are read from bakes (tornado_bake.slang) instead of worked out at every step.
// DJK_TORNADO_STORM
#ifdef DJK_MSAA_DEPTH
[[vk::binding(7, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(7, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(8, 0)]] ConstantBuffer<DjkWaterGrade> water_grade;
[[vk::binding(9, 0)]] Texture3D<float4> water_grade_lut;
[[vk::binding(10, 0)]] Texture2D<float4> sea; // the water's color about the foot (tornado_sea.slang)
#ifdef DJK_FAST
// By angle, distance and height: root of the density, light, dust, skin.
[[vk::binding(11, 0)]] Texture3D<float4> baked_a;
[[vk::binding(12, 0)]] Texture3D<float4> baked_b;
// Below 660 m, cover, shares of the sky's and the key's light.
[[vk::binding(13, 0)]] Texture2DArray<float4> baked_decks;
[[vk::binding(14, 0)]] SamplerState turning;
#endif
#ifdef DJK_SMOKE
#ifdef DJK_FAST
[[vk::binding(15, 0)]] Texture2D<float4> smoke_field;
#else
[[vk::binding(11, 0)]] Texture2D<float4> smoke_field;
#endif
// DJK_NINJA_SMOKE
#endif
// DJK_WATER_GRADE

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

// Lightning, already at the picture's brightness.
float3 flashes(float3 p) {
    float3 lit = float3(0.0);
    for (int i = 0; i < 4; i++) {
        float reach = max(params.flash_at[i].w, 1.0);
        float r = distance(p, params.flash_at[i].xyz);
        float core = reach * 0.2;
        lit += params.flash_color[i].rgb * (exp(-r / reach) / (r * r / (core * core) + 1.0));
    }
    return lit;
}

// `water`: how much of the opacity has the sea's color, y with its light and shade.
struct Layer { float3 light; float3 flash; float opacity; float distance; float2 water; };
Layer nothing() {
    Layer layer;
    layer.light = float3(0.0);
    layer.flash = float3(0.0);
    layer.opacity = 0.0;
    layer.distance = 60000.0;
    layer.water = float2(0.0);
    return layer;
}

#ifdef DJK_FAST
// `storm` from the two bakes about now, and `soft`, the light left toward the key.
float baked_storm(float3 p, float ds, bool fine, out float dust, out float skin, out float soft) {
    dust = 0.0;
    skin = 1.0;
    soft = 1.0;
    float y = standing(p);
    float h = shape_height(y);
    if (h > 652.0 || h < -1.0) { return 0.0; }
    float2 q = p.xz - axis_at(h);
    q.y *= params.pose.w;
    float r = length(q);
    float reach = storm_reach(h);
    if (r > reach) { return 0.0; }
    // The bake holds the pattern by its own angle and height, which turn and rise with it.
    float a = atan2(q.y, q.x) + params.pose.y + y * 0.0054;
    float2 at = float2(a * 0.15915494, r / reach);
    // Farther out it does so slower.
    float slow = slowing(r, h);
    float4 newer = baked_a.SampleLevel(turning, float3(at.x - slow * params.shots[0].z * 0.15915494, at.y, bake_level(y - (1.0 - slow) * params.shots[0].x)), 0.0);
    float4 older = baked_b.SampleLevel(turning, float3(at.x - slow * params.shots[1].z * 0.15915494, at.y, bake_level(y - (1.0 - slow) * params.shots[1].x)), 0.0);
    newer.r *= newer.r;
    older.r *= older.r;
    float4 both = lerp(older, newer, params.bake.x);
    float density = both.r * DENSEST;
    if (density <= 0.002) { return 0.0; }
    float sharp = sharpness(h);
    if (fine && sharp > 0.0) {
        float4 n3 = fine_noise(a, r, y, slow, ds);
        // As `storm` tears them: the funnel, and a waterspout's spray, of which less is torn off.
        float spray = both.b * params.tint.w;
        float fade = water_fade(y);
        density = max(density - (1.0 - min(density, 1.0)) * (n3.g - 0.22) * 0.72 * eaten(density, h) * sharp
            * lerp(1.0, 0.55, thinness(outer_radius(h) * params.pose.x)) * smoothness() * fade * fade * (1.0 - spray), 0.0);
        density *= lerp(1.0, spray_torn(n3.g), spray);
        density *= lerp(1.0, 0.74 + 0.55 * n3.r, sharp);
    }
    soft = both.g;
    dust = both.b;
    skin = both.a;
    return density;
}
#endif

#ifdef DJK_SMOKE
// The smoke that whirls over the ground into the foot: Fluid Ninja's field of it (TornadoSmoke), raised by its own
// material. `q` from the axis, not mirrored, `y` above the ground.
// Low at its rim, and up into the funnel in the middle.
float smoke_top(float r) { return params.smoke.y * lerp(1.0, 0.36, smoothstep(0.12, 0.75, r / params.smoke.x)); }
// Where the field holds it. It winds up as the funnel does, and the field turns the other way about.
float2 smoke_uv(float2 q, float y) {
    float2 wind;
    sincos(max(y, 0.0) * 0.0054, wind.y, wind.x);
    return 0.5 + 0.5 * float2(q.x * wind.x - q.y * wind.y, -q.x * wind.y - q.y * wind.x) / params.smoke.x;
}
// What the material fills there, and `look`: how open it lies, how light its strands are.
float smoke_filled(float2 q, float y, float2 since, out float2 look) {
    look = 1.0;
    float r = length(q);
    float away = r / params.smoke.x;
    float w = y / smoke_top(r);
    if (away >= 1.0 || w >= 1.0 || w < -0.1) { return 0.0; }
    float density = smoke_field.SampleLevel(clamp_linear, smoke_uv(q, y) - since, 0.0).z;
    // It ends in shreds, not at the field's square border.
    density = max(density - 0.24 * smoothstep(0.4, 1.0, away), 0.0) * (1.0 - smoothstep(0.8, 1.0, away));
    float open;
    float filled = ninja_tornado_smoke(density, away, max(w, 0.0), open);
    look = float2(open, lerp(0.62, 1.25, smoothstep(0.12, 0.5, density)));
    return filled;
}
// Only where there is enough of it: its thick strands stand higher than the gaps between them.
float smoke_density(float filled) { return params.smoke.z * saturate((filled - 0.10) * 3.6); }
#endif

#ifdef DJK_FAST
// As long as the bake's texels allow, longer still through clear air.
float stride(float t) { return clamp(2.6 + t * 0.011, 3.2, 14.0); }
static const float CLEAR = 1.2;
#else
float stride(float t) { return clamp(2.0 + t * 0.0074, 2.2, 10.0); }
static const float CLEAR = 0.45;
#endif

// The air between, the same for the funnel, its cloud and the deck.
float3 hazed(float3 light, float3 haze, float t) { return lerp(light, haze * 0.85, 1.0 - exp(-t / 6500.0)); }

Layer march_storm(float3 ro, float3 rd, float end, float jitter, float3 haze, Key key) {
    Layer layer = nothing();
    // All of it stands within this of the middle of its lean.
    float2 lean = axis_at(560.0);
    float bound = 0.5 * length(lean) + params.bend.x * 1.4 + 0.2 * params.wander.x + 20.0 + max(storm_reach(388.0), storm_reach(600.0));
#ifdef DJK_SMOKE
    bool smoky = params.smoke.z > 0.0;
    if (smoky) { bound = max(bound, 0.5 * length(lean) + params.smoke.x + 20.0); }
#endif
    float2 o = ro.xz - 0.5 * lean;
    float A = dot(rd.xz, rd.xz);
    float B = dot(o, rd.xz);
    float C = dot(o, o) - bound * bound;
    float disc = B * B - A * C;
    if (disc < 0.0 || A < 1e-7) { return layer; }
    float root = sqrt(disc);
    float t0 = max((-B - root) / A, 0.0);
    float t1 = (-B + root) / A;
    float top = top_height(), bottom = params.ground.w - 1.0;
    if (rd.y > 1e-4) {
        t1 = min(t1, (top - ro.y) / rd.y);
        t0 = max(t0, (bottom - ro.y) / rd.y);
    } else if (rd.y < -1e-4) {
        t1 = min(t1, (bottom - ro.y) / rd.y);
        t0 = max(t0, (top - ro.y) / rd.y);
    }
    t1 = min(t1, end);
    if (t1 <= t0) { return layer; }

    float3 to_sun = key.toward;
    float2 sun_side = normalize(to_sun.xz + float2(1e-5, 0.0));
    float mu = dot(rd, to_sun);
    float phase = lerp(phase_hg(mu, 0.58), phase_hg(mu, -0.18), 0.42) * 12.566;
    float3 sun = key.light;
    float3 sky = key.sky;
    // From here up the wall cloud is in the way.
    float shoulder = true_height(330.0);

    float T = 1.0;
    float weight = 0.0, distance_sum = 0.0;
    float t = t0 + 1.09 * stride(t0) * jitter;
    for (int i = 0; i < 170; i++) {
        if (t > t1 || T < 0.03) { break; }
        float3 p = ro + rd * t;
        float h = shape_height(p.y);
        // The cloud is too soft to need steps as short.
        float ds = stride(t) * lerp(1.0, 2.0, smoothstep(330.0, 460.0, h));
        float2 q = p.xz - axis_at(h);
        float r = length(q);
        float column = storm_reach(h);
        float limit = column;
#ifdef DJK_SMOKE
        bool low = smoky && p.y < GROUND_TOP;
        if (low) { limit = max(limit, params.smoke.x); }
#endif
        if (r > limit) {
            float skip = r - limit;
#ifdef DJK_SMOKE
            // Not over the smoke from above.
            if (smoky && !low && rd.y < 0.0) { skip = min(skip, (p.y - GROUND_TOP) / max(-rd.y, 0.03) + 6.0); }
#endif
            if (p.y < shoulder) { skip = min(skip, (shoulder - p.y) / max(abs(rd.y), 0.03) + 6.0); }
            t += max(skip * 0.72, ds);
            continue;
        }
#ifdef DJK_SMOKE
        float smoke = 0.0, smoke_y = 0.0, strands = 1.0;
        float2 smoke_look = 1.0, smoke_since = 0.0;
        if (low && r < params.smoke.x) {
            smoke_y = standing(p);
            float over = smoke_y - smoke_top(r);
            if (over < 0.0) {
                float2 at = float2(q.x, q.y * params.pose.w);
                smoke_since = smoke_field.SampleLevel(clamp_linear, smoke_uv(at, smoke_y), 0.0).xy * params.smoke.w;
                float filled = smoke_filled(at, smoke_y, smoke_since, smoke_look);
                // Torn as finely as the funnel, by its noise, which adds no more than this.
                if (filled > 0.034) {
                    float4 n3 = t < 1100.0 ? fine_noise(atan2(at.y, at.x) + params.pose.y + smoke_y * 0.0054, r, smoke_y, 0.0, ds) : 0.4;
                    smoke = smoke_density(filled - (n3.g - 0.3) * 0.22) * (0.74 + 0.55 * n3.r);
                }
            }
            // Beside the funnel there is nothing else, and nothing in it that needs steps as short.
            if (r > column) {
                if (smoke <= 0.0) {
                    t += max(over * 0.6, ds * 1.6);
                    continue;
                }
                ds *= 1.5;
            }
        }
#endif
        float dust, skin;
#ifdef DJK_FAST
        float soft;
        float density = baked_storm(p, ds, t < 1100.0, dust, skin, soft);
#else
        float density = storm(p, ds, t < 1100.0, dust, skin);
#endif
#ifdef DJK_SMOKE
        density += smoke;
#endif
        if (density > 0.008) {
#ifdef DJK_FAST
            float hard = pow(max(soft, 1e-4), HARD_LIGHT / SOFT_LIGHT);
#else
            float depth = 0.0, previous = 0.0;
            for (int k = 0; k < (h > 440.0 ? 3 : 5); k++) {
                float unused_dust, unused_skin;
                float next = LENGTHS[k];
                depth += storm(p + to_sun * lerp(previous, next, 0.62 + 0.3 * jitter), (next - previous) * 0.7, false,
                    unused_dust, unused_skin) * (next - previous);
                previous = next;
                if (depth * SIGMA > 7.0) { break; }
            }
            float soft = exp(-depth * SIGMA * SOFT_LIGHT);
            float hard = exp(-depth * SIGMA * HARD_LIGHT);
#endif
#ifdef DJK_SMOKE
            if (smoke > 0.0) {
                float share = smoke / density;
                float2 unused;
                float2 side = float2(to_sun.x, to_sun.z * params.pose.w), at = float2(q.x, q.y * params.pose.w);
                float above = smoke_density(smoke_filled(at + side * 13.0, smoke_y + to_sun.y * 13.0, smoke_since, unused)) * 26.0
                    + smoke_density(smoke_filled(at + side * 46.0, smoke_y + to_sun.y * 46.0, smoke_since, unused)) * 40.0;
                soft = lerp(soft, exp(-above * SIGMA * SOFT_LIGHT), share);
                hard = lerp(hard, exp(-above * SIGMA * HARD_LIGHT), share);
                dust = lerp(dust, 1.0, share);
                skin = lerp(skin, smoke_look.x, share);
                strands = lerp(1.0, smoke_look.y, share);
            }
            // The column draws its earth up with it.
            if (smoky) { dust = max(dust, 0.85 * params.smoke.z / (params.smoke.z + 0.3) * (1.0 - smoothstep(0.55, 1.7, p.y / params.smoke.y))); }
#endif
            // Light this low does not reach far up under the cloud. It falls off over most of the column, so that the
            // column is as dark as the cloud where they meet; still less of it comes through the cloud's thin end.
            float out = smoothstep(0.1, 0.9, r / cloud_spread()) * smoothstep(380.0, 450.0, h);
            float reached = lerp(1.0, lerp(0.20, 0.08, key.overcast), smoothstep(0.12, 0.80, p.y / (560.0 + params.sky.w))) * (1.0 - 0.8 * out);
            float3 direct = sun * reached * (hard * phase * 0.47 + soft * 0.038);
            float occlusion = 0.20 + 0.80 * skin;
            float toward = dot(q / max(r, 1e-3), sun_side);
            float facing = max(toward, 0.0);
            // The original's fixed sky, sunlit horizon and ground, as shares of its sky and sun.
            float3 ambient = (sky * (0.78 * (0.32 + 0.82 * smoothstep(0.0, 520.0, h) + 0.45 * dust * params.tint.w))
                + sun * (0.082 * 0.34 * reached * facing * facing + 0.025 * exp(-max(p.y, 0.0) / 135.0))) * occlusion;
            ambient += sun * (0.031 * 0.35 * smoothstep(0.1, 1.0, -toward) * exp(-max(p.y, 0.0) / 260.0) * occlusion);
            float3 cloud = float3(0.60, 0.615, 0.64) * lerp(0.60, 1.0, smoothstep(40.0, 380.0, h)) * params.tint.rgb;
            float3 skirt = lerp(float3(0.405, 0.282, 0.182), float3(0.66, 0.70, 0.74), params.tint.w);
            float3 albedo = lerp(cloud, skirt, dust);
#ifdef DJK_SMOKE
            albedo *= strands;
#endif
            float3 S = albedo * (direct + ambient);
            // Toward its end the cloud takes on the shade of the deck it hangs under, and the column on its way up that of
            // the cloud: no ring where it opens into it.
            float joining = 0.92 * smoothstep(0.15, 0.85, p.y / (560.0 + params.sky.w));
            float flat = max(out, joining);
            float3 shade = (sky * 0.36 + sun * 0.010) * params.tint.rgb;
            if (h > 330.0) {
                // The deck's own patterns, wound up as it is, for a base that is not one tone.
                float2 rel = p.xz - axis_at(560.0);
                float R = length(rel);
                float4 billows = joined(plane(wound(rel, R, 0) / 1150.0, 1.0), plane(wound(rel, R, 1) / 1150.0 + 0.37, 1.0), winding_share());
                shade *= lerp(1.0, 0.45 + 1.1 * smoothstep(0.2, 0.8, billows.g * 0.6 + billows.b * 0.4), smoothstep(330.0, 440.0, h));
            }
            S = lerp(S, shade, flat);
            S = hazed(S, haze, t);
            float transmitted = exp(-density * SIGMA * ds);
            float share = T * (1.0 - transmitted);
            layer.light += share * S;
            // Spray is the sea's own water: low down it has mostly its color, lighter where it is torn to foam.
            layer.water += share * params.tint.w * dust * 0.78 * exp(-max(p.y, 0.0) / (2.2 * spray_width()))
                * float2(1.0, lerp(1.0, 1.5, smoothstep(0.2, 0.9, soft)));
            layer.flash += share * (0.16 + 0.84 * skin * skin) * (0.5 + albedo.b) * flashes(p);
            weight += share;
            distance_sum += share * t;
            T *= transmitted;
        } else if (density <= 0.0) {
            t += ds * CLEAR;
        }
        t += ds;
    }
    layer.opacity = 1.0 - saturate((T - 0.03) / 0.97);
    layer.water = min(layer.water, float2(layer.opacity, layer.opacity * 1.5));
    if (weight > 1e-4) { layer.distance = distance_sum / weight; }
    return layer;
}

// The deck's bottom at p, from the axis.
#ifdef DJK_FAST
float4 baked_deck(float2 p) {
    float2 uv = deck_to_map(p) * 0.5 + 0.5;
    return lerp(baked_decks.SampleLevel(clamp_linear, float3(uv, params.shots[1].y), 0.0),
        baked_decks.SampleLevel(clamp_linear, float3(uv, params.shots[0].y), 0.0), params.bake.x);
}
#endif
float bottom_at(float2 p, float fp) {
#ifdef DJK_FAST
    return 660.0 + baked_deck(p).r;
#else
    float mammatus;
    return deck_bottom(p, fp, mammatus);
#endif
}
#ifdef DJK_FAST
static const int DECK_STEPS = 12;
#else
static const int DECK_STEPS = 26;
#endif

Layer deck(float3 ro, float3 rd, float end, float3 haze, Key key) {
    Layer layer = nothing();
    // The deck's own heights are the original's.
    ro.y -= params.sky.w;
    // It hangs about the funnel's top.
    float2 center = axis_at(560.0);
    ro.xz -= center;
    // From within it only what lies above is seen.
    float under = 1.0 - smoothstep(560.0, 640.0, ro.y);
    if (rd.y < 0.012 || under <= 0.0) { return layer; }
    float t0 = max((470.0 - ro.y) / rd.y, 0.0), t1 = (660.0 - ro.y) / rd.y;
    if (t0 > min(16000.0, end)) { return layer; }
    // Nothing of it out there.
    float2 near = ro.xz + rd.xz * t0;
    float limit = deck_spread() + 600.0;
    if (dot(near, near) > limit * limit && dot(near, rd.xz) > 0.0) { return layer; }
    float t = t0, dt = (t1 - t0) / float(DECK_STEPS), before = t0;
    float fp = min(max(t0, 60.0) * params.eye.w / (rd.y + 0.10), 60.0);
    bool hit = false;
    for (int i = 0; i <= DECK_STEPS; i++) {
        float3 p = ro + rd * t;
        if (p.y >= bottom_at(p.xz, fp)) { hit = true; break; }
        before = t;
        t += dt;
    }
    if (!hit) { t = t1; }
    for (int i = 0; i < 5; i++) {
        float middle = 0.5 * (before + t);
        float3 p = ro + rd * middle;
        if (p.y >= bottom_at(p.xz, fp)) { t = middle; } else { before = middle; }
    }
    float3 p = ro + rd * t;
    float2 sun_side = normalize(key.toward.xz + float2(1e-5, 0.0));
    float side = dot(normalize(rd.xz + float2(1e-5, 0.0)), sun_side) * 0.5 + 0.5;
#ifdef DJK_FAST
    float4 baked = baked_deck(p.xz);
    float cover = baked.g * under;
    if (cover <= 0.001) { return layer; }
    float3 shares = float3(baked.ba, 1.28);
#else
    float cover = deck_cover(p.xz) * under;
    if (cover <= 0.001) { return layer; }
    float mammatus;
    float b = deck_bottom(p.xz, fp, mammatus);
    float3 shares = deck_shares(p.xz, b, fp, 24.0 + t * 0.012, mammatus, side, key);
#endif
    float3 light = (key.sky * shares.x + key.light * shares.y) * params.tint.rgb;
    layer.light = hazed(light, haze, t);
    // Its end comes near what it is seen against.
    layer.light = lerp(layer.light, haze, lerp(1.0, 0.6, key.sunny) * smoothstep(0.35, 1.0, length(p.xz) / deck_spread()));
    layer.flash = flashes(p + float3(center.x, params.sky.w, center.y)) * shares.z;
    layer.opacity = cover * (1.0 - smoothstep(9000.0, 16000.0, t));
    layer.light *= layer.opacity;
    layer.flash *= layer.opacity;
    layer.distance = t;
    return layer;
}

float load_depth(int2 position, int index) {
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(position, index);
#else
    return scene_depth.Load(int3(position, 0));
#endif
}
float3 unproject(float2 position, float depth) {
    float2 ndc = position * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
    return h.xyz / h.w;
}
float4 finish(Layer layer) {
    if (layer.opacity < 0.002) { return float4(0.0); }
    float3 shown = djkWaterGrade(max(layer.light / layer.opacity, 0.0), float3(0.0), 1.0, clamp_linear);
    float4 water = sea.Load(int3(0, 0, 0));
    float known = min(water.a * 4.0, 1.0);
    return float4(shown * (layer.opacity - layer.water.x * known) + water.rgb / max(water.a, 1e-4) * layer.water.y * known + layer.flash, layer.opacity);
}

// Premultiplied, w opacity; the distances of both.
struct Picture { float4 storm : SV_Target0; float4 deck : SV_Target1; float2 distance : SV_Target2; };

[shader("fragment")]
Picture fs_main(float4 clip : SV_Position) {
    float3 rd = normalize(unproject(clip.xy, 1e-7) - params.eye_world.xyz);
    float3 ro = params.eye.xyz;
    // The farthest thing near this pixel: nothing behind it shows in any pixel that reads this one.
    float scale = params.target.w;
    int2 center = int2(clip.xy * scale);
    int2 last = int2(round(2.0 * scale / params.target.xy)) - 1;
    float far = 1.0;
    for (int i = 0; i < 5; i++) {
        int2 side = i == 4 ? int2(0, 0) : int2((i & 1) * 2 - 1, (i & 2) - 1) * int(scale + 1.0);
        far = min(far, load_depth(clamp(center + side, int2(0, 0), last), 0));
    }
    float end = far > 0.0 ? distance(unproject(clip.xy, far), params.eye_world.xyz) / params.eye_world.w + 40.0 : 1e9;

    float jitter = frac(52.9829189 * frac(dot(clip.xy, float2(0.06711056, 0.00583715))));
    Key key = key_light();
    float3 haze = greyed(haze_toward(rd), params.sun.w > 0.5 ? 0.5 * key.sunny : 1.0);
    Layer cloud = march_storm(ro, rd, end, jitter, haze, key);
    Picture picture;
    picture.storm = finish(cloud);
    picture.deck = float4(0.0);
    picture.distance = float2(cloud.distance, 60000.0);
    if (cloud.opacity < 0.995) {
        Layer over = deck(ro, rd, end, haze, key);
        picture.deck = finish(over);
        picture.distance.y = over.distance;
    }
    return picture;
}
