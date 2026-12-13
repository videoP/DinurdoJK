
struct SurfelCamera {
    float4 camera_pos_time;
    float4 settings;
    uint4 counts;
};

struct SurfelLight {
    float4 start_radius;
    float4 end_range;
    float4 color_kind;
    float4 direction_inner;
    float4 outer;
};

struct HitSurface {
    float3 position;
    float3 normal;
    float3 albedo;
    float3 emission;
    bool valid;
    bool backface;
};
