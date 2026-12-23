// DinurdoJK ShadowReceiverUniform (renderer/uniforms.rs:601-609). Matrices are in renderer units.
struct HazeCSM { float4x4 view_proj[4]; float4 split_depths; float4 light_direction_enabled; float4 params; float4 camera_forward; float4 cascade_texel_sizes; float4 bevy_params; uint4 dynamic_coverage[4]; };
[[vk::binding(5,1)]] ConstantBuffer<HazeCSM> shadowParams;
[[vk::binding(6,1)]] Texture2DArray<float> hazeShadowDepth;
int shadowCascadeOf(float metres) {
    if (hazeParams.csmEnabled < 0.5) return -1;
    if (shadowParams.light_direction_enabled.w < 0.5) return -1;
    let d=max(metres*hazeParams.units,0.0);
    var c=0;
    if(d>shadowParams.split_depths.x) c=1;
    if(d>shadowParams.split_depths.y) c=2;
    if(d>shadowParams.split_depths.z) c=3;
    if(c>=int(shadowParams.bevy_params.w+0.5) || d>shadowParams.split_depths[c]) return -1;
    return c;
}
float4 hazeShadowClip(float3 P, int c, float w) {
    return mul(float4(P*hazeParams.units+float3(0.0,hazeParams.plane*w,0.0),w),shadowParams.view_proj[c]);
}
float _shadowDepth(float2 uv,int layer) {
    uint w,h,l; hazeShadowDepth.GetDimensions(w,h,l);
    let p=clamp((int2)(uv*float2(w,h)),(int2)(0),int2(w,h)-1);
    let raw=hazeShadowDepth.Load(int4(p,layer,0));
    return shadowParams.params.w>0.5 ? 1.0-raw : raw;
}
float twHazeHardClip(float4 sc,int c) {
    if(sc.w<=0.0) return 1.0;
    let ndc=sc.xyz/sc.w;
    if(any(ndc.xy<= (float2)(-1.0)) || any(ndc.xy >= (float2)(1.0)) || ndc.z<0.0 || ndc.z>1.0) return 1.0;
    let uv=ndc.xy*float2(0.5,-0.5)+0.5;
    let z=shadowParams.params.w>0.5 ? 1.0-ndc.z : ndc.z;
    var stat=1.0;
    if(shadowParams.params.w<=1.5) stat=twSelect(0.0,1.0,z-2e-5<=_shadowDepth(uv,c));
    var moving=1.0;
    if(shadowParams.light_direction_enabled.w>1.5 && shadowParams.params.w>0.5) {
        let region=asfloat(shadowParams.dynamic_coverage[c]);
        if(all(ndc.xy>=region.xy) && all(ndc.xy<=region.zw)) moving=twSelect(0.0,1.0,z-2e-5<=_shadowDepth(uv,c+5));
    }
    if(shadowParams.params.w>1.1 && shadowParams.params.w<1.5) return 1.0-(1.0-moving)*stat;
    return min(stat,moving);
}
float twHazeSunShadowHard(float3 P) {
    let fwd=-float3(frame.view[0][2],frame.view[1][2],frame.view[2][2]);
    let c=shadowCascadeOf(dot(P-frame.cameraPos,fwd));
    if(c<0) return 1.0;
    return twHazeHardClip(hazeShadowClip(P,c,1.0),c);
}
