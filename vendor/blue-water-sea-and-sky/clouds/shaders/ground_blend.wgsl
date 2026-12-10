// Crossfade of the cloud ground shadow map (`ground_cache.rs`): the receivers' map becomes the previous snapshot
// mixed toward the freshly baked one. Both lie in the clouds' drifting frame, so texels match one to one.

@group(0) @binding(0) var previous_map: texture_2d<f32>;
@group(0) @binding(1) var next_map: texture_2d<f32>;
@group(0) @binding(2) var display_map: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<uniform> amount: vec4<f32>;

@compute @workgroup_size(8, 8, 1)
fn ground_blend(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(display_map)) {
        return;
    }
    let p = vec2<i32>(id.xy);
    textureStore(display_map, p, mix(textureLoad(previous_map, p, 0), textureLoad(next_map, p, 0), amount.x));
}
