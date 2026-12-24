// Recolours the relighting sky; keeps directional hue and peak radiance
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }

[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);

[[vk::binding(1, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> out_atlas : register(u1, space0);

[[vk::binding(2, 0)]] ConstantBuffer<float4> tint : register(b2, space0);


[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
if (any(id.xy >= textureDimensions(out_atlas))) { return; }
    let at = int2(id.xy);
    let texel = textureLoad(source, at, 0);
    let rgb = max(texel.rgb, float3(0.0));
    let peak = max(rgb.r, max(rgb.g, rgb.b));
    
    let reference = max(textureLoad(source, int2(312, int(textureDimensions(source).y)-56), 0).rgb, float3(0.0));
    let ref_peak = max(reference.r, max(reference.g, reference.b));
    let filtered = rgb * tint.rgb / max(reference, float3(max(ref_peak*0.01, 1e-8)));
    let maximum = max(filtered.r, max(filtered.g, filtered.b));
    let recolored = djk_select(tint.rgb * peak, filtered * (peak / max(maximum, 1e-8)), maximum > 1e-8);
    textureStore(out_atlas, at, float4(recolored, dot(recolored, float3(0.2126, 0.7152, 0.0722))));
}
