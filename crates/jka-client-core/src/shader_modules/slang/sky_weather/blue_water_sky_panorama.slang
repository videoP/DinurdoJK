// Native Slang equivalent of blue_water_sky_panorama.wgsl.
struct CachedSkyCamera { column_major float4x4 view_projection; column_major float4x4 clip_to_ray; float4 viewport; };
struct PanoramaDisplay { float4 current_delta_radius; float4 previous_delta_radius; float4 params; float4 reserved; };
[[vk::binding(0,0)]] ConstantBuffer<CachedSkyCamera> host;
[[vk::binding(1,0)]] Texture2DArray<float4> sky_faces;
[[vk::binding(2,0)]] Texture2D<float4> sky_down;
[[vk::binding(3,0)]] SamplerState sky_sampler;
[[vk::binding(0,1)]] ConstantBuffer<PanoramaDisplay> panorama;
[[vk::binding(1,1)]] TextureCube<float4> cloud_current;
[[vk::binding(2,1)]] TextureCube<float4> cloud_previous;
[[vk::binding(3,1)]] SamplerState cloud_sampler;
float3 sample_sky_faces(float3 d) {
    float3 ad=abs(d); float2 uv; int layer;
    if(ad.x>=ad.y && ad.x>=ad.z) {
        if(d.x>=0.0) {uv=float2(-d.z,-d.y)/ad.x; layer=0;} else {uv=float2(d.z,-d.y)/ad.x; layer=1;}
    } else if(ad.y>=ad.z) {
        if(d.y<0.0) {uv=float2(d.x,-d.z)/ad.y; return sky_down.SampleLevel(sky_sampler,uv*0.5+0.5,0.0).rgb;}
        uv=float2(d.x,d.z)/ad.y; layer=2;
    } else {
        if(d.z>=0.0) {uv=float2(d.x,-d.y)/ad.z; layer=3;} else {uv=float2(-d.x,-d.y)/ad.z; layer=4;}
    }
    return sky_faces.SampleLevel(sky_sampler,float3(uv*0.5+0.5,float(layer)),0.0).rgb;
}
float3 shell_direction(float3 direction,float4 offset_height) {
    float height=max(offset_height.w,1.0);
    float3 e=offset_height.xyz;
    if(direction.y<=0.0 || height-e.y<0.05*height) return direction;
    float planet=6360000.0;
    float b=dot(e,direction)+planet*direction.y;
    float c=dot(e,e)+2.0*planet*(e.y-height)-height*height;
    float disc=b*b-c;
    if(disc<=0.0) return direction;
    return normalize(e+direction*max(-b+sqrt(disc),0.0));
}
struct SkyMaskOut {
    float4 clip:SV_Position;
    [[vk::location(0)]] float3 ray:TEXCOORD0;
};
[shader("vertex")]
SkyMaskOut sky_mask([[vk::location(0)]] float3 position:TEXCOORD0,
                    uint vertex:SV_VulkanVertexID, uint instance:SV_VulkanInstanceID) {
    float4 clip=mul(host.view_projection,float4(position,1.0));
    clip.z=0.0;
    // Instance zero masks to BSP polygons. One covers the far plane once.
    if(instance==1u) clip=float4(vertex==1u?3.0:-1.0,vertex==2u?3.0:-1.0,0.0,1.0);
    SkyMaskOut result;
    result.clip=clip;
    result.ray=mul(host.clip_to_ray,clip).xyz;
    return result;
}
// Premultiplied cloud radiance/coverage, crossfading the previous capture.
float4 sample_clouds(float3 direction) {
    float4 cloud=cloud_current.SampleLevel(cloud_sampler,shell_direction(direction,panorama.current_delta_radius),0.0);
    if(panorama.params.y<0.999) {
        float4 old=cloud_previous.SampleLevel(cloud_sampler,shell_direction(direction,panorama.previous_delta_radius),0.0);
        cloud=lerp(old,cloud,smoothstep(0.0,1.0,panorama.params.y));
    }
    return cloud;
}
// Match the live SDR scene overlay (premultiplied output).
float4 cloud_sdr(float4 cloud) {
    float a=clamp(cloud.a,0.0,1.0);
    if(a<=0.0) return float4(0.0);
    float3 rgb=max(cloud.rgb,float3(0.0));
    return float4(a*(rgb/(a+rgb)),a);
}
[shader("fragment")]
float4 sky_clouds([[vk::location(0)]] float3 ray:TEXCOORD0):SV_Target0 {
    if(panorama.params.x<=0.5) return float4(0.0);
    float4 cloud=sample_clouds(normalize(ray));
    if(panorama.params.z>0.5) return cloud_sdr(cloud);
    return cloud;
}
[shader("fragment")]
float4 sky_color([[vk::location(0)]] float3 ray:TEXCOORD0):SV_Target0 {
    float3 direction=normalize(ray);
    float3 radiance=sample_sky_faces(direction);
    if(panorama.params.z>0.5) {radiance=max(radiance,float3(0.0));radiance=radiance/(1.0+radiance);}
    if(panorama.params.x>0.5) {
        float4 cloud=sample_clouds(direction);
        if(panorama.params.z>0.5) cloud=cloud_sdr(cloud);
        radiance=cloud.rgb+radiance*(1.0-cloud.a);
    }
    return float4(radiance,1.0);
}
