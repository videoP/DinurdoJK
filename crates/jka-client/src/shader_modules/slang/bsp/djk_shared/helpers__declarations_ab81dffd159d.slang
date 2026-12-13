
[[vk::binding(13, 2)]] Texture3D<float4> irradiance_volume : register(t13, space2);

[[vk::binding(14, 2)]] ConstantBuffer<IrradianceVolumeSettings> irradiance_volume_info : register(b14, space2);
