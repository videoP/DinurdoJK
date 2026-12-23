// @djk-section column
// Negative B selects an adaptive height tile. Puddle scores share A.
fn weather_scores(t: vec4<f32>) -> vec2<f32> {
    if (t.z >= 0.0) { return t.zw; }
    let packed = u32(t.w);
    return vec2<f32>(f32(packed & 4095u), f32(packed >> 12u)) / 4095.0;
}

fn weather_quad(field: texture_2d<f32>, code: u32, cell: vec2<u32>, side: u32, width: u32) -> vec4<f32> {
    let offset = (code >> 2u) + (cell.y / 2u) * (side / 2u) + cell.x / 2u;
    let stride = max(width / 2u, 1u);
    return textureLoad(field, vec2<i32>(i32(offset % stride), i32(offset / stride)), 1);
}

// Blocker height and relative sample pitch.
fn weather_column(field: texture_2d<f32>, t: vec4<f32>, p: vec2<f32>, width: u32) -> vec2<f32> {
    var top = t.x;
    var scale = 1.0;
    if (t.z < 0.0) {
        let code = u32(-t.z) - 1u;
        let side = 2u << (code & 3u);
        let subcell = vec2<u32>(fract(p) * f32(side));
        let lane = (subcell.y & 1u) * 2u + (subcell.x & 1u);
        top = weather_quad(field, code, subcell, side, width)[lane];
        scale /= f32(side);
    }
    return vec2<f32>(top, scale);
}
// @djk-endsection
