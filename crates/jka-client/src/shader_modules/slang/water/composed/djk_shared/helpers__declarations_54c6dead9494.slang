[[vk::binding(1, 0)]] StructuredBuffer<float4> state_a : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> state_b : register(t2, space0);
[[vk::binding(3, 0)]] StructuredBuffer<float4> geometry : register(t3, space0);
[[vk::binding(5, 0)]] StructuredBuffer<float4> surface : register(t5, space0);
[[vk::binding(7, 0)]] RWStructuredBuffer<Atomic<uint>> dirty : register(u7, space0);
[[vk::binding(8, 0)]] StructuredBuffer<int> tile_slots : register(t8, space0); 
[[vk::binding(9, 0)]] StructuredBuffer<int2> slot_tiles : register(t9, space0);
[[vk::binding(10, 0)]] RWStructuredBuffer<uint> worklist : register(u10, space0);

[[vk::binding(11, 0)]] RWStructuredBuffer<Atomic<uint>> indirect_args : register(u11, space0);
