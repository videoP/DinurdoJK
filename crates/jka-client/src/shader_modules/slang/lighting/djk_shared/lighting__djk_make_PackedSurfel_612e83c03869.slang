
PackedSurfel djk_make_PackedSurfel(PackedSH v_radiance, uint2 v_normal, float3 v_position, uint v_radius) { PackedSurfel r = (PackedSurfel)0; r.radiance = v_radiance; r.normal = v_normal; r.position = v_position; r.radius = v_radius; return r; }
