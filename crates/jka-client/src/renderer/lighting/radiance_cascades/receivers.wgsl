// Receiver reconstruction from the matching single-sample depth and octahedral
// normal prepass. Uses DinurdoJK's reverse-Z depth and pixel-centre convention.
struct Params { inverse_vp: mat4x4<f32>, size: vec2<u32>, dispatch_width: u32, stride: u32 };
struct Receiver { position: vec4<f32>, normal: vec4<f32> };
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var<storage,read_write> receivers: array<Receiver>;
fn decode_oct(e: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(e,1.0-abs(e.x)-abs(e.y));
    let t = max(-n.z,0.0);
    n.x += select(t,-t,n.x>=0.0);
    n.y += select(t,-t,n.y>=0.0);
    return normalize(n);
}
@compute @workgroup_size(64,1,1)
fn reconstruct(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x + id.y*params.dispatch_width;
    let grid=(params.size+vec2<u32>(params.stride-1u))/params.stride;
    if (i>=grid.x*grid.y) { return; }
    // Preserve the full-resolution pixel centres sampled by Wicked's spawn.
    let pixel = vec2<u32>(i%grid.x,i/grid.x)*params.stride;
    if (any(textureDimensions(depth)!=params.size) || any(textureDimensions(normals,0)!=params.size)) {
        receivers[i]=Receiver(vec4<f32>(0),vec4<f32>(0)); return;
    }
    let d = textureLoad(depth,vec2<i32>(pixel),0);
    let e = textureLoad(normals,vec2<i32>(pixel),0).xy;
    if (!(d>0.0 && d<=1.0 && all(abs(e)<=vec2<f32>(1.0)))) {
        receivers[i]=Receiver(vec4<f32>(0),vec4<f32>(0)); return;
    }
    let uv = (vec2<f32>(pixel)+0.5)/vec2<f32>(params.size);
    let h = params.inverse_vp*vec4<f32>(2.0*uv.x-1.0,1.0-2.0*uv.y,d,1.0);
    if (!(abs(h.w)>1e-12)) { receivers[i]=Receiver(vec4<f32>(0),vec4<f32>(0)); return; }
    receivers[i]=Receiver(vec4<f32>(h.xyz/h.w,1.0),vec4<f32>(decode_oct(e),0.0));
}
