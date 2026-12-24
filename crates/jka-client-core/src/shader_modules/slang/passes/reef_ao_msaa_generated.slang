// Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
float textureLoad(Texture2DMS<float> tex, int2 p, int index) { return tex.Load(p, index); }

struct Params {
    float4x4 inverse_view;
    float4x4 world_to_local;
    float4x4 local_to_world;
    float4 minimum;
    float4 extent;
    float4 dims_strength;
    float4 screen;
};

struct ReefParams {
    Params params;
    float4 rect;
};

struct ReefOut {
    float4 pos : SV_Position;
    [[vk::location(0)]] nointerpolation uint instance : TEXCOORD0;
};

[[vk::binding(0, 0)]] StructuredBuffer<ReefParams> reef_instances : register(t0, space0);

uint djk_length_reef_instances() { uint n, stride; reef_instances.GetDimensions(n,stride); return n; }

#ifndef DJK_SAMPLES
#define DJK_SAMPLES 4u
#endif
static const uint SAMPLES = DJK_SAMPLES;

[[vk::binding(1, 0)]] Texture2DMS<float> depth_tex : register(t1, space0);

[[vk::binding(0, 1)]] Texture3D<float4> field : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState linear_sampler : register(s1, space1);

float depth_at(Params p, int2 pixel);

float3 world_at(Params p, int2 pixel, float d);

float3 gradient(Params p, int2 pixel, int2 delta, float d, float3 c);


[shader("vertex")]
ReefOut vs_main(uint i : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
let field = reef_instances[instance];
    let corner = float2(float(i & 1u), float(i >> 1u));
    let uv = (field.rect.xy + corner * field.rect.zw) / field.params.screen.xy;
    ReefOut djk_out = (ReefOut)0;
    djk_out.pos = float4(uv * float2(2.,-2.) + float2(-1.,1.),0.,1.);
    djk_out.instance = instance;
    return djk_out;
}


float depth_at(Params p, int2 pixel) {
let q=clamp(pixel,int2(0),int2(p.screen.xy)-int2(1));
    var d=0.; for(var i=0u;i<SAMPLES;i++){d=max(d,textureLoad(depth_tex,q,int(i)));} return d;
}


float3 world_at(Params p, int2 pixel, float d) {
let q=clamp(pixel,int2(0),int2(p.screen.xy)-int2(1));
    let uv=(float2(q)+0.5)/p.screen.xy;
    let h=mul(float4(uv*float2(2.,-2.)+float2(-1.,1.),d,1.), p.inverse_view);
    return h.xyz/h.w;
}


float3 gradient(Params p, int2 pixel, int2 delta, float d, float3 c) {
let a=depth_at(p,pixel-delta); let b=depth_at(p,pixel+delta);
    if (a>0. && (b<=0. || abs(a-d)<abs(b-d))) {return c-world_at(p,pixel-delta,a);}
    if (b>0.) {return world_at(p,pixel+delta,b)-c;}
    return float3(0.);
}


[shader("fragment")]
float4 fs_main(ReefOut input) : SV_Target0 {
let p = reef_instances[input.instance].params;
    let pos = input.pos;
    let pixel=int2(pos.xy); let d=depth_at(p,pixel);
    if (d<=0.) {discard;}
    let world=world_at(p,pixel,d);
    let local=(mul(float4(world,1.), p.world_to_local)).xyz;
    let uvw=(local-p.minimum.xyz)/p.extent.xyz;
    if (any(uvw<float3(0.)) || any(uvw>float3(1.))) {discard;}
    let dx=gradient(p,pixel,int2(1,0),d,world);
    let dy=gradient(p,pixel,int2(0,1),d,world);
    
    let cross_n=cross(dy,dx);
    if (dot(cross_n,cross_n)<1e-14) {discard;}
    let n=normalize(cross_n);
    let local_n=normalize((mul(float4(n,0.), transpose(p.local_to_world))).xyz);
    
    
    let uv_bias=uvw+p.screen.z*local_n/p.dims_strength.xyz;
    let cone=textureSampleLevel(field,linear_sampler,uv_bias,0.);
    let w=cone.a;
    let raw=(mul(float4(cone.rgb*2.-1.,0.), p.local_to_world)).xyz;
    let dir=raw*rsqrt(max(dot(raw,raw),1e-10));
    let ao=1.-p.dims_strength.w*w*clamp(dot(n,dir)/(2.*max(w,1e-6))+0.5,0.,1.);
    return float4(float3(clamp(ao,0.,1.)),1.);
}
