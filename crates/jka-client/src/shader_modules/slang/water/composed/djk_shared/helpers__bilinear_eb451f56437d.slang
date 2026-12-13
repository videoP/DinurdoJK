



float bilinear(float2 unit, uint channel) {
    let size = float2(params.dimensions.xy);
    let at = clamp(unit * size - 0.5, float2(0.0), size - 1.0);
    let cell = int2(floor(at));
    let f = at - float2(cell);
    let upper = clamp_cell(cell + int2(1));
    let a = read_water(cell)[channel];
    let b = read_water(int2(upper.x, cell.y))[channel];
    let c = read_water(int2(cell.x, upper.y))[channel];
    let d = read_water(upper)[channel];
    let bottom = a + f.x * (b - a);
    let top = c + f.x * (d - c);
    return bottom + f.y * (top - bottom);
}
