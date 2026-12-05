// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section hash_u32
fn hash_u32(x0: u32) -> u32 {
    var x = x0;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

fn hash01(seed: u32) -> f32 {
    return f32(hash_u32(seed) & 0x00ffffffu) / 16777215.0;
}
// @djk-endsection

// @djk-section hash12
fn hash12(x: vec2<f32>) -> f32 {
    var p = bitcast<vec2<u32>>(x);
    p = vec2<u32>(1103515245u) * ((p >> vec2<u32>(1u)) ^ p.yx);
    let h32 = 1103515245u * (p.x ^ (p.y >> 3u));
    let n = h32 ^ (h32 >> 16u);
    return f32(n) * (1.0 / 4294967295.0);
}
// @djk-endsection
