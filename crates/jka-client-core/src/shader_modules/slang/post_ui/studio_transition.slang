// Live on Vulkan (renderer/ui_slang.rs). Keep in step with renderer/frame/studio_transition.wgsl.
#include "fullscreen.slang"
[shader("vertex")] float4 vs_main(uint index : SV_VulkanVertexID) : SV_Position {return fullscreenAlternate(index).position;}
struct Params {float4 rect;float progress;uint effect;uint _pad0;uint _pad1;};
[[vk::binding(0, 0)]] Texture2D<float4> outgoing : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> incoming : register(t1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> depth_outgoing : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> depth_incoming : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> identity_outgoing : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> identity_incoming : register(t6, space0);
float soft(float edge,float value) {float t=clamp(value/edge+0.5,0.0,1.0);return t*t*(3.0-2.0*t);}
float tile_random(uint2 cell) {uint n=cell.x*374761393u+cell.y*668265263u+1442695041u;n=(n^(n>>13u))*1274126177u;return float(n^(n>>16u))/4294967295.0;}
float depth_order(float raw) {if(raw>=999999.0)return 1.0;return clamp(log2(1.0+max(raw,0.0)/16.0)/log2(1025.0),0.0,0.9999);}
float4 load_uv(Texture2D<float4> t,float2 xy) {int2 d=int2(dimensions(t));return t.Load(int3(clamp(int2(xy*float2(d)),int2(0),d-1),0));}
[shader("fragment")] float4 fs_main(float4 pos:SV_Position):SV_Target0 {
    float2 xy=(pos.xy-params.rect.xy)/max(params.rect.zw,1.0);
    float p=clamp(params.progress,0.0,1.0);
    float3 a=load_uv(outgoing,xy).rgb,b=load_uv(incoming,xy).rgb;
    float w=p;
    switch(params.effect) {
    case 0u:w=p>=1.0?1.0:0.0;break;
    case 3u:w=soft(0.006,p-xy.x);break;
    case 4u:w=soft(0.006,p-(1.0-xy.x));break;
    case 5u:w=soft(0.006,p-xy.y);break;
    case 6u:w=soft(0.006,p-(1.0-xy.y));break;
    case 7u:w=soft(0.006,p*0.71-distance(xy,float2(0.5)));break;
    case 8u:case 9u:case 10u:{
        float z_a=depth_order(load_uv(depth_outgoing,xy).r);
        if(params.effect==8u)w=soft(0.07,p-(0.05+0.90*z_a));
        else if(params.effect==9u)w=soft(0.07,p-(0.05+0.90*(1.0-z_a)));
        else {float z=0.5*(z_a+depth_order(load_uv(depth_incoming,xy).r));w=soft(0.035,p-(0.05+0.90*floor(min(z,0.9999)*9.0)/8.0));}
        break;
    }
    case 11u:case 12u:{float lum=clamp(dot(a,float3(0.2126,0.7152,0.0722)),0.0,1.0);float order=params.effect==11u?1.0-lum:lum;w=soft(0.10,p-(0.06+0.88*order));break;}
    case 13u:{uint2 cell=uint2(floor(xy*float2(32.0,18.0)));w=soft(0.055,p-(0.035+0.93*tile_random(cell)));break;}
    case 14u:{float d=distance(xy,float2(0.5));w=soft(0.03,p*0.83-0.065-d+0.025*sin(d*64.0-p*12.0));break;}
    case 15u:case 16u:{float2 m_a=load_uv(identity_outgoing,xy).rg,m_b=load_uv(identity_incoming,xy).rg;
        float player=max(m_a.r,m_b.r),entity=max(m_a.g,m_b.g);
        if(params.effect==15u)w=soft(0.22,p-(0.76-0.61*player));
        else {float phase=player>0.05?0.16:(entity>0.05?0.48:0.80);w=soft(0.23,p-phase);}break;}
    default:break;
    }
    if(p<=0.0)w=0.0;if(p>=1.0)w=1.0;
    float ga=1.0-w,gb=w;if(params.effect==2u){ga=clamp(1.0-2.0*p,0.0,1.0);gb=clamp(2.0*p-1.0,0.0,1.0);}
    return float4(a*ga+b*gb,1.0);
}
