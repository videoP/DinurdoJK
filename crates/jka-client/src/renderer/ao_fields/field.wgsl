// Nathan Reed, GDC 2012, AO Fields: directional cone evaluation and sample bias.
// Final-depth receiver normal reconstruction is a DinurdoJK forward-renderer adaptation.
struct Params {
    inverse_view: mat4x4<f32>,
    world_to_local: mat4x4<f32>,
    local_to_world: mat4x4<f32>,
    minimum: vec4<f32>,
    extent: vec4<f32>,
    dims_strength: vec4<f32>,
    screen: vec4<f32>,
};
@group(0) @binding(0) var<uniform> p: Params;
// DEPTH_DECL
@group(1) @binding(0) var field: texture_3d<f32>;
@group(1) @binding(1) var linear_sampler: sampler;
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let xy=vec2<f32>(f32((i<<1u)&2u),f32(i&2u));
    return vec4<f32>(xy*vec2<f32>(2.,-2.)+vec2<f32>(-1.,1.),0.,1.);
}
fn depth_at(pixel:vec2<i32>)->f32 {
    let q=clamp(pixel,vec2<i32>(0),vec2<i32>(p.screen.xy)-vec2<i32>(1));
    // DEPTH_LOAD
}
fn world_at(pixel:vec2<i32>,d:f32)->vec3<f32> {
    let q=clamp(pixel,vec2<i32>(0),vec2<i32>(p.screen.xy)-vec2<i32>(1));
    let uv=(vec2<f32>(q)+0.5)/p.screen.xy;
    let h=p.inverse_view*vec4<f32>(uv*vec2<f32>(2.,-2.)+vec2<f32>(-1.,1.),d,1.);
    return h.xyz/h.w;
}
fn gradient(pixel:vec2<i32>,delta:vec2<i32>,d:f32,c:vec3<f32>)->vec3<f32> {
    let a=depth_at(pixel-delta); let b=depth_at(pixel+delta);
    if a>0. && (b<=0. || abs(a-d)<abs(b-d)) {return c-world_at(pixel-delta,a);}
    if b>0. {return world_at(pixel+delta,b)-c;}
    return vec3<f32>(0.);
}
@fragment fn fs_main(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32> {
    let pixel=vec2<i32>(pos.xy); let d=depth_at(pixel);
    if d<=0. {discard;}
    let world=world_at(pixel,d);
    let local=(p.world_to_local*vec4<f32>(world,1.)).xyz;
    let uvw=(local-p.minimum.xyz)/p.extent.xyz;
    if any(uvw<vec3<f32>(0.)) || any(uvw>vec3<f32>(1.)) {discard;}
    let dx=gradient(pixel,vec2<i32>(1,0),d,world);
    let dy=gradient(pixel,vec2<i32>(0,1),d,world);
    // Screen Y grows down; cross(dy,dx) faces the viewer.
    let cross_n=cross(dy,dx);
    if dot(cross_n,cross_n)<1e-14 {discard;}
    let n=normalize(cross_n);
    let local_n=normalize((transpose(p.local_to_world)*vec4<f32>(n,0.)).xyz);
    // Receiver-normal bias in voxels (slide 25). GLM uses a smaller
    // bias to retain nearby limb occlusion; MD3/inline retain half a voxel.
    let uv_bias=uvw+p.screen.z*local_n/p.dims_strength.xyz;
    let cone=textureSampleLevel(field,linear_sampler,uv_bias,0.);
    let w=cone.a;
    let raw=(p.local_to_world*vec4<f32>(cone.rgb*2.-1.,0.)).xyz;
    let dir=raw*inverseSqrt(max(dot(raw,raw),1e-10));
    let ao=1.-p.dims_strength.w*w*clamp(dot(n,dir)/(2.*max(w,1e-6))+0.5,0.,1.);
    return vec4<f32>(vec3<f32>(clamp(ao,0.,1.)),1.);
}
