// forward. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/materials__textureDimensions_be64088606c5.slang"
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
#include "djk_shared/materials__textureStore_876cfb7bae40.slang"

struct Params {
    float4 camera;
    uint2 size;
    uint2 _pad;
};

struct Receiver {
    float4 position;
    float4 normal;
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Receiver> receivers : register(t1, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<float4> irradiance : register(t2, space0);

uint djk_length_irradiance() { uint n, stride; irradiance.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> light_image : register(u3, space0);

[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> receiver_image : register(u4, space0);


[shader("compute")]
[numthreads(8, 8, 1)]
void pack(uint3 id : SV_DispatchThreadID) {
if ((any(id.xy>=params.size))) { return; }
    let i=id.x+id.y*params.size.x;
    let r=receivers[i];let e=irradiance[i];
    let p=int3(int2(id.xy),0);
    let relative=r.position.xyz-params.camera.xyz;
    if ((r.position.w<=0.0 || e.w<=0.0 || !all(abs(relative)<=float3(65504.0)))) {
        textureStore(light_image,p,float4(0.0));
        textureStore(receiver_image,p,float4(0.0));return;
    }
    textureStore(light_image,p,float4(clamp(e.rgb,float3(0.0),float3(65504.0)),1.0));
    textureStore(receiver_image,p,float4(relative,1.0));
}
