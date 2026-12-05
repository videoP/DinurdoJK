// Source: shader_modules/post/fullscreen.wgsl and ui/neon.wgsl.
// WGPU Vulkan uses negative viewport height: do NOT request a second Y flip.
struct FullscreenOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
FullscreenOut fullscreen(uint index) {
    const float2 p[3] = {float2(-1,-3), float2(-1,1), float2(3,1)};
    FullscreenOut o; o.position = float4(p[index],0,1);
    o.uv = float2(p[index].x*0.5+0.5,0.5-p[index].y*0.5); return o;
}
FullscreenOut fullscreenAlternate(uint index) {
    const float2 p[3] = {float2(-1,-1), float2(3,-1), float2(-1,3)};
    FullscreenOut o; o.position = float4(p[index],0,1);
    o.uv = float2((p[index].x+1)*0.5,(1-p[index].y)*0.5); return o;
}
uint2 dimensions(Texture2D<float4> image) { uint w,h; image.GetDimensions(w,h); return uint2(w,h); }
