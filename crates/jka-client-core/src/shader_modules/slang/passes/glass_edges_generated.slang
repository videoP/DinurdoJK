// glass_edges. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
#include "djk_shared/materials__textureStore_876cfb7bae40.slang"

struct DjkBlock_bounds {
    uint4 items[4];
};

[[vk::binding(0, 0)]] Texture2D<float4> mask : register(t0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> previous : register(t1, space0);

[[vk::binding(2, 0)]] [[vk::image_format("rgba16f")]] RWTexture2D<float4> next : register(u2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<uint4> params : register(b3, space0);

[[vk::binding(5, 0)]] ConstantBuffer<DjkBlock_bounds> bounds : register(b5, space0);

[[vk::binding(4, 0)]] Texture2D<float4> scene_depth : register(t4, space0);

uint2 region_pixel(uint3 gid);

bool outside_region(uint2 p);

float4 mask_at(int2 p);

float3 normal_of(float4 value);

bool foreground_at(int2 p);


uint2 region_pixel(uint3 gid) {
return bounds.items[1].xy + gid.xy;
}


bool outside_region(uint2 p) {
return any(p >= min(bounds.items[1].zw, textureDimensions(next)));
}


float4 mask_at(int2 p) {
let size = int2(textureDimensions(next));
    let full = int2(textureDimensions(mask));
    let uv = (float2(clamp(p,int2(0),size-1)) + 0.5) / float2(size);
    return textureLoad(mask,clamp(int2(uv*float2(full)),int2(0),full-1),0);
}


float3 normal_of(float4 value) {
let oct = value.xy / max(value.w,0.001);
    var n = float3(oct,1.0-abs(oct.x)-abs(oct.y));
    if ((n.z < 0.0)) { n = float3((1.0-abs(n.yx))*djk_select(float2(-1.0),float2(1.0),n.xy>=float2(0.0)),n.z); }
    return normalize(n);
}


bool foreground_at(int2 p) {
let value=mask_at(p);
    let size=int2(textureDimensions(next));
    let full=int2(textureDimensions(scene_depth));
    let uv=(float2(clamp(p,int2(0),size-1))+0.5)/float2(size);
    let depth=textureLoad(scene_depth,clamp(int2(uv*float2(full)),int2(0),full-1),0).r;
    return value.w>0.25 && depth<=value.z/max(value.w,0.001)+0.5;
}


[shader("compute")]
[numthreads(8, 8, 1)]
void seed_edges(uint3 gid : SV_DispatchThreadID) {
let size = textureDimensions(next);
    let pixel = region_pixel(gid);
    if ((outside_region(pixel))) { return; }
    let p = int2(pixel);
    let center = mask_at(p);
    let inside = center.w > 0.25;
    let foreground=foreground_at(p);
    var boundary = false;
    var foreground_boundary=false;
    int2 offsets[4] = {int2(1,0),int2(-1,0),int2(0,1),int2(0,-1)};
    for (var i=0u;i<4u;i+=1u) {
        let other = mask_at(p+offsets[i]);
        boundary = boundary || (inside != (other.w>0.25));
        if ((inside && other.w>0.25)) {
            boundary = boundary || dot(normal_of(center),normal_of(other))<0.9;
            foreground_boundary=foreground_boundary || foreground!=foreground_at(p+offsets[i]);
        }
    }
    let uv = (float2(pixel)+0.5)/float2(size);
    textureStore(next,p,float4(djk_select(float2(-1.0),uv,boundary),djk_select(float2(-1.0),uv,foreground_boundary)));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void jump_edges(uint3 gid : SV_DispatchThreadID) {
let size = textureDimensions(next);
    let pixel = region_pixel(gid);
    if ((outside_region(pixel))) { return; }
    let p = int2(pixel);
    let uv = (float2(pixel)+0.5)/float2(size);
    var closest = textureLoad(previous,p,0);
    var best = float2(1e20);
    if ((closest.x>=0.0)) { let delta=(uv-closest.xy)*float2(params.yz); best.x=dot(delta,delta); }
    if ((closest.z>=0.0)) { let delta=(uv-closest.zw)*float2(params.yz); best.y=dot(delta,delta); }
    for (var y=-1;y<=1;y+=1) { for (var x=-1;x<=1;x+=1) {
        let q=p+int2(x,y)*int(params.x);
        if ((any(q<int2(0)) || any(q>=int2(size)))) { continue; }
        let candidate=textureLoad(previous,q,0);
        if ((candidate.x>=0.0)) {
            let delta=(uv-candidate.xy)*float2(params.yz); let distance=dot(delta,delta);
            if ((distance<best.x)) { best.x=distance; closest=float4(candidate.xy,closest.zw); }
        }
        if ((candidate.z>=0.0)) {
            let delta=(uv-candidate.zw)*float2(params.yz); let distance=dot(delta,delta);
            if ((distance<best.y)) { best.y=distance; closest=float4(closest.xy,candidate.zw); }
        }
    } }
    textureStore(next,p,closest);
}
