// egui 0.36.2 (vendor/egui-wgpu-0.36.2): the panel and overlay pipeline
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct VertexOutput {
    [[vk::location(0)]] float2 tex_coord : TEXCOORD0;
    [[vk::location(1)]] float4 color : TEXCOORD1;
    float4 position : SV_Position;
};

struct Locals {
    float2 screen_size;
    uint dithering;
    uint predictable_texture_filtering;
};

[[vk::binding(0, 0)]] ConstantBuffer<Locals> r_locals : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> r_tex_color : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState r_tex_sampler : register(s1, space1);

float interleaved_gradient_noise(float2 n);

float3 dither_interleaved(float3 rgb, float levels, float4 frag_coord);

float3 linear_from_gamma_rgb(float3 srgb);

float4 unpack_color(uint color);

float4 position_from_screen(float2 screen_pos);

float4 sample_texture(VertexOutput in);


float interleaved_gradient_noise(float2 n) {
let f = 0.06711056 * n.x + 0.00583715 * n.y;
    return frac(52.9829189 * frac(f));
}


float3 dither_interleaved(float3 rgb, float levels, float4 frag_coord) {
var noise = interleaved_gradient_noise(frag_coord.xy);
    
    noise = (noise - 0.5) * 0.95;
    return rgb + noise / (levels - 1.0);
}


float3 linear_from_gamma_rgb(float3 srgb) {
let cutoff = srgb < float3(0.04045);
    let lower = srgb / float3(12.92);
    let higher = pow((srgb + float3(0.055)) / float3(1.055), float3(2.4));
    return djk_select(higher, lower, cutoff);
}


float4 unpack_color(uint color) {
return float4(
        float(color & 255u),
        float((color >> 8u) & 255u),
        float((color >> 16u) & 255u),
        float((color >> 24u) & 255u)
    ) / 255.0;
}


float4 position_from_screen(float2 screen_pos) {
return float4(
        2.0 * screen_pos.x / r_locals.screen_size.x - 1.0,
        1.0 - 2.0 * screen_pos.y / r_locals.screen_size.y,
        0.0,
        1.0
    );
}


[shader("vertex")]
VertexOutput vs_main([[vk::location(0)]] float2 a_pos : TEXCOORD0, [[vk::location(1)]] float2 a_tex_coord : TEXCOORD1, [[vk::location(2)]] uint a_color : TEXCOORD2) {
VertexOutput djk_out = (VertexOutput)0;
    djk_out.tex_coord = a_tex_coord;
    djk_out.color = unpack_color(a_color);
    djk_out.position = position_from_screen(a_pos);
    return djk_out;
}


float4 sample_texture(VertexOutput in) {
if (r_locals.predictable_texture_filtering == 0) {
        
        return textureSample(r_tex_color, r_tex_sampler, in.tex_coord);
    } else {
        
        let texture_size = int2(textureDimensions(r_tex_color, 0));
        let texture_size_f = float2(texture_size);
        let pixel_coord = in.tex_coord * texture_size_f - 0.5;
        let pixel_fract = frac(pixel_coord);
        let pixel_floor = int2(floor(pixel_coord));

        
        let max_coord = texture_size - int2(1, 1);
        let p00 = clamp(pixel_floor + int2(0, 0), int2(0, 0), max_coord);
        let p10 = clamp(pixel_floor + int2(1, 0), int2(0, 0), max_coord);
        let p01 = clamp(pixel_floor + int2(0, 1), int2(0, 0), max_coord);
        let p11 = clamp(pixel_floor + int2(1, 1), int2(0, 0), max_coord);

        
        let tl = textureLoad(r_tex_color, p00, 0);
        let tr = textureLoad(r_tex_color, p10, 0);
        let bl = textureLoad(r_tex_color, p01, 0);
        let br = textureLoad(r_tex_color, p11, 0);

        
        let top = lerp(tl, tr, pixel_fract.x);
        let bottom = lerp(bl, br, pixel_fract.x);
        return lerp(top, bottom, pixel_fract.y);
    }
}


[shader("fragment")]
float4 fs_main_linear_framebuffer(VertexOutput in) : SV_Target0 {
let tex_gamma = sample_texture(in);
    var out_color_gamma = in.color * tex_gamma;
    
    
    
    
    if (r_locals.dithering == 1) {
        let out_color_gamma_rgb = dither_interleaved(out_color_gamma.rgb, 256.0, in.position);
        out_color_gamma = float4(out_color_gamma_rgb, out_color_gamma.a);
    }
    let out_color_linear = linear_from_gamma_rgb(out_color_gamma.rgb);
    return float4(out_color_linear, out_color_gamma.a);
}


[shader("fragment")]
float4 fs_main_gamma_framebuffer(VertexOutput in) : SV_Target0 {
let tex_gamma = sample_texture(in);
    var out_color_gamma = in.color * tex_gamma;
    
    
    if (r_locals.dithering == 1) {
        let out_color_gamma_rgb = dither_interleaved(out_color_gamma.rgb, 256.0, in.position);
        out_color_gamma = float4(out_color_gamma_rgb, out_color_gamma.a);
    }
    return out_color_gamma;
}
