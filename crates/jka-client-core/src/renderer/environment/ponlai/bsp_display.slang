// Native engine display bridge, column-major glam ABI.
struct Camera { float4x4 vp; float4x4 clip_to_ray; float4 viewport_read_sdr; float4 balance0; float4 balance1; float4 balance2; float4 desaturate_cool; float4 cloud_blend; float4 current_wind; float4 previous_wind; float4 tone_in0; float4 tone_in1; float4 tone_in2; float4 tone_out0; float4 tone_out1; float4 tone_out2; float4 tone_num; float4 tone_den; float4 shade; float4 highlight_grey;
    // The low sun's mirage (bsp_display.rs `Mirage`): xyz toward the sun, w its disc's radius (radians),
    // which also place the disc's edge (`sky_color`);
    // then refraction, mirage line height, edge ripple (all in disc radii) and the clock (wraps at 1024 s).
    // mirage_floor.x: the lowest direction (y) it bends, below the horizon; w: an open sea covers that. y, z: the current and
    // previous capture's stored radiance to viewport_read_sdr.z's scale (captures differ in pre-exposure).
    float4 mirage_sun; float4 mirage; float4 mirage_floor;
    // The flat ground under the horizon (w of ground_albedo: draw it): its colour; what lights it in the lightmap's
    // units (ground_light.rgb; .w of the capture's sky irradiance is added), no less than ground_floor.rgb, and
    // ground_floor.w of the map grade.
    float4 ground_albedo; float4 ground_light; float4 ground_floor; };
[[vk::binding(0,0)]] ConstantBuffer<Camera> camera;
[[vk::binding(1,0)]] Texture2DArray<float4> sky;
[[vk::binding(2,0)]] SamplerState sky_sampler;
[[vk::binding(3,0)]] Texture2D<float> noise;
[[vk::binding(4,0)]] Texture2D<float4> sky_down;
[[vk::binding(5,0)]] Texture2DArray<float4> previous_sky;
[[vk::binding(6,0)]] Texture2D<float4> previous_down;
[[vk::binding(7,0)]] Texture3D<float4> grade_lut;
// The whole sky's light on level ground, over pi, in raw radiance (sky-probe-irradiance).
[[vk::binding(8,0)]] Texture2D<float4> sky_irradiance;
// The live sky (live.rs): screen-sized dome and cloud layer, mirrored in x like the cube capture.
[[vk::binding(9,0)]] Texture2D<float4> live_sky;
[[vk::binding(10,0)]] Texture2D<float4> live_cloud;
// `sdr_grade` as one lookup (grade_table.rs), read while cloud_blend.w (its size) is not 0.
[[vk::binding(11,0)]] Texture3D<float4> grade_table;
// Cube-face projection and horizon rule.
float4 sample_upper(Texture2DArray<float4> tex,float3 d,bool cloud){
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
    if(layer!=2){uint w,h,l;tex.GetDimensions(w,h,l);st.y=min(st.y,(ceil(float(h)*0.5)-0.5)/float(h));}
    if(cloud)layer+=5;
    return tex.SampleLevel(sky_sampler,float3(st,float(layer)),0.0);
}
float3 shell_direction(float3 direction,float4 offset_height){
    float height=max(offset_height.w,1.0);float3 e=offset_height.xyz;
    if(direction.y<=0.0||height-e.y<0.05*height)return direction;
    float planet=6360000.0;float b=dot(e,direction)+planet*direction.y;
    float c=dot(e,e)+2.0*planet*(e.y-height)-height*height;
    float disc=b*b-c;if(disc<=0.0)return direction;
    return normalize(e+direction*max(-b+sqrt(disc),0.0));
}
// Signed value noise; its third axis is time and repeats after `period` cells (a power of two).
float mirage_hash(int3 p){
    uint3 q=uint3(p)*uint3(1597334673u,3812015801u,2798796415u);uint n=(q.x^q.y^q.z)*1597334673u;
    n^=n>>15;n*=2246822519u;n^=n>>13;return float(n>>8)*(2.0/16777215.0)-1.0;
}
float mirage_noise(float x,float y,float rate){
    float3 p=float3(x,y,camera.mirage.w*rate);int period=int(1024.0*rate);
    int3 i=int3(floor(p));float3 f=p-floor(p);f=f*f*(3.0-2.0*f);
    int z0=i.z&(period-1);int z1=(i.z+1)&(period-1);
    float2 a=float2(mirage_hash(int3(i.x,i.y,z0)),mirage_hash(int3(i.x,i.y,z1)));
    float2 b=float2(mirage_hash(int3(i.x+1,i.y,z0)),mirage_hash(int3(i.x+1,i.y,z1)));
    float2 c=float2(mirage_hash(int3(i.x,i.y+1,z0)),mirage_hash(int3(i.x,i.y+1,z1)));
    float2 d=float2(mirage_hash(int3(i.x+1,i.y+1,z0)),mirage_hash(int3(i.x+1,i.y+1,z1)));
    float2 s=lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y);return lerp(s.x,s.y,f.z);
}
// Where the sky seen toward `d` really is, round a low sun: air layers of different temperature
// flatten the disc toward the horizon, cut its edge into shimmering steps, and just over the
// horizon mirror it (an inferior mirage: the pinched neck and wide foot of an "omega" sun).
// Over an open sea the mirrored foot runs on under the sky's horizon, since from a height the sea ends
// lower and covers it there; with no sea it fades out just under the horizon (`sky_color`). Only the lookup of the finished sky bends, so the cube and the live dome share it, nothing is
// baked, and the map in front never moves. `footprint` is a pixel's angle.
float3 mirage_direction(float3 d,float footprint){
    float3 sun=camera.mirage_sun.xyz;float disc=camera.mirage_sun.w;
    float lowest=camera.mirage_floor.x;
    if(camera.mirage.z<=0.0||d.y<lowest)return d;
    float share=1.0-smoothstep(1.6,3.6,acos(clamp(dot(d,sun),-1.0,1.0))/disc);
    if(share<=0.0)return d;
    // Heights over the horizon and offsets beside the sun, in disc radii (an oversized sun keeps
    // the air's own scale).
    float unit=min(disc,0.1);float2 h=normalize(d.xz);float2 s=normalize(sun.xz);
    float x=atan2(s.x*h.y-s.y*h.x,dot(s,h))/unit;float v=asin(clamp(d.y,-1.0,1.0))/unit;
    float refraction=camera.mirage.x;float foot=camera.mirage.y;float ripple=camera.mirage.z;
    float mid=saturate(1.5-12.0*footprint/unit);float fine=saturate(1.5-27.0*footprint/unit);
    float u=v;
    if(foot>0.0){
        float q=v-foot*(1.0+0.1*mirage_noise(x*0.7,3.0,0.5));
        u=lerp(v,foot+sqrt((q<0.0?4.0:1.0)*q*q+0.0144*foot*foot),saturate(foot*8.0));
    }
    float up=u+refraction*(1.0-exp(-u))
        +ripple*(0.08*mirage_noise(x*0.3,v*4.0,0.125)+0.04*mid*mirage_noise(x*0.8+31.0,v*9.0,0.5));
    float side=ripple*(0.03*mirage_noise(x*0.4+7.0,v*5.0+11.0,0.25)+0.04*mid*mirage_noise(x*0.7+57.0,v*10.0,1.0)
        +0.03*fine*mirage_noise(x*1.5+91.0,v*20.0,2.0));
    if(lowest<0.0)share*=smoothstep(lowest,0.5*lowest,d.y);
    float elevation=lerp(v,up,share)*unit;float turn=side*share*unit;
    float2 flat=float2(h.x*cos(turn)-h.y*sin(turn),h.x*sin(turn)+h.y*cos(turn))*cos(elevation);
    return float3(flat.x,sin(elevation),flat.y);
}
// The sky and its clouds toward `d`, at or above the horizon.
float3 composite(Texture2DArray<float4> tex,float3 d,float4 wind){
    float3 rgb=sample_upper(tex,d,false).rgb;
    if(camera.cloud_blend.y>0.5){float4 c=sample_upper(tex,shell_direction(d,wind),true);rgb=rgb*saturate(c.a)+c.rgb;}
    return max(rgb,0.0);
}
// The captured cloud layer alone (premultiplied radiance, transmittance), in viewport_read_sdr.z's scale.
float4 cloud_layer(float3 s){
    float4 current=sample_upper(sky,shell_direction(s,camera.current_wind),true);
    current.rgb*=camera.mirage_floor.y;
    if(camera.cloud_blend.x>=1.0)return current;
    float4 old=sample_upper(previous_sky,shell_direction(s,camera.previous_wind),true);
    old.rgb*=camera.mirage_floor.z;
    return lerp(old,current,smoothstep(0.0,1.0,camera.cloud_blend.x));
}
// The sky toward `d`, at or above the horizon: the captures, or while the clock moves (cloud_blend.z) the live
// dome with its sky, sun, moon and stars (live.rs) under the last captured clouds. `pixel` is this pixel's place on
// the live dome; a direction the mirage or the sun's edge moved is projected instead.
float3 sky_toward(float3 d,bool moved,float2 pixel){
    if(camera.cloud_blend.z>0.5){
        float2 uv=pixel/camera.viewport_read_sdr.xy;
        if(moved){float4 clip=mul(camera.vp,float4(d,0.0));uv=float2(0.5,-0.5)*clip.xy/clip.w+0.5;}
        uv.x=1.0-uv.x;
        float3 rgb=live_sky.SampleLevel(sky_sampler,uv,0.0).rgb;
        if(camera.cloud_blend.y>0.5){float4 c=cloud_layer(d);rgb=rgb*saturate(c.a)+c.rgb;}
        return max(rgb,0.0);
    }
    float3 current=composite(sky,d,camera.current_wind);
    if(camera.cloud_blend.x>=1.0)return current;
    return lerp(composite(previous_sky,d,camera.previous_wind)*camera.mirage_floor.z,current,smoothstep(0.0,1.0,camera.cloud_blend.x));
}
// The background below the horizon (sky_down holds the live one while the clock moves).
float3 background(){
    float3 current=sky_down.SampleLevel(sky_sampler,float2(0.5,0.5),0.0).rgb;
    if(camera.cloud_blend.z>0.5||camera.cloud_blend.x>=1.0)return current;
    return lerp(previous_down.SampleLevel(sky_sampler,float2(0.5,0.5),0.0).rgb*camera.mirage_floor.z,current,smoothstep(0.0,1.0,camera.cloud_blend.x));
}
// `a` to `b` by `t` in about the range the display shows. The disc is some thousand times brighter than the sky:
// mixed as light it stays white to the last hundredth, which draws a hard, stepped edge.
float3 seen_mix(float3 a,float3 b,float t){
    float2 w=float2(1.0-t,t)/(1.0+float2(max(max(a.x,a.y),a.z),max(max(b.x,b.y),b.z)));
    return (a*w.x+b*w.y)/(w.x+w.y);
}
// The direction `at` (x along the horizon, y up; disc radii) from the sun's centre, at angular radius `q` and not
// under `lowest`: along the horizon it slides sideways, so it never crosses the disc's edge.
float3 beside_sun(float2 at,float q,float lowest,float3 sun,float3 right,float disc){
    float2 p=at*(q/max(length(at),0.0001));
    if(p.y<lowest)p=float2((p.x<0.0?-1.0:1.0)*sqrt(max(q*q-lowest*lowest,0.0)),lowest);
    float angle=length(p)*disc;float2 turn=p*(sin(angle)/max(length(p),0.0001));
    float3 d=sun*cos(angle)+right*turn.x+cross(sun,right)*turn.y;
    d.y=max(d.y,0.0015);return normalize(d);
}
float3 desaturate(float3 rgb){
    float3x3 balance=float3x3(camera.balance0.xyz,camera.balance1.xyz,camera.balance2.xyz);
    float3 b=mul(rgb,balance);
    float cool=smoothstep(camera.desaturate_cool.z,camera.desaturate_cool.w,(b.z-b.x)/max(max(max(b.x,b.y),b.z)-min(min(b.x,b.y),b.z),0.000001));
    return rgb+(dot(rgb,float3(0.2126,0.7152,0.0722))-rgb)*(camera.desaturate_cool.x*lerp(1.0,cool,camera.desaturate_cool.y));
}
// Original global SDR display grade, after composing the linear layers.
float3 sdr_grade(float3 input){
    float size=camera.cloud_blend.w;
    if(size>0.5){float3 x=max(input,0.0);return grade_table.SampleLevel(sky_sampler,(sqrt(x/(x+1.0))*(size-1.0)+0.5)/size,0.0).rgb;}
    float3 luma=float3(0.2126,0.7152,0.0722);float3 rgb=desaturate(input);
    rgb*=exp2(min(log2(max(dot(rgb,luma),0.000001))-log2(camera.shade.x),0.0)*camera.shade.y);
    float3x3 ti=float3x3(camera.tone_in0.xyz,camera.tone_in1.xyz,camera.tone_in2.xyz);
    float3x3 to=float3x3(camera.tone_out0.xyz,camera.tone_out1.xyz,camera.tone_out2.xyz);
    float3 x=max(mul(rgb,ti),0.0);float4 n=camera.tone_num;float4 d=camera.tone_den;
    float3 y=saturate(mul(saturate((((x*n.x+n.y)*x+n.z)*x)/((((x*d.x+d.y)*x+d.z)*x)+1.0)),to));
    float3 g=grade_lut.SampleLevel(sky_sampler,sqrt(max(y,0.0))*0.96875+0.015625,0.0).rgb;
    rgb=g*g;float l=dot(rgb,luma);rgb=lerp(rgb,l,camera.highlight_grey.x*smoothstep(camera.highlight_grey.y,camera.highlight_grey.z,l)*camera.shade.z);
    rgb=saturate(rgb);return lerp(rgb*4.5,pow(max(rgb,0.018),0.45)*1.099-0.099,step(0.018,rgb));
}
float3 srgb_decode(float3 c){float3 s=saturate(c);return float3(s.x<=0.04045?s.x/12.92:pow((s.x+0.055)/1.055,2.4),s.y<=0.04045?s.y/12.92:pow((s.y+0.055)/1.055,2.4),s.z<=0.04045?s.z/12.92:pow((s.z+0.055)/1.055,2.4));}
struct SkyMaskOut {
    float4 clip:SV_Position;
    [[vk::location(0)]] float3 ray:TEXCOORD0;
};
[shader("vertex")]
SkyMaskOut sky_mask([[vk::location(0)]] float3 position:POSITION,
                    uint vertex:SV_VulkanVertexID, uint instance:SV_VulkanInstanceID) {
    float4 clip=mul(camera.vp,float4(position,1.0));
    clip.z=0.0;
    // Instance zero masks to BSP polygons. One covers the far plane once.
    if(instance==1u) clip=float4(vertex==1u?3.0:-1.0,vertex==2u?3.0:-1.0,0.0,1.0);
    SkyMaskOut result;
    result.clip=clip;
    result.ray=mul(camera.clip_to_ray,clip).xyz;
    return result;
}
float3 display_color(float3 rgb, float4 pixel) {
    if(camera.viewport_read_sdr.w>0.5){
        rgb=sdr_grade(rgb);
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
    return rgb;
}
// The skybox's painted ground as one flat colour, as this pixel shows it. It is lit as the relit lightmap lights open
// level ground and takes the map grade, not the sky's tone curve, so it brightens and darkens with the map.
float3 ground_color(float4 pixel){
    float3 light=camera.ground_light.rgb+sky_irradiance.Load(int3(0,0,0)).rgb*camera.ground_light.w;
    light=max(light,camera.ground_floor.rgb);
    if(camera.ground_floor.w>0.0){
        // map_grade.slang's `map_graded_light`.
        float3 shown=srgb_decode(sdr_grade(light*0.18))/0.18;
        light=max(light+(shown-light)*camera.ground_floor.w,0.0);
    }
    float3 rgb=camera.ground_albedo.rgb*light;
    // An SDR target that takes display values.
    if(camera.viewport_read_sdr.w>0.5&&camera.viewport_read_sdr.w<1.5){
        float3 c=saturate(rgb);
        rgb=float3(c.x<=0.0031308?c.x*12.92:1.055*pow(c.x,1.0/2.4)-0.055,c.y<=0.0031308?c.y*12.92:1.055*pow(c.y,1.0/2.4)-0.055,c.z<=0.0031308?c.z*12.92:1.055*pow(c.z,1.0/2.4)-0.055);
        rgb=saturate(rgb+(noise.Load(int3(int2(floor(pixel.xy)) & int2(63,63),0))-0.5)/255.0);
    }
    return rgb;
}
[shader("fragment")] float4 sky_color(float4 pixel:SV_Position, [[vk::location(0)]] float3 ray:TEXCOORD0):SV_Target0 {
    float3 direction=normalize(ray);
    // Below the horizon the horizon's sky fades into the background within half a degree, and the sun, or its
    // mirrored foot, fades with it. Over an open sea (`mirage_floor.w`) the foot stays whole: the sea covers it.
    float footprint=length(fwidth(direction));
    // Clear of the sun and over the horizon, nothing below applies: most of the sky.
    float3 away=direction-camera.mirage_sun.xyz;float clear=3.7*camera.mirage_sun.w;
    if(direction.y>=0.0&&dot(away,away)>clear*clear)
        return float4(display_color(sky_toward(direction,false,pixel.xy)*camera.viewport_read_sdr.z,pixel),1.0);
    float3 seen=mirage_direction(direction,footprint);
    float height=camera.mirage_floor.w>0.5?seen.y:direction.y;
    float fade=smoothstep(0.0,0.00872654,-height);
    // The sun's edge is cut here, per screen pixel, as upstream's dome cuts it (SkyDome.ts `mask`): a capture's
    // texel is some 1/20 of the disc's radius, which a zoomed view shows as a blurred, stepped rim. Beside the edge
    // the sky is read clear of the captured rim, on the pixel's own side. Only pixels near the sun pay for it.
    float3 sun=camera.mirage_sun.xyz;float disc=camera.mirage_sun.w;
    float chord=length(seen-sun);float pixel_width=fwidth(chord);
    float3 look=seen;float3 other=seen;float share=0.0;
    if(seen.y<0.0)look=normalize(float3(seen.x,0.0,seen.z));
    if(chord<3.5*disc&&fade<1.0){
        // The dome fades the disc over the last 0.001 above the horizon; the background's fade stands for it here.
        if(look.y<0.0015){look.y=0.0015;look=normalize(look);}
        float r=2.0*asin(min(0.5*chord,1.0))/disc;
        float texel=pixel_width/disc;
        if(camera.cloud_blend.z<=0.5){uint w,h,l;sky.GetDimensions(w,h,l);texel=2.0/(float(h)*disc);}
        // The dome's own softening of the rim (sky-dome `sunEdgeWidth`), then the filter's reach.
        float margin=min(clamp(0.8*texel,0.055,0.4)+1.5*texel,0.6);float reach=min(3.0*margin,0.9);
        if(abs(r-1.0)<reach){
            float3 right=abs(sun.y)<0.9999?normalize(cross(float3(0.0,1.0,0.0),sun)):float3(1.0,0.0,0.0);
            float2 at=float2(dot(seen,right),dot(seen,cross(sun,right)));
            float lowest=(asin(0.0015)-asin(clamp(sun.y,-1.0,1.0)))/disc;
            float squeeze=(reach-margin)/reach;
            float inside=saturate(0.5+(1.0-r)/clamp(pixel_width/disc,0.00001,reach));
            float within=1.0-margin-max(1.0-r,0.0)*squeeze;float beyond=1.0+margin+max(r-1.0,0.0)*squeeze;
            // The pixel's own side; on the edge itself the other side too, by `share`.
            look=beside_sun(at,inside>=0.5?within:beyond,lowest,sun,right,disc);
            share=min(inside,1.0-inside);
            if(share>0.0)other=beside_sun(at,inside>=0.5?beyond:within,lowest,sun,right,disc);
        }
    }
    float3 rgb=float3(0.0);
    if(fade<1.0){
        rgb=sky_toward(look,any(look!=direction),pixel.xy)*camera.viewport_read_sdr.z;
        if(share>0.0)rgb=seen_mix(rgb,sky_toward(other,true,pixel.xy)*camera.viewport_read_sdr.z,share);
    }
    if(camera.ground_albedo.w>0.5){
        float3 over=fade<1.0?display_color(rgb,pixel):float3(0.0);
        return float4(fade>0.0?lerp(over,ground_color(pixel),fade):over,1.0);
    }
    if(fade>0.0)rgb=seen_mix(rgb,background()*camera.viewport_read_sdr.z,fade);
    return float4(display_color(rgb, pixel), 1.0);
}

// The cloud layer over another sky's reflection atlas (scene_sky.rs), as `cloud_overlay` lays it over that sky.
#ifdef DJK_CLOUD_ATLAS
[[vk::binding(0,1)]] Texture2D<float4> atlas_sky;
[[vk::binding(1,1)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> atlas_out;
// environment.wgsl cube_uv_direction, as in map_environment.slang.
float3 cube_uv_direction(float2 uv_in,uint face){
    float2 uv=uv_in*2.0-1.0;
    if(face==0)return float3(1.0,uv.y,uv.x);
    if(face==1)return float3(-uv.x,1.0,-uv.y);
    if(face==2)return float3(-uv.x,uv.y,1.0);
    if(face==3)return float3(-1.0,uv.y,-uv.x);
    if(face==4)return float3(-uv.x,-1.0,uv.y);
    return float3(uv.x,uv.y,-1.0);
}
// The atlas is linear whatever the scene's target holds.
float3 atlas_color(float3 rgb){
    if(camera.viewport_read_sdr.w>0.5)return srgb_decode(sdr_grade(rgb));
    return display_color(rgb,float4(0.0));
}
[shader("compute")][numthreads(8,8,1)] void cloud_atlas(uint3 id:SV_DispatchThreadID){
    if(id.x>=384||id.y>=256)return;
    uint face=id.x/128+3*(id.y/128);float2 local=float2(id.xy%128);
    // A texel covers many of the capture's: 4x4 taps.
    float4 sum=float4(0.0);
    for(uint i=0;i<16;i++){
        float2 tap=(float2(float(i&3),float(i>>2))+0.5)*0.25-0.5;
        float3 d=normalize(cube_uv_direction((local+tap-0.5)/126.0,face));
        if(d.y<=-0.00872654)continue;
        float4 cloud=cloud_layer(d.y<0.0?normalize(float3(d.x,0.0,d.z)):d);
        float opacity=saturate(1.0-cloud.a);
        if(opacity<0.0001)continue;
        float3 rgb=max(cloud.rgb,0.0)*(camera.viewport_read_sdr.z/opacity);
        opacity*=1.0-smoothstep(0.0,0.00872654,-d.y);
        sum+=float4(atlas_color(rgb)*opacity,opacity);
    }
    sum*=0.0625;
    float3 color=atlas_sky.Load(int3(int2(id.xy),0)).rgb*(1.0-sum.a)+sum.rgb;
    atlas_out[id.xy]=float4(color,dot(color,float3(0.2126,0.7152,0.0722)));
}
#endif

// Capture layers 5..9 store premultiplied cloud radiance and transmittance.
// The selected sky and its sun are already in the destination. Apply the
// nonlinear display transform to straight colour, then restore coverage.
[shader("fragment")] float4 cloud_overlay(float4 pixel:SV_Position, [[vk::location(0)]] float3 ray:TEXCOORD0):SV_Target0 {
    float3 d = normalize(ray);
    if (d.y <= -0.00872654) return float4(0.0);
    float3 upper = d.y < 0.0 ? normalize(float3(d.x, 0.0, d.z)) : d;
    float4 cloud = cloud_layer(upper);
    float opacity = saturate(1.0 - cloud.a);
    if (opacity < 0.0001) return float4(0.0);
    float3 rgb = max(cloud.rgb, 0.0) * (camera.viewport_read_sdr.z / opacity);
    opacity *= 1.0 - smoothstep(0.0, 0.00872654, -d.y);
    return float4(display_color(rgb, pixel) * opacity, opacity);
}
