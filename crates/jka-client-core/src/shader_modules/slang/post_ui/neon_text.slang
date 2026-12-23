// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_text.wgsl, the other-backend path.
struct View {float4 size;};
[[vk::binding(0, 0)]] ConstantBuffer<View> view : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> aurebesh : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> latin : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState atlas_sampler : register(s3, space0);
struct In {
    [[vk::location(0)]] float2 position:POSITION;
    [[vk::location(1)]] float2 uv:TEXCOORD0;
    [[vk::location(2)]] float4 color:COLOR0;
    [[vk::location(3)]] float4 params:TEXCOORD1;
};
struct Out {
    float4 position:SV_Position;
    [[vk::location(0)]] float2 uv:TEXCOORD0;
    [[vk::location(1)]] float4 color:COLOR0;
    [[vk::location(2)]] float4 params:TEXCOORD1;
};
[shader("vertex")] Out vs_main(In input) {
    Out o;o.position=float4(input.position/view.size.xy*float2(2,-2)+float2(-1,1),0,1);o.uv=input.uv;o.color=input.color;o.params=input.params;return o;
}
float rounded_box(float2 p,float2 half_size,float radius) {float2 q=abs(p)-half_size+radius;return length(max(q,0.0))+min(max(q.x,q.y),0.0)-radius;}

[shader("fragment")] float4 fs_main(Out input):SV_Target0 {
    uint mode = uint(input.params.x + 0.5);
    if (mode == 1u) {
        float a = aurebesh.Sample(atlas_sampler, input.uv).a * input.color.a;
        return float4(input.color.rgb * a, a);
    }
    if (mode == 2u) {
        float a = latin.Sample(atlas_sampler, input.uv).a * input.color.a;
        return float4(input.color.rgb * a, a);
    }
    if (mode == 3u) {
        // A backlit acrylic sign: two fluorescent tubes behind a diffuser,
        // a hotter band where they sit, a dark aluminium frame.
        float2 size = input.params.yz;
        float2 p = (input.uv - 0.5) * size;
        float outer = rounded_box(p, size * 0.5, 5.0);
        float frame = 4.0;
        float inner = rounded_box(p, size * 0.5 - float2(frame), 3.0);
        float coverage = 1.0 - smoothstep(-0.75, 0.75, outer);
        float face = 1.0 - smoothstep(-0.75, 0.75, inner);
        float x = input.uv.x;
        float tubes = 0.80 + 0.12 * exp(-pow((x - 0.3) / 0.16, 2.0)) + 0.12 * exp(-pow((x - 0.7) / 0.16, 2.0));
        float falloff = 1.0 - 0.10 * pow(abs(input.uv.y - 0.5) * 2.0, 3.0);
        float edge_shadow = smoothstep(0.0, 9.0, -inner);
        float3 lit = input.color.rgb * tubes * falloff * lerp(0.82, 1.0, edge_shadow);
        float3 metal = float3(0.018, 0.019, 0.022) * (1.0 + 0.6 * smoothstep(-frame, 0.0, -abs(inner + frame * 0.5)));
        float3 rgb = lerp(metal, lit, face);
        return float4(rgb * coverage, coverage);
    }
    return float4(input.color.rgb * input.color.a, input.color.a);
}
