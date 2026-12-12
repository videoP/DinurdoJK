// Cached diffuse transport operator. Static surface nodes are subtriangles
// of the exact BLAS triangle list. One row aggregates repeated destinations;
// no ray origins, ray sequences, or individual hit positions are persisted.
// Header meta.z = row stride, meta.w = number of sampled rays.
@group(1) @binding(11) var<storage,read> transport_meta:array<vec4<u32>>;
@group(1) @binding(12) var<storage,read> transport_solution:array<vec4<f32>>;
@group(1) @binding(13) var<storage,read_write> transport_edges:array<vec4<u32>>;
@group(1) @binding(14) var<storage,read_write> transport_work:array<vec4<f32>>;

fn transport_hit_node(hit:RayIntersection)->u32 {
    if (hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0]) {return NONE;}
    let g=scene[1]+hit.geometry_index*2u;
    if (hit.primitive_index>=scene[g+1u]) {return NONE;}
    let tri=scene[g]+hit.primitive_index;
    if (tri>=transport_meta[0].x) {return NONE;}
    let info=transport_meta[1u+tri];
    let n=info.y;
    if (n==0u) {return NONE;}
    let uv=clamp(hit.barycentrics,vec2<f32>(0.0),vec2<f32>(1.0))*f32(n);
    let i=min(u32(uv.x),n-1u);
    let j=min(u32(uv.y),n-1u-i);
    let upper=select(0u,1u,i+j<n-1u && uv.x-f32(i)+uv.y-f32(j)>1.0);
    return info.x+i*(2u*n-i)+2u*j+upper;
}
fn transport_position(node:u32)->vec3<f32> {return bitcast<vec3<f32>>(transport_meta[1u+transport_meta[0].x+node*2u].xyz);}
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
    let origin=transport_position(node)+n*bake.settings.x;
    let axis=select(vec3<f32>(0,0,1),vec3<f32>(1,0,0),abs(n.z)>0.9);
    let tangent=normalize(cross(axis,n));let bitangent=cross(n,tangent);
    trace_cull_mask=0x01u;
    var count=0u;
    var emission=vec3<f32>(0.0);
    let rotation=f32(bake_hash(node))* (1.0/4294967296.0);
    for (var r=0u;r<transport_meta[0].w;r++) {
        let u=(f32(r)+0.5)/f32(transport_meta[0].w);
        let phi=2.0*PI*fract(rotation+f32(r)*0.61803398875);
        let dir=sqrt(u)*(cos(phi)*tangent+sin(phi)*bitangent)+sqrt(1.0-u)*n;
        let hit=closest(origin,dir,0.0,bake.settings.y);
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
    transport_edges[row]=vec4<u32>(bitcast<vec3<u32>>(emission),count);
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
    for (var j=0u;j<header.w;j++) {
        let link=transport_edges[row+9u+j];
        value+=bitcast<vec3<f32>>(link.yzw)*transport_work[src*nodes+link.x].rgb;
    }
    transport_work[dst*nodes+node]=vec4<f32>(max(value,vec3<f32>(0.0)),0.0);
}
