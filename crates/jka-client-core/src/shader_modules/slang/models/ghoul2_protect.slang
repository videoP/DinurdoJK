// Protect and Absorb on GPU-skinned bodies. Separate from ghoul2_skin.slang so
// it does not change the shader cache of ordinary players.
#define DJK_MODEL_SKINNED 1
#define DJK_MODEL_ENCODED 0
#define DJK_MODEL_GLASS 0
#include "djk_shared/model_surface_family.slang"
#include "djk_shared/force_protect.slang"
