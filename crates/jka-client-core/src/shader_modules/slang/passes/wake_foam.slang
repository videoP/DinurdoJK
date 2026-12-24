// Wake foam window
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

struct FoamParams {
    float4 window;
    float4 previous;
    float4 sim;
    float4 extra;
};

[[vk::binding(0, 0)]] ConstantBuffer<FoamParams> p : register(b0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> previous_foam : register(t1, space0);

[[vk::binding(2, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> out_foam : register(u2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> sim_vd : register(t3, space0);

[[vk::binding(4, 0)]] SamplerState linear_clamp : register(s4, space0);

[[vk::binding(5, 0)]] StructuredBuffer<float4> stamps : register(t5, space0);

uint djk_length_stamps() { uint n, stride; stamps.GetDimensions(n,stride); return n; }


[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
let size = textureDimensions(out_foam);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let uv = (float2(id.xy) + 0.5) / float2(size);
    let world = p.window.xy + (uv - 0.5) * p.window.z;
    var velocity = float2(0.0);
    if (p.sim.w > 0.0) {
        let suv = (world - p.sim.xy) * p.sim.z + 0.5;
        if (all(suv > float2(0.0)) && all(suv < float2(1.0))) {
            velocity = textureSampleLevel(sim_vd, linear_clamp, suv, 0.0).rg;
        }
    }
    
    let source = world - velocity * p.sim.w * p.window.w;
    let puv = (source - p.previous.xy) / p.window.z + 0.5;
    var foam = 0.0;
    if (all(puv > float2(0.0)) && all(puv < float2(1.0))) {
        let texel = 1.0 / float2(size);
        let c = textureSampleLevel(previous_foam, linear_clamp, puv, 0.0).r;
        let around = 0.25 * (textureSampleLevel(previous_foam, linear_clamp, puv + float2(texel.x, 0.0), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv - float2(texel.x, 0.0), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv + float2(0.0, texel.y), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv - float2(0.0, texel.y), 0.0).r);
        foam = lerp(c, around, p.extra.x) * p.previous.z;
    }
    for (var i = 0u; i < uint(p.previous.w); i++) {
        let s = stamps[i];
        let d = distance(world, s.xy);
        foam += s.w * p.window.w * (1.0 - smoothstep(0.35 * s.z, s.z, d));
    }
    textureStore(out_foam, int2(id.xy), float4(min(foam, 1.25), 0.0, 0.0, 1.0));
}
