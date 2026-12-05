[shader("vertex")] float4 vs_main(uint index:SV_VertexID):SV_Position {
    float2 uv=float2(float((index<<1u)&2u),float(index&2u));return float4(uv.x*2.0-1.0,1.0-uv.y*2.0,0.0,1.0);
}
static const float PI=3.141592653589793;
#ifndef DJK_SAMPLES
#error DJK_SAMPLES must equal photo_strips.rs SAMPLES_VALUE
#endif
struct Params {float2 origin;float2 full;uint mode;uint pad0;uint pad1;uint pad2;};
[[vk::binding(0, 0)]] TextureCube<float4> cube_image : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState samp : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);
float3 face_direction(uint face,float2 uv) {
    float2 p=uv*2.0-1.0;
    switch(face) {
    case 0u:return float3(1.0,-p.y,-p.x);
    case 1u:return float3(-1.0,-p.y,p.x);
    case 2u:return float3(p.x,1.0,p.y);
    case 3u:return float3(p.x,-1.0,-p.y);
    case 4u:return float3(p.x,-p.y,1.0);
    default:return float3(-p.x,-p.y,-1.0);
    }
}
float4 sample_projection(float2 uv) {
    uint mode=params.mode;float3 direction=float3(0,0,1);
    if(mode==0u||mode==5u) {
        float lon=(uv.x-0.5)*2.0*PI;
        if(mode==0u) {float lat=(0.5-uv.y)*PI;direction=float3(sin(lon)*cos(lat),sin(lat),cos(lon)*cos(lat));}
        else direction=normalize(float3(sin(lon),1.0-2.0*uv.y,cos(lon)));
    } else if(mode==1u) {
        float2 grid=uv*float2(4,3);uint2 cell=uint2(floor(grid));uint face=6u;
        if(cell.y==1u) {switch(cell.x){case 0u:face=1u;break;case 1u:face=4u;break;case 2u:face=0u;break;default:face=5u;break;}}
        else if(cell.x==1u&&cell.y==0u)face=2u;
        else if(cell.x==1u&&cell.y==2u)face=3u;
        if(face==6u)return float4(0,0,0,1);
        direction=face_direction(face,frac(grid));
    } else if(mode==3u||mode==4u) {
        float2 p=(uv*2.0-1.0)*2.0;float r2=dot(p,p);float sign_y=mode==4u?1.0:-1.0;
        direction=float3(2.0*p.x,sign_y*(1.0-r2),-2.0*p.y)/(1.0+r2);
    } else if(mode==6u) {
        bool back=uv.x>=0.5;float2 p=float2(frac(uv.x*2.0)*2.0-1.0,1.0-2.0*uv.y);float radius=length(p);
        if(radius>1.0)return float4(0,0,0,1);
        float theta=radius*PI*0.5;float2 radial=p/max(radius,0.000001)*sin(theta);
        direction=float3(back?-radial.x:radial.x,radial.y,back?-cos(theta):cos(theta));
    } else direction=face_direction(mode-7u,uv);
    return float4(cube_image.SampleLevel(samp,direction,0).rgb,1.0);
}
[shader("fragment")] float4 fs_main(float4 pos:SV_Position):SV_Target0 {
    float2 pixel=params.origin+floor(pos.xy);float4 color=0.0;
    for(uint y=0;y<DJK_SAMPLES;y++)for(uint x=0;x<DJK_SAMPLES;x++) {
        float2 offset=(float2(float(x),float(y))+0.5)/float(DJK_SAMPLES);
        color+=sample_projection((pixel+offset)/params.full);
    }
    return color/float(DJK_SAMPLES*DJK_SAMPLES);
}
