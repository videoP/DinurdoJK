struct AutoExposureSettings {float4 params; float4 adaptation;};
struct AutoExposureState {float exposure_ev;float average_luminance;float target_ev;float reserved;};
[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<AutoExposureState> state : register(u1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<AutoExposureSettings> settings : register(b2, space0);
groupshared float log_luminance[256];
[shader("compute")] [numthreads(16,16,1)]
void cs_main(uint3 local_id:SV_GroupThreadID,uint local_index:SV_GroupIndex) {
    uint w,h;scene_texture.GetDimensions(w,h);
    uint sample_x=min((local_id.x*w+w/2u)/16u,w-1u);
    uint sample_y=min((local_id.y*h+h/2u)/16u,h-1u);
    float3 color=scene_texture.Load(int3(int(sample_x),int(sample_y),0)).rgb;
    log_luminance[local_index]=log2(max(dot(max(color,0.0),float3(0.2126,0.7152,0.0722)),1.0e-5));
    GroupMemoryBarrierWithGroupSync();
    for(uint stride=128u;stride>0u;stride/=2u) {
        if(local_index<stride)log_luminance[local_index]+=log_luminance[local_index+stride];
        GroupMemoryBarrierWithGroupSync();
    }
    if(local_index==0u) {
        AutoExposureState result;
        if(settings.params.x<0.5) {result.exposure_ev=0;result.average_luminance=1;result.target_ev=0;result.reserved=0;state[0]=result;return;}
        float average=exp2(log_luminance[0]/256.0);
        float middle_gray=max(settings.adaptation.x,1.0e-4);
        float target_exposure_ev=clamp(log2(middle_gray/max(average,1.0e-5)),settings.params.z,settings.params.w);
        float previous=state[0].exposure_ev;
        float speed=target_exposure_ev<previous?settings.adaptation.z:settings.adaptation.y;
        float blend=1.0-exp(-max(speed,0.0)*max(settings.params.y,0.0));
        result.exposure_ev=lerp(previous,target_exposure_ev,clamp(blend,0.0,1.0));
        result.average_luminance=average;result.target_ev=target_exposure_ev;result.reserved=0;state[0]=result;
    }
}
