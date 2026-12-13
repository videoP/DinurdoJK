

HitSurface load_static_surface(RayIntersection hit, float3 ray_direction) {
var surface=djk_make_HitSurface(float3(0),float3(0),float3(0),float3(0),false,false);
    if (hit.kind==0u || hit.instance_custom_data!=STATIC_OPAQUE_ID || hit.geometry_index>=scene[0u]) { return surface; }
    let g=scene[1u]+hit.geometry_index*2u;
    if (hit.primitive_index>=scene[g+1u]) { return surface; }
    let t=scene[2u]+(scene[g]+hit.primitive_index)*4u;
    let material=scene[t+3u];
    if (material==NONE || material>=scene[6u]) { return surface; }
    let a=scene[t]*15u; let b=scene[t+1u]*15u; let c=scene[t+2u]*15u;
    let bary=float3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let pa=v3(a); let pb=v3(b); let pc=v3(c);
    surface.position=pa*bary.x+pb*bary.y+pc*bary.z;
    let uv=v2(a+3u)*bary.x+v2(b+3u)*bary.y+v2(c+3u)*bary.z;
    let n=v3(a+7u)*bary.x+v3(b+7u)*bary.y+v3(c+7u)*bary.z;
    let gn=cross(pb-pa,pc-pa);
    if (!(dot(n,n)>1e-12 && dot(gn,gn)>1e-12)) { return surface; }
    
    
    surface.normal=normalize(n);
    surface.backface=dot(surface.normal,-ray_direction)<=0.0;
    if (surface.backface) { surface.normal=-surface.normal; }
    let m=scene[3u]+material*8u;
    var albedo=float3(1);
    if (scene[m]!=NONE) { albedo=sample_material(scene[m],uv); }
    surface.albedo=clamp(albedo*float3(asfloat(scene[m+2u]),asfloat(scene[m+3u]),asfloat(scene[m+4u])),float3(0),float3(1));
    if (scene[m+1u]!=NONE) { surface.emission=sample_material(scene[m+1u],uv); }
    surface.emission+=float3(asfloat(scene[m+5u]),asfloat(scene[m+6u]),asfloat(scene[m+7u]));
    surface.valid=true;
    return surface;
}
