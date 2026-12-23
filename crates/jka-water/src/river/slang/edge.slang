// Wet edge of the drawn sheet (not Unreal; shared by water, lava and slime surfaces).
// Wet where the cubic B-spline of the per-cell wet mask (depth > 1e-8) is at least 0.5,
// instead of wherever any bilinear corner is wet: that union of cell squares drew the
// shoreline as a staircase. Samples are cell-centred, as river_live_field's.
//
// The inner 2 x 2 weights sum to at least 5/6 per axis, so an all-wet inner quad is above
// 0.5 (>= 25/36) and an all-dry one below it (<= 11/36): only mixed quads read the 4 x 4
// ring. The contour never leaves the old wet region (an all-dry quad stays dry).

// Uniform cubic B-spline weights for cells -1..2 around the bilinear cell.
float4 river_edge_bspline(float t) {
    let s = 1.0 - t;
    let t2 = t * t;
    let t3 = t2 * t;
    return float4(s * s * s, 3.0 * t3 - 6.0 * t2 + 4.0, -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0, t3) / 6.0;
}

float river_edge_wet(float4 s) {
    return djk_select(0.0, 1.0, s.y > 1e-8);
}

// rows[j][i]: wet flags of cells (i - 1, j - 1) around the bilinear cell; f its fraction.
float river_edge_blend(float2 f, float4 r0, float4 r1, float4 r2, float4 r3) {
    let wx = river_edge_bspline(f.x);
    return dot(river_edge_bspline(f.y), float4(dot(wx, r0), dot(wx, r1), dot(wx, r2), dot(wx, r3)));
}

// Grid textures (field in .y), zero outside.
float river_edge_load(Texture2D<float4> grid, int2 cell) {
    if (any(cell < int2(0)) || any(cell >= int2(textureDimensions(grid, 0)))) { return 0.0; }
    return river_edge_wet(textureLoad(grid, cell, 0));
}

float4 river_edge_row(Texture2D<float4> grid, int2 cell) {
    return float4(river_edge_load(grid, cell + int2(-1, 0)), river_edge_load(grid, cell),
    river_edge_load(grid, cell + int2(1, 0)), river_edge_load(grid, cell + int2(2, 0)));
}

float river_edge_coverage(Texture2D<float4> grid, float2 uv) {
    let position = uv * float2(textureDimensions(grid, 0)) - float2(0.5);
    let cell = int2(floor(position));
    let inner = river_edge_load(grid, cell) + river_edge_load(grid, cell + int2(1, 0))
    + river_edge_load(grid, cell + int2(0, 1)) + river_edge_load(grid, cell + int2(1, 1));
    if (inner > 3.5) { return 1.0; }
    if (inner < 0.5) { return 0.0; }
    return river_edge_blend(position - float2(cell), river_edge_row(grid, cell + int2(0, -1)),
    river_edge_row(grid, cell), river_edge_row(grid, cell + int2(0, 1)), river_edge_row(grid, cell + int2(0, 2)));
}

// `depth` (the bilinear field depth at uv) where the smooth contour is wet, else 0.
float river_edge_depth(Texture2D<float4> grid, float2 uv, float depth) {
    return djk_select(0.0, depth, river_edge_coverage(grid, uv) >= 0.5);
}
