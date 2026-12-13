// Reversed-Z BSP admission. SDR cube already contains original BT.709 display codes.
struct Camera { vp:mat4x4<f32>, inverse_vp:mat4x4<f32>, viewport_read_sdr:vec4<f32>, balance0:vec4<f32>, balance1:vec4<f32>, balance2:vec4<f32>, desaturate_cool:vec4<f32> }
@group(0) @binding(0) var<uniform> camera:Camera;
@group(0) @binding(1) var sky:texture_2d_array<f32>;
@group(0) @binding(2) var sky_sampler:sampler;
@group(0) @binding(3) var noise:texture_2d<f32>;
@group(0) @binding(4) var sky_down:texture_2d<f32>;
// Five upper faces, in WGPU cube order with -Y omitted, matching FaceCamera.
fn sample_upper(d:vec3<f32>)->vec3<f32>{
    let a=abs(d);var uv:vec2<f32>;var layer:i32;
    if a.x>=a.y && a.x>=a.z {
        if d.x>=0.0 {uv=vec2<f32>(-d.z,-d.y)/a.x;layer=0;}
        else {uv=vec2<f32>(d.z,-d.y)/a.x;layer=1;}
    } else if a.y>=a.z {
        uv=vec2<f32>(d.x,d.z)/a.y;layer=2;
    } else {
        if d.z>=0.0 {uv=vec2<f32>(d.x,-d.y)/a.z;layer=3;}
        else {uv=vec2<f32>(-d.x,-d.y)/a.z;layer=4;}
    }
    var st=uv*0.5+0.5;
    // Never filter into the intentionally unrendered lower rows of a side face.
    if layer!=2 {let h=f32(textureDimensions(sky,0).y);st.y=min(st.y,(ceil(h*0.5)-0.5)/h);}
    return textureSampleLevel(sky,sky_sampler,st,layer,0.0).rgb;
}
fn sample_visible(d:vec3<f32>)->vec3<f32>{
    if d.y>=0.0 {return sample_upper(d);}
    let bg=textureSampleLevel(sky_down,sky_sampler,vec2<f32>(0.5),0.0).rgb;
    // Five-degree horizon transition, then a direction-independent background.
    if d.y<=-0.08715574 {return bg;}
    return mix(sample_upper(vec3<f32>(d.x,0.0,d.z)),bg,smoothstep(0.0,0.08715574,-d.y));
}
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
    var rgb=sample_visible(direction)*camera.viewport_read_sdr.z;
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
