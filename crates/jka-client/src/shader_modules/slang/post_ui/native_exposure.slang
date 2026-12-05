#include "auto_exposure.slang"
[[vk::binding(0, 1)]] StructuredBuffer<float4> sky_mean_buffer : register(t0, space1);
groupshared float native_samples[256];
groupshared float native_sum[256];
float luminance(float3 c){return dot(max(c,0.0),float3(0.2126,0.7152,0.0722));}
[shader("compute")] [numthreads(16,16,1)] void cs_native(uint3 local:SV_GroupThreadID,uint index:SV_GroupIndex) {
    uint w,h;scene_texture.GetDimensions(w,h);uint2 dim=uint2(w,h);
    uint2 pixel=min((local.xy*dim+dim/2u)/16u,dim-1u);
    float4 sky_mean=sky_mean_buffer[0];
    float sample_log=log2(max(luminance(scene_texture.Load(int3(int2(pixel),0)).rgb),1e-6));
    float own_sky=max(luminance(sky_mean.rgb),1e-6),clear_sky=sky_mean.w>0.0?sky_mean.w:own_sky;
    float sky_log=log2(own_sky),clear_log=log2(max(clear_sky,1e-6));
    native_samples[index]=sample_log;native_sum[index]=min(sample_log,sky_log+0.5);
    GroupMemoryBarrierWithGroupSync();
    for(uint stride=128u;stride>0u;stride/=2u){if(index<stride)native_sum[index]+=native_sum[index+stride];GroupMemoryBarrierWithGroupSync();}
    for(uint width=2u;width<=256u;width*=2u){for(uint stride=width/2u;stride>0u;stride/=2u){
        uint other=index^stride;float value=native_samples[index],pair=native_samples[other];bool ascending=(index&width)==0u;bool take_min=(index<other)==ascending;
        float sorted=take_min?min(value,pair):max(value,pair);GroupMemoryBarrierWithGroupSync();native_samples[index]=sorted;GroupMemoryBarrierWithGroupSync();
    }}
    if(index==0u){float mean_log=native_sum[0]/256.0,bright_log=0.0;for(uint i=230u;i<256u;i++)bright_log+=native_samples[i];bright_log/=26.0;
        float day=smoothstep(-5.5,-3.0,clear_log),bright_over_clear=bright_log-clear_log;
        float opening=min(clamp(-0.37-(mean_log-clear_log),0.0,2.0),max(1.5-bright_over_clear,0.0));
        float closing=clamp(max(mean_log-sky_log,bright_over_clear-1.5),0.0,1.0);
        bool available=settings.params.x>0.5&&luminance(sky_mean.rgb)>0.0;
        float desired_ev=available&&settings.adaptation.w<0.5?(opening-closing)*day:0.0;
        float previous=state[0].exposure_ev,speed=desired_ev<previous?settings.adaptation.z:settings.adaptation.y;
        float blend=1.0-exp(-max(speed,0.0)*max(settings.params.y,0.0));AutoExposureState result;
        result.exposure_ev=lerp(previous,desired_ev,clamp(blend,0.0,1.0));result.average_luminance=exp2(mean_log);result.target_ev=desired_ev;result.reserved=available?1.0-day:0.0;state[0]=result;
    }
}
