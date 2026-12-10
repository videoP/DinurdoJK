// Wicked's R16G16_FLOAT atlas, four by four texels per surfel.
@group(0) @binding(9) var moments_atlas: texture_2d<f32>;
@group(0) @binding(11) var moments_sampler: sampler;
@group(0) @binding(31) var moments_storage: texture_storage_2d<rg16float, read_write>;

fn moment_tile(id: u32) -> vec2<u32> {
    return vec2<u32>(id % MOMENT_TILES, id / MOMENT_TILES) * MOMENT_RES;
}

fn moment_texel(id: u32, lane: u32) -> vec2<i32> {
    return vec2<i32>(moment_tile(id) + vec2<u32>(lane % MOMENT_RES, lane / MOMENT_RES));
}

fn load_moment(id: u32, lane: u32) -> vec2<f32> {
    return textureLoad(moments_storage, moment_texel(id, lane)).xy;
}

fn store_moment(id: u32, lane: u32, value: vec2<f32>) {
    textureStore(moments_storage, moment_texel(id, lane), vec4<f32>(value, 0, 0));
}

fn filter_moment(id: u32, pixel: vec2<f32>) -> vec2<f32> {
    let uv = (vec2<f32>(moment_tile(id)) + pixel) / f32(MOMENT_TILES * MOMENT_RES);
    return textureSampleLevel(moments_atlas, moments_sampler, uv, 0.0).xy;
}
