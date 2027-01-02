// Realistic (cg_shadows 2) character shadows. Each nearby character is a
// shadow-map tile per selected light (Godot proposal #5841 per-object
// shadows); penumbrae come from image space gathering (Robison & Shirley,
// HPG 2009). Lights: sunlight gated per receiver by the authored-sun map,
// plus independent lamp/lightgrid sources. Native Slang only.
#ifndef DJK_SAMPLE_COUNT
#define DJK_SAMPLE_COUNT 1
#endif
static const uint SAMPLE_COUNT = DJK_SAMPLE_COUNT;
static const uint TILE = 8;
// sun_view_proj/sun: the cached authored-sun map (shadow + sky layer 4) and
// the unit direction toward that sun; sun.w is 1 once the map is ready.
struct CameraData { column_major float4x4 inv_view_proj; float4 eye; column_major float4x4 view_proj; uint4 tile;
    column_major float4x4 sun_view_proj; float4 sun; float4 screen;
    column_major float4x4 csm_view_proj[4]; float4 csm_texel_sizes; float4 csm_splits; float4 csm_forward; float4 csm_params; };
// light: toward the sun (or the grid light without a sun), w unused.
// params: any direct, unused, sun reach, unused. grid: toward the
// lightgrid + lamp light, w = its reach. weights: x sun, z grid where the
// sun is blocked (it fades in as the receiver's sun visibility drops); y and
// w are the sun and grid cone growth per unit (penumbra width).
struct DirectLight { float4 source; float4 params; };
struct Group { float4 rect; float4 light; float4 params; uint4 span; float4 low; float4 high; float4 grid; float4 weights; DirectLight lights[4]; };
[[vk::binding(0,0)]] ConstantBuffer<CameraData> camera;
#if DJK_SAMPLE_COUNT > 1
[[vk::binding(1,0)]] Texture2DMS<float> depth_tex;
[[vk::binding(4,0)]] Texture2DMS<float4> receiver_tex;
uint2 depth_dims() { uint w,h,s; depth_tex.GetDimensions(w,h,s); return uint2(w,h); }
float load_depth(int2 q,uint i) { return depth_tex.Load(q,int(i)); }
float4 load_receiver(int2 q,uint i) { return receiver_tex.Load(q,int(i)); }
#else
[[vk::binding(1,0)]] Texture2D<float> depth_tex;
[[vk::binding(4,0)]] Texture2D<float4> receiver_tex;
uint2 depth_dims() { uint w,h; depth_tex.GetDimensions(w,h); return uint2(w,h); }
float load_depth(int2 q,uint i) { return depth_tex.Load(int3(q,0)); }
float4 load_receiver(int2 q,uint i) { return receiver_tex.Load(int3(q,0)); }
#endif
[[vk::binding(3,0)]] StructuredBuffer<Group> groups;
[[vk::binding(5,0)]] StructuredBuffer<uint2> tile_masks;
[[vk::binding(6,0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> half_out;
[[vk::binding(7,0)]] Texture2D<float4> half_in;
[[vk::binding(8,0)]] Texture2DArray<float> sun_depth;
[[vk::binding(9,0)]] Texture2DArray<float> sun_sky;
// Indirect draw args (vertex count, tile count, 0, 0), then packed tiles.
[[vk::binding(10,0)]] RWStructuredBuffer<uint> active_out;
[[vk::binding(11,0)]] StructuredBuffer<uint> active_in;
static const int SUN_LAYER = 4;
uint2 out_dims() { return (depth_dims()+uint2(1))/2u; }
uint2 half_dims() { uint w,h; half_in.GetDimensions(w,h); return uint2(w,h); }

struct Receiver { float depth; float coverage; float3 normal; uint kind; };
// Alpha identifies a model sample, RGB carries its interpolated world normal.
// Select the nearest valid depth of the requested kind (0 world, 1 model,
// 2 either). Track coverage of that kind, never mix world/model normals.
Receiver receiver_at(int2 q, uint desired) {
    let dims=int2(depth_dims());
    Receiver result = (Receiver)0;
    if (any(q<int2(0)) || any(q>=dims)) {return result;}
    var counts=float2(0.0);
    for(uint i=0u;i<SAMPLE_COUNT;i++) {
        let d=load_depth(q,i);
        if (d<=1e-7) {continue;}
        let packed=load_receiver(q,i);
        let kind=(packed.a>0.5 ? 1u : 0u);
        if (desired<2u && desired!=kind) {continue;}
        counts[kind]+=1.0;
        if (d>result.depth) {
            result.depth=d;result.kind=kind;
            result.normal=packed.rgb*2.0-float3(1.0);
        }
    }
    result.coverage=counts[result.kind]/float(SAMPLE_COUNT);
    return result;
}
float3 world_pos(int2 q, float depth) {
    let uv=(float2(q)+float2(0.5))/float2(depth_dims());
    let w=mul(camera.inv_view_proj,float4(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0));
    return w.xyz/max(abs(w.w),1e-7)*sign(w.w);
}
// Choose the one-sided derivative with the closer world position. Never
// differentiate through player/sky depth. This also avoids 2x2 quad normals
// straddling silhouette edges; only world receivers use geometric normals.
float3 axis_delta(int2 q, float3 p, int2 axis) {
    let a=receiver_at(q-axis,0u);let b=receiver_at(q+axis,0u);
    var da=float3(0.0);var db=float3(0.0);
    if (a.depth>0.0) {da=p-world_pos(q-axis,a.depth);}
    if (b.depth>0.0) {db=world_pos(q+axis,b.depth)-p;}
    if (a.depth<=0.0) {return db;}
    if (b.depth<=0.0) {return da;}
    return (dot(da,da)<=dot(db,db) ? da : db);
}
float3 receiver_normal(int2 q, float3 p, Receiver r) {
    if (r.kind==1u) {
        let nl=dot(r.normal,r.normal);
        if (nl>1e-4) {return r.normal*rsqrt(nl);}
        return normalize(camera.eye.xyz-p);
    }
    let raw=cross(axis_delta(q,p,int2(1,0)),axis_delta(q,p,int2(0,1)));
    let nl=length(raw);
    if (nl<1e-7) {return float3(0,1,0);}
    let n=raw/nl;
    return (dot(n,camera.eye.xyz-p)<0.0 ? -n : n);
}
uint2 tile_mask(int2 q) {
    let tile=uint2(q)/(TILE*2u);
    return tile_masks[tile.y*camera.tile.x+tile.x];
}
// A swept world AABB alone is very loose for diagonal light. Test the
// finite light segment against the shape bounds inflated by the maximum cone
// footprint. This is conservative for every capsule in the group.
bool direct_bounds(Group g, float3 p, float3 l, float reach, float2 soft) {
    let pad=float3(max(soft.x,reach*soft.y));
    let lo=g.low.xyz-pad;let hi=g.high.xyz+pad;
    var near=0.0;var far=reach;
    for(uint axis=0u;axis<3u;axis++) {
        if (abs(l[axis])<1e-6) {
            if (p[axis]<lo[axis] || p[axis]>hi[axis]) {return false;}
        } else {
            let a=(lo[axis]-p[axis])/l[axis];let b=(hi[axis]-p[axis])/l[axis];
            near=max(near,min(a,b));far=min(far,max(a,b));
            if (near>far) {return false;}
        }
    }
    return true;
}
// Per-light ray bounds reject unrelated directions before capsule work.
bool light_ray(Group g, DirectLight light, float3 p, out float3 dir, out float reach, out float attenuation) {
    dir=light.source.xyz;reach=light.params.y;attenuation=1.0;
    if (light.source.w==1.0) {
        let delta=dir-p;let distance=length(delta);
        if (distance<=0.001 || distance>=light.params.z) {return false;}
        dir=delta/distance;reach=min(reach,distance);
        attenuation=1.0-smoothstep(light.params.z*0.8,light.params.z,distance);
    }
    return light.params.x>0.0 && direct_bounds(g,p,dir,reach,float2(g.low.w,0.12));
}
bool any_direct_light(Group g,float3 p) {
    for(uint k=0u;k<g.span.w;k++) {
        float3 dir;float reach,att;
        if (light_ray(g,g.lights[k],p,dir,reach,att)) {return true;}
    }
    return false;
}
uint2 candidate_mask(float3 p, uint2 mask) {
    // Conservative geometric rejection only. Evaluate sunlight visibility
    // once with the actual receiver normal, not a guessed normal here.
    var candidate=uint2(0u);
    for(uint word=0u;word<2u;word++) {
        var bits=mask[word];
        while (bits!=0u) {
            let bit=uint(firstbitlow(bits));bits=bits&(bits-1u);
            if (any_direct_light(groups[word*32u+bit],p)) {candidate[word]|=1u<<bit;}
        }
    }
    return candidate;
}
// Deep snow (renderer/deep_snow.rs): the first part of bsp/djk_shared/deep_snow.slang's DeepSnowParams, its heights and
// light near the player, and its heights further out.
struct SnowParams { float4 window; float4 map; float4 sun; float4 eye; float4 look; float4 sunlight; float4 sky_up; float4 sky_side; float4 sky_lean; };
[[vk::binding(19,0)]] ConstantBuffer<SnowParams> snow_params;
[[vk::binding(20,0)]] Texture2D<float4> snow_heights;
[[vk::binding(21,0)]] Texture2D<float4> snow_light;
[[vk::binding(22,0)]] Texture2D<float4> snow_wide_heights;
// on: this is deep snow; top: where the sun's map has it, units; open: how much sun the snow itself leaves here.
struct SnowSpot { bool on; float top; float open; };
SnowSpot snow_spot(float3 p) {
    SnowSpot o;
    o.on=false;o.top=p.y;o.open=1.0;
    if (snow_params.map.z<0.5) {return o;}
    let units=snow_params.window.w;
    let y=p.y/units;
    let away=abs(p.xz-snow_params.window.xy);
    let edge=max(away.x,away.y);
    if (edge<snow_params.window.z*0.93) {
        let n=int(snow_params.map.x);
        let cell=p.xz/snow_params.map.y;
        // Surface, and without the tracks.
        let h=snow_heights.Load(int3((int2(floor(cell))%n+n)%n,0)).rg;
        if (h.y<-5000.0 || y<min(h.x,h.y)-0.15 || y>max(h.x,h.y)+0.15) {return o;}
        o.on=true;
        o.top=max(p.y,h.y*units);
        uint w,hh;snow_light.GetDimensions(w,hh);
        let m=int(w);
        o.open=snow_light.Load(int3((int2(floor(cell*float(m)/float(n)))%m+m)%m,0)).r;
    } else if (edge<snow_params.look.z*0.97) {
        let n=int(snow_params.sky_side.w);
        let h=snow_wide_heights.Load(int3((int2(floor(p.xz/units/snow_params.look.w))%n+n)%n,0)).r;
        o.on=abs(y-h)<0.3;
    }
    return o;
}
float snow_bright(float3 c) { return dot(c,float3(0.2126,0.7152,0.0722)); }
float3 snow_picture(float3 x) { let p=pow(max(x,float3(0.0)),float3(1.38));return min(float3(1.0),1.05*p/(p+0.42)); }
// What is left of level snow's light once something hides the sun: the blue of the sky, as deep_snow_baked has it.
float3 snow_shade() {
    let white=float3(0.91,0.94,0.97);
    let sky=snow_params.sky_up.rgb;
    let least=snow_params.sky_lean.w;
    var tint=snow_picture(white*sky)/max(snow_picture(white*(sky+snow_params.sunlight.rgb*max(snow_params.sun.y,0.0))),float3(1e-3));
    tint=max(lerp(float3(snow_bright(tint)),tint,snow_params.look.x),float3(0.0));
    return lerp(float3(1.0),tint,(1.0-max(least,snow_params.sky_up.w))/max(1.0-least,0.05));
}
// Static authored-sun visibility of the receiver, from the map-wide cached
// shadow + sky-admission layer (same test as the world shader's
// original_sun_visibility, 5 taps). 1 when no map is available.
float receiver_sun(float3 p, float3 n) {
    if (camera.sun.w<0.5) {return 1.0;}
    let toward=camera.sun.xyz;
    int layer=SUN_LAYER;
    float4 clip;
    let current=camera.csm_params.x>0.5;
    if (current) {
        let depth=max(dot(p-camera.eye.xyz,camera.csm_forward.xyz),0.0);
        layer=0;
        if (depth>camera.csm_splits.x) {layer=1;}
        if (depth>camera.csm_splits.y) {layer=2;}
        if (depth>camera.csm_splits.z) {layer=3;}
        if (depth>camera.csm_splits.w) {return 0.0;}
        let offset=n*(camera.csm_texel_sizes[layer]*camera.csm_params.w)+toward*camera.csm_params.z;
        clip=mul(camera.csm_view_proj[layer],float4(p+offset,1.0));
    } else {
        clip=mul(camera.sun_view_proj,float4(p+toward*1.5,1.0));
    }
    if (clip.w<=0.0) {return 0.0;}
    let ndc=clip.xyz/clip.w;
    if (any(abs(ndc.xy)>=float2(0.995)) || ndc.z<=0.0 || ndc.z>=1.0) {return 0.0;}
    uint w,h,layers;sun_depth.GetDimensions(w,h,layers);
    let dims=int2(int(w),int(h));
    let texel=(ndc.xy*float2(0.5,-0.5)+float2(0.5))*float2(dims);
    let sky_receiver=0.5+atan(ndc.z)/3.14159265358979323846;
    let bias=current ? 0.0 : 0.00035+0.001*(1.0-max(dot(n,toward),0.0));
    var sum=0.0;
    for(int k=0;k<5;k++) {
        let off=float2(k==0 ? 0.0 : ((k&1)!=0 ? 1.0 : -1.0),k==0 ? 0.0 : ((k&2)!=0 ? 1.0 : -1.0));
        let loc=clamp(int2(floor(texel+off)),int2(0),dims-int2(1));
        bool sky_ok=true;
        if (!current || camera.csm_params.y>0.5) {
            let sky=sun_sky.Load(int4(loc,layer,0));
            sky_ok=sky>0.000001 && sky>=sky_receiver-0.0005;
        }
        let caster=sun_depth.Load(int4(loc,layer,0));
        if (sky_ok && ndc.z+bias>=caster) {sum+=1.0;}
    }
    return sum*0.2;
}
// Occluders are per-character shadow-map tiles; a light without a tile
// casts no character shadow. Penumbrae come from image space gathering
// (Robison & Shirley, HPG 2009, sec. 3.1): a parameter search for the
// occluder-distance-driven penumbra radius, then a cross bilateral gather of
// the hard shadow.
// params: near, far, perspective, penumbra growth per unit occluder distance.
// atlas: texel origin, size, world texel size (per unit view depth if perspective).
struct MapTile { column_major float4x4 view_proj; float4 params; float4 atlas; };
// region: dispatched half-res rectangle; params: search radius (world),
// largest kernel radius (half-res pixels), search and gather grid sides.
struct IsgParams { uint4 region; float4 params; };
[[vk::binding(12,0)]] StructuredBuffer<MapTile> map_tiles;
[[vk::binding(13,0)]] StructuredBuffer<uint4> group_maps;
[[vk::binding(14,0)]] Texture2D<float> map_atlas;
[[vk::binding(15,0)]] Texture2D<float4> isg_raw;
[[vk::binding(16,0)]] SamplerState isg_linear;
[[vk::binding(17,0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> isg_out;
[[vk::binding(18,0)]] ConstantBuffer<IsgParams> isg_params;
// Hard visibility of one receiver in one tile: x 2x2 bilinear PCF occlusion,
// y mean occluder distance along the light, z world texel size there.
float3 map_occlusion(MapTile t, float3 p, float3 n, float3 toward) {
    let perspective=t.params.z>0.5;
    var texel=t.atlas.w;
    if (perspective) {texel*=max(mul(t.view_proj,float4(p,1.0)).w,1.0);}
    // Normal offset of 1.5 texels plus half a texel toward the light.
    let q=p+n*(1.5*texel)+toward*(0.5*texel);
    let clip=mul(t.view_proj,float4(q,1.0));
    if (clip.w<=1e-4) {return float3(0.0,0.0,texel);}
    let ndc=clip.xyz/clip.w;
    if (any(abs(ndc.xy)>=float2(1.0)) || ndc.z<=0.0) {return float3(0.0,0.0,texel);}
    let near=t.params.x;let far=t.params.y;
    let receiver=perspective ? clip.w : near+ndc.z*(far-near);
    let size=t.atlas.z;
    let pos=t.atlas.xy+(ndc.xy*float2(0.5,-0.5)+float2(0.5))*size-float2(0.5);
    let base=floor(pos);let f=pos-base;
    let lo=int2(t.atlas.xy);let hi=lo+int2(int(size))-int2(1);
    var occ=0.0;var dsum=0.0;
    for(uint k=0u;k<4u;k++) {
        let o=int2(int(k&1u),int(k>>1u));
        let z=map_atlas.Load(int3(clamp(int2(base)+o,lo,hi),0));
        if (z>=0.99999) {continue;}
        let occluder=perspective ? near*far/(far-z*(far-near)) : near+z*(far-near);
        let d=receiver-occluder;
        if (d<=0.0) {continue;}
        let w=(o.x==1 ? f.x : 1.0-f.x)*(o.y==1 ? f.y : 1.0-f.y);
        occ+=w;dsum+=d*w;
    }
    return float3(occ,occ>0.0 ? dsum/occ : 0.0,texel);
}
// Per selected light: range fade, facing and authored-sun admission. x
// weighted map darkness, y that darkness times the penumbra radius (world).
// Weights are per light, not shares of one total, so overlapping shadows do
// not add: each darkens what the others left above the common floor.
float2 evaluate_maps(int2 q, float3 p, Receiver receiver, uint2 candidate) {
    if (all(candidate==uint2(0u))) {return float2(0.0);}
    let n=receiver_normal(q,p,receiver);
    let model=receiver.kind==1u;
    let sample_p=p+n*(model ? 0.5 : 0.0);
    var map_dark=0.0;var penumbra=0.0;
    var cap=0.0;var remaining=1.0;
    SnowSpot snow;snow.on=false;snow.top=p.y;snow.open=1.0;
    if (!model) {snow=snow_spot(p);}
    // The sun's map has the snow without its tracks, which would be in its shade.
    let sun_p=snow.on ? float3(p.x,snow.top+4.0,p.z) : p;
    for(uint word=0u;word<2u;word++) {
        var bits=candidate[word];
        while (bits!=0u) {
            let bit=uint(firstbitlow(bits));bits=bits&(bits-1u);
            let index=word*32u+bit;
            let g=groups[index];
            let slots=group_maps[index];
            // On snow the sun's shade is whole, and snow_shade knows how dark that is.
            let most=snow.on ? 1.0 : g.params.y;
            cap=max(cap,most);
            for(uint k=0u;k<g.span.w;k++) {
                let light=g.lights[k];float3 dir;float reach,att;
                if (!light_ray(g,light,p,dir,reach,att)) {continue;}
                let facing=smoothstep(0.0,0.15,dot(n,dir));
                if (facing<=0.0) {continue;}
                var weight=light.params.x*att;
                var fade_start=0.65;
                if (snow.on && light.source.w!=1.0 && light.source.w<3.0 && dot(dir,snow_params.sun.xyz)>0.98) {
                    weight=min(g.params.y/0.8125,1.0)*snow.open;
                }
                if (light.source.w>=3.0) {
                    // Lightgrid light beside a detected sun: only where that sun is blocked.
                    if (camera.sun.w>=0.5) {weight*=1.0-receiver_sun(sun_p,n);}
                } else if (light.source.w>=2.0) {
                    let mapped=camera.sun.w>=0.5 && dot(camera.sun.xyz,dir)>0.98;
                    if (mapped) {weight*=receiver_sun(sun_p,n);}
                    else if (camera.screen.z>0.5) {continue;}
                }
                if (weight<=0.001) {continue;}
                let slot=slots[k];
                if (slot==0u) {continue;}
                let t=map_tiles[slot-1u];
                let hit=map_occlusion(t,sample_p,n,dir);
                if (hit.x>0.0) {
                    let dark=hit.x*facing*weight*(1.0-smoothstep(reach*fade_start,reach,hit.y));
                    map_dark+=dark;
                    remaining*=1.0-clamp(dark/max(most,1e-4),0.0,1.0);
                    penumbra+=dark*max(hit.z,hit.y*t.params.w);
                }
            }
        }
    }
    if (map_dark<=0.0) {return float2(0.0);}
    let combined=cap*(1.0-remaining);
    return float2(combined,penumbra*combined/map_dark);
}
// Raw half-resolution input of the gather: (map darkness, darkness x
// penumbra radius, eye distance, receiver kind).
// Zero distance marks no receiver.
void evaluate_half_maps(uint2 h) {
    if (any(h>=out_dims())) {return;}
    let q0=int2(h*2u);
    let mask=tile_mask(q0);
    if (all(mask==uint2(0u))) {half_out[int2(h)]=float4(0.0);return;}
    var q=q0;var r=receiver_at(q,2u);
    if (r.depth<=0.0) {
        for(uint k=1u;k<4u;k++) {
            let next=q0+int2(int(k&1u),int(k>>1u));let other=receiver_at(next,2u);
            if (other.depth>r.depth) {q=next;r=other;}
        }
    }
    if (r.depth<=0.0) {half_out[int2(h)]=float4(0.0);return;}
    let p=world_pos(q,r.depth);
    let e=evaluate_maps(q,p,r,candidate_mask(p,mask));
    let dist=clamp(length(p-camera.eye.xyz),0.0001,65504.0);
    half_out[int2(h)]=float4(e.x,e.y,dist,float(r.kind));
}
// Shirley-Chiu concentric map of cell i of an n x n grid onto the unit disk
// (the paper's sampling pattern).
float2 isg_disk(uint i, uint n) {
    let a=(float(i%n)+0.5)/float(n)*2.0-1.0;
    let b=(float(i/n)+0.5)/float(n)*2.0-1.0;
    float r;float phi;
    if (abs(a)>abs(b)) {r=a;phi=0.78539816339*(b/a);}
    else {r=b;phi=1.57079632679-0.78539816339*(a/b);}
    return r*float2(cos(phi),sin(phi));
}
// The images are continuous textures, point sampled with bilinear
// interpolation (sec. 3), clamped to this frame's evaluated rectangle.
float4 isg_tap(float2 x, float2 dims) {
    let lo=float2(isg_params.region.xy)+float2(0.5);
    let hi=max(float2(isg_params.region.zw)-float2(0.5),lo);
    return isg_raw.SampleLevel(isg_linear,clamp(x,lo,hi)/dims,0.0);
}
// Unprojected points at a fixed NDC depth lie on a plane, so a world point
// on the view ray of half-res position x is affine in x before normalizing.
struct IsgRays { float3 origin; float3 dx; float3 dy; };
float3 isg_plane(float2 x) {
    let uv=x*2.0/camera.screen.xy;
    let w=mul(camera.inv_view_proj,float4(uv.x*2.0-1.0,1.0-uv.y*2.0,0.5,1.0));
    return w.xyz/w.w-camera.eye.xyz;
}
float3 isg_world(IsgRays rays, float2 offset, float dist) {
    return camera.eye.xyz+normalize(rays.origin+rays.dx*offset.x+rays.dy*offset.y)*dist;
}
float4 isg_pixel(uint2 h, float2 dims) {
    let raw=isg_raw.Load(int3(int2(h),0));
    if (raw.z<=0.0) {return float4(1.0,0.0,0.0,0.0);}
    let kind=raw.w>=0.5 ? 1.0 : 0.0;
    let x0=float2(h)+float2(0.5);
    IsgRays rays;
    rays.origin=isg_plane(x0);
    rays.dx=isg_plane(x0+float2(1.0,0.0))-rays.origin;
    rays.dy=isg_plane(x0+float2(0.0,1.0))-rays.origin;
    let p0=isg_world(rays,float2(0.0),raw.z);
    // World size of one half-res pixel at the receiver (eq. 5/9 projection).
    let footprint=max(length(isg_world(rays,float2(1.0,0.0),raw.z)-p0),1e-4);
    let max_px=isg_params.params.y;
    // Parameter search (eq. 5-7): Gaussian world-distance range function
    // times inShadow, over the penumbra estimates of shadowed taps; the sum
    // starts at the shaded point itself.
    let search_px=clamp(isg_params.params.x/footprint,1.0,max_px);
    let search_world=search_px*footprint;
    let sigma_search=2.0*search_world*search_world;
    var sw=0.0;var sd=0.0;
    if (raw.x>0.001) {sw=1.0;sd=raw.y/raw.x;}
    let search_n=uint(isg_params.params.z);
    for(uint i=0u;i<search_n*search_n;i++) {
        let offset=isg_disk(i,search_n)*search_px;
        let t=isg_tap(x0+offset,dims);
        if (t.x<=0.001 || t.z<=0.0) {continue;}
        let l=isg_world(rays,offset,t.z)-p0;
        let r=exp(-dot(l,l)/sigma_search);
        sw+=r;sd+=r*(t.y/t.x);
    }
    var shade=0.0;
    if (sw>1e-4) {
        // Penumbra radius (eq. 8 via the per-light growth) projected to
        // the gather support (eq. 9). Sub-pixel support keeps the hard result.
        let support=(sd/sw)/footprint;
        if (support<0.75) {
            shade=raw.x;
        } else {
            let radius=min(support,max_px);
            let gather_world=radius*footprint;
            let sigma_gather=2.0*gather_world*gather_world;
            var sum=raw.x;var weights=1.0;
            let gather_n=uint(isg_params.params.w);
            for(uint i=0u;i<gather_n*gather_n;i++) {
                let offset=isg_disk(i,gather_n)*radius;
                let t=isg_tap(x0+offset,dims);
                if (t.z<=0.0) {continue;}
                let l=isg_world(rays,offset,t.z)-p0;
                let w=exp(-dot(l,l)/sigma_gather);
                sum+=w*t.x;weights+=w;
            }
            shade=sum/weights;
        }
    }
    let v=1.0-clamp(shade,0.0,1.0);
    return float4(v,raw.z,1.0,kind);
}
groupshared uint isg_shadowed;
[shader("compute")]
[numthreads(8,8,1)]
void cs_gather(uint3 invocation : SV_DispatchThreadID, uint3 group : SV_GroupID, uint local : SV_GroupIndex) {
    if (local==0u) {isg_shadowed=0u;}
    GroupMemoryBarrierWithGroupSync();
    let h=invocation.xy+camera.tile.zw*TILE;
    uint w,hh;isg_raw.GetDimensions(w,hh);
    if (all(h<uint2(w,hh))) {
        let v=isg_pixel(h,float2(float(w),float(hh)));
        isg_out[int2(h)]=v;
        if (v.z>0.5 && v.x<0.999) {InterlockedOr(isg_shadowed,1u);}
    }
    GroupMemoryBarrierWithGroupSync();
    if (local==0u && isg_shadowed!=0u) {
        uint slot;InterlockedAdd(active_out[1],1u,slot);
        let tile=group.xy+camera.tile.zw;
        active_out[4u+slot]=tile.x|(tile.y<<16u);
    }
}
// One workgroup is one 16x16 composite tile; cs_evaluate writes the raw
// gather input and cs_gather appends shadowed tiles to the indirect list.
[shader("compute")]
[numthreads(8,8,1)]
void cs_evaluate(uint3 invocation : SV_DispatchThreadID) {
    evaluate_half_maps(invocation.xy+camera.tile.zw*TILE);
}
[shader("vertex")]
float4 vs_tiles(uint v : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) : SV_Position {
    const float2 corner[6] = {float2(0,0),float2(1,0),float2(0,1),float2(0,1),float2(1,0),float2(1,1)};
    let packed=active_in[4u+instance];
    let tile=float2(float(packed&0xffffu),float(packed>>16u));
    let px=min((tile+corner[v])*float(TILE*2u),camera.screen.xy);
    return float4(px.x/camera.screen.x*2.0-1.0,1.0-px.y/camera.screen.y*2.0,0,1);
}
// Reuse the tiled half-resolution result only for matching receiver types
// and depths. A missing tap is a local full-resolution evaluation, not white.
float composite_receiver(int2 q, float2 pos, Receiver r, uint2 mask) {
    if (r.depth<=0.0) {return 1.0;}
    let p=world_pos(q,r.depth);let candidate=candidate_mask(p,mask);
    if (all(candidate==uint2(0u))) {return 1.0;}
    let dist=clamp(length(p-camera.eye.xyz),0.0,65504.0);
    let half_coord=pos*0.5-float2(0.5);
    let base=int2(floor(half_coord));let f=frac(half_coord);
    let dims=int2(half_dims());
    let tolerance=max(2.0,dist*0.02);
    var weights=0.0;var sum=0.0;
    for(uint k=0u;k<4u;k++) {
        let offset=int2(int(k&1u),int(k>>1u));
        let h=clamp(base+offset,int2(0),dims-int2(1));
        let tap=half_in.Load(int3(h,0));
        let pair=tap.xy;let valid=tap.z;
        if (tap.w!=float(r.kind)) {continue;}
        let b=lerp(float2(1.0)-f,f,float2(offset));
        let w=b.x*b.y*valid*(1.0-smoothstep(tolerance*0.25,tolerance,abs(pair.y-dist)));
        weights+=w;sum+=pair.x*w;
    }
    if (weights>0.0001) {return sum/weights;}
    // Missing tap: the hard (ungathered) result at full resolution.
    return 1.0-clamp(evaluate_maps(q,p,r,candidate).x,0.0,1.0);
}
// How much of its light full shade takes from a receiver.
float3 receiver_loses(int2 q, Receiver r) {
    if (r.kind==1u || !snow_spot(world_pos(q,r.depth)).on) {return float3(1.0);}
    return float3(1.0)-snow_shade();
}
[shader("fragment")]
float4 fs_composite(float4 pos : SV_Position) : SV_Target0 {
    let q=int2(pos.xy);let mask=tile_mask(q);
    if (all(mask==uint2(0u))) {discard;}
    // Most of a character's screen bounds receive no shadow. When all four
    // half-resolution results around this pixel were evaluated and fully lit,
    // skip the receiver loads and the color read-modify-write entirely.
    {
        let half_coord=pos.xy*0.5-float2(0.5);
        let base=int2(floor(half_coord));let dims=int2(half_dims());
        var lit=true;
        for(uint k=0u;k<4u;k++) {
            let tap=half_in.Load(int3(clamp(base+int2(int(k&1u),int(k>>1u)),int2(0),dims-int2(1)),0));
            if (tap.x<0.999 || tap.z<0.5) {lit=false;}
        }
        if (lit) {discard;}
    }
    let r=receiver_at(q,2u);
    if (r.depth<=0.0) {discard;}
    let darkness=(1.0-composite_receiver(q,pos.xy,r,mask))*r.coverage;
    var left=float3(1.0)-darkness*receiver_loses(q,r);
    // On an MSAA silhouette, shade both receiver classes independently.
    // Applying to resolved color is still a coverage-weighted approximation.
    if (SAMPLE_COUNT>1u && r.coverage<1.0) {
        let other=receiver_at(q,1u-r.kind);
        if (other.depth>0.0) {
            left-=(1.0-composite_receiver(q,pos.xy,other,mask))*other.coverage*receiver_loses(q,other);
        }
    }
    let shade=clamp(left,float3(0.0),float3(1.0));
    if (all(shade>=float3(0.999))) {discard;}
    return float4(shade,1.0);
}
