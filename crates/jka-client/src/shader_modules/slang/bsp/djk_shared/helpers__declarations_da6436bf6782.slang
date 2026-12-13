
[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0 : register(t25, space1);

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1 : register(t26, space1);

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler : register(s27, space1);
