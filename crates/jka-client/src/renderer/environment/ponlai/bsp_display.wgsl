// Reversed-Z BSP admission. SDR cube already contains original BT.709 display codes.
struct Camera { vp:mat4x4<f32>, inverse_vp:mat4x4<f32>, viewport_read_sdr:vec4<f32>, balance0:vec4<f32>, balance1:vec4<f32>, balance2:vec4<f32>, desaturate_cool:vec4<f32> }
@group(0) @binding(0) var<uniform> camera:Camera;
@group(0) @binding(1) var sky:texture_cube<f32>;
@group(0) @binding(2) var sky_sampler:sampler;
@group(0) @binding(3) var noise:texture_2d<f32>;
fn srgb_decode(c:vec3<f32>)->vec3<f32> {
    let s=clamp(c,vec3<f32>(0.),vec3<f32>(1.));
    return select(pow((s+0.055)/1.055,vec3<f32>(2.4)),s/12.92,s<=vec3<f32>(0.04045));
}
@vertex fn sky_mask(@location(0) position:vec3<f32>)->@builtin(position) vec4<f32>{
    var clip=camera.vp*vec4<f32>(position,1.0);clip.z=0.0;return clip;
}
@fragment fn sky_color(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{
    let ndc=vec2<f32>(2.0*pixel.x/camera.viewport_read_sdr.x-1.0,1.0-2.0*pixel.y/camera.viewport_read_sdr.y);
    let a=camera.inverse_vp*vec4<f32>(ndc,0.75,1.0);let b=camera.inverse_vp*vec4<f32>(ndc,0.25,1.0);
    let direction=normalize(b.xyz/b.w-a.xyz/a.w);
    var rgb=textureSampleLevel(sky,sky_sampler,direction,0.0).rgb*camera.viewport_read_sdr.z;
    if camera.viewport_read_sdr.w>0.5 {
        let n=textureLoad(noise,vec2<i32>(floor(pixel.xy)) & vec2<i32>(63),0).r;
        rgb=clamp(rgb+vec3<f32>((n-0.5)/255.),vec3<f32>(0.),vec3<f32>(1.));
        if camera.viewport_read_sdr.w>1.5 {rgb=srgb_decode(rgb);}
    } else {
        // HDR: display-grade's desaturation (cool share read through the white balance), then the balance.
        let balance=mat3x3<f32>(camera.balance0.xyz,camera.balance1.xyz,camera.balance2.xyz);
        let b=balance*rgb;
        let cool=smoothstep(camera.desaturate_cool.z,camera.desaturate_cool.w,(b.z-b.x)/max(max(max(b.x,b.y),b.z)-min(min(b.x,b.y),b.z),0.000001));
        rgb=rgb+(vec3<f32>(dot(rgb,vec3<f32>(0.2126,0.7152,0.0722)))-rgb)*(camera.desaturate_cool.x*mix(1.0,cool,camera.desaturate_cool.y));
        rgb=max(balance*rgb,vec3<f32>(0.0));
    }
    return vec4<f32>(rgb,1.0);
}
