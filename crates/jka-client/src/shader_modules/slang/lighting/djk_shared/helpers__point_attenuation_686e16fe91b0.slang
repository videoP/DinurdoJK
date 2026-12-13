

float point_attenuation(float dist2, float range) {
let ratio=dist2/(range*range);
    let metres2=dist2/sq(camera.settings.z);
    return sat(1.0-ratio*ratio)/max(0.0001,metres2);
}


float3 sampled_light(float3 p, float3 n, inout uint2 rng) {
let count=camera.counts.x;
    if (count==0u) { return float3(0); }
    let index=min(uint(rng_float(rng)*float(count)),count-1u);
    let light=source_lights[index];
    var l=float3(0);
    var dist=0.0;
    var rgb=light.color_kind.xyz;
    let kind=uint(light.color_kind.w);
    if (kind==2u) {
        l=light.direction_inner.xyz;
        
        
        l+=cosine_direction(l,rng_pair(rng))*light.start_radius.w;
        dist=camera.settings.x;
    } else if (kind==3u) {
        
        
        
        
        let delta=light.start_radius.xyz-p;
        let d2=dot(delta,delta);
        let range=max(light.end_range.w,1.0);
        if (!(d2>1e-12 && d2<range*range)) { return float3(0); }
        dist=sqrt(d2); l=delta/dist;
        rgb*=sq(max(1.0-dist/range,0.0));
        let mode=light.direction_inner.w;
        if (mode>0.5) {
            let facing=dot(normalize(light.direction_inner.xyz),-l);
            rgb*=djk_select(max(facing,0.0),abs(facing),mode>1.5);
        }
    } else {
        var position=light.start_radius.xyz;
        if (kind==0u) {
            position=lerp(position,light.end_range.xyz,rng_float(rng));
        }
        let delta=position-p;
        if (dot(delta,delta)<=1e-12) { return float3(0); }
        let original=normalize(delta);
        position+=cosine_direction(original,rng_pair(rng))*light.start_radius.w;
        l=position-p;
        let d2=dot(l,l);
        let range=light.end_range.w;
        if (!(d2>1e-12 && d2<range*range)) { return float3(0); }
        dist=sqrt(d2); l/=dist;
        rgb*=point_attenuation(d2,range);
        if (kind==1u) {
            let spot=dot(original,-light.direction_inner.xyz);
            let outer=light.outer.x;
            if (spot<=outer) { return float3(0); }
            rgb*=sq(sat((spot-outer)/max(1e-6,light.direction_inner.w-outer)));
        }
    }
    let cosine=sat(dot(l,n));
    
    
    let tmin=0.001*camera.settings.z;
    if (cosine<=0.0 || dist<=tmin) { return float3(0); }
    
    
    let shadow_dist=djk_select(dist,max(tmin,dist-2.0),kind==3u);
    if (closest(p,normalize(l),tmin,shadow_dist).kind!=0u) { return float3(0); }
    return float(count)*max(float3(0),rgb*cosine/PI);
}


float3 surfel_surface_radiance(HitSurface surface, inout uint2 rng) {
var incoming=sampled_light(surface.position,surface.normal,rng);
    if ((camera.counts.y&32u)!=0u) {
        incoming+=sample_cache(surface.position,surface.normal,true).irradiance_weight.xyz;
    }
    var radiance=incoming*surface.albedo;
    if ((camera.counts.y&8u)!=0u) { radiance+=surface.emission; }
    return radiance;
}
