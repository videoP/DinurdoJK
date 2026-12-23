
TaaResolve djk_make_TaaResolve(float3 v_color, float v_history_confidence) { TaaResolve r = (TaaResolve)0; r.color = v_color; r.history_confidence = v_history_confidence; return r; }

TaaFragmentOut djk_make_TaaFragmentOut(float4 v_display, float4 v_history) { TaaFragmentOut r = (TaaFragmentOut)0; r.display = v_display; r.history = v_history; return r; }
