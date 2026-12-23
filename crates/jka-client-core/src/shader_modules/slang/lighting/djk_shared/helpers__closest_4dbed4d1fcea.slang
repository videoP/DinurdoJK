

RayIntersection closest(float3 origin, float3 direction, float t_min, float t_max) {
RayQuery<RAY_FLAG_NONE> query;
    
    
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = direction; djk_ray.TMin = t_min; djk_ray.TMax = t_max; query.TraceRayInline(rt_shadow_scene, 0x200u, trace_cull_mask, djk_ray); };
    while (true) {
        if ((!query.Proceed())) { break; }
        RayIntersection candidate = (RayIntersection)0;
if ((query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { candidate.kind = 1u; candidate.instance_custom_data = query.CandidateInstanceID(); candidate.geometry_index = query.CandidateGeometryIndex(); candidate.primitive_index = query.CandidatePrimitiveIndex(); candidate.barycentrics = query.CandidateTriangleBarycentrics(); candidate.object_to_world = query.CandidateObjectToWorld4x3(); candidate.t = query.CandidateTriangleRayT(); }
        if ((candidate.kind == 1u && rt_alpha_candidate_blocks(candidate))) {
            query.CommitNonOpaqueTriangleHit();
        }
    }
    RayIntersection djk_hit = (RayIntersection)0;
if ((query.CommittedStatus() != COMMITTED_NOTHING)) { djk_hit.kind = uint(query.CommittedStatus()); djk_hit.instance_custom_data = query.CommittedInstanceID(); djk_hit.geometry_index = query.CommittedGeometryIndex(); djk_hit.primitive_index = query.CommittedPrimitiveIndex(); djk_hit.barycentrics = query.CommittedTriangleBarycentrics(); djk_hit.object_to_world = query.CommittedObjectToWorld4x3(); djk_hit.t = query.CommittedRayT(); }
return djk_hit;
}


float3 v3(uint base) {
return float3(asfloat(vertices[base]),asfloat(vertices[base+1u]),asfloat(vertices[base+2u]));
}


float2 v2(uint base) {
return float2(asfloat(vertices[base]),asfloat(vertices[base+1u]));
}


float3 texture_pixel(uint desc, int2 xy) {
let size = int2(int(scene[desc+1u]),int(scene[desc+2u]));
    let flags = scene[desc+3u];
    var p = clamp(xy,int2(0),size-1);
    if (((flags&1u)==0u)) {
        p = ((xy%size)+size)%size;
    }
    let packed = scene[scene[5u]+scene[desc]+(uint(p.x)+uint(p.y)*uint(size.x))];
    let c = float3(float(packed&255u), float((packed>>8u)&255u),float((packed>>16u)&255u))/255.0;
    
    if (((flags&2u)!=0u)) {
        return djk_select(c/12.92,pow((c+0.055)/1.055,float3(2.4)),c>float3(0.04045));
    }
    return c;
}


float3 sample_material(uint index, float2 uv) {
let d = scene[4u]+index*4u;
    let size = float2(float(scene[d+1u]),float(scene[d+2u]));
    let p = djk_select(frac(uv),clamp(uv,float2(0),float2(1)),(scene[d+3u]&1u)!=0u)*size-0.5;
    let q = int2(floor(p)); let f = frac(p);
    return lerp(lerp(texture_pixel(d,q),texture_pixel(d,q+int2(1,0)),f.x),
        lerp(texture_pixel(d,q+int2(0,1)),texture_pixel(d,q+int2(1,1)),f.x),f.y);
}


float3 sky_radiance(float3 d) {
let uv = float2(atan2(d.z,d.x)/(2.0*PI)+0.5,acos(clamp(d.y,-1.0,1.0))/PI);
    let size = int2(textureDimensions(sky,0));
    let p = uv*float2(size)-0.5;
    let q = int2(floor(p)); let f = frac(p);
    let x0 = ((q.x%size.x)+size.x)%size.x; let x1 = (x0+1)%size.x;
    let y0 = clamp(q.y,0,size.y-1); let y1 = clamp(q.y+1,0,size.y-1);
    return lerp(lerp(textureLoad(sky,int2(x0,y0),0).rgb,textureLoad(sky,int2(x1,y0),0).rgb,f.x),
        lerp(textureLoad(sky,int2(x0,y1),0).rgb,textureLoad(sky,int2(x1,y1),0).rgb,f.x),f.y)*camera.settings.y;
}
