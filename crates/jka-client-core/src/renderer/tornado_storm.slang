// The tornado and the storm cloud it hangs from: its shape, its light and its deck, for the march
// (tornado_march.slang) and for the fast path's bake (tornado_bake.slang).
// `storm` and `deck_*` are ported from web/common.js and web/volume.js of "Tornado (three.js)", Copyright (c) 2026
// crossps, MIT, seen from outside (uInEye and uInWall 0). Lengths are the original's metres from the funnel's foot.
// Its fixed sky and sun became this sky's, the deck thins out into this sky's clouds, and the column between the
// foot and the cloud is longer (`shape_height`).
struct Params {
    float4x4 inverse_view_projection;
    float4 eye_world;   // xyz map units, w map units in a metre
    float4 eye;         // xyz, w radians a pixel of this picture covers
    float4 target;      // xy 2 / size of this picture, z depth samples, w pixels of the scene in one of this, each way
    float4 lean;        // xy the top's offset, zw the sway's two angles
    float4 bend;        // x metres the column winds from side to side, yzw that motion's angles
    float4 wander;      // x metres the top drifts about, yz that motion's angles, w the bends' closeness
    float4 look;        // width, the foot's share of it, flare below the cloud, bulges: 1 as designed
    float4 look2;       // dust, how gradually the cloud ends 0..1, spread of the cloud
    float4 pose;        // girth (uRs), spin (uSpin), rise (uRise), 1 or -1 turning direction
    float4 to_sun;      // xyz, w formed 0..1
    float4 sun;         // illuminance, w 1: the sky is read from `sky_atlas`
    float4 sky;         // light from above as radiance, without the atlas; w metres the column is longer
    float4 tint;        // rgb, w over water
    float4 noise_at;    // xyz offset into the noise
    float4 atlas;       // xy texel size, z largest level
    float4 ground;      // xy the middle of `ground_map`, z half its side, w the lowest ground
    float4 land;        // x the ground map's height 0, y the water's height at the foot
    float4 bake;        // baking: x first slice, y first row, z the deck's layer; fast march: x the newer bake's share
    float4 shots[2];    // fast march, of the newer and the older bake: x the rise since, y its deck's layer, z the turn since
    float4 smoke;       // the smoke on the ground: x reach, y height, z strength, w what its velocities have moved it since
    float4 debris;      // x the storm's time
    float4x4 view_projection;
    float4 flash_at[4];     // xyz metres, w reach
    float4 flash_color[4];
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
[[vk::binding(1, 0)]] Texture3D<float4> noise_volume;
[[vk::binding(2, 0)]] Texture2D<float4> noise_plane;
[[vk::binding(3, 0)]] SamplerState repeat_linear;
[[vk::binding(4, 0)]] Texture2D<float4> sky_atlas;
[[vk::binding(5, 0)]] SamplerState clamp_linear;
[[vk::binding(6, 0)]] Texture2D<float> ground_map;

// Light from the low open sky against its radiance, and what the storm leaves of the sky's light.
static const float KEY = 4.0;
static const float SHADE = 0.4;

// ---- this sky's light
// three's CubeUV atlas (sky_environment.slang). Level 4 and below are 16 texel faces, blurrier downward.
float3 atlas_at(float3 d, float level) {
    float3 a = abs(d);
    float face;
    float2 uv;
    if (a.x > a.z && a.x > a.y) {
        face = d.x > 0.0 ? 0.0 : 3.0;
        uv = float2(d.x > 0.0 ? d.z : -d.z, d.y) / a.x;
    } else if (a.z >= a.x && a.z > a.y) {
        face = d.z > 0.0 ? 2.0 : 5.0;
        uv = float2(d.z > 0.0 ? -d.x : d.x, d.y) / a.z;
    } else {
        face = d.y > 0.0 ? 1.0 : 4.0;
        uv = float2(-d.x, d.y > 0.0 ? -d.z : d.z) / a.y;
    }
    float extra = max(4.0 - level, 0.0);
    float size = exp2(max(level, 4.0));
    float2 at = 0.5 * (uv + 1.0) * (size - 2.0) + 1.0;
    if (face > 2.0) { at.y += size; face -= 3.0; }
    at.x += face * size + extra * 48.0;
    at.y += 4.0 * (exp2(params.atlas.z) - size);
    return sky_atlas.SampleLevel(clamp_linear, at * params.atlas.xy, 0.0).rgb;
}
// Mean radiance above, and what stands behind the storm toward `d`.
float3 sky_above() { return params.sun.w > 0.5 ? atlas_at(float3(0.0, 1.0, 0.0), -2.0) : params.sky.rgb; }
// Its own grey under a sunny sky: only so much of a light's color.
float3 greyed(float3 light, float share) { return lerp(light, dot(light, float3(0.2126, 0.7152, 0.0722)) * float3(0.95, 1.0, 1.06), share); }
// 0 under an overcast sky, whose clouds it is one of and has the color of, 1 in the sun or where the sky is not known.
float sunny() {
    static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
    // The original's sun is 17.6 times its sky.
    return params.sun.w > 0.5 ? smoothstep(1.5, 9.0, dot(params.sun.rgb, LUMA) / max(dot(sky_above(), LUMA), 1e-4)) : 1.0;
}
float3 haze_toward(float3 d) {
    if (params.sun.w < 0.5) { return params.sky.rgb; }
    return atlas_at(normalize(float3(d.x, max(d.y, 0.06), d.z)), 2.0);
}

// The light on the storm. Under an overcast sky the sun hardly counts, and a high one shines on the deck's top: light
// then comes from the open sky low on the sun's side, in under the cloud's edge, as the original's evening sun does,
// and the storm shades what hangs below it.
struct Key { float3 toward; float3 light; float3 sky; float overcast; float sunny; }; // overcast: how far that is so
Key key_light() {
    static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
    Key key;
    key.sunny = sunny();
    bool known = params.sun.w > 0.5;
    float3 above = greyed(sky_above(), known ? lerp(0.25, 0.65, key.sunny) : 1.0);
    float overcast = max(1.0 - smoothstep(1.5, 9.0, dot(params.sun.rgb, LUMA) / max(dot(above, LUMA), 1e-4)), smoothstep(0.25, 0.55, params.to_sun.y));
    float2 side = normalize(params.to_sun.xz + float2(1e-5, 0.0));
    key.toward = normalize(lerp(params.to_sun.xyz, float3(side.x * 0.985, 0.17, side.y * 0.985), overcast));
    float3 open = haze_toward(float3(side.x, 0.12, side.y));
    // Under an overcast sky what comes in low has that sky's color too.
    open = lerp(open, above * (dot(open, LUMA) / max(dot(above, LUMA), 1e-5)), 0.8 * (1.0 - key.sunny));
    open = known ? lerp(open, dot(open, LUMA) * float3(1.12, 1.0, 0.86), 0.85 * key.sunny) : greyed(open, 1.0);
    key.light = lerp(params.sun.rgb, open * KEY, overcast);
    key.sky = above * lerp(1.0, SHADE, overcast);
    key.overcast = overcast;
    return key;
}

// ---- the funnel's shape
// Wider with height all the way up, so that the foot is never the widest part. The original has its waist above the foot.
float outer_radius(float h) {
    h = clamp(h, 0.0, 600.0);
    // A cone by its true height, and a trumpet for the last quarter of it.
    float s = saturate(true_height(h) / (560.0 + params.sky.w));
    float b = max(0.0, (s - 0.72) / 0.28);
    float radius = 200.0 * params.look.x * lerp(params.look.y, 1.0, pow(s, 1.15)) + 230.0 * params.look.z * b * b;
    if (params.look.w > 0.0) {
        // Bulges that travel up it.
        float y = true_height(h);
        float free = smoothstep(80.0, 450.0, y) * (1.0 - smoothstep(330.0, 450.0, h));
        radius *= 1.0 + params.look.w * free * (0.07 * sin(y * 0.0105 - params.bend.w) + 0.04 * sin(y * 0.0231 - params.bend.y * 2.0));
    }
    return radius;
}
// The original's height for one of this funnel's: the foot and the cloud keep their size, the column between is longer.
float shape_height(float y) {
    float extra = params.sky.w;
    if (y < 60.0) { return y; }
    return y < 392.0 + extra ? 60.0 + (y - 60.0) * 332.0 / (332.0 + extra) : y - extra;
}
// And back.
float true_height(float h) {
    float extra = params.sky.w;
    if (h < 60.0) { return h; }
    return h < 392.0 ? 60.0 + (h - 60.0) * (332.0 + extra) / 332.0 : h + extra;
}
float top_height() { return 652.0 + params.sky.w; }
float inner_radius(float h) { return 57.0 + 70.0 * pow(max(h / 560.0, 0.0), 1.35); }
float2 axis_at(float h) {
    float k = h / 560.0;
    // The top drifts about with its cloud and the rest trails behind it, down to the foot, with a bend or so on the
    // way: not in the original. Above the cloud base all goes with the top.
    float y = max(true_height(min(h, 560.0)), 0.0);
    float s = y / max(560.0 + params.sky.w, 1.0);
    float behind = 1.1 * (1.0 - s);
    float2 drift = params.wander.x * pow(s, 1.5) * float2(sin(params.wander.y - behind), cos(params.wander.z - behind));
    float wave = 0.0032 * params.wander.w * y;
    float2 winding = params.bend.x * smoothstep(0.0, 0.45, s) * (float2(sin(wave - params.bend.y), cos(wave * 0.87 - params.bend.z))
        + 0.2 * float2(cos(wave * 2.1 - params.bend.w), sin(wave * 2.3 - params.bend.w)));
    return params.lean.xy * (k * k) + drift + winding
        + float2(sin(h * 0.0115 + params.lean.z), cos(h * 0.0093 + params.lean.w)) * (11.0 * smoothstep(15.0, 300.0, h));
}
// How far out the cloud around its top ends, and the deck around that.
float cloud_spread() { return 820.0 * params.look2.z * lerp(0.62, 1.0, params.pose.x); }
float deck_spread() { return 2600.0 * params.look2.z; }
// What either hides at `out` of its way: all in the middle, where the funnel runs into it, and then ever less to its end.
float cloud_share(float out) { return 1.0 - smoothstep(lerp(0.6, 0.0, params.look2.y), 1.0, out); }
float dust_width(float Ro) { return Ro * (1.0 + 0.37 * params.look2.x) + 9.0 * params.look2.x; }
// Of a waterspout's ring of spray, which stands about the foot of its funnel, wider than it.
float spray_width() { return (175.0 * params.look.x * params.pose.x + 12.0) * lerp(0.7, 1.0, saturate(params.look2.x)); }
// The storm stands on the ground around it: height above that ground low down, above the foot from GROUND_TOP up.
static const float GROUND_TOP = 320.0;
float ground_at(float2 p) {
    if (params.ground.z <= 0.0) { return 0.0; }
    float ground = ground_map.SampleLevel(clamp_linear, (p - params.ground.xy) / (2.0 * params.ground.z) + 0.5, 0.0);
    return max(ground + params.land.x, params.land.y);
}
float standing(float3 p) {
    if (params.ground.z <= 0.0 || p.y >= GROUND_TOP) { return p.y; }
    float ground = ground_at(p.xz);
    return (p.y - ground) * GROUND_TOP / (GROUND_TOP - ground);
}
// Beyond this distance from the axis there is no storm.
float storm_reach(float h) {
    float Ro = outer_radius(h) * params.pose.x;
    float column = max(Ro * 1.2 + 110.0, dust_width(Ro) + 60.0);
    if (params.tint.w > 0.0) { column = max(column, spray_width() * 1.4); }
    return lerp(column, max(column, cloud_spread() + 90.0), smoothstep(330.0, 388.0, h));
}
float4 tex(float3 at, float lod) { return noise_volume.SampleLevel(repeat_linear, at + params.noise_at.xyz, max(lod, 0.0)); }
float4 plane(float2 at, float lod) { return noise_plane.SampleLevel(repeat_linear, at, max(lod, 0.0)); }

// The cloud turns and rises slower the farther it is from the axis, down to the pace of the deck it runs into. That
// shears it without end, so, as in the deck, two shears half their length apart take over from one another.
static const float DECK_PACE = 0.13;
static const float SHEAR = 3.1415927;   // goes evenly into where uSpin wraps
static const float RISE_A_TURN = 44.0;  // uRise against uSpin
// 0 with the funnel, 1 not at all.
float slowing(float r, float h) {
    float size = lerp(0.62, 1.0, params.pose.x);
    return smoothstep(260.0 * size, 800.0 * size, r) * smoothstep(370.0, 450.0, h) * (1.0 - DECK_PACE * exp(-r / 1300.0));
}
float sheared(int which) { return (frac(params.pose.y / SHEAR + 0.5 * float(which)) - 0.5) * SHEAR; }
float shear_share() { return abs(2.0 * frac(params.pose.y / SHEAR) - 1.0); }
// Two patterns in one, as strong as either.
float4 joined(float4 a, float4 b, float share) {
    return (lerp(a, b, share) - 0.5) / sqrt(share * share + (1.0 - share) * (1.0 - share)) + 0.5;
}
// Where the funnel's own pattern is at angle a, distance r and height y.
float3 pattern_at(float a, float r, float y, float slow, int which) {
    float shear = slow * sheared(which);
    float turned = a - shear;
    return float3(cos(turned) * r, y - params.pose.z + shear * RISE_A_TURN, sin(turned) * r);
}
float4 fine_noise(float a, float r, float y, float slow, float ds) {
    float lod = log2(max(ds / 0.55, 1.0));
    float4 n = tex(pattern_at(a, r, y, slow, 0) / float3(29.0, 18.0, 29.0), lod);
    if (slow > 0.001) { n = joined(n, tex(pattern_at(a, r, y, slow, 1) / float3(29.0, 18.0, 29.0), lod), shear_share()); }
    return n;
}

// How much of a thin spot the fine noise may eat: all, but up in the cloud, where thin parts are to stay.
float eaten(float density, float h) { return lerp(1.0, smoothstep(0.0, 0.5, density), smoothstep(280.0, 400.0, h)); }

// Share of the fine noise: none up in the cloud, too soft to show it.
float sharpness(float h) { return 1.0 - smoothstep(370.0, 440.0, h); }

// 1 where a column of this radius is as thin as a waterspout's: whole then, less ragged, not hollow, and thicker.
float thinness(float Ro) { return 1.0 - smoothstep(18.0, 62.0, Ro); }
// Over water it is vapour, not torn earth: smoother.
float smoothness() { return 1.0 - 0.55 * params.tint.w; }
// What is left of a waterspout's funnel at height y: it thins out toward the water.
float water_fade(float y) { return lerp(1.0, lerp(0.10, 1.0, smoothstep(0.02, 0.28, y / (560.0 + params.sky.w))), params.tint.w); }
float spray_torn(float noise) { return 0.45 + 1.1 * smoothstep(0.25, 0.7, noise); }

// Density at p for steps of ds. `dust`: earth or spray against cloud; `skin`: 1 at the surface, less inside.
float storm(float3 p, float ds, bool fine, out float dust, out float skin) {
    dust = 0.0;
    skin = 1.0;
    // Shapes go by the original's height, patterns by the true one.
    float y = standing(p);
    float h = shape_height(y);
    if (h > 652.0 || h < -1.0) { return 0.0; }
    float girth = params.pose.x;
    float formed = params.to_sun.w;
    float2 q = p.xz - axis_at(h);
    q.y *= params.pose.w;
    float r = length(q);
    float Ro = outer_radius(h) * girth;
    float rin = min(inner_radius(h) * girth * 0.30, Ro * 0.35);
    // A thin foot is torn less wide.
    float slim = lerp(0.45, 1.0, saturate(Ro / 110.0));
    float thin = thinness(Ro);
    slim *= lerp(1.0, 0.5, thin);
    float water = params.tint.w;
    slim *= smoothness();
    if (r > storm_reach(h)) { return 0.0; }
    float a = atan2(q.y, q.x) + params.pose.y + y * 0.0054;
    float slow = slowing(r, h);
    float lod1 = log2(max(ds / 3.7, 1.0)), lod2 = log2(max(ds / 1.5, 1.0));
    float3 nc = pattern_at(a, r, y, slow, 0);
    float4 n1 = tex(nc / float3(238.0, 172.0, 238.0), lod1);
    float4 n2 = tex(nc / float3(83.0, 45.0, 83.0) + float3(0.31, 0.67, 0.13), lod2);
    float groove = sin((a - slow * sheared(0)) * 3.0 + y * 0.052 + (n1.a - 0.5) * 7.0);
    if (slow > 0.001) {
        float share = shear_share();
        nc = pattern_at(a, r, y, slow, 1);
        float4 m1 = tex(nc / float3(238.0, 172.0, 238.0), lod1);
        groove = lerp(groove, sin((a - slow * sheared(1)) * 3.0 + y * 0.052 + (m1.a - 0.5) * 7.0), share);
        n1 = joined(n1, m1, share);
        n2 = joined(n2, tex(nc / float3(83.0, 45.0, 83.0) + float3(0.31, 0.67, 0.13), lod2), share);
    }
    float disp = (n1.r - 0.46) * 50.0 + (n2.r - 0.5) * 23.0 + groove * 5.5;
    float d = r - Ro - disp * (0.72 + h / 520.0) * lerp(0.65, 1.0, girth) * slim;
    float w = 4.5 + h * 0.017;
    float outer = 1.0 - smoothstep(-w, w, d);
    float di = r - rin - ((n1.g - 0.5) * 27.0 + (n2.g - 0.5) * 19.0) * slim;
    float inner = lerp(smoothstep(-5.0, 6.0, di), 1.0, max(thin, water));
    // A waterspout is a tube, clearer along its middle.
    inner *= 1.0 - 0.75 * water * (1.0 - smoothstep(0.35, 0.85, r / max(Ro, 1.0)));
    // Whole until well inside the cloud.
    float top = 1.0 - smoothstep(560.0, 640.0, h);
    // It forms from the cloud down.
    float tip = lerp(620.0, -60.0, formed);
    float reach = smoothstep(tip - 60.0, tip + 40.0, h + (n1.a - 0.5) * 50.0);
    float stripes = n2.b * 0.52 + n1.b * 0.48;
    float f = outer * inner * top * reach * lerp(1.0, 2.2, thin) * (0.62 + 0.98 * smoothstep(0.32, 0.68, stripes))
        * (1.0 + 0.22 * groove * smoothstep(-40.0, 0.0, d)) * (1.0 + 0.45 * (1.0 - smoothstep(40.0, 230.0, y)));
    // The skirt of torn earth.
    float skirt = exp(-y / (10.0 + 34.0 * n1.r * n1.r + 7.0 * girth))
        * (1.0 - smoothstep(Ro * 0.88, dust_width(Ro), r + (n2.r - 0.5) * 84.0 * slim))
        * smoothstep(rin * 0.80, rin * 1.18, r + (n1.g - 0.5) * 34.0 * slim) * min(params.look2.x, 1.0);
    skirt *= smoothstep(0.35, 0.76, n2.r * 0.6 + n1.a * 0.4) * 0.92 * lerp(0.55, 1.0, girth) * smoothstep(0.55, 1.0, formed);
    // Over water a cylinder of spray instead, dense at the surface and a thin veil farther up, where the funnel, which
    // thins out toward the water, comes down into it. Not in the original.
    float fade = 1.0, spray = 0.0;
    if (water > 0.0) {
        float wide = spray_width();
        float up = max(y, 0.0) / wide;
        fade = water_fade(y);
        if (up < 5.0) {
            float at = r / wide + (n2.r - 0.5) * 0.55 + (n1.g - 0.5) * 0.35;
            float ring = (1.0 - smoothstep(0.55, 1.15, at)) * lerp(0.4, 1.0, smoothstep(0.2, 0.7, at));
            spray = ring * (1.5 * exp(-up / (0.16 + 0.55 * n1.r * n1.r)) * (0.45 + 1.1 * smoothstep(0.35, 0.7, n2.b))
                + 0.10 * (1.0 - smoothstep(1.0, 4.6, up + (n1.a - 0.5) * 2.0)))
                * params.look2.x * water * smoothstep(0.55, 1.0, formed);
        }
        skirt *= 1.0 - water;
    }
    // The wall cloud, the base of the rotating updraught.
    float cloud = 0.0;
    if (h > 332.0) {
        float base = 458.0 + (n1.r - 0.5) * 92.0 + (r / 700.0) * (r / 700.0) * 88.0 - 34.0 * (1.0 - smoothstep(150.0, 330.0, r));
        // So thick that what it hides falls off evenly to its end, without a rim.
        float out = max(r + ((n1.a - 0.5) * 215.0 + (n2.r - 0.5) * 70.0) * smoothstep(0.0, 300.0, r), 0.0) / cloud_spread();
        cloud = smoothstep(base - 45.0, base + 110.0, h) * (1.0 - smoothstep(598.0, 650.0, h))
            * (-log(1.0 - 0.985 * cloud_share(out)) * 0.25);
        cloud *= smoothstep(rin * 0.98, rin * 1.38, r + (n2.g - 0.5) * 30.0) * smoothstep(0.0, 0.35, formed);
        if (cloud > 0.0) {
            float lod = log2(max(ds / 2.4, 1.0));
            float4 layers = tex(float3((a - slow * sheared(0)) * 0.47746, h / 66.0 + r / 410.0, r / 330.0), lod);
            if (slow > 0.001) {
                layers = joined(layers, tex(float3((a - slow * sheared(1)) * 0.47746, h / 66.0 + r / 410.0, r / 330.0), lod), shear_share());
            }
            float lay = layers.b;
            cloud *= 0.30 + 1.32 * smoothstep(0.30, 0.74, lay);
            skin = exp(-max(h - base, 0.0) / 74.0);
        }
    }
    float density = f + skirt * 0.82 + cloud * 0.62;
    // The funnel is torn before it is thinned: thin it would be torn through.
    if (density + spray <= 0.0) { return 0.0; }
    float sharp = sharpness(h);
    if (fine && sharp > 0.0) {
        float4 n3 = fine_noise(a, r, y, slow, ds);
        density = max(density - (1.0 - min(density, 1.0)) * (n3.g - 0.22) * 0.72 * eaten(density, h) * sharp * lerp(1.0, 0.55, thin) * smoothness(), 0.0);
        density *= lerp(1.0, 0.74 + 0.55 * n3.r, sharp);
        spray *= spray_torn(n3.g);
    }
    density = density * fade + spray;
    if (density <= 0.0) { return 0.0; }
    dust = saturate((skirt * 0.82 + spray + f * fade * (1.0 - smoothstep(2.0, 125.0, y - (n1.r - 0.5) * 90.0)) * 0.86) / max(density, 1e-3));
    float shell = exp(-max(-d, 0.0) / 34.0);
    if (di < 26.0) { shell = max(shell, exp(-max(di, 0.0) / 17.0)); }
    skin = f + skirt + spray > cloud * 0.62 ? max(shell, saturate(spray / max(density, 1e-3))) : skin;
    return density;
}

float phase_hg(float c, float g) {
    float g2 = g * g;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * g * c, 1.5) * 0.0796;
}

// ---- the supercell overhead
// The deck turns faster toward its middle. The original wound it up for the 42 seconds it lasts; here two windings,
// each as long as that and half of it apart, take over from one another. `share` is the second's.
static const float WINDING = 25.132741;
float2 wound(float2 rel, float R, int which) {
    float an = (frac(params.pose.y / WINDING + 0.5 * float(which)) - 0.5) * WINDING * DECK_PACE * exp(-R / 1300.0);
    float cs = cos(an), sn = sin(an);
    return float2(cs * rel.x - sn * rel.y, sn * rel.x + cs * rel.y);
}
float winding_share() { return abs(2.0 * frac(params.pose.y / WINDING) - 1.0); }

float deck_bottom(float2 rel, float fp, out float mammatus) {
    rel.y *= params.pose.w;
    float R = length(rel) + 1.0;
    float texels = log2(max(fp * 1024.0, 1e-3));
    float3 lumps[2];
    for (int i = 0; i < 2; i++) {
        float2 pr = wound(rel, R, i) + float(i) * 1310.0;
        lumps[i] = float3(plane(pr / 2900.0, max(texels - log2(2900.0), 0.0) + 2.2).r,
            plane(pr / 910.0 + 0.31, max(texels - log2(910.0), 0.0) + 2.6).g,
            plane(pr / 370.0 + 0.13, max(texels - log2(370.0), 0.0) + 2.6).r);
    }
    float3 mixed = lerp(lumps[0], lumps[1], winding_share());
    float n = mixed.x, m = mixed.y, f = mixed.z;
    float th = atan2(rel.y, rel.x);
    float arms = 0.5 + 0.5 * sin(th * 5.0 + log(R) * 9.5 - params.pose.y * 0.35 + n * 5.0);
    float lump = n * 72.0 + m * 25.0 + f * 9.0 + arms * 46.0 * exp(-R / 1350.0) + 58.0 * (1.0 - smoothstep(260.0, 900.0, R));
    float2 p = rel + params.noise_at.xy * 5200.0;
    mammatus = smoothstep(0.52, 0.74, plane(p / 5200.0 + 0.71, 0.0).r) * smoothstep(600.0, 1300.0, R);
    float2 warp = float2(plane(p / 1700.0 + 0.2, 3.0).r, plane(p / 1700.0 + 0.63, 3.0).r) - 0.5;
    float pouch = plane((p + warp * 260.0) / 2300.0, max(texels - log2(2300.0), 0.0) + 2.0).b;
    float pp = pouch * pouch;
    pp *= pp;
    return 660.0 - lump * lerp(1.0, 0.62, mammatus) - lerp(pouch * pouch, pp, 0.55) * mammatus * 58.0 * (0.45 + 1.1 * m);
}
float deck_cover(float2 rel) {
    float2 p = rel + params.noise_at.yz * 5300.0;
    float4 a = plane(p / 5300.0, 1.0), b = plane(p / 1500.0 + 0.5, 1.0);
    float R = length(rel);
    float ragged = (a.r - 0.5) * 1700.0 + (b.g - 0.5) * 620.0;
    // Out there the sky has its own clouds.
    float out = max(R + ragged * 0.35 * smoothstep(0.0, 1500.0, R), 0.0) / deck_spread();
    // Gaps far from the core.
    float gaps = smoothstep(0.60, 0.95, b.r * 0.55 + a.g * 0.45) * smoothstep(1000.0, 3000.0, R) * 0.80;
    return 0.985 * cloud_share(out) * (1.0 - gaps) * smoothstep(0.0, 0.5, params.to_sun.w);
}

// Of the deck's surface at p (from the axis) and height b: the shares of the sky's and the key's light it shows,
// and its brightness under lightning. `e` metres between the heights its slope is taken from, `side` 0..1 toward the light.
float3 deck_shares(float2 p, float b, float fp, float e, float mammatus, float side, Key key) {
    float2 sun_side = normalize(key.toward.xz + float2(1e-5, 0.0));
    float mx, mz;
    float bx = deck_bottom(p + float2(e, 0.0), fp, mx), bz = deck_bottom(p + float2(0.0, e), fp, mz);
    float3 N = normalize(float3((bx - b) / e, -1.0, (bz - b) / e));
    float lod = clamp(log2(fp / 1.4) + 1.0, 1.0, 5.0);
    float2 rel = p * float2(1.0, params.pose.w);
    float edge = smoothstep(-1300.0, 1250.0, dot(p, sun_side));
    float R = length(rel);
    float2 sa = wound(rel, R, 0), sb = wound(rel, R, 1);
    float n = lerp(plane(float2(atan2(sa.y, sa.x) * 0.95493 + log(R + 60.0) * 0.8, R / 2100.0), lod + 0.8).r,
            plane(float2(atan2(sb.y, sb.x) * 0.95493 + log(R + 60.0) * 0.8, R / 2100.0 + 0.37), lod + 0.8).r, winding_share()) * 0.6
        + plane(rel / 1150.0, lod + 0.8).g * 0.4;
    float n2 = plane(rel / 2300.0 + 0.2, lod * 0.5).r;
    float low = saturate((660.0 - b) / 150.0);
    // The original's (.036 .049 .080) to (.100 .126 .190) under a sky of (.185 .245 .385).
    float sky = lerp(0.20, 0.51, smoothstep(0.25, 0.75, n2)) * (0.72 + 0.58 * n) * (1.12 - 0.52 * low)
        + 0.29 * mammatus * max(-dot(N.xz, sun_side), 0.0) * 2.2;
    // Low sun coming in under the edge, and thrown back up from the ground.
    float level = 1.0 - smoothstep(0.25, 0.7, key.toward.y);
    float face = max(dot(N, key.toward) + 0.20, 0.0);
    float sun = level * (edge * edge * (0.010 + 0.17 * face * face + 0.045 * face)
            + mammatus * max(dot(N.xz, sun_side) + 0.05, 0.0) * 0.105 * (0.35 + 0.65 * side))
        + 0.0235 * max(-N.y, 0.0) * (0.12 + 0.88 * edge) * 0.55;
    return float3(sky, sun * lerp(1.0, 0.6, key.overcast), 1.35 * (0.45 + n));
}

// ---- the bakes of the fast path
// Its slices lie closer toward the ground, where it is seen from near.
float bake_level(float y) { return pow(saturate(y / top_height()), 0.74); }
float bake_height(float level) { return top_height() * pow(level, 1.0 / 0.74); }
// Of the light toward the key through a depth of cloud, the share the bake keeps; the full march's other is a power of it.
static const float SIGMA = 0.056;
static const float SOFT_LIGHT = 0.24;
static const float HARD_LIGHT = 1.05;
static const float DENSEST = 4.0;
static const float LENGTHS[5] = { 7.0, 19.0, 39.0, 72.0, 128.0 };
// The deck's map is finer toward its middle: from the axis, metres, to -1..1 and back.
static const float DECK_REACH = 7200.0;
static const float DECK_WARP = 4000.0;
float2 deck_to_map(float2 p) { return p * ((1.0 + DECK_WARP / DECK_REACH) / (length(p) + DECK_WARP)); }
float2 deck_from_map(float2 m) {
    float k = min(length(m), 1.0);
    return m * (DECK_WARP / max(1.0 + DECK_WARP / DECK_REACH - k, 1e-3));
}
