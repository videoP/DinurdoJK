// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
#include "generated_abi.slang"
#include "rt_bindings_g2.slang"
#include "rt_local_rate_base.slang"
#define ENABLE_MAP_LIGHT_SIMULATION (rt_shadow_settings.flags.z != 0u)
#include "rt_core_scalar.slang"
#undef ENABLE_MAP_LIGHT_SIMULATION
