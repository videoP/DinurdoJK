struct FSIn { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };
[shader("vertex")] FSIn vs(uint i : SV_VulkanVertexID) {
    let p = float2(float((i << 1u) & 2u), float(i & 2u));
    FSIn o = {}; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = float2(p.x, 1.0 - p.y); return o;
}
