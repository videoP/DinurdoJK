// Native counterpart of sky_atmosphere.wgsl. Sharp level of native CubeUV.
struct Environment {
    float2 texel_size; float max_mip; float generation;
    float3 light_direction; float light_intensity;
    float3 light_color; float night;
    float3 sun_direction; float moon_phase;
    float3 moon_direction; float moon_illumination;
};
[[vk::binding(0,0)]] Texture2D<float4> atlas : register(t0, space0);
[[vk::binding(1,0)]] SamplerState atlas_sampler : register(s1, space0);
[[vk::binding(2,0)]] ConstantBuffer<Environment> env : register(b2, space0);
static const float PI = 3.141592653589793;
[shader("vertex")]
float4 vs(uint i : SV_VulkanVertexID) : SV_Position {
    let p=float2(float((i<<1u)&2u),float(i&2u));
    return float4(p*2.0-1.0,0.0,1.0);
}
float3 sample_atmosphere(float3 d) {
    let a=abs(d);
    float face=0.0;
    float2 uv=float2(0.0);
    if (a.x>a.z && a.x>a.y) {
        if (d.x>0.0) { face=0.0; uv=float2(d.z,d.y)/a.x; }
        else { face=3.0; uv=float2(-d.z,d.y)/a.x; }
    } else if (a.z>a.y && a.z>=a.x) {
        if (d.z>0.0) { face=2.0; uv=float2(-d.x,d.y)/a.z; }
        else { face=5.0; uv=float2(d.x,d.y)/a.z; }
    } else {
        if (d.y>0.0) { face=1.0; uv=float2(-d.x,-d.z)/a.y; }
        else { face=4.0; uv=float2(-d.x,d.z)/a.y; }
    }
    let size=exp2(env.max_mip);
    uv=(uv*0.5+0.5)*(size-2.0)+1.0;
    if (face>2.0) { uv.y+=size; face-=3.0; }
    uv.x+=face*size;
    return max(atlas.SampleLevel(atlas_sampler,uv*env.texel_size,0.0).rgb,float3(0.0));
}
[shader("fragment")]
float4 fs(float4 pixel : SV_Position) : SV_Target0 {
    let uv=pixel.xy/float2(512.0,256.0);
    let phi=(uv.x-0.5)*2.0*PI;
    let theta=uv.y*PI;
    let d=float3(sin(theta)*cos(phi),cos(theta),sin(theta)*sin(phi));
    if (d.y<=0.0) { return float4(0.0,0.0,0.0,1.0); }
    return float4(sample_atmosphere(d),1.0);
}
