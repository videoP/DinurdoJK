




struct JkaHybridSwell {
    float4 direction_wave;
    float4 motion_mix;
    float4 breaker;
};[[vk::binding(17, 1)]] ConstantBuffer<JkaHybridSwell> jka_hybrid : register(b17, space1);




struct JkaInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};struct JkaInteractionDomains {
    JkaInteractionDomain domains[4];
};[[vk::binding(23, 1)]] Texture2DArray<float4> jka_interaction_field : register(t23, space1);
[[vk::binding(24, 1)]] ConstantBuffer<JkaInteractionDomains> jka_interactions : register(b24, space1);
