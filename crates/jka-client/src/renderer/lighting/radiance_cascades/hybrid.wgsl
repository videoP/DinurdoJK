// Receiver-only composition. Never feeds either transport history.
struct Luxel { position_page: vec4<f32>, normal_xy: vec4<f32> }
struct Window { start: u32, count: u32, pad: vec2<u32> }
@group(0) @binding(0) var a: texture_2d_array<f32>;
@group(0) @binding(1) var b: texture_2d_array<f32>;
@group(0) @binding(2) var dst: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(3) var<storage, read> records: array<Luxel>;
@group(0) @binding(4) var<uniform> window: Window;
fn merge(p: vec3<i32>) {
    let x = textureLoad(a, p.xy, p.z, 0);
    let y = textureLoad(b, p.xy, p.z, 0);
    textureStore(dst, p.xy, p.z, vec4<f32>(min(x.rgb+y.rgb, vec3<f32>(65504.0)), max(x.a,y.a)));
}
@compute @workgroup_size(8,8,1)
fn full(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    merge(vec3<i32>(id));
}
@compute @workgroup_size(64)
fn incremental(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= window.count { return; }
    let rec = records[window.start+id.x];
    let xy = bitcast<u32>(rec.normal_xy.w);
    merge(vec3<i32>(i32(xy & 65535u), i32(xy >> 16u), i32(bitcast<u32>(rec.position_page.w))));
}
@group(0) @binding(5) var volume_a: texture_3d<f32>;
@group(0) @binding(6) var volume_b: texture_3d<f32>;
@group(0) @binding(7) var volume_dst: texture_storage_3d<rgba16float, write>;
@compute @workgroup_size(4,4,4)
fn pack_volume(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(volume_a);
    if any(id >= dims) { return; }
    textureStore(volume_dst, vec3<i32>(id), textureLoad(volume_a, vec3<i32>(id),0));
    textureStore(volume_dst, vec3<i32>(id + vec3<u32>(dims.x,0,0)), textureLoad(volume_b, vec3<i32>(id),0));
}
@group(0) @binding(8) var clear_dst: texture_storage_3d<rgba16float, write>;
@compute @workgroup_size(4,4,4)
fn clear_volume(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id >= textureDimensions(clear_dst)) { return; }
    textureStore(clear_dst, vec3<i32>(id), vec4<f32>(0.0));
}
