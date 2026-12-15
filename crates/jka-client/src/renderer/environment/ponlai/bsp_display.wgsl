// Reversed-Z BSP admission. Composite native linear layers before display grading.
struct Camera { vp:mat4x4<f32>, inverse_vp:mat4x4<f32>, viewport_read_sdr:vec4<f32>, balance0:vec4<f32>, balance1:vec4<f32>, balance2:vec4<f32>, desaturate_cool:vec4<f32>, cloud_blend:vec4<f32>, current_wind:vec4<f32>, previous_wind:vec4<f32>, tone_in0:vec4<f32>, tone_in1:vec4<f32>, tone_in2:vec4<f32>, tone_out0:vec4<f32>, tone_out1:vec4<f32>, tone_out2:vec4<f32>, tone_num:vec4<f32>, tone_den:vec4<f32>, shade:vec4<f32>, highlight_grey:vec4<f32> }
@group(0) @binding(0) var<uniform> camera:Camera;
@group(0) @binding(1) var sky:texture_2d_array<f32>;
@group(0) @binding(2) var sky_sampler:sampler;
@group(0) @binding(3) var noise:texture_2d<f32>;
@group(0) @binding(4) var sky_down:texture_2d<f32>;
@group(0) @binding(5) var previous_sky:texture_2d_array<f32>;
@group(0) @binding(6) var previous_down:texture_2d<f32>;
@group(0) @binding(7) var grade_lut:texture_3d<f32>;
@group(0) @binding(8) var exposure:texture_2d<f32>;
// Five upper faces per layer, in WGPU cube order with -Y omitted, matching FaceCamera.
fn sample_upper(tex:texture_2d_array<f32>,d:vec3<f32>,cloud:bool)->vec4<f32>{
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
    if layer!=2 {let h=f32(textureDimensions(tex,0).y);st.y=min(st.y,(ceil(h*0.5)-0.5)/h);}
    if cloud {layer+=5;}
    return textureSampleLevel(tex,sky_sampler,st,layer,0.0);
}
// From Bluewater's sky panorama: intersect the curved cloud shell in the
// drifting frame, then look up the hit point from the frozen capture eye.
fn shell_direction(direction:vec3<f32>,offset_height:vec4<f32>)->vec3<f32>{
    let height=max(offset_height.w,1.0);let e=offset_height.xyz;
    if direction.y<=0.0 || height-e.y<0.05*height {return direction;}
    let planet=6360000.0;let b=dot(e,direction)+planet*direction.y;
    let c=dot(e,e)+2.0*planet*(e.y-height)-height*height;
    let disc=b*b-c;if disc<=0.0{return direction;}
    return normalize(e+direction*max(-b+sqrt(disc),0.0));
}
fn composite(tex:texture_2d_array<f32>,down:texture_2d<f32>,d:vec3<f32>,wind:vec4<f32>)->vec3<f32>{
    // Above the horizon the sky alone (upstream SkyDome.ts `domeColour` switches at d.y = 0); below
    // it the horizon's sky fades into the background within half a degree, where the sea covers it.
    let bg=textureSampleLevel(down,sky_sampler,vec2<f32>(0.5),0.0).rgb;
    if d.y<=-0.00872654{return bg;}
    let s=select(d,normalize(vec3<f32>(d.x,0.0,d.z)),d.y<0.0);
    var rgb=sample_upper(tex,s,false).rgb;
    if camera.cloud_blend.y>0.5 {
        let c=sample_upper(tex,shell_direction(s,wind),true);
        rgb=rgb*clamp(c.a,0.0,1.0)+c.rgb;
    }
    if d.y<0.0 {rgb=mix(rgb,bg,smoothstep(0.0,0.00872654,-d.y));}
    return max(rgb,vec3<f32>(0.0));
}
fn sample_visible(d:vec3<f32>)->vec3<f32>{
    let current=composite(sky,sky_down,d,camera.current_wind);
    if camera.cloud_blend.x>=1.0{return current;}
    return mix(composite(previous_sky,previous_down,d,camera.previous_wind),current,camera.cloud_blend.x);
}
fn desaturate(rgb:vec3<f32>)->vec3<f32>{
    let balance=mat3x3<f32>(camera.balance0.xyz,camera.balance1.xyz,camera.balance2.xyz);
    let b=balance*rgb;
    let cool=smoothstep(camera.desaturate_cool.z,camera.desaturate_cool.w,(b.z-b.x)/max(max(max(b.x,b.y),b.z)-min(min(b.x,b.y),b.z),0.000001));
    return rgb+(vec3<f32>(dot(rgb,vec3<f32>(0.2126,0.7152,0.0722)))-rgb)*(camera.desaturate_cool.x*mix(1.0,cool,camera.desaturate_cool.y));
}
// Directly factored from display-grade.frag.wgsl with LOCAL_TONE_ON=false,
// display.tone=0, vignette=0, original LUT, and original BT.709 transfer curve.
fn sdr_grade(input:vec3<f32>)->vec3<f32>{
    let luma=vec3<f32>(0.2126,0.7152,0.0722);
    var rgb=desaturate(input);
    rgb*=exp2(min(log2(max(dot(rgb,luma),0.000001))-log2(camera.shade.x),0.0)*camera.shade.y);
    let ti=mat3x3<f32>(camera.tone_in0.xyz,camera.tone_in1.xyz,camera.tone_in2.xyz);
    let to=mat3x3<f32>(camera.tone_out0.xyz,camera.tone_out1.xyz,camera.tone_out2.xyz);
    let x=max(ti*rgb,vec3<f32>(0.0));let n=camera.tone_num;let d=camera.tone_den;
    let y=clamp(to*clamp((((x*n.x+vec3<f32>(n.y))*x+vec3<f32>(n.z))*x)/((((x*d.x+vec3<f32>(d.y))*x+vec3<f32>(d.z))*x)+vec3<f32>(1.0)),vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(0.0),vec3<f32>(1.0));
    let g=textureSampleLevel(grade_lut,sky_sampler,sqrt(max(y,vec3<f32>(0.0)))*0.96875+vec3<f32>(0.015625),0.0).rgb;
    rgb=g*g;let l=dot(rgb,luma);
    rgb=mix(rgb,vec3<f32>(l),camera.highlight_grey.x*smoothstep(camera.highlight_grey.y,camera.highlight_grey.z,l)*camera.shade.z);
    rgb=clamp(rgb,vec3<f32>(0.0),vec3<f32>(1.0));
    return mix(rgb*4.5,pow(max(rgb,vec3<f32>(0.018)),vec3<f32>(0.45))*1.099-vec3<f32>(0.099),step(vec3<f32>(0.018),rgb));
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
        rgb=sdr_grade(rgb*exp2(textureLoad(exposure,vec2<i32>(0),0).x));
        let n=textureLoad(noise,vec2<i32>(floor(pixel.xy)) & vec2<i32>(63),0).r;
        rgb=clamp(rgb+vec3<f32>((n-0.5)/255.),vec3<f32>(0.),vec3<f32>(1.));
        if camera.viewport_read_sdr.w>1.5 {rgb=srgb_decode(rgb);}
    } else if camera.viewport_read_sdr.w<-0.5 {
        // Whole-frame grade (post tone mapping 6): exposed linear, graded once in post.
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
