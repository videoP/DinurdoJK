// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"











static const int SURFACE_LDS_RADIUS = 5;
static const int SURFACE_LDS_SIDE = 18; 



groupshared float2 surface_hd[324];

groupshared float2 surface_velocity[100];
#include "djk_shared/helpers__surface_masked_8730197daa8c.slang"



