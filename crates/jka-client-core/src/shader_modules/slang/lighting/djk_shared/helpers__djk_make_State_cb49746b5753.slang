
State djk_make_State(uint v_ray_offset, uint v_ray_count, uint v_properties, float v_max_inconsistency) { State r = (State)0; r.ray_offset = v_ray_offset; r.ray_count = v_ray_count; r.properties = v_properties; r.max_inconsistency = v_max_inconsistency; return r; }
