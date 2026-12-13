// Native engine display bridge, matching bsp_display.wgsl, column-major glam ABI.
struct Camera { float4x4 vp; float4x4 inverse_vp; float4 viewport_read_sdr; float4 balance0; float4 balance1; float4 balance2; float4 desaturate_cool; };
[[vk::binding(0,0)]] ConstantBuffer<Camera> camera;
[[vk::binding(1,0)]] Texture2DArray<float4> sky;
[[vk::binding(2,0)]] SamplerState sky_sampler;
[[vk::binding(3,0)]] Texture2D<float> noise;
[[vk::binding(4,0)]] Texture2D<float4> sky_down;
// Same cube-face projection and horizon rule as bsp_display.wgsl.
float3 sample_upper(float3 d){
    float3 a=abs(d);float2 uv;uint layer;
    if(a.x>=a.y && a.x>=a.z){
        if(d.x>=0.0){uv=float2(-d.z,-d.y)/a.x;layer=0;}
        else{uv=float2(d.z,-d.y)/a.x;layer=1;}
    }else if(a.y>=a.z){uv=float2(d.x,d.z)/a.y;layer=2;}
    else{
        if(d.z>=0.0){uv=float2(d.x,-d.y)/a.z;layer=3;}
        else{uv=float2(-d.x,-d.y)/a.z;layer=4;}
    }
    float2 st=uv*0.5+0.5;
    if(layer!=2){uint w,h,l;sky.GetDimensions(w,h,l);st.y=min(st.y,(ceil(float(h)*0.5)-0.5)/float(h));}
    return sky.SampleLevel(sky_sampler,float3(st,float(layer)),0.0).rgb;
}
float3 sample_visible(float3 d){
    if(d.y>=0.0)return sample_upper(d);
    float3 bg=sky_down.SampleLevel(sky_sampler,float2(0.5,0.5),0.0).rgb;
    if(d.y<=-0.08715574)return bg;
    return lerp(sample_upper(float3(d.x,0.0,d.z)),bg,smoothstep(0.0,0.08715574,-d.y));
}
float3 srgb_decode(float3 c){float3 s=saturate(c);return float3(s.x<=0.04045?s.x/12.92:pow((s.x+0.055)/1.055,2.4),s.y<=0.04045?s.y/12.92:pow((s.y+0.055)/1.055,2.4),s.z<=0.04045?s.z/12.92:pow((s.z+0.055)/1.055,2.4));}
[shader("vertex")] float4 sky_mask([[vk::location(0)]] float3 position:POSITION):SV_Position {
    float4 clip=mul(camera.vp,float4(position,1.0));clip.z=0.0;return clip;
}
[shader("fragment")] float4 sky_color(float4 pixel:SV_Position):SV_Target0 {
    float2 ndc=float2(2.0*pixel.x/camera.viewport_read_sdr.x-1.0,1.0-2.0*pixel.y/camera.viewport_read_sdr.y);
    float4 a=mul(camera.inverse_vp,float4(ndc,0.75,1.0));float4 b=mul(camera.inverse_vp,float4(ndc,0.25,1.0));
    float3 direction=normalize(b.xyz/b.w-a.xyz/a.w);
    float3 rgb=sample_visible(direction)*camera.viewport_read_sdr.z;
    if(camera.viewport_read_sdr.w>0.5){
        float n=noise.Load(int3(int2(floor(pixel.xy)) & int2(63,63),0));
        rgb=saturate(rgb+(n-0.5)/255.0);
        if(camera.viewport_read_sdr.w>1.5)rgb=srgb_decode(rgb);
    }else{
        // HDR: display-grade's desaturation (cool share read through the white balance), then the balance.
        float3x3 balance=float3x3(camera.balance0.xyz,camera.balance1.xyz,camera.balance2.xyz);
        float3 b=mul(rgb,balance);
        float cool=smoothstep(camera.desaturate_cool.z,camera.desaturate_cool.w,(b.z-b.x)/max(max(max(b.x,b.y),b.z)-min(min(b.x,b.y),b.z),0.000001));
        rgb=rgb+(dot(rgb,float3(0.2126,0.7152,0.0722))-rgb)*(camera.desaturate_cool.x*lerp(1.0,cool,camera.desaturate_cool.y));
        rgb=max(mul(rgb,balance),0.0);
    }
    return float4(rgb,1.0);
}
