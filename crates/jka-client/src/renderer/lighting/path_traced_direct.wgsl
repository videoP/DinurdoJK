// Bake-only direct path estimator (next-event estimation, zero indirect bounces).
// One invocation integrates a receiver/fixture pair. The CPU receives only
// integrated flux, a special-material fallback flag, and diagnostic ray count.
enable wgpu_ray_query;
const HAS_SPECIAL: bool = true;
struct Receiver { position: vec4<f32>, normal: vec4<f32> }
struct Piece { position_radius: vec4<f32>, power_spread: vec4<f32> }
struct Params {
    center_radius: vec4<f32>,
    ex_half: vec4<f32>,
    ey_half: vec4<f32>,
    emitter_side: vec4<f32>,
    intensity_cutoff_grid: vec4<f32>,
    counts: vec4<f32>,
}
@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage, read> receivers: array<Receiver>;
@group(0) @binding(2) var<storage, read> sources: array<Params>;
@group(0) @binding(3) var<storage, read> pieces: array<Piece>;
@group(0) @binding(4) var<storage, read_write> result: array<vec4<f32>>;

fn safe_normal(v: vec3<f32>) -> vec3<f32> {
    return v * inverseSqrt(max(dot(v,v), 1e-20));
}
fn hash32(v: u32) -> u32 {
    var x = v;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}
fn jitter(i: u32, salt: u32) -> f32 {
    return (f32(hash32(i ^ salt) >> 8u) + 0.5) / 16777216.0;
}
fn trace_hit(origin: vec3<f32>, direction: vec3<f32>, mask: u32, flags: u32, start: f32, limit: f32) -> RayIntersection {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(flags, mask, start, limit, origin, direction));
    loop {
        if (!rayQueryProceed(&q)) { break; }
        if (rayQueryGetCandidateIntersection(&q).kind == 1u) { rayQueryConfirmIntersection(&q); }
    }
    return rayQueryGetCommittedIntersection(&q);
}
// -1 = delegate to CPU (cutout/translucency/reversed-patch semantics).
fn visible(origin: vec3<f32>, light_point: vec3<f32>) -> f32 {
    let delta = light_point - origin;
    let distance = length(delta);
    let limit = distance - 0.1;
    if (limit <= 0.001) { return 1.0; }
    let direction = delta / distance;
    let coplanar_tolerance = 0.001;
    // Use any-hit for ordinary geometry when no material fallback is possible.
    let hit = trace_hit(origin, direction, select(1u, 3u, HAS_SPECIAL),
        select(0x204u, 0x200u, HAS_SPECIAL), 0.001, limit);
    if (hit.kind == 0u) { return 1.0; }
    if (HAS_SPECIAL) {
        if (hit.instance_custom_data == 2u) { return -1.0; }
        // A special hit in front would already have won. Check only the
        // coplanar tolerance around the opaque hit before accepting it.
        let near_hit = trace_hit(origin, direction, 2u, 0x204u,
            max(0.001, hit.t - coplanar_tolerance), min(limit, hit.t + coplanar_tolerance));
        if (near_hit.kind != 0u) { return -1.0; }
    }
    return 0.0;
}
// Port of lightmap_local.rs::quad_form_factor. Preserve the existing analytic
// whole-rectangle unoccluded normalization, including horizon clipping.
fn form_factor(center: vec3<f32>, ex: vec3<f32>, ey: vec3<f32>, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let d = center - p;
    let corners = array<vec3<f32>,4>(d-ex-ey,d+ex-ey,d+ex+ey,d-ex+ey);
    var clipped: array<vec3<f32>,8>;
    var count = 0u;
    for (var i=0u; i<4u; i++) {
        let a=corners[i]; let b=corners[(i+1u)%4u];
        let da=dot(a,n); let db=dot(b,n);
        if (da>0.0) { clipped[count]=a; count++; }
        if ((da>0.0)!=(db>0.0)) { clipped[count]=a+(b-a)*(da/(da-db)); count++; }
    }
    if (count<3u) { return 0.0; }
    var sum=vec3<f32>(0.0);
    for (var i=0u; i<count; i++) {
        let a=safe_normal(clipped[i]); let b=safe_normal(clipped[(i+1u)%count]);
        let x=clamp(dot(a,b),-1.0,1.0); let y=abs(x);
        let v=(0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
        let k=select(0.5*inverseSqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);
        sum+=cross(a,b)*k;
    }
    return abs(dot(sum,n));
}
fn cutoff_weight(params: Params, incident: f32) -> f32 {
    let max_rgb=params.intensity_cutoff_grid.y;
    if (max_rgb < 0.0) { return 1.0; }
    // Promoted-only threshold, in the existing lightmap irradiance units.
    return clamp(incident * max_rgb * 1024.0 - 1.0, 0.0, 1.0);
}
fn rectangle(params: Params, p: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let center=params.center_radius.xyz;
    let radius=params.center_radius.w;
    let ex=params.ex_half.xyz; let ey=params.ey_half.xyz;
    let ln=params.emitter_side.xyz;
    let side=dot(p-center,ln);
    if (params.emitter_side.w==0.0 && side<=0.0) { return vec4<f32>(0.0); }
    let distance=length(center+ln*8.0-p);
    if (radius<=0.0 || distance>=radius) { return vec4<f32>(0.0); }
    let r=distance/radius; let r2=r*r; let r4=r2*r2;
    let scale=3.0*params.intensity_cutoff_grid.x/(4.0*max(params.ex_half.w,1.0)*max(params.ey_half.w,1.0))*max(0.0,1.0-r4*r4);
    let incident=form_factor(center,ex,ey,p,n)*scale;
    let fade=cutoff_weight(params, incident);
    if (incident<=1e-8 || fade<=0.0) { return vec4<f32>(0.0); }
    let nx=u32(params.intensity_cutoff_grid.z); let ny=u32(params.intensity_cutoff_grid.w);
    let origin=p+n*0.5;
    let offset=ln*select(-0.1,0.1,side>=0.0);
    // Stratified uniform area samples with projected solid-angle weights. Use
    // a coherent deterministic pattern per fixture: less spatial noise than
    // independently scrambling every luxel. Normalize visibility against the
    // analytic full irradiance to retain brightness in unoccluded regions.
    var total=0.0; var lit=0.0; var rays=0.0;
    var positive=0u;
    var weights: array<f32,32>;
    var visibility: array<f32,32>;
    let seed=u32(params.counts.w);
    for (var y=0u; y<ny; y++) {
        for (var x=0u; x<nx; x++) {
            let i=y*nx+x;
            let u=2.0*(f32(x)+jitter(i,seed^0x53a9e219u))/f32(nx)-1.0;
            let v=2.0*(f32(y)+jitter(i,seed^0x6d2b79f5u))/f32(ny)-1.0;
            let light_point=center+ex*u+ey*v;
            let d=light_point-p; let d2=max(dot(d,d),1e-6); let direction=d*inverseSqrt(d2);
            let w=max(dot(n,direction),0.0)*abs(dot(ln,direction))/d2;
            if (w<=0.0) { continue; }
            let vis=visible(origin,light_point+offset); rays+=1.0;
            if (vis<0.0) { return vec4<f32>(incident*fade,0.0,1.0,rays); }
            weights[i]=w; visibility[i]=vis; positive+=1u;
            total+=w; lit+=w*vis;
        }
    }
    // Keep the original coherent pilot. Only refine strata neighboring a
    // visibility transition (or the receiver horizon). The second point is
    // antithetic within the same stratum, not a new random pattern per luxel.
    // Equal area quadrature: replace the old sample with the mean of both.
    if (params.counts.z>1.5 && total>0.0 && ((lit>0.0 && lit<total) || positive<nx*ny)) {
        for (var y=0u; y<ny; y++) {
            for (var x=0u; x<nx; x++) {
                let i=y*nx+x;
                let w=weights[i]; let vis=visibility[i];
                var mixed=false;
                for (var yy=max(i32(y)-1,0); yy<=min(i32(y)+1,i32(ny)-1); yy++) {
                    for (var xx=max(i32(x)-1,0); xx<=min(i32(x)+1,i32(nx)-1); xx++) {
                        let j=u32(yy)*nx+u32(xx);
                        if (weights[j]>0.0 && (w<=0.0 || abs(visibility[j]-vis)>0.0625)) { mixed=true; }
                        if (w>0.0 && weights[j]<=0.0) { mixed=true; }
                    }
                }
                if (!mixed) { continue; }
                let u=2.0*(f32(x)+1.0-jitter(i,seed^0x53a9e219u))/f32(nx)-1.0;
                let v=2.0*(f32(y)+1.0-jitter(i,seed^0x6d2b79f5u))/f32(ny)-1.0;
                let point=center+ex*u+ey*v;
                let d=point-p; let d2=max(dot(d,d),1e-6); let direction=d*inverseSqrt(d2);
                let w2=max(dot(n,direction),0.0)*abs(dot(ln,direction))/d2;
                var vis2=0.0;
                if (w2>0.0) {
                    vis2=visible(origin,point+offset); rays+=1.0;
                    if (vis2<0.0) { return vec4<f32>(incident*fade,0.0,1.0,rays); }
                }
                total+=0.5*(w2-w); lit+=0.5*(w2*vis2-w*vis);
            }
        }
    }
    // Thin horizon intersections can be missed by finite random samples.
    if (total<=0.0) { return vec4<f32>(incident*fade,0.0,1.0,rays); }
    return vec4<f32>(incident*fade,incident*fade*clamp(lit/total,0.0,1.0),0.0,rays);
}
fn piece_weight(params: Params, piece: Piece, p: vec3<f32>, n: vec3<f32>) -> f32 {
    let d=piece.position_radius.xyz-p;
    let distance=length(d); let radius=piece.position_radius.w;
    if (distance<=0.0001 || distance>=radius) { return 0.0; }
    let direction=d/distance;
    var emission=1.0;
    let ln=params.emitter_side.xyz;
    if (dot(ln,ln)>0.5) {
        let c=dot(ln,-direction);
        emission=select(max(c,0.0),abs(c),params.emitter_side.w!=0.0);
    }
    let base=piece.power_spread.x * max(dot(n,direction),0.0)*emission;
    if (piece.power_spread.z!=0.0) {
        let spread=piece.power_spread.y;
        return base/max(256.0,distance*distance+spread*spread);
    }
    let f=max(0.0,1.0-distance/radius);
    return base*f*f*0.35;
}
fn discrete(params: Params, p: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let count=u32(params.counts.y);
    var incident=0.0;
    for (var i=0u; i<count; i++) { incident+=piece_weight(params, pieces[u32(params.ex_half.w)+i],p,n); }
    let fade=cutoff_weight(params, incident);
    if (incident<=1e-8 || fade<=0.0) { return vec4<f32>(0.0); }
    var lit=0.0; var rays=0.0;
    for (var i=0u; i<count; i++) {
        let w=piece_weight(params, pieces[u32(params.ex_half.w)+i],p,n);
        if (w<=0.0) {continue;}
        let vis=visible(p+n*0.5,pieces[u32(params.ex_half.w)+i].position_radius.xyz); rays+=1.0;
        if (vis<0.0) {return vec4<f32>(incident*fade,0.0,1.0,rays);}
        lit+=w*vis;
    }
    return vec4<f32>(incident*fade,lit*fade,0.0,rays);
}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;
    if (i>=u32(sources[0].counts.x)) {return;}
    let r=receivers[i];
    let params=sources[u32(r.position.w)];
    let n=safe_normal(r.normal.xyz);
    if (dot(n,n)<0.5) {result[i]=vec4<f32>(0.0);return;}
    if (params.counts.z!=0.0) {result[i]=rectangle(params,r.position.xyz,n);}
    else {result[i]=discrete(params,r.position.xyz,n);}
}
