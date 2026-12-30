// Promoted ocean seabed (r_seabed): sand with ripple fields, seagrass meadows and coral rubble painted over the
// map's own ground below the still water level. The BSP triangle still draws once; its color and normal are
// replaced before lighting, through the weather ground's shading (bsp_surface_family.slang).
// Ported from Tidewater (MIT, core/ocean/reef/LICENSE-Tidewater.txt): Terrain.js seabed path, TerrainData.js
// _seabed. Tidewater's meadow and rubble masks are baked from its island; here the same formulas run on the
// detail texture's noise. Metres are world units / seabed_params.look.z.
#ifndef DJK_ENABLE_SEABED
#define DJK_ENABLE_SEABED false
#endif
static const bool ENABLE_SEABED = DJK_ENABLE_SEABED;
static const uint MATERIAL_FLAG_SEABED = 0x00008000u;

struct SeabedParams {
    float4 field; // x, z of texel 0, texels per unit, 1 = a map with ocean ground
    float4 look;  // swell direction x, z, units per metre, unused
    uint4 size;   // texels
};
// R: still water level over the texel (units, very low = no ocean), G: bottom of that water.
[[vk::binding(42, 3)]] Texture2D<float4> seabed_field : register(t42, space3);
// Tidewater's DetailTextures.js: R rock, G litter, B sand grains and shell grit, A fbm.
[[vk::binding(43, 3)]] Texture2D<float4> seabed_detail : register(t43, space3);
[[vk::binding(44, 3)]] ConstantBuffer<SeabedParams> seabed_params : register(b44, space3);

struct SeabedShading {
    float3 color;
    float3 normal;
    float roughness;
    float cover;
};

bool seabed_material(uint material_word) {
    return ENABLE_SEABED && (material_word & MATERIAL_FLAG_SEABED) != 0u && seabed_params.field.w > 0.5;
}

// The weather ground's stages: the one that carries the ground's own texture.
bool seabed_receiver_active(uint material_word, uint tc_gen, uint flags) {
    return seabed_material(material_word) && tc_gen != 1u
        && ((flags & MATERIAL_FLAG_OPAQUE_STAGE) != 0u || (material_word & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) != 0u)
        && (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) == 0u;
}

// Metres below the still water; negative above it, away from the ocean and in rooms under its floor.
float seabed_depth(float3 world) {
    let at = (world.xz - seabed_params.field.xy) * seabed_params.field.z;
    if (any(at < float2(0.0)) || any(at >= float2(seabed_params.size.xy))) { return -1.0; }
    let column = seabed_field.Load(int3(int2(at), 0)).rg;
    if (world.y < column.g - 8.0) { return -1.0; }
    return (column.r - world.y) / seabed_params.look.z;
}

float2 seabed_rotate(float2 v, float2 cs) { return float2(cs.x * v.x - cs.y * v.y, cs.y * v.x + cs.x * v.y); }

struct SeabedPoint {
    float2 xz;
    float2 dx;
    float2 dy;
};

float4 seabed_tap(SeabedPoint p, float2 cs, float tile, float offset) {
    let s = 1.0 / tile;
    return seabed_detail.SampleGrad(tw_receiver::smpAnisoRepeat, seabed_rotate(p.xz, cs) * s + offset,
        seabed_rotate(p.dx, cs) * s, seabed_rotate(p.dy, cs) * s);
}

// dM and macroB of Terrain.js: every mask below shares them.
float4 seabed_medium(SeabedPoint p) { return seabed_tap(p, float2(0.267498829, 0.963558185), 6.7, 0.21); }
float seabed_broad(SeabedPoint p) { return seabed_tap(p, float2(-0.504846105, 0.863209367), 47.0, 0.0).w; }

// Sand from 0.2 to 1 m under the still water with a ragged edge, never above it; steep ground keeps its texture.
float seabed_cover(float depth, float up, float medium, float broad) {
    let edge = depth + (medium - 0.5) * 0.9 + (broad - 0.5) * 0.6;
    return smoothstep(0.2, 1.0, edge) * smoothstep(0.02, 0.2, depth)
        * smoothstep(0.62, 0.8, up + (medium - 0.5) * 0.2);
}

// What a stage lying over the seabed's opaque one gives up (blended textures, a separate $lightmap).
float seabed_overlay_cover(uint material_word, float3 world, float3 normal) {
    let depth = seabed_depth(world);
    SeabedPoint p;
    p.xz = world.xz / seabed_params.look.z;
    p.dx = ddx(p.xz);
    p.dy = ddy(p.xz);
    let up = normalize(normal).y;
    if (!seabed_material(material_word) || (material_word & MATERIAL_FLAG_WEATHER_GROUND_OVERLAY) == 0u
        || depth <= 0.0 || up < 0.5) { return 0.0; }
    return seabed_cover(depth, up, seabed_medium(p).w, seabed_broad(p));
}

// Mikkelsen surface-gradient bump (terrainPerturbNormal in TerrainShading.js).
float3 seabed_perturb(float3 dpx, float3 dpy, float3 n, float dhdx, float dhdy) {
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let ad = abs(det);
    let grad = (r1 * dhdx + r2 * dhdy) * sign(det);
    let area = length(cross(dpx, dpy));
    let fr = area / max(length(dpx) * length(dpy), 1e-20);
    let facet = ad / max(area, 1e-20);
    let k = smoothstep(0.12, 0.35, fr) * smoothstep(0.3, 0.6, facet);
    let g = grad * min(1.0, ad * 1.4 / max(length(grad), 1e-20)) * k;
    return normalize(n * max(ad, 1e-20) - g);
}

// `ground`: the map texture's average albedo. The sand leans to its hue along the shore and meets its
// brightness halfway, since the map's light was made for it.
SeabedShading seabed_surface(float3 world, float3 normal, float3 ground) {
    let n = normalize(normal);
    let units = seabed_params.look.z;
    let position = world / units;
    let dpx = ddx(position);
    let dpy = ddy(position);
    SeabedPoint p;
    p.xz = position.xz;
    p.dx = dpx.xz;
    p.dy = dpy.xz;
    let depth = seabed_depth(world);
    SeabedShading result;
    result.color = float3(0.0);
    result.normal = n;
    result.roughness = 0.75;
    result.cover = 0.0;
    var height = 0.0;
    [branch] if (depth > 0.0 && n.y > 0.5) {
        let dM = seabed_medium(p);
        let macroB = seabed_broad(p);
        result.cover = seabed_cover(depth, n.y, dM.w, macroB);
        [branch] if (result.cover > 0.0) {
            let dN = seabed_tap(p, float2(1.0, 0.0), 1.9, 0.0);
            let dF = seabed_tap(p, float2(-0.737393716, 0.675463181), 0.63, 0.53);
            let grain = min(dN.z, 0.62);
            let grainF = min(dF.z, 0.62);
            let sw = seabed_params.look.xy;
            // Phase widths without implicit derivatives; the second term covers the noise inside the phases.
            let swell = dot(p.xz, sw);
            let swell_width = abs(dot(p.dx, sw)) + abs(dot(p.dy, sw)) + 0.6 * (length(p.dx) + length(p.dy));
            let ph2 = swell * (6.2832 / 0.75) + dM.w * 16.0 + macroB * 24.0;
            let fade2 = 1.0 - smoothstep(0.5, 2.0, swell_width * (6.2832 / 0.75));
            let rip2 = pow(sin(ph2) * 0.5 + 0.5, 1.4);
            let ph3 = swell * (6.2832 / 0.16) + dM.w * 26.0 + dN.w * 5.0;
            let fade3 = 1.0 - smoothstep(0.6, 2.2, swell_width * (6.2832 / 0.16));
            let rip3 = pow(sin(ph3) * 0.5 + 0.5, 1.5);
            var under = lerp(float3(0.673860, 0.570482, 0.367246), float3(0.477000, 0.447988, 0.295700), smoothstep(1.0, 9.0, depth));
            under *= ((dM.w - 0.5) * 0.14 + 1.0) * ((grain - 0.45) * 0.25 + 1.0);
            let ground_luma = max(dot(ground, float3(0.2126, 0.7152, 0.0722)), 0.01);
            let shore = 1.0 - smoothstep(0.8, 5.0, depth);
            under *= lerp(float3(1.0), clamp(ground / ground_luma, float3(0.5), float3(1.6)), 0.6 * shore)
                * clamp(0.5 + 0.5 * ground_luma / 0.35, 0.5, 1.0);
            // megaripple fields across the swell, troughs collect darker shell hash
            let field_w = smoothstep(0.42, 0.62, macroB + (dM.w - 0.5) * 0.35) * smoothstep(0.9, 2.0, depth);
            under *= (rip2 - 0.55) * 0.22 * field_w * fade2 + 1.0;
            var meadow_w = 0.0;
            var rubble_w = 0.0;
            var blades = 0.0;
            [branch] if (depth > 1.2 && depth < 14.0) {
                // _seabed: noise in [-1, 1] is (sample - 0.5) / 0.55; seabed_rocks.rs repeats the rubble mask.
                let nB = (macroB - 0.5) / 0.55;
                let nM = (dM.w - 0.5) / 0.55;
                let dj = depth + nB * 1.1 + nM * 0.3;
                let window = smoothstep(1.7, 2.8, dj) * (1.0 - smoothstep(8.5, 12.5, dj)) * smoothstep(1.2, 1.6, depth);
                let f = (seabed_tap(p, float2(0.921060994, 0.389418342), 120.0, 0.13).w - 0.5) / 0.55
                    + nB * 0.22 + nM * 0.08 + 0.12 * (1.0 - abs(depth - 5.5) / 4.0);
                // blowouts: sand holes scoured inside the meadows
                let hole = smoothstep(0.42, 0.62,
                    (seabed_tap(p, float2(-0.128844494, 0.991664810), 31.0, 0.61).w - 0.5) / 0.55 * 1.4 + nM * 0.15);
                let meadow_mask = smoothstep(0.1, 0.3, f) * window * (1.0 - hole * 0.95);
                let rubble_mask = smoothstep(0.42, 0.56,
                    (seabed_tap(p, float2(-0.970958165, 0.239249329), 52.0, 0.37).w - 0.5) / 0.55 * 1.6 + nM * 0.3)
                    * smoothstep(1.8, 3.0, depth) * (1.0 - smoothstep(11.0, 14.0, depth)) * (1.0 - meadow_mask * 0.6);
                // ragged edges, blade streaks leaning with the wave surge, epiphyte tips. The mask gates the
                // clump noise: Tidewater's splat is 0 outside a meadow and the clumps alone stay below 0.3.
                let clumps = (dM.w - 0.5) * 0.5 + (dN.y - 0.45) * 0.4 + (macroB - 0.5) * 0.3;
                meadow_w = smoothstep(0.3, 0.55, meadow_mask + clumps) * smoothstep(0.0, 0.1, meadow_mask);
                let across = float2(-sw.y, sw.x);
                blades = seabed_detail.SampleGrad(tw_receiver::smpAnisoRepeat,
                    float2(swell / 2.6, dot(p.xz, across) / 0.35),
                    float2(dot(p.dx, sw) / 2.6, dot(p.dx, across) / 0.35),
                    float2(dot(p.dy, sw) / 2.6, dot(p.dy, across) / 0.35)).y;
                var meadow = lerp(float3(0.013412, 0.021981, 0.005981), float3(0.059254, 0.068385, 0.019607), smoothstep(0.35, 0.75, blades));
                meadow = lerp(meadow, float3(0.046964, 0.033105, 0.011645), smoothstep(0.55, 0.8, dM.y + (macroB - 0.5) * 0.4) * 0.5);
                // sparse at the fringe, thinner and paler patches inside
                meadow = lerp(under, meadow, smoothstep(0.3, 0.85, meadow_mask + clumps * 0.5) * 0.35 + 0.65);
                meadow = lerp(meadow, lerp(meadow, under, 0.45), smoothstep(0.58, 0.8, macroB + (dM.w - 0.5) * 0.4));
                under = lerp(under, meadow, meadow_w);
                // rubble heads: coral rubble and rock turfed with algae, pink coralline crusts
                rubble_w = smoothstep(0.3, 0.6, rubble_mask + (dN.x - 0.5) * 0.4 + (dM.w - 0.5) * 0.3)
                    * smoothstep(0.0, 0.1, rubble_mask);
                var rubble = lerp(float3(0.033105, 0.030074, 0.019607), float3(0.106539, 0.088982, 0.054972), smoothstep(0.3, 0.7, dN.x));
                rubble = lerp(rubble, float3(0.033105, 0.046964, 0.010023), smoothstep(0.5, 0.7, dF.y) * 0.6);
                rubble = lerp(rubble, float3(0.295700, 0.119280, 0.162647), smoothstep(0.62, 0.74, dM.x) * 0.6);
                under = lerp(under, rubble, rubble_w);
            }
            // outAO: this surface has no occlusion of its own, so it darkens the color.
            result.color = under * (1.0 - meadow_w * 0.3) * (1.0 - rubble_w * (1.0 - smoothstep(0.2, 0.55, dN.x)) * 0.35);
            height = grain * 0.004 + grainF * 0.003
                + rip3 * 0.012 * fade3 * smoothstep(0.3, 0.9, depth) * (1.0 - meadow_w)
                + rip2 * 0.035 * fade2 * field_w * (1.0 - meadow_w)
                + meadow_w * (blades * 0.05 + 0.08) + rubble_w * (dN.x * 0.07 + dF.x * 0.015);
            height *= result.cover;
        }
    }
    // After the branch, in uniform control flow.
    let dhdx = ddx(height);
    let dhdy = ddy(height);
    if (result.cover > 0.0) { result.normal = seabed_perturb(dpx, dpy, n, dhdx, dhdy); }
    return result;
}

// Lays the seabed over what the weather ground (or nothing) left in `snow`.
NinjaSnowShading seabed_over(NinjaSnowShading snow, SeabedShading bed) {
    var result = snow;
    let cover = 1.0 - (1.0 - snow.cover) * (1.0 - bed.cover);
    if (bed.cover <= 0.0) { return result; }
    let share = bed.cover / cover;
    result.color = lerp(snow.color, bed.color, share);
    result.emissive = snow.emissive * (1.0 - share);
    result.specular = lerp(snow.specular, 0.4, share);
    result.roughness = lerp(snow.roughness, bed.roughness, share);
    result.normal = normalize(lerp(snow.normal, bed.normal, bed.cover));
    result.layer = 1.0 - (1.0 - snow.layer) * (1.0 - bed.cover);
    result.melt_water = snow.melt_water * (1.0 - bed.cover);
    result.cover = cover;
    return result;
}
