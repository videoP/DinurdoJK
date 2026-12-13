
HitSurface djk_make_HitSurface(float3 v_position, float3 v_normal, float3 v_albedo, float3 v_emission, bool v_valid, bool v_backface) { HitSurface r = (HitSurface)0; r.position = v_position; r.normal = v_normal; r.albedo = v_albedo; r.emission = v_emission; r.valid = v_valid; r.backface = v_backface; return r; }
