uint djk_count_legacy_dlight_surface_masks() { uint count,stride; legacy_dlight_surface_masks.GetDimensions(count,stride); return count; }

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
