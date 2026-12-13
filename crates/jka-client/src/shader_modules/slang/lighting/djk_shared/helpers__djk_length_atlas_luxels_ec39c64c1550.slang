
[[vk::binding(19, 0)]] StructuredBuffer<AtlasLuxel> atlas_luxels : register(t19, space0);

uint djk_length_atlas_luxels() { uint n, stride; atlas_luxels.GetDimensions(n,stride); return n; }

[[vk::binding(20, 0)]] ConstantBuffer<AtlasUpdate> atlas_update : register(b20, space0);
