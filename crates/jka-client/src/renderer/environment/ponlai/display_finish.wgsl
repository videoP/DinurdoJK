// Direct translation of Ponlai PipelineDisplay.ts finish (SDR, default island
// grain=0, no upscaler). Input is already BT.709 codes, not linear radiance.
// sRGB attachment compensation is a native engine ABI adaptation only.
struct Finish { gamma:f32, calibration:u32, size:vec2<u32> }
@group(0) @binding(0) var<uniform> settings:Finish;
@group(0) @binding(1) var graded:texture_2d<f32>;
@group(0) @binding(2) var noise:texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let xy=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.))[i];
    return vec4<f32>(xy,0.,1.);
}
fn calibration_mark(at:vec2<f32>,size:vec2<f32>)->f32 {
    let r=length(at-size*0.5)/(size.y*0.04);
    let px=1./(size.y*0.04);
    let disc=1.-smoothstep(0.4-px,0.4+px,r);
    let ring=smoothstep(0.75-px,0.75+px,r)*(1.-smoothstep(1.-px,1.+px,r));
    return max(disc,ring);
}
fn finish_codes(pixel:vec4<f32>)->vec3<f32> {
    let p=vec2<i32>(floor(pixel.xy));
    var s=textureLoad(graded,p,0).rgb;
    if settings.calibration==1u { s=vec3<f32>(calibration_mark(pixel.xy,vec2<f32>(settings.size))*0.04); }
    if settings.gamma!=1. { s=pow(max(s,vec3<f32>(0.)),vec3<f32>(settings.gamma)); }
    let n=textureLoad(noise,p & vec2<i32>(63),0).r;
    return s+vec3<f32>((n-0.5)/255.);
}
fn srgb_decode(c:vec3<f32>)->vec3<f32> {
    let s=clamp(c,vec3<f32>(0.),vec3<f32>(1.));
    return select(pow((s+0.055)/1.055,vec3<f32>(2.4)),s/12.92,s<=vec3<f32>(0.04045));
}
@fragment fn finish_unorm(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    return vec4<f32>(finish_codes(pixel),1.);
}
@fragment fn finish_srgb(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    return vec4<f32>(srgb_decode(finish_codes(pixel)),1.);
}
