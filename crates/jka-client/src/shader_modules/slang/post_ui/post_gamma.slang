#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
#include "color.slang"
struct GammaSettings {float4 values; float4 flags; float4 ponlai; float4 ponlai_grade[14];};
[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<GammaSettings> settings : register(b2, space0);
[[vk::binding(3, 0)]] Texture3D<float4> color_lut_texture : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState color_lut_sampler : register(s4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> jk2_gamma_lut : register(t5, space0);
[[vk::binding(6, 0)]] Texture3D<float4> ponlai_grade_lut : register(t6, space0);
float3 jk2_gamma_lut_rgb(float3 linear) {
    float3 uv=(sqrt(clamp(linear,0.0,1.0))*1023.0+0.5)/1024.0;
    return float3(jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.r,0.5),0).r,
        jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.g,0.5),0).r,
        jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.b,0.5),0).r);
}
float3 apply_color_lut(float3 color) {
    float strength=clamp(settings.values.y,0.0,1.0);
    if (strength<=0.001) return color;
    float scale=settings.flags.y>0.5?max(1.0,max(color.r,max(color.g,color.b))):1.0;
    float3 coord_input=clamp(color/scale,0.0,1.0);
    if (settings.flags.w>1.5) coord_input=sqrt(coord_input);
    float3 coord=(coord_input*32.0+0.5)/33.0;
    return lerp(color,color_lut_texture.Sample(color_lut_sampler,coord).rgb*scale,strength);
}
// Ponlai's display grade (r_ponlaiFrameGrade): post.wgsl `ponlai_frame_grade` (tone mapping 6).
// WGSL mat3x3(a,b,c) * v takes a,b,c as columns: the column-major product is
// a*v.x + b*v.y + c*v.z, written out here so no matrix-order convention is involved.
float3 ponlai_cols(float4 a, float4 b, float4 c, float3 v) {return a.xyz*v.x+b.xyz*v.y+c.xyz*v.z;}
float3 ponlai_grade_desaturate(float3 rgb) {
    float3 b=ponlai_cols(settings.ponlai_grade[0],settings.ponlai_grade[1],settings.ponlai_grade[2],rgb);
    float4 g3=settings.ponlai_grade[3];
    float cool=smoothstep(g3.z,g3.w,(b.z-b.x)/max(max(max(b.x,b.y),b.z)-min(min(b.x,b.y),b.z),0.000001));
    return rgb+(float3(dot(rgb,float3(0.2126,0.7152,0.0722)))-rgb)*(g3.x*lerp(1.0,cool,g3.y));
}
float3 ponlai_frame_grade(float3 input) {
    float3 luma=float3(0.2126,0.7152,0.0722);
    float3 rgb=ponlai_grade_desaturate(max(input,0.0));
    float4 g12=settings.ponlai_grade[12];
    rgb*=exp2(min(log2(max(dot(rgb,luma),0.000001))-log2(g12.x),0.0)*g12.y);
    float3 x=max(ponlai_cols(settings.ponlai_grade[4],settings.ponlai_grade[5],settings.ponlai_grade[6],rgb),0.0);
    float4 n=settings.ponlai_grade[10];
    float4 d=settings.ponlai_grade[11];
    float3 curve=clamp((((x*n.x+n.y)*x+n.z)*x)/((((x*d.x+d.y)*x+d.z)*x)+1.0),0.0,1.0);
    float3 y=clamp(ponlai_cols(settings.ponlai_grade[7],settings.ponlai_grade[8],settings.ponlai_grade[9],curve),0.0,1.0);
    float3 graded=ponlai_grade_lut.SampleLevel(color_lut_sampler,sqrt(max(y,0.0))*0.96875+0.015625,0).rgb;
    rgb=graded*graded;
    float l=dot(rgb,luma);
    float4 g13=settings.ponlai_grade[13];
    rgb=lerp(rgb,float3(l),g13.x*smoothstep(g13.y,g13.z,l)*g12.z);
    rgb=clamp(rgb,0.0,1.0);
    float3 code=lerp(rgb*4.5,pow(max(rgb,0.018),0.45)*1.099-0.099,step(0.018,rgb));
    return select(code<=0.04045,code/12.92,pow((code+0.055)/1.055,2.4));
}
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float3 color=scene_texture.Sample(scene_sampler,clamp(input.uv,0.0,1.0)).rgb;
    float gamma=max(settings.values.x,0.05);
    float3 corrected=color*exp2(settings.values.w);
    if (settings.ponlai.x>0.5) corrected=ponlai_frame_grade(corrected);
    bool jk2_sdr=settings.flags.w>0.5;
    if (!(jk2_sdr && settings.flags.w>1.5)) {
        if (jk2_sdr && (abs(gamma-1.0)>0.001 || settings.flags.z>0.5)) corrected=jk2_gamma_lut_rgb(corrected);
        else if (abs(gamma-1.0)>0.001) corrected=pow(max(corrected,0.0),1.0/gamma);
    }
    corrected=apply_color_lut(corrected);
    if (settings.values.z>0.5) corrected*=1.0-smoothstep(0.28,0.78,distance(input.uv,float2(0.5)))*0.28;
    if (settings.flags.z>0.5 && !jk2_sdr) corrected*=2.0;
    if (settings.flags.y<0.5) corrected=output_dither_srgb8(corrected,input.position.xy);
    return float4(corrected,1.0);
}
