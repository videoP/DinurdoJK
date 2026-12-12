// DinurdoJK extension to the DX12 interval tracer. Exact analytic capsule
// intersection for primary rays; uniform surface-area quadrature for one bounce.
// These luminous proxies are not inserted into the shared shadow TLAS.
struct Emitter { start_radius: vec4<f32>, end_pad: vec4<f32>, radiance: vec4<f32>, quad: vec4<f32> };
@group(0) @binding(13) var<storage,read> emitters: array<Emitter>;
const LOCAL_DIRECT: u32 = 16u;
const LOCAL_BOUNCE: u32 = 32u;

// Test both roots, so a ray starting inside a proxy or an interval starting
// within the capsule can still find the exit. Only accept the outward-facing
// surface later, according to the same policy as opaque BSP radiance.
fn sphere_cap_hit(o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, r: f32,
    axis: vec3<f32>, sign_axis: f32, lo: f32, hi: f32) -> f32 {
    let q = o-c;
    let b = dot(q,d);
    let h = b*b-dot(q,q)+r*r;
    if (h<0.0) { return hi; }
    let s = sqrt(h);
    var best = hi;
    for (var j=0u; j<2u; j++) {
        let t = -b+select(-s,s,j==1u);
        if (t>=lo && t<best && sign_axis*dot(q+d*t,axis)>=0.0) { best=t; }
    }
    return best;
}
fn capsule_hit(e: Emitter, o: vec3<f32>, d: vec3<f32>, lo: f32, hi: f32) -> f32 {
    let a=e.start_radius.xyz; let b=e.end_pad.xyz; let r=e.start_radius.w;
    let delta=b-a; let len=length(delta);
    if (len<1e-5) { return sphere_cap_hit(o,d,a,r,vec3<f32>(0),0.0,lo,hi); }
    let axis=delta/len;
    let q=o-a; let qz=dot(q,axis); let dz=dot(d,axis);
    let dp=d-axis*dz; let qp=q-axis*qz;
    let aa=dot(dp,dp); let bb=dot(dp,qp); let cc=dot(qp,qp)-r*r;
    var best=hi;
    let h=bb*bb-aa*cc;
    if (aa>1e-10 && h>=0.0) {
        let s=sqrt(h);
        for (var j=0u; j<2u; j++) {
            let t=(-bb+select(-s,s,j==1u))/aa;
            let z=qz+t*dz;
            if (t>=lo && t<best && z>=0.0 && z<=len) { best=t; }
        }
    }
    best=sphere_cap_hit(o,d,a,r,axis,-1.0,lo,best);
    return sphere_cap_hit(o,d,b,r,axis,1.0,lo,best);
}
fn emitter_normal(e: Emitter, p: vec3<f32>) -> vec3<f32> {
    let axis=e.end_pad.xyz-e.start_radius.xyz;
    let u=clamp(dot(p-e.start_radius.xyz,axis)/max(dot(axis,axis),1e-12),0.0,1.0);
    return normalize(p-e.start_radius.xyz-axis*u);
}
struct EmitterHit { distance: f32, index: u32 };
fn closest_emitter(o: vec3<f32>, d: vec3<f32>, lo: f32, hi: f32) -> EmitterHit {
    var best=EmitterHit(hi,NONE);
    for (var i=0u; i<camera.emitter_counts.x; i++) {
        let t=capsule_hit(emitters[i],o,d,lo,best.distance);
        if (t<best.distance) { best=EmitterHit(t,i); }
    }
    return best;
}
struct AreaSample { position: vec3<f32>, normal: vec3<f32>, area: f32 };
// Uniform surface-area mapping for the full cylinder and two hemispheres.
// The sphere case (zero cylinder length) is included without a special PDF.
fn sample_capsule(e: Emitter, u: f32, v: f32) -> AreaSample {
    let a=e.start_radius.xyz; let b=e.end_pad.xyz; let r=e.start_radius.w;
    let len=length(b-a);
    var axis=vec3<f32>(0,0,1);
    if (len>1e-5) { axis=(b-a)/len; }
    let ref_axis=select(vec3<f32>(0,0,1),vec3<f32>(1,0,0),abs(axis.z)>0.99);
    let tx=normalize(cross(ref_axis,axis)); let ty=cross(axis,tx);
    let phi=2.0*PI*v; let radial=cos(phi)*tx+sin(phi)*ty;
    let span=len+2.0*r; let q=u*span;
    let area=2.0*PI*r*span;
    if (q<len) { return AreaSample(a+axis*q+radial*r,radial,area); }
    let z=clamp((q-len)/r-1.0,-1.0,1.0);
    let n=radial*sqrt(max(1.0-z*z,0.0))+axis*z;
    let center=select(a,b,z>=0.0);
    return AreaSample(center+n*r,n,area);
}
fn local_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let origin=position+n*camera.settings.x;
    let count=camera.emitter_counts.y;
    var sum=vec3<f32>(0);
    for (var i=0u; i<camera.emitter_counts.x; i++) {
        let e=emitters[i];
        for (var j=0u; j<count; j++) {
            let u=(f32(j)+0.5)/f32(count);
            // Base-2 radical inverse (Hammersley sequence), stable between frames.
            let v=min(f32(reverseBits(j))*2.3283064365386963e-10,0.99999994);
            let s=sample_capsule(e,u,v);
            let delta=s.position-origin; let d2=dot(delta,delta);
            if (d2<=1e-8) { continue; }
            let dist=sqrt(d2); let d=delta/dist;
            let cr=max(dot(n,d),0.0); let ce=max(dot(s.normal,-d),0.0);
            if (cr<=0.0 || ce<=0.0) { continue; }
            // Convex emitter: a front-facing sample is visible to itself.
            // Opaque BSP/models and other luminous proxies can occlude it.
            let end=dist-max(1e-4,dist*1e-5);
            if (end<=0.0 || closest(origin,d,0.0,end).kind!=0u) { continue; }
            if (closest_emitter(origin,d,0.0,end).index!=NONE) { continue; }
            sum+=e.radiance.rgb*(cr*ce*s.area/(d2*f32(count)));
        }
    }
    return sum;
}

// Fixed map rectangles: same diffuse LTC polygon integral as the realtime
// light_interface.wgsl. One of 16 equal-area subrectangles is selected per
// path hit; multiplying its integral by 16 estimates the full fixture sum.
var<private> map_lamp_seed: u32;
var<private> map_lamp_weighted: bool;
fn map_lamp_hash(v: u32) -> u32 {
    var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
fn map_quad_edge(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let aa = a * inverseSqrt(max(dot(a,a),1e-20));
    let bb = b * inverseSqrt(max(dot(b,b),1e-20));
    let x = clamp(dot(aa,bb),-1.0,1.0); let y = abs(x);
    let v = (0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
    let k = select(0.5*inverseSqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);
    return cross(aa,bb)*k;
}
fn map_quad_factor(d: vec3<f32>, ex: vec3<f32>, ey: vec3<f32>, n: vec3<f32>) -> f32 {
    let corners = array<vec3<f32>,4>(d-ex-ey,d+ex-ey,d+ex+ey,d-ex+ey);
    var clipped: array<vec3<f32>,8>;
    var count = 0u;
    for (var j=0u; j<4u; j++) {
        let a=corners[j]; let b=corners[(j+1u)%4u];
        let da=dot(a,n); let db=dot(b,n);
        if (da>0.0) { clipped[count]=a; count+=1u; }
        if ((da>0.0)!=(db>0.0)) { clipped[count]=a+(b-a)*(da/(da-db)); count+=1u; }
    }
    if (count<3u) { return 0.0; }
    var sum=vec3<f32>(0.0);
    for (var j=0u; j<count; j++) { sum+=map_quad_edge(clipped[j],clipped[(j+1u)%count]); }
    return abs(dot(sum,n));
}
fn map_quad_irradiance(e: Emitter, position: vec3<f32>, n: vec3<f32>, origin: vec3<f32>, dist: f32, sample_index: u32) -> vec3<f32> {
    let ln=normalize(e.end_pad.xyz);
    let center=e.start_radius.xyz-ln*8.0;
    let side=dot(position-center,ln);
    if (e.end_pad.w<1.5 && side<=0.0) { return vec3<f32>(0.0); }
    let ex=e.quad.xyz; let hx=length(ex); let hy=e.quad.w;
    let ey=cross(ln,ex/hx)*hy;
    var nx=4u; var ny=4u;
    if (hx>=8.0*hy) { nx=16u; ny=1u; }
    else if (hx>=2.0*hy) { nx=8u; ny=2u; }
    else if (hy>=8.0*hx) { nx=1u; ny=16u; }
    else if (hy>=2.0*hx) { nx=2u; ny=8u; }
    let sx=ex/f32(nx); let sy=ey/f32(ny);
    let c=center+sx*(2.0*f32(sample_index%nx)+1.0-f32(nx))
        +sy*(2.0*f32(sample_index/nx)+1.0-f32(ny));
    let factor=map_quad_factor(c-position,sx,sy,n)*16.0;
    if (factor<=0.0) { return vec3<f32>(0.0); }
    let delta=c+ln*select(-0.1,0.1,side>=0.0)-origin;
    let len=length(delta);
    if (len>0.1 && closest(origin,delta/len,0.0,len-0.1).kind!=0u) { return vec3<f32>(0.0); }
    let x=dist/e.start_radius.w; let x2=x*x; let x4=x2*x2;
    return e.radiance.rgb*(factor*clamp(1.0-x4*x4,0.0,1.0));
}

// RNM-only fixed map fixtures: finite rectangles or legacy analytic lamps.
// Irradiance (not outgoing radiance).
fn map_lamp_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    let origin = position + n * camera.settings.x;
    // Traverse immutable sphere-AABB BVH; fallback to a linear scan if the
    // buffer cannot hold the tree. Reservoir selection is unbiased: all
    // overlapping lamps have equal inclusion probability, no truncation bias.
    var chosen: array<u32,4>;
    var weighted: array<u32,4>;
    var weights: array<f32,4>;
    var total_weight = 0.0;
    var count = 0u;
    let tree_end = camera.emitter_counts.w;
    var cursor = select(0u,camera.emitter_counts.x,tree_end!=0u);
    let end = select(camera.emitter_counts.x,tree_end,tree_end!=0u);
    for (; cursor<end;) {
        var i = cursor;
        if (tree_end!=0u) {
            let node=emitters[cursor];
            let skip=bitcast<u32>(node.end_pad.w);
            if (any(position<node.start_radius.xyz) || any(position>node.end_pad.xyz)) {cursor=skip;continue;}
            i=bitcast<u32>(node.start_radius.w);
            cursor+=1u;
            if (i==NONE) {continue;}
        } else {cursor+=1u;}
        let e=emitters[i];
        let delta=e.start_radius.xyz-position;
        if (dot(delta,delta)>=e.start_radius.w*e.start_radius.w) {continue;}
        count+=1u;
        let random=map_lamp_hash(map_lamp_seed ^ (count*0x85ebca6bu));
        let slot=select(random%count,count-1u,count<=4u);
        if (slot<4u) {chosen[slot]=i;}
        if (map_lamp_weighted) {
            // Positive proxy for unoccluded contribution. Keep support for all
            // candidates (even if a center-based estimate is zero).
            let dist = length(delta);
            let atten = max(1.0-dist/e.start_radius.w,0.0);
            var factor = atten*atten;
            if (e.radiance.w >= 0.0) { factor = 1.0/max(256.0,dist*dist+e.radiance.w*e.radiance.w); }
            if (e.quad.w > 0.0) { factor = min(1.0,4.0*length(e.quad.xyz)*e.quad.w/max(1.0,dist*dist)); }
            let weight = max(1e-8,max(max(e.radiance.r,e.radiance.g),e.radiance.b)*max(factor,1e-5));
            total_weight += weight;
            for (var j=0u;j<4u;j++) {
                let rnd = f32(map_lamp_hash(map_lamp_seed ^ (count*0x85ebca6bu) ^ ((j+1u)*0xc2b2ae35u)) >> 8u)*(1.0/16777216.0);
                if (count==1u || rnd < weight/total_weight) {weighted[j]=i;weights[j]=weight;}
            }
        }
    }
    for (var j=0u;j<min(count,4u);j++) {
        var i=chosen[j];
        var multiplier=1.0;
        if (map_lamp_weighted && count>4u) { i=weighted[j]; multiplier=total_weight/(4.0*weights[j]); }
        let e=emitters[i];
        let delta=e.start_radius.xyz-position;
        let dist=length(delta);
        if (e.quad.w>0.0) {
            let slot_seed=select(0u,(j+1u)*0xc2b2ae35u,map_lamp_weighted && count>4u);
            let cell=map_lamp_hash(map_lamp_seed ^ (i*0x9e3779b9u) ^ slot_seed) & 15u;
            sum+=multiplier*map_quad_irradiance(e,position,n,origin,dist,cell);
            continue;
        }
        if (dist <= 0.0001) { continue; }
        let dir = delta / dist;
        let cosine = max(dot(n, dir), 0.0);
        var facing = 1.0;
        if (e.end_pad.w > 0.5) {
            let c = dot(e.end_pad.xyz, -dir);
            facing = max(c, 0.0);
            if (e.end_pad.w > 1.5) { facing = abs(c); }
        }
        if (cosine * facing <= 0.0) { continue; }
        let shadow_delta = e.start_radius.xyz - origin;
        let shadow_dist = length(shadow_delta);
        if (shadow_dist > 0.1 && closest(origin,shadow_delta/shadow_dist,0.0,shadow_dist-0.1).kind != 0u) { continue; }
        let atten = 1.0 - dist / e.start_radius.w;
        // Match lightmap_local::irradiance (including authored q3map2 area
        // source spread). CPU supplies PI * direct engine light multiplier.
        var falloff = atten * atten;
        if (e.radiance.w >= 0.0) {
            falloff = 1.0 / max(256.0, dist*dist + e.radiance.w*e.radiance.w);
        }
        sum += multiplier * e.radiance.rgb * (falloff * cosine * facing);
    }
    if (map_lamp_weighted && count>4u) { return sum; }
    return sum * (f32(count)/f32(max(1u,min(count,4u))));
}
