
struct SkyFogRegion {
    float4 bounds;
    float4 plane;
    float4 segments[16];
};
struct Optics {
    float4x4 inverse_view_projection;
    float4 eye;
    float4 forward;
    float4 fog;
    float4 params;
    float4 minimum[8];
    float4 maximum[8];
    SkyFogRegion sky_regions[8];
    float4 sky_info;
    float4 caustic_tuning;
    float4 procedural_params;
    float4 eye_wave;
};
