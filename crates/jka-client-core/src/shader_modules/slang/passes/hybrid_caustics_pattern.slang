// Hybrid procedural caustics: 32 phases packed
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint2 textureDimensions(RWTexture2DArray<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint2(w, h); }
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

[[vk::binding(0, 0)]] [[vk::image_format("rgba8")]] RWTexture2DArray<float4> frames : register(u0, space0);


[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
if ((gid.x >= 256u || gid.y >= 256u || gid.z >= 8u)) { return; }
    let tau = 6.283185307179586;
    let p = (float2(gid.xy) + float2(0.5)) * (tau / 256.0);
    var output = float4(0.0);
    for (var channel = 0u; channel < 4u; channel += 1u) {
    let t = float(gid.z * 4u + channel) * (tau / 32.0);
    
    
    let warp = float2(
        sin(p.y * 3.0 + t) + 0.45 * sin(p.x * 5.0 - t * 2.0),
        cos(p.x * 4.0 - t) + 0.38 * sin(p.y * 7.0 + t * 3.0)
    ) * 0.16;
    let q = p + warp;
    let a = 0.67 * sin(q.x * 4.0 + q.y * 3.0 + t)
          + 0.56 * sin(q.x * 7.0 - q.y * 4.0 - t * 2.0)
          + 0.44 * cos(q.x * 2.0 + q.y * 8.0 + t * 3.0);
    let b = 0.72 * cos(q.x * 5.0 - q.y * 6.0 - t)
          + 0.48 * sin(q.x * 9.0 + q.y * 2.0 + t * 2.0);
    let web = exp2(-14.0 * a * a) * 0.86 + exp2(-24.0 * b * b) * 0.40;
    let brightness = clamp(web, 0.0, 1.0);
    output[channel] = brightness;
    }
    textureStore(frames, int2(gid.xy), int(gid.z), output);
}
