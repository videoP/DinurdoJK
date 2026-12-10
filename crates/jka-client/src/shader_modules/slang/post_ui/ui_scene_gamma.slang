// Live on Vulkan (renderer/ui_slang.rs). Keep in step with ui_scene_gamma.wgsl, the other-backend path.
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
[[vk::binding(0, 0)]] Texture2D<float4> ui_font : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState ui_font_sampler : register(s1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> ui_small_font : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> ui_splash : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> ui_keys : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> ui_icons : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> ui_team_icons : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> ui_ext_images : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> ui_clean_font : register(t8, space0);
[[vk::binding(9, 0)]] Texture2D<float4> ui_avatars : register(t9, space0);
[[vk::binding(10, 0)]] Texture2D<float4> ui_remap_thumbs : register(t10, space0);
[[vk::binding(11, 0)]] Texture2D<float4> ui_jura_fallback : register(t11, space0);
[[vk::binding(12, 0)]] Texture2D<float4> ui_chat_emojis : register(t12, space0);
#include "color.slang"
struct UiGamma {float4 values;};
[[vk::binding(0, 1)]] ConstantBuffer<UiGamma> gamma_control : register(b0, space1);
float4 compensate_ui(float4 v) {float3 encoded=gamma_control.values.y>0.5?encode_srgb(v.rgb):v.rgb;
    float3 corrected=pow(clamp(encoded,0.0,1.0),gamma_control.values.x);
    return float4(gamma_control.values.y>0.5?decode_srgb(corrected):corrected,v.a);}
[shader("fragment")] float4 fs_main(VertexOut input) : SV_Target0 {
    // Gradients in uniform control flow, for the mipped clean font below.
    float2 uv_dx = ddx(input.uv);
    float2 uv_dy = ddy(input.uv);
    if (input.textured < 0.5) {
        return compensate_ui(input.color);
    }
    float4 glyph;
    if (input.textured < 1.5) {
        glyph = ui_font.SampleLevel(ui_font_sampler, input.uv, 0.0);
    } else if (input.textured < 2.5) {
        glyph = ui_small_font.SampleLevel(ui_font_sampler, input.uv, 0.0);
    } else if (input.textured < 3.5) {
        float4 splash = ui_splash.SampleLevel(ui_font_sampler, input.uv, 0.0);
        return compensate_ui(splash * input.color);
    } else if (input.textured < 4.5) {
        // gfx/hud/keys art: an ordinary alpha-blended 2D pic, tinted by vertex colour.
        return compensate_ui(ui_keys.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured < 5.5) {
        // gfx/2d/lag and gfx/2d/net (lagometer): likewise an ordinary 2D pic.
        return compensate_ui(ui_icons.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured < 6.5) {
        // Dynamic CG_DrawTeamOverlay model/weapon/powerup atlas.
        return compensate_ui(ui_team_icons.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured < 7.5) {
        // Pixel-exact sprite crops: point read of the same atlas, as in ui.slang.
        if (input.textured > 7.125) {
            uint2 dim = dimensions(ui_ext_images);
            int2 texel = clamp(int2(floor(input.uv * float2(dim))),
                              int2(0), int2(dim) - int2(1));
            return compensate_ui(ui_ext_images.Load(int3(texel,0)) * input.color);
        }
        // Game images requested by extension hud_image() calls.
        return compensate_ui(ui_ext_images.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured < 8.5) {
        glyph = ui_clean_font.SampleGrad(ui_font_sampler, input.uv, uv_dx, uv_dy);
    } else if (input.textured < 9.5) {
        return compensate_ui(ui_avatars.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured < 10.5) {
        // Shader Remaps thumbnail slot atlas; see ui::shader_remap.
        return compensate_ui(ui_remap_thumbs.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else if (input.textured > 13.5) {
        return compensate_ui(ui_chat_emojis.SampleLevel(ui_font_sampler, input.uv, 0.0) * input.color);
    } else {
        glyph = ui_jura_fallback.SampleGrad(ui_font_sampler, input.uv, uv_dx, uv_dy);
        if (input.textured > 12.5) {
            // Embedded color emoji keep their authored RGB and caller opacity.
            return compensate_ui(float4(glyph.rgb, input.color.a * glyph.a));
        }
        if (input.textured > 11.5) {
            glyph.a = min(glyph.a * 2.0, 1.0);
        }
    }
    return compensate_ui(float4(input.color.rgb, input.color.a * glyph.a));
}
