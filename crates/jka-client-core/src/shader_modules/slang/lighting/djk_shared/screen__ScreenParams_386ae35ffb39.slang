
struct ScreenParams {
    float4x4 previous_view_projection;
    float4 current_depth_row;
    float4 scale;
    uint4 controls;
};

struct CoverageResult {
    bool receiver;
    bool refreshed;
    bool near;
    uint shared_count;
    uint candidates;
    uint base_candidates;
    bool history_valid;
    bool history_blended;
    uint contributors;
};

struct CoverageGroupStats {
    uint4 receivers;
    uint4 candidates;
    uint4 temporal;
};
