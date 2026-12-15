// Native Slang translation of capsule_shadows.wgsl (V5). Keep both in sync.
// Direct shadows: a sun term gated per receiver by the cached authored-sun
// map, and a lightgrid + lamp term that takes over where the sun is blocked.
#ifndef DJK_SAMPLE_COUNT
#define DJK_SAMPLE_COUNT 1
#endif
#ifndef DJK_MESH_ENABLED
#define DJK_MESH_ENABLED false
#endif
#ifndef DJK_V4_REFERENCE
#define DJK_V4_REFERENCE false
#endif
#ifdef DJK_MESH_QUERY
[[vk::binding(0,1)]] RaytracingAccelerationStructure mesh_scene;
#endif
static const bool V4_REFERENCE = DJK_V4_REFERENCE;
static const bool MESH_ENABLED = DJK_MESH_ENABLED;
static const uint SAMPLE_COUNT = DJK_SAMPLE_COUNT;
static const uint TILE = 8;
// sun_view_proj/sun: the cached authored-sun map (shadow + sky layer 4) and
// the unit direction toward that sun; sun.w is 1 once the map is ready.
struct CameraData { column_major float4x4 inv_view_proj; float4 eye; column_major float4x4 view_proj; uint4 tile;
    column_major float4x4 sun_view_proj; float4 sun; float4 screen;
    column_major float4x4 csm_view_proj[4]; float4 csm_texel_sizes; float4 csm_splits; float4 csm_forward; float4 csm_params; };
struct Capsule { float4 a; float4 b; };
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
[[vk::binding(2,0)]] StructuredBuffer<Capsule> capsules;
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
float3 closest_on_segment(float3 p, float3 a, float3 b) {
    let ab=b-a;return a+ab*clamp(dot(p-a,ab)/max(dot(ab,ab),1e-6),0.0,1.0);
}
// soft: minimum cone radius and its growth per unit along the light. The
// sun has slow cone growth with a configurable softness floor; the grid light is
// an area/bounce estimate (wide, faint).
float direct_occ(float3 p, float3 l, float3 a, float3 b, float r, float reach, float2 soft, float fade_start) {
    // Preserve V3 integrator 1's finite-spine penumbra. Reject axial misses
    // before solving closest points. Allow an actual world receiver inside a
    // fitted capsule (e.g. a foot on the floor) to receive its contact shadow.
    let ab=b-a;let q=a-p;let ll=dot(ab,ab);let dl=dot(ab,l);
    let qa=dot(q,l);let qb=qa+dl;
    if (max(qa,qb)<-r || min(qa,qb)>reach+r) {return 0.0;}
    let denom=max(ll-dl*dl,0.0);
    var s=clamp((dl*qa-dot(ab,q))/max(denom,1e-6),0.0,1.0);
    if (ll>1e-6 && denom<=ll*1e-5 && abs(dl)>1e-6) {
        let near=max(0.0,min(qa,qb));let far=min(reach,max(qa,qb));
        if (far>near) {s=clamp(((near+far)*0.5-qa)/dl,0.0,1.0);}
    }
    var t=clamp(qa+dl*s,0.0,reach);
    s=clamp(dot(l*t-q,ab)/max(ll,1e-6),0.0,1.0);
    let v=q+ab*s;let along=dot(v,l);t=clamp(along,0.0,reach);
    if (along < -r || along>reach+r) {return 0.0;}
    let cone=max(soft.x,t*soft.y);
    let off=v-l*t;let dd=dot(off,off);
    if (dd>=(r+cone)*(r+cone)) {return 0.0;}
    let penumbra=1.0-smoothstep(max(r-cone,0.0),r+cone,sqrt(dd));
    let coverage=min(1.0,r*r/(cone*cone));
    return penumbra*coverage*(1.0-smoothstep(reach*fade_start,reach,max(along,0.0)));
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
bool in_sun_bounds(Group g, float3 p) {
    return g.params.x>0.0 && g.weights.x>0.0
        && direct_bounds(g,p,g.light.xyz,g.params.z,float2(g.low.w,g.weights.y));
}
bool in_grid_bounds(Group g, float3 p) {
    return g.params.x>0.0 && g.weights.z>0.0
        && direct_bounds(g,p,g.grid.xyz,g.grid.w,float2(g.low.w,g.weights.w));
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
            let g=groups[word*32u+bit];
            if (g.span.w>0u) {
                if (any_direct_light(g,p)) {candidate[word]|=1u<<bit;}
                continue;
            }
            if (in_sun_bounds(g,p)) {candidate[word]|=1u<<bit;continue;}
            if (!in_grid_bounds(g,p)) {continue;}
            candidate[word]|=1u<<bit;
        }
    }
    return candidate;
}
// Only model surfaces need protection against intersecting their own fitted
// proxies. Suppress a local capsule smoothly, never the entire caster, so
// other limbs and other characters can still cast shadows on the receiver.
// World receivers keep the exact V4 ground-contact behavior.
float model_proxy_weight(float3 p, float3 n, float3 a, float3 b, float r) {
    let v=closest_on_segment(p,a,b)-p;
    let outside=smoothstep(r*0.85,r*1.2,length(v));
    let above=smoothstep(-0.1*r,0.25*r,dot(n,v)+r);
    return outside*above;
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
// Debug: x 0.3 outside the map; y dims on a failed sky test, z on a failed
// caster test (center texel only).
float3 sun_debug_terms(float3 p, float3 toward) {
    let clip=mul(camera.sun_view_proj,float4(p+toward*1.5,1.0));
    if (clip.w<=0.0) {return float3(0.3);}
    let ndc=clip.xyz/clip.w;
    if (any(abs(ndc.xy)>=float2(0.995)) || ndc.z<=0.0 || ndc.z>=1.0) {return float3(0.3);}
    uint w,h,layers;sun_depth.GetDimensions(w,h,layers);
    let dims=int2(int(w),int(h));
    let loc=clamp(int2(floor((ndc.xy*float2(0.5,-0.5)+float2(0.5))*float2(dims))),int2(0),dims-int2(1));
    let sky=sun_sky.Load(int4(loc,SUN_LAYER,0));
    let caster=sun_depth.Load(int4(loc,SUN_LAYER,0));
    let sky_ok=sky>0.000001 && sky>=0.5+atan(ndc.z)/3.14159265358979323846-0.0005;
    let caster_ok=ndc.z+0.00035>=caster;
    return float3(1.0,sky_ok ? 1.0 : 0.3,caster_ok ? 1.0 : 0.3);
}
// Threaded BVH over actual posed model triangles; same packed shape stream.
// Same parallel-slab rule as the WGSL fallback.
bool mesh_box(float3 p,float3 inv_d,float3 lo,float3 hi,float reach) {
    let a=lo-0.0001-p;
    let b=hi+0.0001-p;
    let x=a*inv_d; let y=b*inv_d;
    let entry=min(x,y);
    let parallel_exit=select(max(a,-b)<=float3(0.0),float3(reach),float3(-1.0));
    let exit_t=select(inv_d==float3(0.0),parallel_exit,max(x,y));
    return max(max(0.0,entry.x),max(entry.y,entry.z))<=min(min(reach,exit_t.x),min(exit_t.y,exit_t.z));
}
float mesh_triangle(float3 p,float3 d,float3 a,float3 e1,float3 e2,float reach) {
    let h=cross(d,e2); let det=dot(e1,h);
    if(abs(det)<1e-7) return reach;
    let inv=1.0/det; let s=p-a; let u=dot(s,h)*inv;
    if(u<0.0 || u>1.0) return reach;
    let q=cross(s,e1); let v=dot(d,q)*inv;
    if(v<0.0 || u+v>1.0) return reach;
    let t=dot(e2,q)*inv;
    return t>0.015 && t<reach ? t : reach;
}
float mesh_trace(Group g,float3 p,float3 d,float3 inv_d,float reach,float opaque_end) {
#ifdef DJK_MESH_QUERY
    if(g.params.w>0.0) {
        if(reach<=0.015) return reach;
        RayDesc ray;
        ray.Origin=p; ray.Direction=d; ray.TMin=0.015; ray.TMax=reach;
        RayQuery<RAY_FLAG_NONE> query;
        query.TraceRayInline(mesh_scene, 0u, uint(g.params.w), ray);
        // All geometry is opaque. Keep the closest hit for the range fade.
        while(query.Proceed()) {}
        if(query.CommittedStatus()==COMMITTED_TRIANGLE_HIT) return query.CommittedRayT();
        return reach;
    }
#endif
    uint cursor=g.span.x; let end=cursor+g.span.y; float hit=reach;
    while(cursor<end) {
        let node=capsules[cursor]; let escape=uint(node.a.w); let leaf=uint(node.b.w);
        if(!mesh_box(p,inv_d,node.a.xyz,node.b.xyz,hit)) {cursor=escape;continue;}
        if (leaf==0u) {cursor+=1u;continue;}
        // Contiguous node headers precede the triangle origins and edges.
        let first=leaf>>2u;
        let count=(leaf&3u)+1u;
        for(uint k=0u;k<count;k++) {
            let v=capsules[first+2u*k]; let w=capsules[first+1u+2u*k];
            hit=mesh_triangle(p,d,v.a.xyz,v.b.xyz,w.a.xyz,hit);
            // All closer hits give the same saturated smoothstep weight.
            if (hit<reach && hit<=opaque_end) {return hit;}
        }
        cursor=escape;
    }
    return hit;
}
float3 mesh_tangent(float3 d) {
    return normalize(cross(d,abs(d.y)>0.9 ? float3(1,0,0) : float3(0,1,0)));
}
float mesh_direct(Group g,float3 p,float3 n,float3 d,float reach,float2 soft,float fade_start,bool model) {
    let along=clamp(dot((g.low.xyz+g.high.xyz)*0.5-p,d),0.0,reach);
    let radius=max(soft.x,along*soft.y);
    let flat_axis=abs(d)<float3(1e-7);
    let inv_d=select(flat_axis,float3(0.0),1.0/select(flat_axis,float3(1.0),d));
    if(!mesh_box(p,inv_d,g.low.xyz-radius,g.high.xyz+radius,reach)) return 0.0;
    let u=mesh_tangent(d); let v=cross(d,u);
    float sum=0.0;
    for(uint i=0u;i<13u;i++) {
        float3 offset=float3(0.0);
        if(i!=0u) {
            let outer=i>6u;
            let angle=float((i-1u)%6u)*1.0471975512+(outer ? 0.5235987756 : 0.0);
            offset=(u*cos(angle)+v*sin(angle))*radius*(outer ? 0.95 : 0.5);
        }
        if(model) offset-=n*min(dot(offset,n),0.0);
        let hit=mesh_trace(g,p+offset,d,inv_d,reach,reach*fade_start);
        sum+=1.0-smoothstep(reach*fade_start,reach,hit);
    }
    return sum/13.0;
}
// Evaluate the original finite-spine/union kernel once per contributing
// source. The world and smooth-model paths share the same light semantics.
float multi_direct(Group g,float3 p,float3 sample_p,float3 n,bool model) {
    var darkness=0.0;
    for(uint k=0u;k<g.span.w;k++) {
        let light=g.lights[k];float3 dir;float reach,att;
        if (!light_ray(g,light,p,dir,reach,att)) {continue;}
        let facing=smoothstep(0.0,0.15,dot(n,dir));
        if (facing<=0.0) {continue;}
        var weight=light.params.x*att;
        var fade_start=0.65;
        if (light.source.w>=2.0) {
            let mapped=camera.sun.w>=0.5 && dot(camera.sun.xyz,dir)>0.98;
            // Match WGSL: modulate contribution, never switch the reach.
            if (mapped) {weight*=receiver_sun(p,n);}
            else if (camera.screen.z>0.5) {continue;} // no matching relit visibility
            fade_start=(128.0*0.65)/reach;
        }
        if (weight<=0.001) {continue;}
        var occ=0.0;
        if(MESH_ENABLED) {
            occ=facing*mesh_direct(g,sample_p,n,dir,reach,float2(g.low.w,0.12),fade_start,model);
        } else {
            for(uint i=0u;i<g.span.y && occ<0.999;i++) {
                let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                let proxy=model ? model_proxy_weight(p,n,a,b,r) : 1.0;
                if (proxy<=0.0) {continue;}
                let d=clamp(proxy*facing*direct_occ(sample_p,dir,a,b,r,reach,float2(g.low.w,0.12),fade_start),0.0,1.0);
                occ=occ+(1.0-occ)*d;
            }
        }
        darkness+=occ*weight;
    }
    return clamp(darkness,0.0,1.0);
}
float evaluate(int2 q, float3 p, Receiver receiver, uint2 candidate) {
    if (all(candidate==uint2(0u))) {return 1.0;}
    let n=receiver_normal(q,p,receiver);var visibility=1.0;
    // Normal-directed origin bias only on models; never lift the floor.
    let sample_p=p+n*(receiver.kind==1u ? 0.5 : 0.0);
    var sun_vis=-1.0;
    for(uint word=0u;word<2u;word++) {
        var bits=candidate[word];
        while (bits!=0u) {
            let bit=uint(firstbitlow(bits));bits=bits&(bits-1u);
            let g=groups[word*32u+bit];
            // Sun shadow where the sun reaches the receiver, the grid/lamp
            // shadow where it is blocked, blended by its sun visibility. The
            // sun loop runs first; evaluate admission before either loop.
            let v4_direct=g.span.z!=0u;
            // In reference mode the primary direction is the original V4
            // lightgrid/relight selector, not necessarily the authored sun.
            let sun_fade_start=(v4_direct ? 0.65 : 0.9);
            let sun_facing=smoothstep(0.0,0.15,dot(n,g.light.xyz));
            let grid_facing=smoothstep(0.0,0.15,dot(n,g.grid.xyz));
            let sun_candidate=sun_facing>0.0 && in_sun_bounds(g,p);
            let want_grid=grid_facing>0.0 && in_grid_bounds(g,p);
            var sun_w=0.0;var grid_w=0.0;
            if (v4_direct) {
                sun_w=g.weights.x;
            } else if (sun_candidate || want_grid) {
                // Preserve the existing authored-sun admission policy when
                // the cache is ready. Without it, retain both light shares.
                let mapped=camera.sun.w>=0.5;
                if (mapped) {
                    if (sun_vis<0.0) {sun_vis=receiver_sun(p,n);}
                    sun_w=g.weights.x*sun_vis;
                    grid_w=g.weights.z*(1.0-sun_vis);
                } else {
                    sun_w=g.weights.x;
                    grid_w=g.high.w;
                }
            }
            if (g.span.w>0u) {sun_w=0.0;grid_w=0.0;}
            let do_sun=sun_candidate && (sun_w>0.001 || (v4_direct && sun_w>0.0));
            var direct=0.0;var grid=0.0;
            if(MESH_ENABLED) {
                if(do_sun) direct=sun_facing*mesh_direct(g,sample_p,n,g.light.xyz,g.params.z,float2(g.low.w,g.weights.y),sun_fade_start,receiver.kind==1u);
            } else if (do_sun) {
                for(uint i=0u;i<g.span.y && direct<0.999;i++) {
                    let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                    var weight=1.0;
                    if (receiver.kind==1u) {weight=model_proxy_weight(p,n,a,b,r);}
                    if (weight<=0.0) {continue;}
                    let d=clamp(weight*sun_facing*direct_occ(sample_p,g.light.xyz,a,b,r,g.params.z,float2(g.low.w,g.weights.y),sun_fade_start),0.0,1.0);
                    direct=direct+(1.0-direct)*d;
                }
            }
            if (want_grid && grid_w>0.001) {
                if(MESH_ENABLED) {
                    if(want_grid) grid=grid_facing*mesh_direct(g,sample_p,n,g.grid.xyz,g.grid.w,float2(g.low.w,g.weights.w),0.65,receiver.kind==1u);
                } else {
                    for(uint i=0u;i<g.span.y && grid<0.999;i++) {
                        let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                        var weight=1.0;
                        if (receiver.kind==1u) {weight=model_proxy_weight(p,n,a,b,r);}
                        if (weight<=0.0) {continue;}
                        let d=clamp(weight*grid_facing*direct_occ(sample_p,g.grid.xyz,a,b,r,g.grid.w,float2(g.low.w,g.weights.w),0.65),0.0,1.0);
                        grid=grid+(1.0-grid)*d;
                    }
                }
            }
            // Both weights partition the same receiver illumination. Blend
            // their darkness, rather than multiplying two full-color masks.
            var multi=0.0;
            if (g.span.w>0u) {multi=multi_direct(g,p,sample_p,n,receiver.kind==1u);}
            visibility*=1.0-clamp(direct*sun_w+grid*grid_w+multi,0.0,1.0);
            if (visibility<=0.001) {return 0.0;}
        }
    }
    return clamp(visibility,0.0,1.0);
}
// V4 world-only evaluator: original per-capsule union, without model bias,
// extra sun admission or local-light splitting. The direct_occ helper has
// the same finite-spine equation as V4 at its original range and softness.
float evaluate_v4_world(int2 q,float3 p,Receiver r,uint2 candidate) {
    if (all(candidate==uint2(0u))) {return 1.0;}
    let n=receiver_normal(q,p,r);var visibility=1.0;
    for(uint word=0u;word<2u;word++) {
        var bits=candidate[word];
        while (bits!=0u) {
            let bit=uint(firstbitlow(bits));bits=bits&(bits-1u);
            let g=groups[word*32u+bit];
            let facing=smoothstep(0.0,0.15,dot(n,g.light.xyz));
            var direct=0.0;
            if (g.span.w==0u && g.params.x>0.0 && facing>0.0) {
                for(uint i=0u;i<g.span.y && direct<0.999;i++) {
                    let c=capsules[g.span.x+i];let radius=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                    let d=clamp(facing*direct_occ(p,g.light.xyz,a,b,radius,g.params.z,float2(g.low.w,0.12),0.65),0.0,1.0);
                    direct=direct+(1.0-direct)*d;
                }
            }
            var multi=0.0;
            if (g.span.w>0u) {multi=multi_direct(g,p,p,n,false);}
            visibility*=1.0-clamp(direct*g.params.x+multi,0.0,1.0);
            if (visibility<=0.001) {return 0.0;}
        }
    }
    return clamp(visibility,0.0,1.0);
}
// Preserve V4's world representative even when a player is visible in the
// same 2x2 block. Pack independent (visibility, distance) pairs in RG and BA.
// Zero distance is an invalid sentinel; real visible receivers have positive depth/distance.
float evaluate_half_v4(uint2 h,int2 q0,uint2 mask) {
    var q=q0;var r=receiver_at(q,0u);
    var mq=q0;Receiver mr=(Receiver)0;mr.kind=1u;
    if (r.coverage<1.0) {
        mr=receiver_at(q0,1u);
        for(uint k=1u;k<4u;k++) {
            let next=q0+int2(int(k&1u),int(k>>1u));
            let other=receiver_at(next,0u);
            if (other.depth>r.depth) {q=next;r=other;}
            if (mr.depth<=0.0) {
                let model=receiver_at(next,1u);
                if (model.depth>0.0) {mq=next;mr=model;}
            }
        }
    }
    var world_pair=float2(1.0,0.0);var model_pair=float2(1.0,0.0);
    if (r.depth>0.0) {
        let p=world_pos(q,r.depth);
        world_pair=float2(evaluate_v4_world(q,p,r,candidate_mask(p,mask)),clamp(length(p-camera.eye.xyz),0.0001,65504.0));
    }
    if (mr.depth>0.0) {
        let p=world_pos(mq,mr.depth);
        model_pair=float2(evaluate(mq,p,mr,candidate_mask(p,mask)),clamp(length(p-camera.eye.xyz),0.0001,65504.0));
    }
    half_out[int2(h)]=float4(world_pair,model_pair);
    return min(world_pair.x,model_pair.x);
}
// Visibility of one half-resolution pixel; -1 outside any group's tiles.
float evaluate_half(uint2 h) {
    if (any(h>=out_dims())) {return -1.0;}
    let q0=int2(h*2u);
    let mask=tile_mask(q0);
    if (all(mask==uint2(0u))) {half_out[int2(h)] = V4_REFERENCE ? float4(1,0,1,0) : float4(1,0,0,0);return -1.0;}
    if (V4_REFERENCE) {return evaluate_half_v4(h,q0,mask);}
    // Both model and world receivers participate. Store the representative
    // receiver class with the half-resolution result for bilateral rejection.
    var q=q0;var r=receiver_at(q,2u);
    if (r.depth<=0.0) {
        for(uint k=1u;k<4u;k++) {
            let next=q0+int2(int(k&1u),int(k>>1u));let other=receiver_at(next,2u);
            if (other.depth>r.depth) {q=next;r=other;}
        }
    }
    if (r.depth<=0.0) {half_out[int2(h)] = float4(1,0,0,0);return 1.0;}
    let p=world_pos(q,r.depth);
    let v=evaluate(q,p,r,candidate_mask(p,mask));
    let dist=clamp(length(p-camera.eye.xyz),0.0,65504.0);
    half_out[int2(h)] = float4(v,dist,1.0,float(r.kind));
    return v;
}
// One workgroup is one 16x16 composite tile. Append the tile to the
// composite's indirect list only if it holds shadow (any tile under debug).
groupshared uint tile_shadowed;
[shader("compute")]
[numthreads(8,8,1)]
void cs_evaluate(uint3 invocation : SV_DispatchThreadID, uint3 group : SV_GroupID, uint local : SV_GroupIndex) {
    if (local==0u) {tile_shadowed=0u;}
    GroupMemoryBarrierWithGroupSync();
    let v=evaluate_half(invocation.xy+camera.tile.zw*TILE);
    if (v>=0.0 && (V4_REFERENCE || v<0.999 || camera.sun.w>1.5)) {InterlockedOr(tile_shadowed,1u);}
    GroupMemoryBarrierWithGroupSync();
    if (local==0u && tile_shadowed!=0u) {
        uint slot;InterlockedAdd(active_out[1],1u,slot);
        let tile=group.xy+camera.tile.zw;
        active_out[4u+slot]=tile.x|(tile.y<<16u);
    }
}
// Two triangles per shadowed 16x16 tile from the evaluate pass list.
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
        var pair=tap.xy;var valid=tap.z;
        if (V4_REFERENCE) {
            if (r.kind==1u) {pair=tap.zw;}
            valid=pair.y>0.0 ? 1.0 : 0.0;
        } else if (tap.w!=float(r.kind)) {continue;}
        let b=lerp(float2(1.0)-f,f,float2(offset));
        let w=b.x*b.y*valid*(1.0-smoothstep(tolerance*0.25,tolerance,abs(pair.y-dist)));
        weights+=w;sum+=pair.x*w;
    }
    if (weights>0.0001) {return sum/weights;}
    if (V4_REFERENCE && r.kind==0u) {return evaluate_v4_world(q,p,r,candidate);}
    return evaluate(q,p,r,candidate);
}
[shader("fragment")]
float4 fs_composite(float4 pos : SV_Position) : SV_Target0 {
    let q=int2(pos.xy);let mask=tile_mask(q);
    if (all(mask==uint2(0u))) {discard;}
    // Most of a character's screen bounds receive no shadow. When all four
    // half-resolution results around this pixel were evaluated and fully lit,
    // skip the receiver loads and the color read-modify-write entirely.
    if (!V4_REFERENCE && camera.sun.w<1.5) {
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
    var darkness=(1.0-composite_receiver(q,pos.xy,r,mask))*r.coverage;
    // On an MSAA silhouette, shade both receiver classes independently.
    // Applying to resolved color is still a coverage-weighted approximation.
    if (SAMPLE_COUNT>1u && r.coverage<1.0) {
        let other=receiver_at(q,1u-r.kind);
        if (other.depth>0.0) {
            darkness+=(1.0-composite_receiver(q,pos.xy,other,mask))*other.coverage;
        }
    }
    let shade=clamp(1.0-darkness,0.0,1.0);
    // r_capsuleShadowDebug: tint receivers the authored sun cannot reach.
    if (camera.sun.w>1.5) {
        let t=sun_debug_terms(world_pos(q,r.depth),camera.sun.xyz);
        return float4(shade*t.x,shade*t.y,shade*t.z,1.0);
    }
    if (!V4_REFERENCE && shade>=0.999) {discard;}
    return float4(float3(shade),1.0);
}
