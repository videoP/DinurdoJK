// Opaque JKA recipes from bsp_lean.wgsl::fs_world_minimal. The world
// compiler selects only compatible material keys. The existing vertex
// shader still owns authored tcGen, tcMods, and geometry.
//
// Bindings are physical Vulkan slots of the registered lean world layout.
// The uniform prefixes include every byte leading to the fields used here.
struct CameraPrefix
{
    float4 viewProjection[4];
    float4 positionTime;
    float4 clipPlane;
    uint4 renderFlags;
};

struct MaterialPrefix
{
    uint4 header;
    float4 vectorS;
    float4 vectorT;
    float4 tcMods[8];
    float4 color;
};

// DX12 uses WGPU's physical root signature, not logical binding numbers.
// The reviewed candidate must match the actual Naga vertex signature before
// approval. Do not enable unreviewed DXIL by merely compiling this file.
#ifdef DJK_DXIL
ConstantBuffer<CameraPrefix> camera : register(b0, space0);
Texture2D<float4> baseTexture : register(t3, space0);
Texture2D<float4> lightmapTexture : register(t4, space0);
ConstantBuffer<MaterialPrefix> material : register(b2, space0);
StructuredBuffer<uint> surfaceSamplerIndices : register(t27, space0);
SamplerState surfaceSamplerHeap[2048] : register(s0, space0);
#define baseSampler surfaceSamplerHeap[surfaceSamplerIndices[0]]
#define lightmapSampler surfaceSamplerHeap[surfaceSamplerIndices[1]]
#else
[[vk::binding(0, 0)]] ConstantBuffer<CameraPrefix> camera;
[[vk::binding(0, 1)]] Texture2D<float4> baseTexture;
[[vk::binding(1, 1)]] SamplerState baseSampler;
[[vk::binding(2, 1)]] Texture2D<float4> lightmapTexture;
[[vk::binding(3, 1)]] SamplerState lightmapSampler;
[[vk::binding(4, 1)]] ConstantBuffer<MaterialPrefix> material;
#endif

struct FragmentInput
{
#ifdef DJK_DXIL
    centroid float2 uv : LOC0;
    centroid float2 lightmapUv : LOC1;
    float4 color : LOC2;
#else
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmapUv : TEXCOORD1;
    [[vk::location(2)]] float4 color : COLOR0;
#endif
};

static const uint VertexLit = 0x00020000;
static const uint HasLightmap = 0x01000000;
static const uint EncodedModulation = 0x10000000;

float3 decodeSrgb(float3 encoded)
{
    float3 value = max(encoded, 0.0);
    return select(value <= 0.04045, value / 12.92, pow((value + 0.055) / 1.055, 2.4));
}

[shader("fragment")]
float4 fs_world_minimal(FragmentInput input) : SV_Target0
{
    uint renderFlags = camera.renderFlags.y;
    if ((renderFlags & (1u << 25)) != 0)
        return float4(0.72, 0.78, 0.81, 1.0);

    float4 texel = baseTexture.Sample(baseSampler, input.uv);
    float alpha = texel.a * material.color.a;
    bool encoded = (material.header.w & EncodedModulation) != 0;
    if ((renderFlags & (1u << 24)) != 0)
        return float4(encoded ? decodeSrgb(texel.rgb) : texel.rgb, alpha);

    if ((renderFlags & (1u << 23)) != 0)
    {
        float3 light = 1.0;
        bool hasLightmap = DJK_LIGHTMAP_RECIPE == 1 || (material.header.z & HasLightmap) != 0;
        if (hasLightmap && input.lightmapUv.x >= 0.0)
            light = lightmapTexture.Sample(lightmapSampler, input.lightmapUv).rgb;
        else if ((material.header.z & VertexLit) != 0)
            light = input.color.rgb;
        float3 color = encoded ? decodeSrgb(texel.rgb) : texel.rgb;
        return float4(color * (DJK_LIGHTMAP_RECIPE == 2 ? float3(1.0) : light), alpha);
    }

    if (DJK_LIGHTMAP_RECIPE == 2)
        alpha = material.color.a;
    float3 result = encoded
        ? decodeSrgb(texel.rgb * clamp(material.color.rgb, 0.0, 1.0))
        : texel.rgb * material.color.rgb;
    if (DJK_LIGHTMAP_RECIPE == 1 && input.lightmapUv.x >= 0.0)
        result *= lightmapTexture.Sample(lightmapSampler, input.lightmapUv).rgb;
    return float4(result, alpha);
}
