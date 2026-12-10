// Live on Vulkan (renderer/ui_slang.rs). Keep in step with neon_menu/neon_footer.wgsl, the other-backend path.
// Source translation of fully composed neon_footer WGSL.
#include "post_translation_ops.slang"
struct Footer {
    float4 screen;
    float4 back;
    float4 quit;
    float4 apply;
    float4 mode;
};
[[vk::binding(0, 0)]] ConstantBuffer<Footer> data : register(b0, space0);

struct Out {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
[shader("vertex")]
Out vs_main(uint index : SV_VulkanVertexID) {
    let xy : float2[6] = {float2(0.,0.),float2(1.,0.),float2(0.,1.),float2(0.,1.),float2(1.,0.),float2(1.,1.)};
    let pos = xy[index];
    var djk_out : Out = {};
    djk_out.position = float4(pos*float2(2.,-2.)+float2(-1.,1.),0.,1.);
    djk_out.uv=pos;
    return djk_out;
}
float3 accent_line(float2 p, float4 rect, bool hovered, float3 gas) {
    if (!hovered || rect.z <= rect.x) { return float3(0.); }
    
    let x0 = lerp(rect.x, rect.z, 0.23);
    let x1 = lerp(rect.x, rect.z, 0.77);
    let x = smoothstep(x0-0.006,x0+0.006,p.x) * (1.0-smoothstep(x1-0.006,x1+0.006,p.x));
    let edge = rect.w - 0.009;
    let y = exp(-pow((p.y-edge)*data.screen.y/2.2,2.0));
    return gas * x * y * 0.55;
}
[shader("fragment")]
float4 fs_main(Out djk_in) : SV_Target0 {
    let p=djk_in.uv;
    let top=data.screen.z;
    if (p.y < top) {
        if (data.mode.x < 0.5) { return float4(0.); }

        let soft = exp(-pow((p.x-0.20)/0.5,2.0));
        return float4(float3(0.001,0.005,0.010)*soft,0.20);
    }
    let v=clamp((p.y-top)/max(0.001,1.0-top),0.0,1.0);

    let edge=exp(-pow((p.y-top)*data.screen.y/1.5,2.0));
    let ambient=float3(0.012,0.030,0.046) + float3(0.015,0.023,0.036)*v;
    var col=ambient + float3(0.025,0.105,0.16)*edge*0.50;
    let hover=uint(data.screen.w+0.5);
    col += accent_line(p,data.back,(hover & 1u)!=0u,float3(0.08,0.64,1.0));
    col += accent_line(p,data.quit,(hover & 2u)!=0u,float3(1.0,0.22,0.45));
    col += accent_line(p,data.apply,(hover & 4u)!=0u,float3(1.0,0.56,0.12));
    let a = 0.26 + 0.26*v + edge*0.16;
    return float4(col*a,a);
}
