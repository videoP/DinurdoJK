[[vk::binding(3, 0)]] SamplerState grid_sampler : register(s3, space0);        
[[vk::binding(4, 0)]] RWStructuredBuffer<RiverSprayParticle> particles : register(u4, space0);
[[vk::binding(5, 0)]] RWStructuredBuffer<float4> probe_slots : register(u5, space0);
