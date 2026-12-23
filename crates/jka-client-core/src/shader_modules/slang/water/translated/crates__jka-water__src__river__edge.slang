// WP04 translated source fragment: crates/jka-water/src/river/edge.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.










float4 river_edge_bspline(float t) {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return float4(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}
float river_edge_wet(float4 s) { return select(s.y > 1e-8, 1.0, 0.0); }

float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3) {
    let wx = river_edge_bspline(f.x);
    return dot(river_edge_bspline(f.y), float4(dot(wx, r0), dot(wx, r1), dot(wx, r2), dot(wx, r3)));
}


float river_edge_load(Texture2D<float4> grid, int2 cell) {
    if (any(cell < int2(0)) || any(cell >= int2(wp_dims(grid, 0)))) { return 0.0; }
    return river_edge_wet(wp_load(grid, cell, 0));
}
float4 river_edge_row(Texture2D<float4> grid, int2 cell) {
    return float4(river_edge_load(grid, cell + int2(-1, 0)), river_edge_load(grid, cell),
        river_edge_load(grid, cell + int2(1, 0)), river_edge_load(grid, cell + int2(2, 0)));
}
float river_edge_coverage(Texture2D<float4> grid, float2 uv) {
    let position = uv * float2(wp_dims(grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_load(grid, cell) + river_edge_load(grid, cell + int2(1, 0))
        + river_edge_load(grid, cell + int2(0, 1)) + river_edge_load(grid, cell + int2(1, 1));
    if (inner > 3.5) { return 1.0; }
    if (inner < 0.5) { return 0.0; }
    return river_edge_blend(position - float2(cell), river_edge_row(grid, cell + int2(0, -1)),
        river_edge_row(grid, cell), river_edge_row(grid, cell + int2(0, 1)), river_edge_row(grid, cell + int2(0, 2)));
}

float river_edge_depth(Texture2D<float4> grid, float2 uv, float depth) {
    return select(river_edge_coverage(grid, uv) >= 0.5, depth, 0.0);
}


