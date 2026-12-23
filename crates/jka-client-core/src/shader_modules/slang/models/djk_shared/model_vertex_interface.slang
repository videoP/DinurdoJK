// Shared model family: model vertex interface.
#if DJK_MODEL_SKINNED

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] uint4 bone_indices : TEXCOORD3;
    [[vk::location(4)]] float4 weights : TEXCOORD4;
    [[vk::location(5)]] uint weight_count : TEXCOORD5;
    [[vk::location(6)]] uint jiggle_region : TEXCOORD6;
    [[vk::location(7)]] float jiggle_weight : TEXCOORD7;
    [[vk::location(8)]] float jiggle_coord : TEXCOORD8;
};

struct VertexOut {
    float4 clip_position : SV_Position;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    [[vk::location(8)]] nointerpolation uint tw_excluded : TEXCOORD8;
#endif
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(4)]] nointerpolation uint draw_index : TEXCOORD4;
    [[vk::location(5)]] float3 predator_local : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float2 predator_grid : TEXCOORD6;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    [[vk::location(9)]] float3 tw_classic_direct : TEXCOORD9;
    [[vk::location(10)]] float3 tw_classic_ambient : TEXCOORD10;
#endif
};

struct SourceLighting {
    float3 diffuse;
    float3 specular;
    float3 rim;
};

struct SkinGoreMaterial {
    float3 diffuse;
    float3 reflectance;
    float perceptual_roughness;
    float roughness;
    float grazing;
};
#else

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float2 uv : TEXCOORD2;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float depth_hack : TEXCOORD4;
    [[vk::location(5)]] float water_wetness : TEXCOORD5;
    [[vk::location(6)]] float foliage_wind : TEXCOORD6;
};

struct VertexOut {
    float4 clip_position : SV_Position;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    [[vk::location(8)]] nointerpolation uint tw_excluded : TEXCOORD8;
#endif
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float3 world_position : TEXCOORD3;
    [[vk::location(4)]] float water_wetness : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float legacy_blob : TEXCOORD5;
    [[vk::location(6)]] float3 predator_local : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float2 predator_grid : TEXCOORD7;
};
#endif

struct PrepassVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float disintegration_tag : TEXCOORD4;
    [[vk::location(5)]] float3 disintegration_hit : TEXCOORD5;
};

struct PrepassOut {
    [[vk::location(0)]] float linear_depth : SV_Target0;
    [[vk::location(1)]] float2 motion_vector : SV_Target1;
    [[vk::location(2)]] float4 reflection_policy : SV_Target2;
};
#if DJK_MODEL_SKINNED

struct PrepassMotionVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float heat_alpha : TEXCOORD3;
    [[vk::location(4)]] float4 current_clip : TEXCOORD4;
    [[vk::location(5)]] float4 previous_clip : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float disintegration_tag : TEXCOORD6;
    [[vk::location(7)]] float3 disintegration_hit : TEXCOORD7;
};
#endif
