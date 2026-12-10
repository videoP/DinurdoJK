// Draw the exact animated, inflated capsule buffer used by the shadow pass.
// X-ray lines deliberately ignore scene depth, so hidden joints are inspectable.
struct CameraData { inv_view_proj: mat4x4<f32>, eye: vec4<f32>, view_proj: mat4x4<f32>, tile: vec4<u32> };
struct Capsule { a: vec4<f32>, b: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: CameraData;
@group(0) @binding(2) var<storage,read> capsules: array<Capsule>;
const PI: f32 = 3.141592653589793;
@vertex fn vs_main(@builtin(vertex_index) vertex:u32,@builtin(instance_index) instance:u32)->@builtin(position) vec4<f32> {
    let c=capsules[instance]; let a=c.a.xyz; let b=c.b.xyz; let r=c.a.w;
    let ab=b-a; let len=length(ab);
    var axis=vec3<f32>(0,1,0);
    if len>1e-6 { axis=ab/len; }
    let ref_axis=select(vec3<f32>(0,1,0),vec3<f32>(1,0,0),abs(axis.y)>0.9);
    let u=normalize(cross(axis,ref_axis)); let v=cross(axis,u);
    let line=vertex/2u; let end=vertex%2u;
    var pos:vec3<f32>;
    if line<32u {
        // Two equator rings, 16 segments each.
        let center=select(a,b,line>=16u);
        let angle=2.0*PI*f32(line%16u+end)/16.0;
        pos=center+r*(cos(angle)*u+sin(angle)*v);
    } else if line<36u {
        // Four axial lines connecting the equators.
        let angle=0.5*PI*f32(line-32u);
        pos=select(a,b,end==1u)+r*(cos(angle)*u+sin(angle)*v);
    } else {
        // Two meridian semicircles per cap, eight segments each.
        let cap=(line-36u)/8u;
        let angle=PI*f32((line-36u)%8u+end)/8.0;
        let center=select(a,b,cap>=2u);
        let pole=select(-axis,axis,cap>=2u);
        let lateral=select(u,v,cap%2u==1u);
        pos=center+r*(cos(angle)*lateral+sin(angle)*pole);
    }
    return camera.view_proj*vec4<f32>(pos,1.0);
}
@fragment fn fs_main()->@location(0) vec4<f32> { return vec4<f32>(0.1,1.0,0.35,1.0); }
