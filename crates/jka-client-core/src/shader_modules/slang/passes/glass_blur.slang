// Foreground-safe glass blur
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct DjkBlock_glass_settings {
    float4 items[9];
};

struct DjkBlock_bounds {
    uint4 items[4];
};

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState linear_sampler : register(s1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> scene_depth : register(t2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> glass_coverage : register(t3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> world_background : register(t4, space0);

[[vk::binding(5, 0)]] ConstantBuffer<DjkBlock_glass_settings> glass_settings : register(b5, space0);

[[vk::binding(6, 0)]] ConstantBuffer<DjkBlock_bounds> bounds : register(b6, space0);

float4 coverage(float2 uv);

float4 valid_source(float2 uv, bool first, bool center_inside);

float4 gaussian(float2 uv, bool first);


[shader("vertex")]
VertexOut vs_main(uint i : SV_VulkanVertexID, uint mip : SV_VulkanInstanceID) {
let full=float2(max(bounds.items[3].xy,uint2(1u)));
    let level=float2(max(bounds.items[3].xy>>uint2(mip),uint2(1u)));
    let lo=floor(float2(bounds.items[2].xy)*level/full);
    let hi=min(ceil(float2(bounds.items[2].zw)*level/full),level);
    float2 corners[6] = {float2(0.0,0.0), float2(1.0,0.0), float2(0.0,1.0), float2(0.0,1.0), float2(1.0,0.0), float2(1.0,1.0)};
    let uv=lerp(lo,max(hi,lo),corners[i])/level;
    VertexOut djk_out = (VertexOut)0; djk_out.position=float4(uv*float2(2.0,-2.0)+float2(-1.0,1.0),0.0,1.0);
    djk_out.uv=uv; return djk_out;
}


float4 coverage(float2 uv) {
let dims=int2(textureDimensions(glass_coverage));
    return textureLoad(glass_coverage,clamp(int2(uv*float2(dims)),int2(0),dims-1),0);
}


float4 valid_source(float2 uv, bool first, bool center_inside) {
let mask=coverage(uv);
    if ((center_inside && mask.w<0.01)) { return float4(0.0); }
    let color=textureSampleLevel(source,linear_sampler,uv,0.0);
    if ((first)) {
        let dims=int2(textureDimensions(scene_depth));
        let depth=textureLoad(scene_depth,clamp(int2(uv*float2(dims)),int2(0),dims-1),0).r;
        if ((mask.w>0.01 && depth<=mask.z/max(mask.w,0.001)+0.5)) {
            if ((glass_settings.items[8].w>0.5)) {
                let background=textureLoad(world_background,clamp(int2(uv*float2(dims)),int2(0),dims-1),0);
                if ((background.a>mask.z/max(mask.w,0.001)+0.5)) { return float4(background.rgb,1.0); }
            }
            return float4(0.0);
        }
        let color_dims=int2(textureDimensions(source));
        let exact=textureLoad(source,clamp(int2(uv*float2(color_dims)),int2(0),color_dims-1),0);
        return float4(exact.rgb,1.0);
    }
    return color;
}


float4 gaussian(float2 uv, bool first) {
let step=1.0/float2(textureDimensions(source));
    let inside=coverage(uv).w>0.01;
    var sum=float4(0.0);
    for (var y=-1;y<=1;y+=1) { for (var x=-1;x<=1;x+=1) {
        let weight=djk_select(1.0,2.0,x==0)*djk_select(1.0,2.0,y==0);
        sum+=valid_source(clamp(uv+float2(float(x),float(y))*step,step*0.5,1.0-step*0.5),first,inside)*weight;
    } }
    return sum/16.0;
}


[shader("fragment")]
float4 fs_first(VertexOut input) : SV_Target0 {
return gaussian(input.uv,true);
}


[shader("fragment")]
float4 fs_next(VertexOut input) : SV_Target0 {
return gaussian(input.uv,false);
}
