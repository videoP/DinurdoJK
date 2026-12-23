// Light injection for the transport graph: cached direct irradiance where the
// baked direct pages cover the patch, explicit rays elsewhere.
const TRANSPORT_TAPS:u32=64u;
// Part of a patch can lie inside a wall or trim standing on it. No ray ever
// sees that part, so its darkness must not dilute the light of the visible rest.
// Inside a solid most directions meet the back of a face, as in transport_build.
fn transport_buried(p:vec3<f32>,n:vec3<f32>,bias:f32,distance:f32)->bool {
    let axis=select(vec3<f32>(0.0,0.0,1.0),vec3<f32>(1.0,0.0,0.0),abs(n.z)>0.9);
    let t=normalize(cross(axis,n));let b=cross(n,t);
    var behind=0u;
    for (var k=0u;k<4u;k++) {
        let side=select(b,t,k<2u)*select(-1.0,1.0,(k&1u)==0u);
        let dir=0.5*n+0.8660254*side;
        let hit=closest(p+n*bias,dir,0.0,distance);
        if (hit.kind!=0u && bake_hit_backface(hit,dir)) {behind+=1u;}
    }
    return behind>=2u;
}
@compute @workgroup_size(64)
fn transport_inject(@builtin(global_invocation_id) id:vec3<u32>) {
    if (id.x>=bake.counts.z) {return;}
    let node=bake.counts.y+id.x;let nodes=bake.counts.x;
    let row=node*transport_meta[0].z;
    let n=transport_normal(node);
    let usable=transport_edges[row].w>>16u;
    if (usable==0u) {
        for (var k=0u;k<3u;k++) {transport_work[k*nodes+node]=vec4<f32>(0.0);}
        transport_work[4u*nodes+node]=vec4<f32>(0.0);
        return;
    }
    trace_cull_mask=0x01u;
    let flags=camera.counts.w;
    let tri=transport_meta[1u+transport_meta[0].x+node*2u].w;
    let taps=clamp(bake.borders.y*4u,1u,TRANSPORT_TAPS);
    var found:array<vec3<f32>,TRANSPORT_TAPS>;
    let has_cache=textureDimensions(baked_direct_input,0).y>1u && tri<transport_meta[0].x;
    var total=vec3<f32>(0.0);
    var open=0u;
    for (var j=0u;j<taps;j++) {
    var direct=vec3<f32>(0.0);
    let point=transport_point(node,j);let p=point.position;
    var cached=vec4<f32>(-1.0);
    if(has_cache && point.bary.x>=0.0){
        let t=scene[2u]+tri*4u;
        let a=scene[t]*15u;let b=scene[t+1u]*15u;let c=scene[t+2u]*15u;
        cached=direct_at(tri,v2(a+5u)*(1.0-point.bary.x-point.bary.y)+v2(b+5u)*point.bary.x+v2(c+5u)*point.bary.y);
    }
    if ((flags&SUN_BOUNCE)!=0u) {if(cached.w>=0.0){direct+=cached.w*camera.sun_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.sun_direction,camera.sun_irradiance.xyz)/PI;}}
    if ((flags&MOON_BOUNCE)!=0u) {if(cached.w>=0.0){direct+=cached.w*camera.moon_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.moon_direction,camera.moon_irradiance.xyz)/PI;}}
    if ((flags&MAP_LAMPS)!=0u) {
        if(all(cached.rgb>=vec3<f32>(0.0))){direct+=cached.rgb;}
        else{map_lamp_seed=bake_hash(node*0x9e3779b9u+j);direct+=map_lamp_irradiance(p,n)/PI;}
    }
    found[j]=direct;
    total+=direct;
    // Only a dark point can be buried.
    if (any(direct>vec3<f32>(0.0)) || !transport_buried(p,n,bake.settings.x,bake.settings.y)) {open+=1u;}
    }
    let points=f32(max(open,1u));
    let direct=total/points;
    // Split for bake_cast: light above twice the patch average is spread over
    // the patch, the rest is evaluated at the hit point.
    let limit=2.0*max(direct.r,max(direct.g,direct.b));
    var excess=vec3<f32>(0.0);
    for (var j=0u;j<taps;j++) {excess+=max(found[j]-vec3<f32>(limit),vec3<f32>(0.0));}
    transport_work[4u*nodes+node]=vec4<f32>(excess/points,limit);
    var indirect=vec3<f32>(0.0);
    if ((flags&SKY)!=0u) {
        for (var j=0u;j<32u;j++) {
            let count=transport_edges[row+1u+j/4u][j%4u];
            if (count!=0u) {indirect+=sky_radiance(transport_sky_direction(j))*(f32(count)/f32(usable));}
        }
    }
    // direct, immutable injection incl sky, ping A, ping B, highlight split.
    // w of the direct slot marks a solved patch (rnm_bake.wgsl bake_cast).
    transport_work[node]=vec4<f32>(direct,1.0);
    transport_work[nodes+node]=vec4<f32>(direct+indirect,0.0);
    transport_work[2u*nodes+node]=vec4<f32>(direct+indirect,0.0);
}
