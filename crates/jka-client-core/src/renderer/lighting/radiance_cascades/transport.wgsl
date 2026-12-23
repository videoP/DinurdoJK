// Cached diffuse transport operator. Static surface nodes are subtriangles
// of the exact BLAS triangle list. One row aggregates repeated destinations;
// no ray origins, ray sequences, or individual hit positions are persisted.
// Header meta.z = row stride, meta.w = number of sampled rays.
@group(1) @binding(11) var<storage,read> transport_meta:array<vec4<u32>>;
@group(1) @binding(12) var<storage,read> transport_solution:array<vec4<f32>>;
@group(1) @binding(13) var<storage,read_write> transport_edges:array<vec4<u32>>;
@group(1) @binding(14) var<storage,read_write> transport_work:array<vec4<f32>>;

fn transport_hit_node(hit:RayIntersection)->u32 {return transport_node_at(hit,vec2<f32>(0.0));}
// Patch solutions are constant over 64+ units. Jittering the lookup by one
// patch turns the steps between patches of a triangle into a blend that the
// receiver's own ray average resolves (stochastic linear filtering).
fn transport_lookup_node(hit:RayIntersection,seed:u32)->u32 {
    let a=bake_hash(seed^0x3c6ef372u);let b=bake_hash(a);
    return transport_node_at(hit,vec2<f32>(f32(a>>8u),f32(b>>8u))*(1.0/16777216.0)-0.5);
}
// `offset` is in patch widths along the two barycentric axes.
fn transport_node_at(hit:RayIntersection,offset:vec2<f32>)->u32 {
    if (hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0]) {return NONE;}
    let g=scene[1]+hit.geometry_index*2u;
    if (hit.primitive_index>=scene[g+1u]) {return NONE;}
    let tri=scene[g]+hit.primitive_index;
    if (tri>=transport_meta[0].x) {return NONE;}
    let info=transport_meta[1u+tri];
    let n=info.y;
    if (n==0u) {return NONE;}
    var bary=clamp(hit.barycentrics+offset/f32(n),vec2<f32>(0.0),vec2<f32>(1.0));
    bary/=max(bary.x+bary.y,1.0);
    let uv=bary*f32(n);
    let i=min(u32(uv.x),n-1u);
    let j=min(u32(uv.y),n-1u-i);
    let upper=select(0u,1u,i+j<n-1u && uv.x-f32(i)+uv.y-f32(j)>1.0);
    return info.x+i*(2u*n-i)+2u*j+upper;
}
fn transport_position(node:u32)->vec3<f32> {return bitcast<vec3<f32>>(transport_meta[1u+transport_meta[0].x+node*2u].xyz);}
// Point k of a low-discrepancy set covering the whole patch, not its centre:
// light and shadow edges cross patches, and part of a patch may lie inside a
// wall. Returns position and the barycentrics of its triangle.
struct TransportPoint { position:vec3<f32>, bary:vec2<f32> };
fn transport_point(node:u32,k:u32)->TransportPoint {
    let position=transport_position(node);
    let tri=transport_meta[1u+transport_meta[0].x+node*2u].w;
    let n=f32(transport_meta[1u+tri].y);
    let t=scene[2u]+tri*4u;
    let a=v3(scene[t]*15u);let e=v3(scene[t+1u]*15u)-a;let f=v3(scene[t+2u]*15u)-a;let d=position-a;
    let ee=dot(e,e);let ff=dot(f,f);let ef=dot(e,f);let det=ee*ff-ef*ef;
    if(!(det>1e-10)){return TransportPoint(position,vec2<f32>(-1.0));}
    let centre=vec2<f32>(dot(d,e)*ff-dot(d,f)*ef,dot(d,f)*ee-dot(d,e)*ef)/det;
    let seed=vec2<f32>(f32(bake_hash(node*2u+1u)),f32(bake_hash(node*2u+2u)))*(1.0/4294967296.0);
    var u=fract(seed+f32(k+1u)*vec2<f32>(0.7548776662466927,0.5698402909980532));
    if(u.x+u.y>1.0){u=1.0-u;}
    // The centroid sits 1/3 into an upright subtriangle, 2/3 into a flipped one.
    let flipped=fract(centre.x*n)>0.5;
    let bary=centre+select(u-1.0/3.0,1.0/3.0-u,flipped)/n;
    return TransportPoint(a+e*bary.x+f*bary.y,bary);
}
fn transport_normal(node:u32)->vec3<f32> {return bitcast<vec3<f32>>(transport_meta[2u+transport_meta[0].x+node*2u].xyz);}
struct TransportMaterial { albedo:vec3<f32>, emission:vec3<f32> };
fn transport_albedo_emission(hit:RayIntersection,dir:vec3<f32>)->TransportMaterial {
    let zero=TransportMaterial(vec3<f32>(0.0),vec3<f32>(0.0));
    let g=scene[1]+hit.geometry_index*2u;
    let t=scene[2]+(scene[g]+hit.primitive_index)*4u;
    let material=scene[t+3u];
    if (material==NONE || material>=scene[6]) {return zero;}
    let a=scene[t]*15u;let b=scene[t+1u]*15u;let c=scene[t+2u]*15u;
    let bary=vec3<f32>(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let normal=v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    if (dot(normal,-dir)<=0.0) {return zero;}
    let uv=v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    let m=scene[3]+material*8u;
    var albedo=vec3<f32>(1.0);
    if (scene[m]!=NONE) {albedo=sample_material(scene[m],uv);}
    albedo=clamp(albedo*vec3<f32>(bitcast<f32>(scene[m+2u]),bitcast<f32>(scene[m+3u]),bitcast<f32>(scene[m+4u])),vec3<f32>(0.0),vec3<f32>(1.0));
    var emission=vec3<f32>(bitcast<f32>(scene[m+5u]),bitcast<f32>(scene[m+6u]),bitcast<f32>(scene[m+7u]));
    if (scene[m+1u]!=NONE) {emission+=sample_material(scene[m+1u],uv);}
    return TransportMaterial(albedo,emission);
}
fn transport_sky_bin(d:vec3<f32>)->u32 {
    let x=min(u32(clamp((atan2(d.z,d.x)+PI)/(2.0*PI),0.0,0.999999)*8.0),7u);
    let y=min(u32(clamp(d.y*0.5+0.5,0.0,0.999999)*4.0),3u);
    return y*8u+x;
}
fn transport_sky_direction(bin:u32)->vec3<f32> {
    let phi=(f32(bin%8u)+0.5)*(2.0*PI/8.0)-PI;
    let y=(f32(bin/8u)+0.5)*0.5-1.0;
    let r=sqrt(max(0.0,1.0-y*y));
    return vec3<f32>(r*cos(phi),y,r*sin(phi));
}
@compute @workgroup_size(64)
fn transport_build(@builtin(global_invocation_id) id:vec3<u32>) {
    if (id.x>=bake.counts.z) {return;}
    let node=bake.counts.y+id.x;
    let row=node*transport_meta[0].z;
    for (var j=0u;j<transport_meta[0].z;j++) {transport_edges[row+j]=vec4<u32>(0u);}
    let n=transport_normal(node);
    let axis=select(vec3<f32>(0,0,1),vec3<f32>(1,0,0),abs(n.z)>0.9);
    let tangent=normalize(cross(axis,n));let bitangent=cross(n,tangent);
    trace_cull_mask=0x01u;
    var count=0u;
    // Rays that start inside or behind other geometry see its back faces.
    // They carry no light for the visible part of the patch: normalize by the
    // others (stored in the row header, bits 16+).
    var usable=0u;
    var emission=vec3<f32>(0.0);
    let rotation=f32(bake_hash(node))* (1.0/4294967296.0);
    for (var r=0u;r<transport_meta[0].w;r++) {
        let u=(f32(r)+0.5)/f32(transport_meta[0].w);
        let phi=2.0*PI*fract(rotation+f32(r)*0.61803398875);
        let dir=sqrt(u)*(cos(phi)*tangent+sin(phi)*bitangent)+sqrt(1.0-u)*n;
        let hit=closest(transport_point(node,r).position+n*bake.settings.x,dir,0.0,bake.settings.y);
        if (hit.kind!=0u && bake_hit_backface(hit,dir)) {continue;}
        usable+=1u;
        if (hit.kind==0u) {
            let bin=transport_sky_bin(dir);
            let at=row+1u+bin/4u;
            var bins=transport_edges[at];bins[bin%4u]+=1u;transport_edges[at]=bins;
            continue;
        }
        let dest_node=transport_hit_node(hit);
        if (dest_node==NONE) {continue;}
        let material=transport_albedo_emission(hit,dir);
        emission+=material.emission/f32(transport_meta[0].w);
        let w=material.albedo/f32(transport_meta[0].w);
        if (all(w<=vec3<f32>(0.0))) {continue;}
        var slot=count;
        for (var j=0u;j<count;j++) {if (transport_edges[row+9u+j].x==dest_node) {slot=j;break;}}
        let at=row+9u+slot;
        var weight=w;
        if (slot==count) {count+=1u;}else {weight+=bitcast<vec3<f32>>(transport_edges[at].yzw);}
        transport_edges[at]=vec4<u32>(dest_node,bitcast<vec3<u32>>(weight));
    }
    // Fewer than a quarter usable: a buried patch, solved by no row.
    if (usable*4u<transport_meta[0].w) {
        for (var j=0u;j<transport_meta[0].z;j++) {transport_edges[row+j]=vec4<u32>(0u);}
        return;
    }
    let scale=f32(transport_meta[0].w)/f32(usable);
    for (var j=0u;j<count;j++) {
        let link=transport_edges[row+9u+j];
        transport_edges[row+9u+j]=vec4<u32>(link.x,bitcast<vec3<u32>>(bitcast<vec3<f32>>(link.yzw)*scale));
    }
    transport_edges[row]=vec4<u32>(bitcast<vec3<u32>>(emission*scale),count|(usable<<16u));
}
// transport_inject (direct light + sky injection) is in transport_direct_cache.wgsl.
@compute @workgroup_size(64)
fn transport_propagate(@builtin(global_invocation_id) id:vec3<u32>) {
    if (id.x>=bake.counts.z) {return;}
    let node=bake.counts.y+id.x;let nodes=bake.counts.x;
    let row=node*transport_meta[0].z;
    let header=transport_edges[row];
    let src=2u+(bake.counts.w&1u);let dst=5u-src;
    var value=transport_work[nodes+node].rgb;
    if (bake.borders.x!=0u) {value+=bitcast<vec3<f32>>(header.xyz);}
    for (var j=0u;j<(header.w&0xffffu);j++) {
        let link=transport_edges[row+9u+j];
        value+=bitcast<vec3<f32>>(link.yzw)*transport_work[src*nodes+link.x].rgb;
    }
    transport_work[dst*nodes+node]=vec4<f32>(max(value,vec3<f32>(0.0)),0.0);
}
