
struct VertexOut {
    [[vk::invariant]] precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float4 pbr_lightgrid_direction : TEXCOORD8;
    [[vk::location(9)]] float4 pbr_lightgrid_lighting : TEXCOORD9;
    [[vk::location(10)]] float3 vertex_dlight : TEXCOORD10;
    [[vk::location(11)]] nointerpolation uint legacy_dlight_bits : TEXCOORD11;
    [[vk::location(12)]] float2 static_ao_uv : TEXCOORD12;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};
