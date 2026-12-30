// r_aoDebug 1: the map's baked AO alone, drawn again over the pixels where the map is the visible surface.
// DJK_AUTHORED (render_defined, r_aoDebug 3) multiplies in the AO channel of packed PBR textures.
// DJK_SAMPLES (render_defined) is set only when the scene depth is multisampled.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/ao_frame.slang"

#ifdef DJK_SAMPLES
[[vk::binding(1, 0)]] Texture2DMS<float> depth_tex : register(t1, space0);
#else
[[vk::binding(1, 0)]] Texture2D<float> depth_tex : register(t1, space0);
#endif
[[vk::binding(2, 0)]] StructuredBuffer<float2> atlas_uv : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> atlas : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState atlas_sampler : register(s4, space0);

#ifdef DJK_AUTHORED
// The start of `Material` in lighting/depth_prepass.slang.
struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
};
[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);
[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);
[[vk::binding(13, 1)]] Texture2D<float4> roughness_texture : register(t13, space1);
static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;
static const uint MATERIAL_FLAG_PACKED_RMO = 0x00000200u;

// `generated_uv` of depth_prepass.slang for the materials that can carry packed PBR (base texture
// coordinates), without its turb and stretch. Parallax and weather do not move the texture here.
float2 material_uv(float2 uv) {
    let elapsed = frame.size.z - material.params.w;
    let time = material.vector_t.w > 0.0 ? min(elapsed, material.vector_t.w) : elapsed;
    for (var i = 0u; i < min(material.header.y, 4u); i++) {
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if (kind == 2u) {
            uv *= a.yz;
        } else if (kind == 3u) {
            let angle = -a.y * time * 0.017453292519943295;
            let p = uv - 0.5;
            uv = float2(p.x * cos(angle) - p.y * sin(angle), p.x * sin(angle) + p.y * cos(angle)) + 0.5;
        } else if (kind == 4u) {
            uv = float2(uv.x * a.y + uv.y * a.z + a.w, uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}

float authored_ao(float2 uv) {
    let packed = MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_PACKED_RMO;
    if ((material.header.z & packed) != packed) { return 1.0; }
    return clamp(roughness_texture.Sample(base_sampler, uv).b, 0.0, 1.0);
}
#endif

// The debug view's white, kept below what bloom picks up. `WHITE` in renderer/ao_fields/debug.rs, and
// `ssao_debug_color` in the post shaders divides it out again.
static const float WHITE = 0.8;

struct WorldOut {
    float4 pos : SV_Position;
    // Atlas coordinate, then the vertex value and whether to use it instead.
    [[vk::location(0)]] float4 ao : TEXCOORD0;
#ifdef DJK_AUTHORED
    [[vk::location(1)]] float2 uv : TEXCOORD1;
#endif
};

[shader("vertex")]
WorldOut vs_main([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float vertex_ao : TEXCOORD1,
#ifdef DJK_AUTHORED
    [[vk::location(2)]] float2 base_uv : TEXCOORD2,
#endif
    uint i : SV_VulkanVertexID) {
    uint count, stride;
    atlas_uv.GetDimensions(count, stride);
    let uv = i < count ? atlas_uv[i] : float2(-1.0);
    var result = (WorldOut)0;
    result.pos = mul(float4(position, 1.0), frame.view_proj);
    result.ao = float4(uv, vertex_ao, uv.x >= 0.0 ? 0.0 : 1.0);
#ifdef DJK_AUTHORED
    result.uv = material_uv(base_uv);
#endif
    return result;
}

[shader("fragment")]
float4 fs_main(WorldOut input) : SV_Target0 {
    let pixel = int2(input.pos.xy);
    let slope = fwidth(input.pos.z);
#ifdef DJK_SAMPLES
    var seen = 0.0;
    for (var i = 0u; i < DJK_SAMPLES; i++) { seen = max(seen, depth_tex.Load(pixel, int(i))); }
#else
    let seen = depth_tex.Load(int3(pixel, 0));
#endif
    var ao = input.ao.w > 0.5 ? clamp(input.ao.z, 0.0, 1.0) : 1.0 - atlas.SampleLevel(atlas_sampler, input.ao.xy, 0.0).r;
    if (frame.size.w < 0.5) { ao = 1.0; }
#ifdef DJK_AUTHORED
    ao *= authored_ao(input.uv);
#endif
    // Something else is in front here, or the map surface was cut away.
    if (abs(seen - input.pos.z) > slope + seen * 0.002) { discard; }
    return float4(float3(ao * WHITE), 1.0);
}
