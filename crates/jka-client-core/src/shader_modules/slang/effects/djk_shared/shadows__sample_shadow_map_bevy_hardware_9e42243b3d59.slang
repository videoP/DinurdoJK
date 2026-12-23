
float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade);

float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade);

float sample_cascade_shadow_legacy(float3 world_position, float3 normal, int cascade);

float sample_cascade_shadow_bevy(float3 world_position, float3 normal, int cascade);
