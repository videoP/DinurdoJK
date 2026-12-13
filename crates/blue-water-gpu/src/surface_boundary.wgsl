// JKA integration boundary, evaluated in native map units before the preserved
// Blue Water material shades a fragment. The upstream shader file is unchanged.
struct JkaWaterBoundary {
    bounds: vec4<f32>,
    // Bottom relative to the water plane in metres; y enables floor clipping.
    depth: vec4<f32>,
    // triangle count, sky segment count, PVS enabled, unused.
    counts: vec4<u32>,
    // JKA units per metre and shoreline tolerance in JKA units.
    scale: vec4<f32>,
    tiles: vec4<u32>,
    pvs: array<vec4<u32>, 8>,
    triangles: array<vec4<f32>, 512>,
    sky: array<vec4<f32>, 16>,
    candidates: array<vec4<u32>, 128>,
    sky_uv: vec4<f32>,
    sky_plane: vec4<f32>,
    // Sky-extended pools: bed colour (linear) and depth below the plane (m, w).
    shelf: vec4<f32>,
    // Fluid Ninja whirlpools over this pool (Ninja ocean modes): centre native x, z (m),
    // sea cut radius (m, 0.85 x the funnel's; 0 = none), rotation sign. The funnel draws there.
    vortex: array<vec4<f32>, 2>,
}

// Undisplaced native xz inside a whirlpool's funnel (`jka_boundary.vortex`).
fn jka_vortex_hole(grid: vec2<f32>) -> bool {
    for (var i = 0u; i < 2u; i += 1u) {
        let v = jka_boundary.vortex[i];
        if v.z > 0.0 && distance(grid, v.xy) < v.z { return true; }
    }
    return false;
}
@group(1) @binding(16) var<uniform> jka_boundary: JkaWaterBoundary;
@group(1) @binding(22) var jka_sky_roof: texture_2d<f32>;

// Sky-extended water outside the authored pool's bounds (a qualified sky
// contact admitted it). The map's geometry there belongs to other rooms and
// arenas over the same XZ, not to this sea, so it never shelters it.
fn jka_water_is_admitted_exterior(grid: vec2<f32>) -> bool {
    let p = grid * jka_boundary.scale.x;
    let exterior = any(p < jka_boundary.bounds.xy) || any(p > jka_boundary.bounds.zw);
    return exterior && jka_boundary.counts.y > 0u && jka_water_contains(grid);
}

// Cover farther above the water than this (JKA units) leaves its sky open: a
// stacked arena 30000 units up blocks a sliver of sky, not all of it.
const JKA_WATER_COVER_REACH: f32 = 2048.0;

// The map-wide cover field (two lowest drawn undersides per texel, see the
// client's weather/field.rs `build_sky_cover`). One nearest load, independent
// of camera/PVS, and no interpolation across rooms. True when the nearest
// underside above `height` (JKA units) lies within the reach.
fn jka_water_covered(grid: vec2<f32>, height: f32) -> bool {
    if jka_boundary.sky_uv.z <= 0.0 { return false; }
    let uv = (grid * jka_boundary.scale.x - jka_boundary.sky_uv.xy) * jka_boundary.sky_uv.zw;
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return false; }
    let cover = textureLoad(jka_sky_roof, vec2<i32>(uv * vec2<f32>(textureDimensions(jka_sky_roof))), 0).xy;
    let above = select(cover.y, cover.x, cover.x > height);
    return above > height && above < height + JKA_WATER_COVER_REACH;
}

fn jka_water_sky_admission(grid: vec2<f32>) -> f32 {
    if jka_water_is_admitted_exterior(grid) { return 1.0; }
    return select(1.0, 0.0, jka_water_covered(grid, jka_boundary.sky_plane.x + 8.0));
}
fn jka_water_sun_admission(grid: vec2<f32>) -> f32 {
    return jka_water_sky_admission(grid);
}

fn jka_water_column_contains(position: vec3<f32>) -> bool {
    return (jka_boundary.depth.y < 0.5 || position.y >= jka_boundary.depth.x)
        && jka_water_contains(position.xz);
}

fn jka_water_contains(grid: vec2<f32>) -> bool {
    // Diagnostic modes are runtime uniform gates (no change to the upstream shader).
    if jka_boundary.counts.w == 2u { return true; }
    let p = grid * jka_boundary.scale.x;
    let bounds = jka_boundary.bounds;
    if any(p < bounds.xy) || any(p > bounds.zw) {
        // Exterior strips and corners need the same sky contacts as JKA.
        var found_x = false;
        var found_z = false;
        let xs = select(select(0u, 2u, p.x > bounds.z), 1u, p.x < bounds.x);
        let zs = select(select(0u, 4u, p.y > bounds.w), 3u, p.y < bounds.y);
        let xc = select(bounds.z, bounds.x, xs == 1u);
        let zc = select(bounds.w, bounds.y, zs == 3u);
        for (var i = 0u; i < jka_boundary.counts.y; i += 1u) {
            let s = jka_boundary.sky[i];
            let side = u32(s.w);
            if ((side == 1u && p.x <= s.x + 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 2u && p.x >= s.x - 2.0 && p.y >= s.y && p.y <= s.z)
                || (side == 3u && p.y <= s.x + 2.0 && p.x >= s.y && p.x <= s.z)
                || (side == 4u && p.y >= s.x - 2.0 && p.x >= s.y && p.x <= s.z)) {
                return true;
            }
            if side == xs && zc >= s.y - 2.0 && zc <= s.z + 2.0 { found_x = true; }
            if side == zs && xc >= s.y - 2.0 && xc <= s.z + 2.0 { found_z = true; }
        }
        return xs != 0u && zs != 0u && found_x && found_z;
    }
    let uv = clamp((p - bounds.xy) / max(bounds.zw - bounds.xy, vec2<f32>(1e-4)),
        vec2<f32>(0.0), vec2<f32>(0.999999));
    if jka_boundary.counts.z != 0u {
        let xy = vec2<u32>(floor(uv * 32.0));
        let row = jka_boundary.pvs[xy.y >> 2u][xy.y & 3u];
        if (row & (1u << xy.x)) == 0u { return false; }
    }
    if jka_boundary.counts.w == 1u || jka_boundary.counts.x == 0u { return true; }
    let xy = vec2<u32>(floor(uv * 8.0));
    let tile = xy.y * 8u + xy.x;
    let code = (jka_boundary.tiles[tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if code == 1u { return false; }
    if code == 2u { return true; }
    let tolerance = jka_boundary.scale.y;
    for (var i = 0u; i < jka_boundary.counts.x; i += 1u) {
        if jka_boundary.counts.w == 3u {
            let word = tile * 8u + (i >> 5u);
            if (jka_boundary.candidates[word >> 2u][word & 3u] & (1u << (i & 31u))) == 0u { continue; }
        }
        let t0 = jka_boundary.triangles[i * 2u];
        let t1 = jka_boundary.triangles[i * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        if any(p < min(a, min(b, c)) - vec2<f32>(tolerance))
            || any(p > max(a, max(b, c)) + vec2<f32>(tolerance)) { continue; }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1e-4);
        if all(vec3<f32>(e0, e1, e2) >= vec3<f32>(-tolerance))
            || all(vec3<f32>(e0, e1, e2) <= vec3<f32>(tolerance)) { return true; }
    }
    return false;
}
