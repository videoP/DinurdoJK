
float3 star_in_cell(float face, float2 cell, float2 local, float row, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let at = int2(float2(face * (n + 1.0) + cell.x, cell.y + row));
    var texel = djk_load(star_grid, at, 0);
    var result = star_of(texel, local, uv, direction, pixel);
    for (var layer = 1; layer < STAR_LAYERS && texel.w >= STAR_MORE_FROM; layer++) {
        texel = djk_load(star_grid, at + int2(0, layer * STAR_LAYER_ROWS), 0);
        result += star_of(texel, local, uv, direction, pixel);
    }
    return result;
}

float3 stars(float3 galactic, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let g = galactic;
    let a = abs(g);
    let x_major = a.x >= a.y && a.x >= a.z;
    let y_major = !x_major && a.y >= a.z;
    let major = select(x_major, a.x, select(y_major, a.y, a.z));
    let face = select(x_major, select(g.x >= 0.0, 0.0, 1.0), select(y_major, select(g.y >= 0.0, 2.0, 3.0), select(g.z >= 0.0, 4.0, 5.0)));
    let uv = select(x_major, g.yz, select(y_major, g.zx, g.xy)) / major;
    let grid = (float2(star_warp(uv.x), star_warp(uv.y)) + 1.0) * (n / 2.0);

    let whole = min(floor(grid), float2(n - 1.0));
    let in_whole = grid - whole;
    var result = star_in_cell(face, whole, in_whole, 0.0, uv, direction, pixel);
    let shifted = grid + 0.5;
    let half = floor(shifted);
    let in_half = shifted - half;
    result += star_in_cell(face, half, in_half, n + 1.0, uv, direction, pixel);
    result += star_in_cell(face, float2(half.x, whole.y), float2(in_half.x, in_whole.y), (n + 1.0) * 2.0, uv, direction, pixel);
    result += star_in_cell(face, float2(whole.x, half.y), float2(in_whole.x, in_half.y), (n + 1.0) * 3.0, uv, direction, pixel);
    return result * sky.star_gain;
}
