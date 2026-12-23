// UE SSRTRayCast.ush / SSRTReflections.usf quality-2 adapter. Copyright Epic Games, Inc. All Rights Reserved.

float4 river_project_cm(float3 p) {
    let q=p/RIVER_CM_PER_UNIT;
    return mul(float4(q.x,q.z,-q.y,1.0), camera.view_proj);
}

// SSRTRayCast.ush GetStepScreenFactorToClipAtScreenEdge.
float river_clip_ray(float2 start, float2 step) {
    let inv_factor=0.5*length(step);
    let s=1.0-max(abs(step+start*inv_factor)-inv_factor,float2(0.0))/max(abs(step),float2(1e-8));
    return min(s.x,s.y)/max(inv_factor,1e-8);
}

// Native SSR hit test, mip progression, line-segment refinement and vignette.
float4 river_ssr(float3 origin, float3 direction, float scene_depth_cm, float roughness, float2 pixel) {
    let fade=clamp(roughness*(-2.0/0.8)+2.0,0.0,1.0);
    if (fade<=0.0) {return float4(0.0);}
    let view_z=dot(direction,river_view.forward.xyz);
    var distance_cm=min(scene_depth_cm,1000000.0);
    if (view_z<0.0) {distance_cm=min(-0.95*scene_depth_cm/view_z,distance_cm);}
    let start_clip=river_project_cm(origin);
    let end_clip=river_project_cm(origin+direction*distance_cm);
    let start=start_clip.xyz/start_clip.w;
    let end=end_clip.xyz/end_clip.w;
    var ray=end-start;
    if (length(ray.xy)<1e-8) {return float4(0.0);}
    ray*=river_clip_ray(start.xy,ray.xy);
    let depth_clip=river_project_cm(origin+river_view.forward.xyz*distance_cm);



    var steps=16u;
    if (river_view.material_lod.z>0.5) {
        let pixels=length(ray.xy*float2(textureDimensions(scene_depth))*0.5);
        steps=uint(clamp(ceil(pixels/2.0),4.0,16.0));
    }
    let tolerance=max(abs(ray.z),(start.z-depth_clip.z/depth_clip.w)*4.0)/float(steps);
    let step=float3(ray.xy*float2(0.5,-0.5),ray.z)/float(steps);
    let jitter=frac(52.9829189*frac(dot(pixel,float2(0.06711056,0.00583715))))-0.5;
    let uvz=float3(start.xy*float2(0.5,-0.5)+0.5,start.z)+step*jitter;
    let hzb_factor=float2(textureDimensions(scene_depth))/(float2(textureDimensions(reflection_hzb))*2.0);
    var last_diff=0.0;
    for(var i=0u;i<steps;i++) {
        let djk_sample=uvz+step*float(i+1u);
        let native_i=i*16u/steps;
        let level=1.0+float(native_i/2u)*(8.0/16.0)*roughness;
        let depth=textureSampleLevel(reflection_hzb,scene_sampler,djk_sample.xy*hzb_factor,level).r;
        let diff=djk_sample.z-depth;
        if (abs(diff+tolerance)<tolerance&&depth!=0.0) {
            let t=clamp(last_diff/(last_diff-diff),0.0,1.0);
            let hit=uvz+step*(float(i)+t);
            let screen=hit.xy*2.0-1.0;
            let edge=clamp(abs(screen)*5.0-4.0,float2(0.0),float2(1.0));
            let weight=clamp(1.0-dot(edge,edge),0.0,1.0)*fade;
            let color=textureSampleLevel(scene_color,gf_sampler,hit.xy,0.0).rgb;
            return float4(color*weight,weight);
        }
        last_diff=diff;
    }
    return float4(0.0);
}
