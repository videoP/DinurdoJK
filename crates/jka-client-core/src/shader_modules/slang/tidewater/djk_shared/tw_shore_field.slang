#ifndef DJK_SHORE_FIELD
#define DJK_SHORE_FIELD
// x: height above still water, y: remaining FFT fraction, z: foam visibility, w: BSP bed.
// The 1x1 fallback has a zeroed uniform, so even UV math is skipped there.
struct ShoreGrid { float4 domain; };
[[vk::binding(10,0)]] Texture2D<float4> shoreMap;
[[vk::binding(11,0)]] ConstantBuffer<ShoreGrid> shoreGrid;
[[vk::binding(12,0)]] Texture2D<float4> uSweLace;
[[vk::binding(13,0)]] Texture2D<float4> uSweFoam;
[[vk::binding(14,0)]] Texture2D<float4> uSweView;
float2 sweUV(float2 p) {
    float4 g=shoreGrid.domain;
    return (p-g.xy)/max(g.z*g.w,.001);
}
float4 shoreAt(float2 xz) {
    float4 g=shoreGrid.domain;
    if(g.w>0.0) {
        float2 uv=(xz-g.xy)/(g.z*g.w);
        if(all(uv>0.0) && all(uv<1.0)) return shoreMap.SampleLevel(smpLinearClamp,uv,0);
    }
    return float4(0,1,0,-20);
}
// Ninja Coast's pre-displacement wet mask (0..100 cm). Keep the
// terrain window fixed to the world while FFT vertices move through it.
float shoreFFTWeight(float4 beach) {
    return beach.y * smoothstep(0.,1.,-beach.w);
}
float shoreHeight(float4 beach,float fft) {
    float y=beach.x+shoreFFTWeight(beach)*fft;
    // The submerged mesh needs the wet-side column even in a deep trough.
    // In the last metre the lost FFT energy leaves still water over the bed.
    float depth=-beach.w;
    if(depth<=0. || depth>=20.) return y;
    float column=max(.004,depth*(1.-smoothstep(0.,1.,depth)));
    return max(y,beach.w+min(depth,column));
}
float4 shoreDisplacement(float2 grid,inout float3 d) {
    float4 start=shoreAt(grid);
    d.xz*=shoreFFTWeight(start);
    float4 end=start;
    if(shoreGrid.domain.w>0. && any(d.xz!=0.)) {
        end=shoreAt(grid+d.xz);
        // A choppy FFT fold cannot jump over the surf zone onto a dry bank.
        if(end.w>=0.) { d.xz=0.; end=start; }
    }
    d.y=shoreHeight(end,d.y);
    return end;
}
float2 shoreSlope(float2 xz) {
    float h=shoreGrid.domain.z;
    float2 x=float2(h,0), z=float2(0,h);
    return float2(shoreAt(xz+x).x-shoreAt(xz-x).x,shoreAt(xz+z).x-shoreAt(xz-z).x)/(2.0*h);
}
#endif
