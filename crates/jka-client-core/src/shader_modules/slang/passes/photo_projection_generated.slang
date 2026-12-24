// photo_projection. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Params {
    float2 origin;
    float2 full;
    uint mode;
    uint _pad0;
    uint _pad1;
    uint _pad2;
};

static const float PI = 3.141592653589793;

#ifndef DJK_SAMPLES
#define DJK_SAMPLES 1u
#endif
static const uint SAMPLES = DJK_SAMPLES;

[[vk::binding(0, 0)]] TextureCube<float4> cube : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState samp : register(s1, space0);

[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);

float3 face_direction(uint face, float2 uv);

float4 sample_projection(float2 uv);


[shader("vertex")]
float4 vs_main(uint index : SV_VulkanVertexID) : SV_Position {
let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(uv.x*2.0-1.0, 1.0-uv.y*2.0, 0.0, 1.0);
}


float3 face_direction(uint face, float2 uv) {
let p = uv*2.0-1.0;
    switch (face) {
        case 0u: { return float3(1.0,-p.y,-p.x); }
        case 1u: { return float3(-1.0,-p.y,p.x); }
        case 2u: { return float3(p.x,1.0,p.y); }
        case 3u: { return float3(p.x,-1.0,-p.y); }
        case 4u: { return float3(p.x,-p.y,1.0); }
        default: { return float3(-p.x,-p.y,-1.0); }
    }
}


float4 sample_projection(float2 uv) {
let mode = params.mode;
    var direction = float3(0.0,0.0,1.0);
    if (mode == 0u || mode == 5u) {
        let lon = (uv.x-0.5)*2.0*PI;
        if (mode == 0u) {
            let lat = (0.5-uv.y)*PI;
            direction = float3(sin(lon)*cos(lat),sin(lat),cos(lon)*cos(lat));
        } else {
            direction = normalize(float3(sin(lon),1.0-2.0*uv.y,cos(lon)));
        }
    } else if (mode == 1u) {
        let grid = uv*float2(4.0,3.0);
        let cell = uint2(floor(grid));
        var face = 6u;
        if (cell.y == 1u) {
            switch (cell.x) { case 0u: {face=1u;} case 1u: {face=4u;} case 2u: {face=0u;} default: {face=5u;} }
        } else if (cell.x == 1u && cell.y == 0u) {face=2u;}
        else if (cell.x == 1u && cell.y == 2u) {face=3u;}
        if (face == 6u) {return float4(0.0,0.0,0.0,1.0);}
        direction = face_direction(face,frac(grid));
    } else if (mode == 3u || mode == 4u) {
        
        
        let p = (uv*2.0-1.0)*2.0;
        let r2 = dot(p,p);
        let sign_y = djk_select(-1.0,1.0,mode==4u);
        direction = float3(2.0*p.x,sign_y*(1.0-r2),-2.0*p.y)/(1.0+r2);
    } else if (mode == 6u) {
        let back = uv.x >= 0.5;
        let p = float2(frac(uv.x*2.0)*2.0-1.0,1.0-2.0*uv.y);
        let radius = length(p);
        if (radius > 1.0) {return float4(0.0,0.0,0.0,1.0);}
        let theta = radius*PI*0.5;
        let radial = p/max(radius,0.000001)*sin(theta);
        direction = float3(djk_select(radial.x,-radial.x,back),radial.y,djk_select(cos(theta),-cos(theta),back));
    } else {
        direction = face_direction(mode-7u,uv);
    }
    return float4(textureSampleLevel(cube,samp,direction,0.0).rgb,1.0);
}


[shader("fragment")]
float4 fs_main(float4 pos : SV_Position) : SV_Target0 {
let pixel = params.origin + floor(pos.xy);
    var color = float4(0.0);
    for (var y = 0u; y < SAMPLES; y++) {
        for (var x = 0u; x < SAMPLES; x++) {
            let offset = (float2(float(x),float(y))+0.5)/float(SAMPLES);
            color += sample_projection((pixel+offset)/params.full);
        }
    }
    return color/float(SAMPLES*SAMPLES);
}
