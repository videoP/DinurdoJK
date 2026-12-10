// @djk-include ui/composite.wgsl#VertexIn

// @djk-include ui/composite.wgsl#VertexOut_2

@group(0) @binding(0) var ui_font: texture_2d<f32>;
@group(0) @binding(1) var ui_font_sampler: sampler;
@group(0) @binding(2) var ui_small_font: texture_2d<f32>;
@group(0) @binding(3) var ui_splash: texture_2d<f32>;
@group(0) @binding(4) var ui_keys: texture_2d<f32>;
@group(0) @binding(5) var ui_icons: texture_2d<f32>;
@group(0) @binding(6) var ui_team_icons: texture_2d<f32>;
@group(0) @binding(7) var ui_ext_images: texture_2d<f32>;
// Clean TrueType UI font (scoreboard, kill feed), mipped; see ui::text::clean_text.
@group(0) @binding(8) var ui_clean_font: texture_2d<f32>;
// On-demand connected-player scoreboard/specHUD icons; see renderer::sync_ui_avatars.
@group(0) @binding(9) var ui_avatars: texture_2d<f32>;
// Shader Remaps thumbnail slots; see renderer::set_remap_thumb.
@group(0) @binding(10) var ui_remap_thumbs: texture_2d<f32>;
@group(0) @binding(11) var ui_jura_fallback: texture_2d<f32>;
@group(0) @binding(12) var ui_chat_emojis: texture_2d<f32>;

// Same source controls both ordinary sRGB and encoded UNORM output.
// In encoded mode the RGB sampled from the atlas is already encoded.
@group(1) @binding(0) var<uniform> ui_gamma: vec4<f32>;
// @djk-include ui/composite.wgsl#encode_srgb
fn compensate_ui(v: vec4<f32>) -> vec4<f32> {
    let encoded = select(v.rgb, encode_srgb(v.rgb), ui_gamma.y > 0.5);
    let corrected = pow(clamp(encoded, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(ui_gamma.x));
    return vec4<f32>(select(corrected, decode_srgb(corrected), ui_gamma.y > 0.5), v.a);
}

@vertex
// @djk-include ui/composite.wgsl#vs_main_2

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    // Gradients in uniform control flow, for the mipped clean font below.
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    if input.textured < 0.5 {
        return compensate_ui(input.color);
    }
    var glyph: vec4<f32>;
    if input.textured < 1.5 {
        glyph = textureSampleLevel(ui_font, ui_font_sampler, input.uv, 0.0);
    } else if input.textured < 2.5 {
        glyph = textureSampleLevel(ui_small_font, ui_font_sampler, input.uv, 0.0);
    } else if input.textured < 3.5 {
        let splash = textureSampleLevel(ui_splash, ui_font_sampler, input.uv, 0.0);
        return compensate_ui(splash * input.color);
    } else if input.textured < 4.5 {
        // gfx/hud/keys art: an ordinary alpha-blended 2D pic, tinted by vertex colour.
        return compensate_ui(textureSampleLevel(ui_keys, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured < 5.5 {
        // gfx/2d/lag and gfx/2d/net (lagometer): likewise an ordinary 2D pic.
        return compensate_ui(textureSampleLevel(ui_icons, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured < 6.5 {
        // Dynamic CG_DrawTeamOverlay model/weapon/powerup atlas.
        return compensate_ui(textureSampleLevel(ui_team_icons, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured < 7.5 {
        // Pixel-exact sprite crops: point read of the same atlas, as in ui.wgsl.
        if input.textured > 7.125 {
            let dim = textureDimensions(ui_ext_images);
            let texel = clamp(vec2<i32>(floor(input.uv * vec2<f32>(dim))),
                              vec2<i32>(0), vec2<i32>(dim) - vec2<i32>(1));
            return compensate_ui(textureLoad(ui_ext_images, texel, 0) * input.color);
        }
        // Game images requested by extension hud_image() calls.
        return compensate_ui(textureSampleLevel(ui_ext_images, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured < 8.5 {
        glyph = textureSampleGrad(ui_clean_font, ui_font_sampler, input.uv, uv_dx, uv_dy);
    } else if input.textured < 9.5 {
        return compensate_ui(textureSampleLevel(ui_avatars, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured < 10.5 {
        // Shader Remaps thumbnail slot atlas; see ui::shader_remap.
        return compensate_ui(textureSampleLevel(ui_remap_thumbs, ui_font_sampler, input.uv, 0.0) * input.color);
    } else if input.textured > 13.5 {
        return compensate_ui(textureSampleLevel(ui_chat_emojis, ui_font_sampler, input.uv, 0.0) * input.color);
    } else {
        glyph = textureSampleGrad(ui_jura_fallback, ui_font_sampler, input.uv, uv_dx, uv_dy);
        if input.textured > 12.5 {
            // Embedded color emoji keep their authored RGB and caller opacity.
            return compensate_ui(vec4<f32>(glyph.rgb, input.color.a * glyph.a));
        }
        if input.textured > 11.5 {
            glyph.a = min(glyph.a * 2.0, 1.0);
        }
    }
    return compensate_ui(vec4<f32>(input.color.rgb, input.color.a * glyph.a));
}
