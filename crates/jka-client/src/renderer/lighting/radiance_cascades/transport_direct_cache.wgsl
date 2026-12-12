// Light injection for the transport graph: cached direct irradiance where the
// baked direct pages cover the patch, explicit rays elsewhere.
@compute @workgroup_size(64)
fn transport_inject(@builtin(global_invocation_id) id:vec3<u32>) {
    if (id.x>=bake.counts.z) {return;}
    let node=bake.counts.y+id.x;let nodes=bake.counts.x;
    let row=node*transport_meta[0].z;
    let p=transport_position(node);let n=transport_normal(node);
    trace_cull_mask=0x01u;
    let flags=camera.counts.w;
    let tri=transport_meta[1u+transport_meta[0].x+node*2u].w;
    var cached=vec4<f32>(-1.0);
    if(textureDimensions(baked_direct_input,0).y>1u && tri<transport_meta[0].x){
        let t=scene[2u]+tri*4u;
        let a=scene[t]*15u;let b=scene[t+1u]*15u;let c=scene[t+2u]*15u;
        let pa=v3(a);let e=v3(b)-pa;let f=v3(c)-pa;let d=p-pa;
        let ee=dot(e,e);let ff=dot(f,f);let ef=dot(e,f);let det=ee*ff-ef*ef;
        if(det>1e-10){let u=(dot(d,e)*ff-dot(d,f)*ef)/det;let v=(dot(d,f)*ee-dot(d,e)*ef)/det;
            cached=direct_at(tri,v2(a+5u)*(1.0-u-v)+v2(b+5u)*u+v2(c+5u)*v);}
    }
    var direct=vec3<f32>(0.0);
    if ((flags&SUN_BOUNCE)!=0u) {if(cached.w>=0.0){direct+=cached.w*camera.sun_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.sun_direction,camera.sun_irradiance.xyz)/PI;}}
    if ((flags&MOON_BOUNCE)!=0u) {if(cached.w>=0.0){direct+=cached.w*camera.moon_irradiance.xyz/PI;}else{direct+=sun_or_moon(p,n,camera.moon_direction,camera.moon_irradiance.xyz)/PI;}}
    if ((flags&MAP_LAMPS)!=0u) {
        map_lamp_weighted = true;
        if(all(cached.rgb>=vec3<f32>(0.0))){direct+=cached.rgb;}
        else{for (var j=0u;j<bake.borders.y;j++) {map_lamp_seed=bake_hash(node*0x9e3779b9u+j);direct+=map_lamp_irradiance(p,n)/(f32(bake.borders.y)*PI);}}
    }
    var indirect=vec3<f32>(0.0);
    if ((flags&SKY)!=0u) {
        for (var j=0u;j<32u;j++) {
            let count=transport_edges[row+1u+j/4u][j%4u];
            if (count!=0u) {indirect+=sky_radiance(transport_sky_direction(j))*(f32(count)/f32(transport_meta[0].w));}
        }
    }
    // direct, immutable injection incl sky, ping A, ping B.
    transport_work[node]=vec4<f32>(direct,0.0);
    transport_work[nodes+node]=vec4<f32>(direct+indirect,0.0);
    transport_work[2u*nodes+node]=vec4<f32>(direct+indirect,0.0);
}
