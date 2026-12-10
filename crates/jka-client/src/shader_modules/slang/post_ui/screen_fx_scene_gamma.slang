// Live on Vulkan (renderer/ui_slang.rs). Keep in step with screen_fx_scene_gamma.wgsl, the other-backend path.
#include "fullscreen.slang"
struct VertexIn {
    [[vk::location(0)]] float2 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD0;
    [[vk::location(2)]] float4 color : COLOR0;
    [[vk::location(3)]] float textured : TEXCOORD1;
};
struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : COLOR0;
    [[vk::location(2)]] float textured : TEXCOORD1;
};
[shader("vertex")] VertexOut vs_main(VertexIn input) {
    VertexOut o; o.position=float4(input.position,0,1);o.uv=input.uv;o.color=input.color;o.textured=input.textured;return o;
}
[[vk::binding(0, 0)]] Texture2D<float4> effect_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState effect_sampler : register(s1, space0);
#include "color.slang"
struct UiGamma {float4 values;};
[[vk::binding(0, 1)]] ConstantBuffer<UiGamma> gamma_control : register(b0, space1);
[shader("fragment")] float4 fs_main(VertexOut input) : SV_Target0 {
    float4 texel = effect_texture.SampleLevel(effect_sampler, input.uv, 0.0) * input.color;
    if ((input.textured > 1.5 && input.textured < 2.5 && texel.a < 0.5)) { discard; }
    if ((input.textured > 2.5 && input.textured < 3.5 && texel.a < 0.75)) { discard; }
    if ((input.textured > 3.5 && input.textured < 4.5 && texel.a <= 0.0)) { discard; }
    if ((input.textured > 4.5 && texel.a >= 0.5)) { discard; }
    return float4(pow(clamp(texel.rgb, float3(0.0), float3(1.0)),
                         float3(gamma_control.values.x)), texel.a);
}
