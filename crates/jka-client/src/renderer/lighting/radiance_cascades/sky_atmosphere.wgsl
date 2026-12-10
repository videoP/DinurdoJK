// Snapshot the native PMREM's sharp CubeUV level in RC's equirectangular
// convention. Port of naval_sky::environment cube_uv_face/cube_uv_texel
// restricted to mip max (no blur or synthetic lower-hemisphere ocean).
struct Environment {
    texel_size: vec2<f32>, max_mip: f32, generation: f32,
    light_direction: vec3<f32>, light_intensity: f32,
    light_color: vec3<f32>, night: f32,
    sun_direction: vec3<f32>, moon_phase: f32,
    moon_direction: vec3<f32>, moon_illumination: f32,
}
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var atlas_sampler: sampler;
@group(0) @binding(2) var<uniform> env: Environment;
const PI:f32 = 3.141592653589793;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let p=vec2<f32>(f32((i<<1u)&2u),f32(i&2u));
    return vec4<f32>(p*2.0-1.0,0.0,1.0);
}
fn sample_atmosphere(d:vec3<f32>)->vec3<f32> {
    let a=abs(d);
    var face=0.0;
    var uv=vec2<f32>(0.0);
    if a.x>a.z && a.x>a.y {
        if d.x>0.0 { face=0.0; uv=vec2(d.z,d.y)/a.x; }
        else { face=3.0; uv=vec2(-d.z,d.y)/a.x; }
    } else if a.z>a.y && a.z>=a.x {
        if d.z>0.0 { face=2.0; uv=vec2(-d.x,d.y)/a.z; }
        else { face=5.0; uv=vec2(d.x,d.y)/a.z; }
    } else {
        if d.y>0.0 { face=1.0; uv=vec2(-d.x,-d.z)/a.y; }
        else { face=4.0; uv=vec2(-d.x,d.z)/a.y; }
    }
    let size=exp2(env.max_mip);
    uv=(uv*0.5+0.5)*(size-2.0)+1.0;
    if face>2.0 { uv.y+=size; face-=3.0; }
    uv.x+=face*size;
    return max(textureSampleLevel(atlas,atlas_sampler,uv*env.texel_size,0.0).rgb,vec3(0.0));
}
@fragment fn fs(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let uv=pixel.xy/vec2<f32>(512.0,256.0);
    let phi=(uv.x-0.5)*2.0*PI;
    let theta=uv.y*PI;
    let d=vec3<f32>(sin(theta)*cos(phi),cos(theta),sin(theta)*sin(phi));
    if d.y<=0.0 { return vec4<f32>(0.0,0.0,0.0,1.0); }
    return vec4<f32>(sample_atmosphere(d),1.0);
}
