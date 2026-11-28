// Single-layer Lava_Sparse adaptation of ocean_lod_snapshot.wgsl. The
// periodic normalized UV and linear-filtered downsample are unchanged.
@group(0) @binding(0) var tile: texture_2d<f32>;
@group(0) @binding(1) var tile_sampler: sampler;
@group(0) @binding(2) var snapshot: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let extent = textureDimensions(snapshot);
    if (any(gid.xy >= extent)) { return; }
    let uv = (vec2<f32>(gid.xy) + vec2<f32>(0.5)) / vec2<f32>(extent);
    textureStore(snapshot, vec2<i32>(gid.xy), textureSampleLevel(tile, tile_sampler, uv, 0.0));
}
