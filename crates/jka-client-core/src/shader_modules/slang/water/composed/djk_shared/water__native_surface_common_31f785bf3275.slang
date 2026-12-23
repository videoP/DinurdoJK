#include "water__crest_transmission_c7a130adbde3.slang"
#include "atmosphere__apply_fog_ac2e85445eb4.slang"






static const float WATER_F0 = 0.02;
static const float WATER_IOR = 1.333;

static const float WINDOW_GAIN = WATER_IOR * WATER_IOR;

static const float MIRRORED_DEEP = 1.0e4;




static const float FOAM_BELOW_LIGHT = 0.4;
static const float FOAM_BELOW_TINT = 0.4;
static const float FOAM_BELOW_DENSE = 0.5;
static const float FOAM_BELOW_THIN = 0.25;
static const float FOAM_BELOW_BUBBLES = 0.75;
#include "lighting__water_fresnel_41ea682637c4.slang"
