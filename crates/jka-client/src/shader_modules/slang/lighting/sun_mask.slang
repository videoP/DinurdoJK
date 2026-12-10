// Baked sun flux installation. Loaded by renderer/screen_slang.rs; sun_mask.wgsl
// is the fallback and must match.
[[vk::binding(0,0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1,0)]] Texture2D<float4> mask : register(t1, space0);
[[vk::binding(2,0)]] SamplerState mask_sampler : register(s2, space0);
[shader("vertex")] float4 vs_main(uint index : SV_VulkanVertexID) : SV_Position {
    const float2 positions[3] = {float2(-1,-1),float2(3,-1),float2(-1,3)};
    return float4(positions[index],0,1);
}
[shader("fragment")] float4 fs_main(float4 position : SV_Position) : SV_Target0 {
    uint w,h; source.GetDimensions(w,h);
    let rgb = source.Load(int3(int2(position.xy),0)).rgb;
    let uv = position.xy / float2(w,h);
    let flux = mask.SampleLevel(mask_sampler,uv,0).r;
    return float4(rgb,flux);
}
