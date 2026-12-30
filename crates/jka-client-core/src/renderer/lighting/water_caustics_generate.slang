// Reflected water light without Tidewater: Tidewater's caustic splat
// (Caustics__causticsFine0/1 and Broad0/1, Caustics.js) over the derivatives of
// its two short-wave cascades (ocean/tidewater/caustic_waves.rs). Each draw is
// one focal plane into channel x or y.
// WATER_CAUSTIC_MIP selects the mip-chain entry points instead.
#if !WATER_CAUSTIC_MIP
struct CausticGen {
    float4 params;    // x tile (m), y focal depth (m), z grid cells, w channel
    float4 sun;       // xyz toward the sun
    float4 source;    // x derivative layer, y its level
};
[[vk::binding(0, 0)]] ConstantBuffer<CausticGen> cgen;
[[vk::binding(1, 0)]] Texture2DArray<float4> derivatives;
[[vk::binding(2, 0)]] SamplerState linear_repeat;

struct CauOut { float4 pos : SV_Position; [[vk::location(0)]] float2 vOld : TEXCOORD0; [[vk::location(1)]] float2 vNew : TEXCOORD1; };

// One triangle strip per grid row (instance), over [-0.35, 1.35]^2 like Tidewater's grid.
[shader("vertex")] CauOut vs_splat(uint vi : SV_VulkanVertexID, uint row : SV_VulkanInstanceID) {
    let cells = cgen.params.z;
    let cell = float2(float(vi / 2u), float(row + (vi & 1u)));
    let uv = cell / cells * 1.7 - 0.35;
    let tile = cgen.params.x;
    let p = uv * tile;
    let d = derivatives.SampleLevel(linear_repeat, float3(uv, cgen.source.x), cgen.source.y);
    let s = float2(d.x / max(d.z + 1.0, 0.3), d.y / max(d.w + 1.0, 0.3));
    let n = normalize(float3(-s.x, 1.0, -s.y));
    let sunDir = cgen.sun.xyz;
    let T = refract(-sunDir, n, 1.0 / 1.333);
    let tDown = max(-T.y, 0.15);
    // flat-surface refraction offset is removed so the pattern stays registered
    // with the entry point (the lookup re-applies it)
    let T0 = refract(-sunDir, float3(0.0, 1.0, 0.0), 1.0 / 1.333);
    let off = (T.xz / tDown - T0.xz / max(-T0.y, 0.15)) * cgen.params.y;
    let qq = p + off;
    CauOut o = {};
    o.vOld = p;
    o.vNew = qq;
    let ndc = qq / tile * 2.0 - 1.0;
    // texture v runs with +z, as the lookup reads it
    o.pos = float4(ndc.x, -ndc.y, 0.0, 1.0);
    return o;
}

[shader("fragment")] float4 fs_splat(CauOut twIn) : SV_Target0 {
    // area ratio between the surface patch and its image on the floor
    let ao = abs(ddx(twIn.vOld).x * ddy(twIn.vOld).y - ddx(twIn.vOld).y * ddy(twIn.vOld).x);
    let an = abs(ddx(twIn.vNew).x * ddy(twIn.vNew).y - ddx(twIn.vNew).y * ddy(twIn.vNew).x);
    // Tidewater's soft limit on nearly folded cells
    let I = ao / max(an + ao * (1.0 / 8.0), 1e-9);
    return cgen.params.w < 0.5 ? float4(I, 0.0, 0.0, 1.0) : float4(0.0, I, 0.0, 1.0);
}
#else
// Mip chain: a bilinear read at the centre of each 2x2 block of the level above.
[[vk::binding(0, 0)]] Texture2D<float4> mip_source;
[[vk::binding(1, 0)]] SamplerState mip_sampler;

struct MipOut { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };

[shader("vertex")] MipOut vs_mip(uint vi : SV_VulkanVertexID) {
    let p = float2(float((vi << 1u) & 2u), float(vi & 2u));
    MipOut o = {};
    o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = float2(p.x, 1.0 - p.y);
    return o;
}

[shader("fragment")] float4 fs_mip(MipOut input) : SV_Target0 {
    return mip_source.SampleLevel(mip_sampler, input.uv, 0.0);
}
#endif
