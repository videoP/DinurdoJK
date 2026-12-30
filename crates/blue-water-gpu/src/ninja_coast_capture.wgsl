// Coast variant of ninja_ocean_capture.wgsl: same contact and eye height passes,
// heights from the private Coast WPO (terrain-aligned surface).
struct CaptureParams {
    domain: vec4<f32>, // centre xz, extent, absolute plane m
    eye_time: vec4<f32>, // relative eye x/y/z and material game time
    config: vec4<f32>, // x contact count
    frame: vec4<f32>, // RVT clamp (UE cm), solver SimZ datum (UE cm), flat mesh Z (UE cm)
};
@group(0) @binding(0) var<uniform> capture: CaptureParams;
@group(0) @binding(2) var<storage,read> contact_points: array<vec4<f32>>;
@group(0) @binding(3) var<storage,read_write> contact_flags: array<u32>;
@group(0) @binding(4) var previous_vd: texture_2d<f32>;
@group(0) @binding(5) var previous_pd: texture_2d<f32>;
@group(0) @binding(6) var previous_painter: texture_2d<f32>;
@group(0) @binding(7) var terrain: texture_2d<f32>;
@group(0) @binding(8) var tile1: texture_2d<f32>;
@group(0) @binding(9) var tile2: texture_2d<f32>;
@group(0) @binding(10) var clamp_sampler: sampler;
@group(0) @binding(11) var repeat_sampler: sampler;
fn capture_uv(xz:vec2<f32>) -> vec2<f32> {
    let d=(xz-capture.domain.xy)/capture.domain.z;
    return vec2<f32>(d.x,-d.y)+0.5;
}
fn capture_cm(p:vec3<f32>)->vec3<f32> {
    return vec3<f32>(p.x*100.0,-p.z*100.0,p.y*100.0+capture.frame.x);
}
// Surface height (m) above the plane at `world_xz`: `ninja_displacement`'s, without its
// horizontal offset (as Ocean2).
fn capture_height(world_xz:vec2<f32>)->f32 {
    let uv=capture_uv(world_xz);
    let share=(1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5))))
        * (1.0-smoothstep(25.0,45.0,abs(capture.eye_time.y)));
    if share<=0.0 {return 0.0;}
    let f=NinjaCoastFrame(capture.frame.x,capture.frame.y);
    let mesh=vec3<f32>(world_xz.x*100.0,-world_xz.y*100.0,capture.frame.z);
    let wpo=ninja_coast_wpo_cm(previous_vd,previous_pd,previous_painter,terrain,tile1,tile2,clamp_sampler,
        repeat_sampler,uv,mesh,capture_cm(capture.eye_time.xyz),capture.eye_time.w,f);
    var rise=mesh.z+wpo.z-f.clamp_cm;
    let bed=textureSampleLevel(terrain,clamp_sampler,uv,0.0);
    if bed.w>0.5 && bed.x>250.0 {rise=min(rise,-100.0);}
    return rise*0.01*share;
}
@compute @workgroup_size(64)
fn contacts(@builtin(global_invocation_id) id:vec3<u32>) {
    if id.x>=u32(capture.config.x) {return;}
    let p=contact_points[id.x];
    let h=capture_height(p.xy);
    contact_flags[id.x]=select(0u,1u,p.z<=h && h<=p.w);
}
@group(1) @binding(0) var<storage,read_write> eye_result:array<vec4<f32>,2>;
@compute @workgroup_size(1)
fn eye_height() {
    let h=capture_height(capture.eye_time.xz);
    eye_result[1]=vec4<f32>(h,0.0,1.0,0.0);
}
