// UE-style tiled half-resolution capsule visibility, independently implemented.
// Capsule integrator-1 plus optional sampled posed-triangle BVH.
const MESH_ENABLED:bool = false;
const V4_REFERENCE:bool = false;
const SAMPLE_COUNT:u32 = 1u;
const TILE:u32 = 8u;
struct CameraData { inv_view_proj:mat4x4<f32>, eye:vec4<f32>, view_proj:mat4x4<f32>, tile:vec4<u32>, sun_view_proj:mat4x4<f32>, sun:vec4<f32>, screen:vec4<f32>, csm_view_proj:array<mat4x4<f32>,4>, csm_texel_sizes:vec4<f32>, csm_splits:vec4<f32>, csm_forward:vec4<f32>, csm_params:vec4<f32> };
struct Capsule { a:vec4<f32>, b:vec4<f32> };
struct DirectLight { source:vec4<f32>, params:vec4<f32> };
struct Group { rect:vec4<f32>, light:vec4<f32>, params:vec4<f32>, span:vec4<u32>, low:vec4<f32>, high:vec4<f32>, grid:vec4<f32>, weights:vec4<f32>, lights:array<DirectLight,4> };
@group(0) @binding(0) var<uniform> camera:CameraData;
@group(0) @binding(1) var depth_tex:texture_depth_2d;
@group(0) @binding(2) var<storage,read> capsules:array<Capsule>;
@group(0) @binding(3) var<storage,read> groups:array<Group>;
@group(0) @binding(4) var receiver_tex: texture_2d<f32>;
@group(0) @binding(5) var<storage,read> tile_masks:array<vec2<u32>>;
@group(0) @binding(6) var half_out:texture_storage_2d<rgba16float,write>;
@group(0) @binding(7) var half_in:texture_2d<f32>;
@group(0) @binding(8) var sun_depth:texture_depth_2d_array;
@group(0) @binding(9) var sun_sky:texture_depth_2d_array;
// Indirect draw args (vertex count, tile count, 0, 0), then packed tiles.
@group(0) @binding(10) var<storage,read_write> active_out:array<atomic<u32>>;
@group(0) @binding(11) var<storage,read> active_in:array<u32>;
const SUN_LAYER:i32 = 4;

struct Receiver { depth:f32, coverage:f32, normal:vec3<f32>, kind:u32 };
// Alpha identifies a model sample, RGB carries its interpolated world normal.
// Select the nearest valid depth of the requested kind (0 world, 1 model,
// 2 either). Track coverage of that kind, never mix world/model normals.
fn receiver_at(q:vec2<i32>,desired:u32)->Receiver {
    let dims=vec2<i32>(textureDimensions(depth_tex));
    var result=Receiver(0.0,0.0,vec3<f32>(0.0),0u);
    if any(q<vec2<i32>(0)) || any(q>=dims) {return result;}
    var counts=vec2<f32>(0.0);
    for(var i=0u;i<SAMPLE_COUNT;i++) {
        let d=textureLoad(depth_tex,q,0);
        if d<=1e-7 {continue;}
        let packed=textureLoad(receiver_tex,q,0);
        let kind=select(0u,1u,packed.a>0.5);
        if desired<2u && desired!=kind {continue;}
        counts[kind]+=1.0;
        if d>result.depth {
            result.depth=d;result.kind=kind;
            result.normal=packed.rgb*2.0-vec3<f32>(1.0);
        }
    }
    result.coverage=counts[result.kind]/f32(SAMPLE_COUNT);
    return result;
}
fn world_pos(q:vec2<i32>,depth:f32)->vec3<f32> {
    let uv=(vec2<f32>(q)+vec2<f32>(0.5))/vec2<f32>(textureDimensions(depth_tex));
    let w=camera.inv_view_proj*vec4<f32>(uv.x*2.0-1.0,1.0-uv.y*2.0,depth,1.0);
    return w.xyz/max(abs(w.w),1e-7)*sign(w.w);
}
// Choose the one-sided derivative with the closer world position. Never
// differentiate through player/sky depth. This also avoids 2x2 quad normals
// straddling silhouette edges; only world receivers use geometric normals.
fn axis_delta(q:vec2<i32>,p:vec3<f32>,axis:vec2<i32>)->vec3<f32> {
    let a=receiver_at(q-axis,0u);let b=receiver_at(q+axis,0u);
    var da=vec3<f32>(0.0);var db=vec3<f32>(0.0);
    if a.depth>0.0 {da=p-world_pos(q-axis,a.depth);}
    if b.depth>0.0 {db=world_pos(q+axis,b.depth)-p;}
    if a.depth<=0.0 {return db;}
    if b.depth<=0.0 {return da;}
    return select(db,da,dot(da,da)<=dot(db,db));
}
fn receiver_normal(q:vec2<i32>,p:vec3<f32>,r:Receiver)->vec3<f32> {
    if r.kind==1u {
        let nl=dot(r.normal,r.normal);
        if nl>1e-4 {return r.normal*inverseSqrt(nl);}
        return normalize(camera.eye.xyz-p);
    }
    let raw=cross(axis_delta(q,p,vec2<i32>(1,0)),axis_delta(q,p,vec2<i32>(0,1)));
    let nl=length(raw);
    if nl<1e-7 {return vec3<f32>(0,1,0);}
    let n=raw/nl;
    return select(n,-n,dot(n,camera.eye.xyz-p)<0.0);
}
fn closest_on_segment(p:vec3<f32>,a:vec3<f32>,b:vec3<f32>)->vec3<f32> {
    let ab=b-a;return a+ab*clamp(dot(p-a,ab)/max(dot(ab,ab),1e-6),0.0,1.0);
}
fn direct_occ(p:vec3<f32>,l:vec3<f32>,a:vec3<f32>,b:vec3<f32>,r:f32,reach:f32,soft:vec2<f32>,fade_start:f32)->f32 {
    // Preserve V3 integrator 1's finite-spine penumbra. Reject axial misses
    // before solving closest points. Allow an actual world receiver inside a
    // fitted capsule (e.g. a foot on the floor) to receive its contact shadow.
    let ab=b-a;let q=a-p;let ll=dot(ab,ab);let dl=dot(ab,l);
    let qa=dot(q,l);let qb=qa+dl;
    if max(qa,qb)<-r || min(qa,qb)>reach+r {return 0.0;}
    let denom=max(ll-dl*dl,0.0);
    var s=clamp((dl*qa-dot(ab,q))/max(denom,1e-6),0.0,1.0);
    if ll>1e-6 && denom<=ll*1e-5 && abs(dl)>1e-6 {
        let near=max(0.0,min(qa,qb));let far=min(reach,max(qa,qb));
        if far>near {s=clamp(((near+far)*0.5-qa)/dl,0.0,1.0);}
    }
    var t=clamp(qa+dl*s,0.0,reach);
    s=clamp(dot(l*t-q,ab)/max(ll,1e-6),0.0,1.0);
    let v=q+ab*s;let along=dot(v,l);t=clamp(along,0.0,reach);
    if along < -r || along>reach+r {return 0.0;}
    let cone=max(soft.x,t*soft.y);
    let off=v-l*t;let dd=dot(off,off);
    if dd>=(r+cone)*(r+cone) {return 0.0;}
    let penumbra=1.0-smoothstep(max(r-cone,0.0),r+cone,sqrt(dd));
    let coverage=min(1.0,r*r/(cone*cone));
    return penumbra*coverage*(1.0-smoothstep(reach*fade_start,reach,max(along,0.0)));
}
fn tile_mask(q:vec2<i32>)->vec2<u32> {
    let tile=vec2<u32>(q)/(TILE*2u);
    return tile_masks[tile.y*camera.tile.x+tile.x];
}
// A swept world AABB alone is very loose for diagonal light. Test the
// finite light segment against the shape bounds inflated by the maximum cone
// footprint. This is conservative for every capsule in the group.
fn direct_bounds(g:Group,p:vec3<f32>,l:vec3<f32>,reach:f32,soft:vec2<f32>)->bool {
    let pad=vec3<f32>(max(soft.x,reach*soft.y));
    let lo=g.low.xyz-pad;let hi=g.high.xyz+pad;
    var near=0.0;var far=reach;
    for(var axis=0u;axis<3u;axis++) {
        if abs(l[axis])<1e-6 {
            if p[axis]<lo[axis] || p[axis]>hi[axis] {return false;}
        } else {
            let a=(lo[axis]-p[axis])/l[axis];let b=(hi[axis]-p[axis])/l[axis];
            near=max(near,min(a,b));far=min(far,max(a,b));
            if near>far {return false;}
        }
    }
    return true;
}
fn in_sun_bounds(g:Group,p:vec3<f32>)->bool {
    return g.params.x>0.0 && g.weights.x>0.0
        && direct_bounds(g,p,g.light.xyz,g.params.z,vec2<f32>(g.low.w,g.weights.y));
}
fn in_grid_bounds(g:Group,p:vec3<f32>)->bool {
    return g.params.x>0.0 && g.weights.z>0.0
        && direct_bounds(g,p,g.grid.xyz,g.grid.w,vec2<f32>(g.low.w,g.weights.w));
}
// xyz = direction; w = finite reach. Zero reach rejects the source.
fn light_ray(g:Group,light:DirectLight,p:vec3<f32>)->vec4<f32> {
    var dir=light.source.xyz;var reach=light.params.y;
    if light.source.w==1.0 {
        let delta=dir-p;let distance=length(delta);
        if distance<=0.001 || distance>=light.params.z {return vec4<f32>(0.0);}
        dir=delta/distance;reach=min(reach,distance);
    }
    if light.params.x<=0.0 || !direct_bounds(g,p,dir,reach,vec2<f32>(g.low.w,0.12)) {return vec4<f32>(0.0);}
    return vec4<f32>(dir,reach);
}
fn any_direct_light(g:Group,p:vec3<f32>)->bool {
    for(var k=0u;k<g.span.w;k++) {
        if light_ray(g,g.lights[k],p).w>0.0 {return true;}
    }
    return false;
}
fn candidate_mask(p:vec3<f32>,mask:vec2<u32>)->vec2<u32> {
    // Conservative geometric rejection only. Evaluate sunlight visibility
    // once with the actual receiver normal, not a guessed normal here.
    var candidate=vec2<u32>(0u);
    for(var word=0u;word<2u;word++) {
        var bits=mask[word];
        while bits!=0u {
            let bit=firstTrailingBit(bits);bits=bits&(bits-1u);
            let g=groups[word*32u+bit];
            if g.span.w>0u {
                if any_direct_light(g,p) {candidate[word]|=1u<<bit;}
                continue;
            }
            if in_sun_bounds(g,p) {candidate[word]|=1u<<bit;continue;}
            if !in_grid_bounds(g,p) {continue;}
            candidate[word]|=1u<<bit;
        }
    }
    return candidate;
}
// Only model surfaces need protection against intersecting their own fitted
// proxies. Suppress a local capsule smoothly, never the entire caster, so
// other limbs and other characters can still cast shadows on the receiver.
// World receivers keep the exact V4 ground-contact behavior.
fn model_proxy_weight(p:vec3<f32>,n:vec3<f32>,a:vec3<f32>,b:vec3<f32>,r:f32)->f32 {
    let v=closest_on_segment(p,a,b)-p;
    let outside=smoothstep(r*0.85,r*1.2,length(v));
    let above=smoothstep(-0.1*r,0.25*r,dot(n,v)+r);
    return outside*above;
}
fn receiver_sun(p:vec3<f32>,n:vec3<f32>)->f32 {
    if camera.sun.w<0.5 {return 1.0;}
    let toward=camera.sun.xyz;
    var layer=SUN_LAYER;
    var clip:vec4<f32>;
    let current=camera.csm_params.x>0.5;
    if current {
        let depth=max(dot(p-camera.eye.xyz,camera.csm_forward.xyz),0.0);
        layer=0;
        if depth>camera.csm_splits.x {layer=1;}
        if depth>camera.csm_splits.y {layer=2;}
        if depth>camera.csm_splits.z {layer=3;}
        if depth>camera.csm_splits.w {return 0.0;}
        let offset=n*(camera.csm_texel_sizes[u32(layer)]*camera.csm_params.w)+toward*camera.csm_params.z;
        clip=camera.csm_view_proj[u32(layer)]*vec4<f32>(p+offset,1.0);
    } else {
        clip=camera.sun_view_proj*vec4<f32>(p+toward*1.5,1.0);
    }
    if clip.w<=0.0 {return 0.0;}
    let ndc=clip.xyz/clip.w;
    if any(abs(ndc.xy)>=vec2<f32>(0.995)) || ndc.z<=0.0 || ndc.z>=1.0 {return 0.0;}
    let dims=vec2<i32>(textureDimensions(sun_depth));
    let texel=(ndc.xy*vec2<f32>(0.5,-0.5)+vec2<f32>(0.5))*vec2<f32>(dims);
    let sky_receiver=0.5+atan(ndc.z)/3.14159265358979323846;
    let bias=select(0.00035+0.001*(1.0-max(dot(n,toward),0.0)),0.0,current);
    var sum=0.0;
    for(var k=0;k<5;k++) {
        let off=vec2<f32>(select(select(-1.0,1.0,(k&1)!=0),0.0,k==0),select(select(-1.0,1.0,(k&2)!=0),0.0,k==0));
        let loc=clamp(vec2<i32>(floor(texel+off)),vec2<i32>(0),dims-vec2<i32>(1));
        var sky_ok=true;
        if !current || camera.csm_params.y>0.5 {
            let sky=textureLoad(sun_sky,loc,layer,0);
            sky_ok=sky>0.000001 && sky>=sky_receiver-0.0005;
        }
        let caster=textureLoad(sun_depth,loc,layer,0);
        if sky_ok && ndc.z+bias>=caster {sum+=1.0;}
    }
    return sum*0.2;
}
// Threaded BVH over actual posed model triangles. The existing shape binding
// stores nodes and leaf records; the lazy mesh shader variant selects this path.
// All 13 taps have the same direction. A zero reciprocal denotes a
// parallel slab: it either accepts the entire segment or rejects it.
fn mesh_box(p:vec3<f32>,inv_d:vec3<f32>,lo:vec3<f32>,hi:vec3<f32>,reach:f32)->bool {
    let a=lo-vec3<f32>(0.0001)-p;
    let b=hi+vec3<f32>(0.0001)-p;
    let x=a*inv_d; let y=b*inv_d;
    let entry=min(x,y);
    let parallel_exit=select(vec3<f32>(-1.0),vec3<f32>(reach),max(a,-b)<=vec3<f32>(0.0));
    let exit_t=select(max(x,y),parallel_exit,inv_d==vec3<f32>(0.0));
    return max(max(0.0,entry.x),max(entry.y,entry.z))<=min(min(reach,exit_t.x),min(exit_t.y,exit_t.z));
}
fn mesh_triangle(p:vec3<f32>,d:vec3<f32>,a:vec3<f32>,e1:vec3<f32>,e2:vec3<f32>,reach:f32)->f32 {
    let h=cross(d,e2); let det=dot(e1,h);
    if abs(det)<1e-7 {return reach;}
    let inv=1.0/det; let s=p-a; let u=dot(s,h)*inv;
    if u<0.0 || u>1.0 {return reach;}
    let q=cross(s,e1); let v=dot(d,q)*inv;
    if v<0.0 || u+v>1.0 {return reach;}
    let t=dot(e2,q)*inv;
    return select(reach,t,t>0.015 && t<reach);
}
fn mesh_trace(g:Group,p:vec3<f32>,d:vec3<f32>,inv_d:vec3<f32>,reach:f32,opaque_end:f32)->f32 {
    // DJK_MESH_QUERY_CALL
    var cursor=g.span.x; let end=cursor+g.span.y; var hit=reach;
    while cursor<end {
        let node=capsules[cursor]; let escape=u32(node.a.w); let leaf=u32(node.b.w);
        if !mesh_box(p,inv_d,node.a.xyz,node.b.xyz,hit) {cursor=escape;continue;}
        if (leaf==0u) {cursor+=1u;continue;}
        // Contiguous node headers precede the triangle origins and edges.
        let first=leaf>>2u;
        let count=(leaf&3u)+1u;
        for(var k=0u;k<count;k++) {
            let v=capsules[first+2u*k]; let w=capsules[first+1u+2u*k];
            hit=mesh_triangle(p,d,v.a.xyz,v.b.xyz,w.a.xyz,hit);
            // All closer hits give the same saturated smoothstep weight.
            if (hit<reach && hit<=opaque_end) {return hit;}
        }
        cursor=escape;
    }
    return hit;
}
fn mesh_tangent(d:vec3<f32>)->vec3<f32> {
    return normalize(cross(d,select(vec3<f32>(0,1,0),vec3<f32>(1,0,0),abs(d.y)>0.9)));
}
fn mesh_direct(g:Group,p:vec3<f32>,n:vec3<f32>,d:vec3<f32>,reach:f32,soft:vec2<f32>,fade_start:f32,model:bool)->f32 {
    // Sample a disk footprint (one center, six inner and six outer taps).
    // Width is at least the world-space softness floor, even at contact.
    // The cone footprint is estimated at the caster's projected center.
    let along=clamp(dot((g.low.xyz+g.high.xyz)*0.5-p,d),0.0,reach);
    let radius=max(soft.x,along*soft.y);
    let flat_axis=abs(d)<vec3<f32>(1e-7);
    let inv_d=select(vec3<f32>(1.0)/select(d,vec3<f32>(1.0),flat_axis),vec3<f32>(0.0),flat_axis);
    let pad=vec3<f32>(radius);
    if !mesh_box(p,inv_d,g.low.xyz-pad,g.high.xyz+pad,reach) {return 0.0;}
    let u=mesh_tangent(d); let v=cross(d,u);
    var sum=0.0;
    for(var i=0u;i<13u;i++) {
        var offset=vec3<f32>(0.0);
        if i!=0u {
            let outer=i>6u;
            let angle=f32((i-1u)%6u)*1.0471975512+select(0.0,0.5235987756,outer);
            offset=(u*cos(angle)+v*sin(angle))*radius*select(0.5,0.95,outer);
        }
        // Do not move model sample origins below the receiver tangent plane.
        if model {offset-=n*min(dot(offset,n),0.0);}
        let hit=mesh_trace(g,p+offset,d,inv_d,reach,reach*fade_start);
        sum+=1.0-smoothstep(reach*fade_start,reach,hit);
    }
    return sum/13.0;
}
fn multi_direct(g:Group,p:vec3<f32>,sample_p:vec3<f32>,n:vec3<f32>,model:bool)->f32 {
    var darkness=0.0;
    for(var k=0u;k<g.span.w;k++) {
        let light=g.lights[k];let ray=light_ray(g,light,p);
        if ray.w<=0.0 {continue;}
        let dir=ray.xyz;var reach=ray.w;var weight=light.params.x;
        if light.source.w==1.0 {weight*=1.0-smoothstep(light.params.z*0.8,light.params.z,length(light.source.xyz-p));}
        let facing=smoothstep(0.0,0.15,dot(n,dir));
        if facing<=0.0 {continue;}
        var fade_start=0.65;
        if light.source.w>=2.0 {
            let mapped=camera.sun.w>=0.5 && dot(camera.sun.xyz,dir)>0.98;
            // Receiver visibility changes the contribution, not the length
            // or the source classification of the entire projected shadow.
            if mapped {weight*=receiver_sun(p,n);}
            else if camera.screen.z>0.5 {continue;} // no matching relit visibility: never darken ambient blindly
            fade_start=(128.0*0.65)/reach;
        }
        if weight<=0.001 {continue;}
        var occ=0.0;
        if MESH_ENABLED {
            occ=facing*mesh_direct(g,sample_p,n,dir,reach,vec2<f32>(g.low.w,0.12),fade_start,model);
        } else {
            for(var i=0u;i<g.span.y && occ<0.999;i++) {
                let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                var proxy=1.0;
                if model {proxy=model_proxy_weight(p,n,a,b,r);}
                if proxy<=0.0 {continue;}
                let d=clamp(proxy*facing*direct_occ(sample_p,dir,a,b,r,reach,vec2<f32>(g.low.w,0.12),fade_start),0.0,1.0);
                occ=occ+(1.0-occ)*d;
            }
        }
        darkness+=occ*weight;
    }
    return clamp(darkness,0.0,1.0);
}
fn evaluate(q:vec2<i32>,p:vec3<f32>,receiver:Receiver,candidate:vec2<u32>)->f32 {
    if all(candidate==vec2<u32>(0u)) {return 1.0;}
    let n=receiver_normal(q,p,receiver);var visibility=1.0;
    // Normal-directed origin bias only on models; never lift the floor.
    let sample_p=p+n*select(0.0,0.5,receiver.kind==1u);
    var sun_vis=-1.0;
    for(var word=0u;word<2u;word++) {
        var bits=candidate[word];
        while bits!=0u {
            let bit=firstTrailingBit(bits);bits=bits&(bits-1u);
            let g=groups[word*32u+bit];
            let v4_direct=g.span.z!=0u;
            // In reference mode the primary direction is the original V4
            // lightgrid/relight selector, not necessarily the authored sun.
            let sun_fade_start=select(0.9,0.65,v4_direct);
            let sun_facing=smoothstep(0.0,0.15,dot(n,g.light.xyz));
            let grid_facing=smoothstep(0.0,0.15,dot(n,g.grid.xyz));
            let sun_candidate=sun_facing>0.0 && in_sun_bounds(g,p);
            let want_grid=grid_facing>0.0 && in_grid_bounds(g,p);
            var sun_w=0.0;var grid_w=0.0;
            if v4_direct {
                sun_w=g.weights.x;
            } else if sun_candidate || want_grid {
                // Preserve the existing authored-sun admission policy when
                // the cache is ready. Without it, retain both light shares.
                let mapped=camera.sun.w>=0.5;
                if mapped {
                    if sun_vis<0.0 {sun_vis=receiver_sun(p,n);}
                    sun_w=g.weights.x*sun_vis;
                    grid_w=g.weights.z*(1.0-sun_vis);
                } else {
                    sun_w=g.weights.x;
                    grid_w=g.high.w;
                }
            }
            if g.span.w>0u {sun_w=0.0;grid_w=0.0;}
            let do_sun=sun_candidate && (sun_w>0.001 || (v4_direct && sun_w>0.0));
            var direct=0.0;var grid=0.0;
            if MESH_ENABLED {
                if do_sun {direct=sun_facing*mesh_direct(g,sample_p,n,g.light.xyz,g.params.z,vec2<f32>(g.low.w,g.weights.y),sun_fade_start,receiver.kind==1u);}
            } else if do_sun {
                for(var i=0u;i<g.span.y && direct<0.999;i++) {
                    let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                    var weight=1.0;
                    if receiver.kind==1u {weight=model_proxy_weight(p,n,a,b,r);}
                    if weight<=0.0 {continue;}
                    let d=clamp(weight*sun_facing*direct_occ(sample_p,g.light.xyz,a,b,r,g.params.z,vec2<f32>(g.low.w,g.weights.y),sun_fade_start),0.0,1.0);
                    direct=direct+(1.0-direct)*d;
                }
            }
            if want_grid && grid_w>0.001 {
                if MESH_ENABLED {
                    if want_grid {grid=grid_facing*mesh_direct(g,sample_p,n,g.grid.xyz,g.grid.w,vec2<f32>(g.low.w,g.weights.w),0.65,receiver.kind==1u);}
                } else {
                    for(var i=0u;i<g.span.y && grid<0.999;i++) {
                        let c=capsules[g.span.x+i];let r=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                        var weight=1.0;
                        if receiver.kind==1u {weight=model_proxy_weight(p,n,a,b,r);}
                        if weight<=0.0 {continue;}
                        let d=clamp(weight*grid_facing*direct_occ(sample_p,g.grid.xyz,a,b,r,g.grid.w,vec2<f32>(g.low.w,g.weights.w),0.65),0.0,1.0);
                        grid=grid+(1.0-grid)*d;
                    }
                }
            }
            // Both weights partition the same receiver illumination. Blend
            // their darkness, rather than multiplying two full-color masks.
            var multi=0.0;
            if g.span.w>0u {multi=multi_direct(g,p,sample_p,n,receiver.kind==1u);}
            visibility*=1.0-clamp(direct*sun_w+grid*grid_w+multi,0.0,1.0);
            if visibility<=0.001 {return 0.0;}
        }
    }
    return clamp(visibility,0.0,1.0);
}
// V4 world-only evaluator: original per-capsule union, without model bias,
// extra sun admission or local-light splitting. The direct_occ helper has
// the same finite-spine equation as V4 at its original range and softness.
fn evaluate_v4_world(q:vec2<i32>,p:vec3<f32>,r:Receiver,candidate:vec2<u32>)->f32 {
    if all(candidate==vec2<u32>(0u)) {return 1.0;}
    let n=receiver_normal(q,p,r);var visibility=1.0;
    for(var word=0u;word<2u;word++) {
        var bits=candidate[word];
        while bits!=0u {
            let bit=firstTrailingBit(bits);bits=bits&(bits-1u);
            let g=groups[word*32u+bit];
            let facing=smoothstep(0.0,0.15,dot(n,g.light.xyz));
            var direct=0.0;
            if g.span.w==0u && g.params.x>0.0 && facing>0.0 {
                for(var i=0u;i<g.span.y && direct<0.999;i++) {
                    let c=capsules[g.span.x+i];let radius=c.a.w;let a=c.a.xyz;let b=c.b.xyz;
                    let d=clamp(facing*direct_occ(p,g.light.xyz,a,b,radius,g.params.z,vec2<f32>(g.low.w,0.12),0.65),0.0,1.0);
                    direct=direct+(1.0-direct)*d;
                }
            }
            var multi=0.0;
            if g.span.w>0u {multi=multi_direct(g,p,p,n,false);}
            visibility*=1.0-clamp(direct*g.params.x+multi,0.0,1.0);
            if visibility<=0.001 {return 0.0;}
        }
    }
    return clamp(visibility,0.0,1.0);
}
// Preserve V4's world representative even when a player is visible in the
// same 2x2 block. Pack independent (visibility, distance) pairs in RG and BA.
// Zero distance is an invalid sentinel; real visible receivers have positive depth/distance.
fn evaluate_half_v4(h:vec2<u32>,q0:vec2<i32>,mask:vec2<u32>)->f32 {
    var q=q0;var r=receiver_at(q,0u);
    var mq=q0;var mr=Receiver(0.0,0.0,vec3<f32>(0.0),1u);
    if r.coverage<1.0 {
        mr=receiver_at(q0,1u);
        for(var k=1u;k<4u;k++) {
            let next=q0+vec2<i32>(i32(k&1u),i32(k>>1u));
            let other=receiver_at(next,0u);
            if other.depth>r.depth {q=next;r=other;}
            if mr.depth<=0.0 {
                let model=receiver_at(next,1u);
                if model.depth>0.0 {mq=next;mr=model;}
            }
        }
    }
    var world_pair=vec2<f32>(1.0,0.0);var model_pair=vec2<f32>(1.0,0.0);
    if r.depth>0.0 {
        let p=world_pos(q,r.depth);
        world_pair=vec2<f32>(evaluate_v4_world(q,p,r,candidate_mask(p,mask)),clamp(length(p-camera.eye.xyz),0.0001,65504.0));
    }
    if mr.depth>0.0 {
        let p=world_pos(mq,mr.depth);
        model_pair=vec2<f32>(evaluate(mq,p,mr,candidate_mask(p,mask)),clamp(length(p-camera.eye.xyz),0.0001,65504.0));
    }
    textureStore(half_out,vec2<i32>(h),vec4<f32>(world_pair,model_pair));
    return min(world_pair.x,model_pair.x);
}
// Visibility of one half-resolution pixel; -1 outside any group's tiles.
fn evaluate_half(h:vec2<u32>)->f32 {
    if any(h>=textureDimensions(half_out)) {return -1.0;}
    let q0=vec2<i32>(h*2u);
    let mask=tile_mask(q0);
    if all(mask==vec2<u32>(0u)) {textureStore(half_out,vec2<i32>(h),select(vec4<f32>(1,0,0,0),vec4<f32>(1,0,1,0),V4_REFERENCE));return -1.0;}
    if V4_REFERENCE {return evaluate_half_v4(h,q0,mask);}
    // Both model and world receivers participate. Store the representative
    // receiver class with the half-resolution result for bilateral rejection.
    var q=q0;var r=receiver_at(q,2u);
    if r.depth<=0.0 {
        for(var k=1u;k<4u;k++) {
            let next=q0+vec2<i32>(i32(k&1u),i32(k>>1u));let other=receiver_at(next,2u);
            if other.depth>r.depth {q=next;r=other;}
        }
    }
    if r.depth<=0.0 {textureStore(half_out,vec2<i32>(h),vec4<f32>(1,0,0,0));return 1.0;}
    let p=world_pos(q,r.depth);
    let v=evaluate(q,p,r,candidate_mask(p,mask));
    let dist=clamp(length(p-camera.eye.xyz),0.0,65504.0);
    textureStore(half_out,vec2<i32>(h),vec4<f32>(v,dist,1.0,f32(r.kind)));
    return v;
}
// One workgroup is one 16x16 composite tile; append it only if shadowed.
var<workgroup> tile_shadowed:atomic<u32>;
@compute @workgroup_size(8,8,1)
fn cs_evaluate(@builtin(global_invocation_id) invocation:vec3<u32>,@builtin(workgroup_id) group:vec3<u32>,@builtin(local_invocation_index) local:u32) {
    if local==0u {atomicStore(&tile_shadowed,0u);}
    workgroupBarrier();
    let v=evaluate_half(invocation.xy+camera.tile.zw*TILE);
    if v>=0.0 && (V4_REFERENCE || v<0.999 || camera.sun.w>1.5) {atomicOr(&tile_shadowed,1u);}
    workgroupBarrier();
    if local==0u && atomicLoad(&tile_shadowed)!=0u {
        let slot=atomicAdd(&active_out[1],1u);
        let tile=group.xy+camera.tile.zw;
        atomicStore(&active_out[4u+slot],tile.x|(tile.y<<16u));
    }
}
// Two triangles per shadowed 16x16 tile from the evaluate pass list.
@vertex fn vs_tiles(@builtin(vertex_index) v:u32,@builtin(instance_index) instance:u32)->@builtin(position) vec4<f32> {
    let corner=array<vec2<f32>,6>(vec2<f32>(0,0),vec2<f32>(1,0),vec2<f32>(0,1),vec2<f32>(0,1),vec2<f32>(1,0),vec2<f32>(1,1));
    let packed=active_in[4u+instance];
    let tile=vec2<f32>(f32(packed&0xffffu),f32(packed>>16u));
    let px=min((tile+corner[v])*f32(TILE*2u),camera.screen.xy);
    return vec4<f32>(px.x/camera.screen.x*2.0-1.0,1.0-px.y/camera.screen.y*2.0,0,1);
}
// Reuse the tiled half-resolution result only for matching receiver types
// and depths. A missing tap is a local full-resolution evaluation, not white.
fn composite_receiver(q:vec2<i32>,pos:vec2<f32>,r:Receiver,mask:vec2<u32>)->f32 {
    if r.depth<=0.0 {return 1.0;}
    let p=world_pos(q,r.depth);let candidate=candidate_mask(p,mask);
    if all(candidate==vec2<u32>(0u)) {return 1.0;}
    let dist=clamp(length(p-camera.eye.xyz),0.0,65504.0);
    let half_coord=pos*0.5-vec2<f32>(0.5);
    let base=vec2<i32>(floor(half_coord));let f=fract(half_coord);
    let dims=vec2<i32>(textureDimensions(half_in));
    let tolerance=max(2.0,dist*0.02);
    var weights=0.0;var sum=0.0;
    for(var k=0u;k<4u;k++) {
        let offset=vec2<i32>(i32(k&1u),i32(k>>1u));
        let h=clamp(base+offset,vec2<i32>(0),dims-vec2<i32>(1));
        let tap=textureLoad(half_in,h,0);
        var pair=tap.xy;var valid=tap.z;
        if V4_REFERENCE {
            if r.kind==1u {pair=tap.zw;}
            valid=select(0.0,1.0,pair.y>0.0);
        } else if tap.w!=f32(r.kind) {continue;}
        let b=mix(vec2<f32>(1.0)-f,f,vec2<f32>(offset));
        let w=b.x*b.y*valid*(1.0-smoothstep(tolerance*0.25,tolerance,abs(pair.y-dist)));
        weights+=w;sum+=pair.x*w;
    }
    if weights>0.0001 {return sum/weights;}
    if V4_REFERENCE && r.kind==0u {return evaluate_v4_world(q,p,r,candidate);}
    return evaluate(q,p,r,candidate);
}
@fragment fn fs_composite(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32> {
    let q=vec2<i32>(pos.xy);let mask=tile_mask(q);
    if all(mask==vec2<u32>(0u)) {discard;}
    // V4 always considers candidate pixels, including full-res edge fallback.
    if !V4_REFERENCE {
        // Skip the receiver loads and color read-modify-write where all four
        // half-resolution results were evaluated and fully lit.
        let half_coord=pos.xy*0.5-vec2<f32>(0.5);
        let base=vec2<i32>(floor(half_coord));let dims=vec2<i32>(textureDimensions(half_in));
        var lit=true;
        for(var k=0u;k<4u;k++) {
            let tap=textureLoad(half_in,clamp(base+vec2<i32>(i32(k&1u),i32(k>>1u)),vec2<i32>(0),dims-vec2<i32>(1)),0);
            if tap.x<0.999 || tap.z<0.5 {lit=false;}
        }
        if lit {discard;}
    }
    let r=receiver_at(q,2u);
    if r.depth<=0.0 {discard;}
    var darkness=(1.0-composite_receiver(q,pos.xy,r,mask))*r.coverage;
    // On an MSAA silhouette, shade both receiver classes independently.
    // Applying to resolved color is still a coverage-weighted approximation.
    if SAMPLE_COUNT>1u && r.coverage<1.0 {
        let other=receiver_at(q,1u-r.kind);
        if other.depth>0.0 {
            darkness+=(1.0-composite_receiver(q,pos.xy,other,mask))*other.coverage;
        }
    }
    let shade=clamp(1.0-darkness,0.0,1.0);
    if !V4_REFERENCE && shade>=0.999 {discard;}
    return vec4<f32>(vec3<f32>(shade),1.0);
}
