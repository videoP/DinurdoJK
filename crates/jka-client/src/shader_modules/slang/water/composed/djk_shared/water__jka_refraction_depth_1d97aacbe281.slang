



float jka_refraction_depth(float2 uv) {
    let size=int2(wp_dims(scene_depth));
    return wp_load(scene_depth, clamp(int2(uv*float2(size)),int2(0),size-1), 0);
}
float3 jka_refraction_uv(float3 wp_point) {
    let clip=wp_naval_camera_world_to_clip(wp_point);
    let ndc=clip.xy/max(clip.w,1e-6);
    return float3(ndc.x*0.5+0.5,0.5-ndc.y*0.5,clip.w);
}


float jka_refraction_crossing(float3 origin, float3 direction, float previous, float along) {
    var low=previous;var high=along;
    for(var step=0u;step<5u;step+=1u) {
        let middle=(low+high)*0.5;
        let probe=origin+direction*middle;
        let screen=jka_refraction_uv(probe);
        let d=jka_refraction_depth(screen.xy);
        let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let probe_depth=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(probe),1.0)).z;
        if (d>0.0 && probe_depth>=receiver) {high=middle;} else {low=middle;}
    }
    return high;
}
float4 jka_refracted_scene(float3 origin, float3 incident, float3 normal, float eta, float reach, bool below) {
    if (surface.reflections.w < 0.5 || surface.reflections.z <= 0.0) {
        return float4(0.0,0.0,0.0,-1.0);
    }
    if (dot(incident,normal)>=-1e-4 || -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z>=wp_naval_camera_camera.far*0.999) {
        return float4(0.0,0.0,0.0,-1.0);
    }
    if (surface.reflections.w < 1.5) {
        
        
        let size = float2(wp_dims(scene_depth));
        let uv = jka_refraction_uv(origin).xy;
        let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
        let vertical = float3(0.0, select(below, 1.0, -1.0), 0.0);
        let tilt = (mul(float4(normal-vertical, 0.0), wp_naval_camera_camera.view_projection)).xy * float2(1.0,-1.0);
        let column = select(below, reach*0.5, reach);
        let offset = clamp(tilt, float2(-1.0), float2(1.0)) * surface.reflections.z * edge * min(column/1.6, 1.0);
        var bent_uv = clamp(uv+offset, 0.5/size, 1.0-0.5/size);
        let depth = jka_refraction_depth(bent_uv);
        let receiver = wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let surface_depth = -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z;
        if (depth > 0.0 && receiver <= surface_depth+0.025) { bent_uv = uv; }
        return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, bent_uv, 0.0).rgb,column);
    }
    let bend=refract(incident,normal,eta);
    if (dot(bend,bend)<1e-6) {return float4(0.0,0.0,0.0,-1.0);}
    let direction=normalize(lerp(incident, bend, clamp(surface.reflections.z/0.1,0.0,1.0)));
    let limit=min(max(reach,2.0),min(wp_naval_camera_camera.far,100.0));
    var previous=0.02;
    for(var i=1u;i<=24u;i+=1u) {
        let fraction=float(i)/24.0;
        let along=max(fraction*fraction*limit,0.03);
        let wp_point=origin+direction*along;
        let projected=jka_refraction_uv(wp_point);
        if (projected.z<=0.0 || projected.z>=wp_naval_camera_camera.far || any(projected.xy<float2(0.002)) || any(projected.xy>float2(0.998))) {break;}
        let depth=jka_refraction_depth(projected.xy);
        let scene=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let ray=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(wp_point),1.0)).z;
        if (depth>0.0 && ray>=scene) {
            let high=jka_refraction_crossing(origin,direction,previous,along);
            let hit=origin+direction*high;
            let screen=jka_refraction_uv(hit);
            let d=jka_refraction_depth(screen.xy);
            let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
            let actual=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(hit),1.0)).z;
            
            if (abs(actual-receiver)>max(0.15,receiver*0.005)) {return float4(0.0,0.0,0.0,-1.0);}
            let ndc=float4(screen.x*2.0-1.0,1.0-screen.y*2.0,d,1.0);
            let unprojected=mul(ndc, wp_naval_camera_camera.inverse_view_projection);
            var world=unprojected.xyz/unprojected.w;
            let across=world.xz-wp_naval_camera_camera.position.xz;
            world.y+=wp_naval_camera_camera.curvature*dot(across,across);
            if (below && (!jka_water_contains(world.xz) || world.y>origin.y+0.1)) {return float4(0.0,0.0,0.0,-1.0);}
            if (!below && world.y<origin.y-0.1) {return float4(0.0,0.0,0.0,-1.0);}
            
            let edge=min(min(screen.x,screen.y),min(1.0-screen.x,1.0-screen.y));
            if (edge<0.02) {return float4(0.0,0.0,0.0,-1.0);}
            return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, screen.xy, 0.0).rgb,distance(origin,world));
        }
        previous=along;
    }
    return float4(0.0,0.0,0.0,-1.0);
}







float4 jka_underwater_reflection(float3 origin, float3 view, float3 up) {
    if (surface.shadows.y < 0.5) {return float4(0.0);}
    let facing=clamp(abs(dot(view,up)),0.00002,1.0);
    var fresnel=0.02+0.98*pow(1.0-facing,5.0);
    if (1.333*1.333*(1.0-facing*facing)>1.0) {fresnel=1.0;}
    let direction=reflect(-view,up);
    
    if (direction.y>-1e-3 || -(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin),1.0)).z>=wp_naval_camera_camera.far*0.999) {return float4(0.0);}
    let limit=min(wp_naval_camera_camera.far,100.0);
    var previous=0.02;
    for(var i=1u;i<=24u;i+=1u) {
        let fraction=float(i)/24.0;
        let along=max(fraction*fraction*limit,0.03);
        let wp_point=origin+direction*along;
        let projected=jka_refraction_uv(wp_point);
        if (projected.z<=0.0 || projected.z>=wp_naval_camera_camera.far || any(projected.xy<float2(0.002)) || any(projected.xy>float2(0.998))) {break;}
        let depth=jka_refraction_depth(projected.xy);
        let scene=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(depth*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
        let ray=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(wp_point),1.0)).z;
        if (depth>0.0 && ray>=scene) {
            let high=jka_refraction_crossing(origin,direction,previous,along);
            let screen=jka_refraction_uv(origin+direction*high);
            let d=jka_refraction_depth(screen.xy);
            let receiver=wp_naval_camera_camera.near*wp_naval_camera_camera.far/(d*(wp_naval_camera_camera.far-wp_naval_camera_camera.near)+wp_naval_camera_camera.near);
            let actual=-(wp_naval_camera_camera.view*float4(wp_naval_camera_curved(origin+direction*high),1.0)).z;
            
            if (abs(actual-receiver)>max(0.15,receiver*0.005)) {return float4(0.0);}
            let edge=min(min(screen.x,screen.y),min(1.0-screen.x,1.0-screen.y));
            let confidence=smoothstep(0.02,0.08,edge);
            return float4(wp_sample_level(scene_color, wp_naval_ocean_wake_wake_sampler, screen.xy, 0.0).rgb,fresnel*confidence);
        }
        previous=along;
    }
    return float4(0.0);
}
