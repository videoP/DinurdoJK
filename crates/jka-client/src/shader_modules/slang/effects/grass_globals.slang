// Phase 3 shared grass source; include at the original declaration site.
struct GrassGlobals {
    float4 sun_direction_strength;
    float4 sun_color;
    float4 base_color;
    float4 tip_color;
    float4 sss_color;
    float4 params;
    float4 weather_wind;
    float4 relight;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 local_fog_color_depth[256];
    float4 interaction_info;
    float4 impulse_positions[64];
    float4 impulse_directions[64];
    float4 impulse_params[64];
    uint4 impulse_cells[512];
    float4 burn_params;
};
