// Heights in the same fixed native-metre domain as the rendered field.
struct CaptureParams {
    domain: vec4<f32>, // centre xz, extent, absolute plane m
    eye_time: vec4<f32>, // relative eye x/y/z and material game time
    config: vec4<f32>, // x contact count
};
@group(0) @binding(0) var<uniform> capture: CaptureParams;
@group(0) @binding(2) var<storage,read> contact_points: array<vec4<f32>>;
@group(0) @binding(3) var<storage,read_write> contact_flags: array<u32>;
@group(0) @binding(4) var previous_pd: texture_2d<f32>;
@group(0) @binding(5) var tile1: texture_2d<f32>;
@group(0) @binding(6) var tile2: texture_2d<f32>;
@group(0) @binding(7) var clamp_sampler: sampler;
@group(0) @binding(8) var repeat_sampler: sampler;
fn capture_uv(xz:vec2<f32>) -> vec2<f32> {
    let d=(xz-capture.domain.xy)/capture.domain.z;
    return vec2<f32>(d.x,-d.y)+0.5;
}
fn capture_cm(p:vec3<f32>)->vec3<f32> {
    return vec3<f32>(p.x,-p.z,p.y+capture.domain.w)*100.0;
}
fn capture_height(world_xz:vec2<f32>)->f32 {
    let uv=capture_uv(world_xz);
    let share=1.0-smoothstep(0.45,0.5,max(abs(uv.x-0.5),abs(uv.y-0.5)));
    let wpo=ninja_ocean_wpo_cm(previous_pd,tile1,tile2,clamp_sampler,repeat_sampler,
        uv,capture_cm(vec3<f32>(world_xz.x,0.0,world_xz.y)),capture_cm(capture.eye_time.xyz),vec3<f32>(0.0,0.0,1.0),capture.eye_time.w,share);
    return wpo.z*0.01;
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
