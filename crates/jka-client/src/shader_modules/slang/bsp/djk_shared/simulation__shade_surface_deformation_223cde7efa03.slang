
float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color);

float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen);
