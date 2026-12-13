
struct Frame {
    float4 camera_scale;
    float4 projection;
    uint4 counts;
    uint4 screen;
};

struct StateStorage {
    uint ray_data;
    uint properties;
    float max_inconsistency;
};
