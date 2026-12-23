// Use the same half2 representation on adapters without RG16Float
// read/write storage textures. Reproduce the atlas filter inside each tile.
@group(0) @binding(9) var<storage, read_write> moments_buffer: array<u32>;

fn load_moment(id: u32, lane: u32) -> vec2<f32> {
    return unpack2x16float(moments_buffer[id * 16u + lane]);
}

fn store_moment(id: u32, lane: u32, value: vec2<f32>) {
    moments_buffer[id * 16u + lane] = pack2x16float(value);
}

fn filter_moment(id: u32, pixel: vec2<f32>) -> vec2<f32> {
    let texel = pixel - 0.5;
    let lo = vec2<u32>(floor(texel));
    let hi = min(lo + vec2<u32>(1), vec2<u32>(MOMENT_RES - 1u));
    let f = fract(texel);
    let a = mix(load_moment(id, lo.y * MOMENT_RES + lo.x), load_moment(id, lo.y * MOMENT_RES + hi.x), f.x);
    let b = mix(load_moment(id, hi.y * MOMENT_RES + lo.x), load_moment(id, hi.y * MOMENT_RES + hi.x), f.x);
    return mix(a, b, f.y);
}
