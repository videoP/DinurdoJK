







static const float wp_naval_ocean_spray_haze_PI = 3.141592653589793;

static const float wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY = 0.75;

static const float wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE = 0.55;
#include "atmosphere__wp_naval_ocean_spray_haze_spray_column_5e2ad802f854.slang"








static const float wp_naval_ocean_rain_TAU = 6.283185307179586;

static const float wp_naval_ocean_rain_RAIN_SLOPE_VARIANCE = 0.02;

static const float wp_naval_ocean_rain_RESOLVED_SHARE = 0.6;

static const float wp_naval_ocean_rain_RING_SPEED = 0.24;
#include "water__wp_naval_ocean_rain_RainSurface_738fa1844d20.slang"

static const float wp_naval_ocean_point_lights_NEAREST = 1.0;


static const float wp_naval_ocean_point_lights_NO_GLINT = 40.0;


static const float wp_naval_ocean_point_lights_FAINT = 1e-3;


static const int wp_naval_ocean_point_lights_SEEN_STEPS = 16;
static const int wp_naval_ocean_point_lights_SEEN_BATCH = 4;


static const float wp_naval_ocean_point_lights_SEEN_RISE = 5.0;

static const float wp_naval_ocean_point_lights_SEEN_CLEARANCE = 4.0;

static const float wp_naval_ocean_point_lights_SEEN_BIAS = 0.5;



static const float wp_naval_ocean_point_lights_SEEN_DEPTH = 30.0;
static const float wp_naval_ocean_point_lights_SEEN_DEPTH_SHARE = 0.05;
#include "lighting__wp_naval_ocean_point_lights_LightShares_7c3363f765cb.slang"









static const float wp_naval_aerial_volume_AERIAL_SLICES = 32.0;
static const float wp_naval_aerial_volume_AERIAL_NEAR = 20.0;
static const float wp_naval_aerial_volume_AERIAL_FAR = 450000.0;
#include "atmosphere__wp_naval_aerial_volume_AerialSample_b68794d8c51e.slang"







static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;
#include "lighting__wp_naval_ocean_underwater_ray_water_light_380f7e02f2fd.slang"












static const float wp_naval_ocean_foam_PI = 3.141592653589793;
static const float wp_naval_ocean_foam_FOAM_TEXELS = 256.0;
static const float wp_naval_ocean_foam_FOAM_ANISOTROPY = 8.0;

static const float wp_naval_ocean_foam_FOAM_TILE = 40.0;
static const float wp_naval_ocean_foam_STREAK_SCALE = 0.5;
static const float wp_naval_ocean_foam_STREAK_STRETCH = 2.5;

static const float wp_naval_ocean_foam_BAND_NEAR = 4.0;
static const float wp_naval_ocean_foam_BAND_FAR = 6.3922453019264;
static const float wp_naval_ocean_foam_BAND_STRETCH = 2.0;
static const float wp_naval_ocean_foam_BAND_WARP_CELL = 600.0;
static const float wp_naval_ocean_foam_BAND_WARP_ALONG = 100.0;
static const float wp_naval_ocean_foam_BAND_WARP_ACROSS = 80.0;
static const float wp_naval_ocean_foam_WINDROW_GATHER = 0.35;
static const float wp_naval_ocean_foam_WINDROW_PEAK = 0.4;
static const float wp_naval_ocean_foam_WINDROW_STREAKING = 0.3;
static const float wp_naval_ocean_foam_WINDROW_EDGE = 0.35;
static const float wp_naval_ocean_foam_RESIDUE_EDGE = 0.35;

static const float wp_naval_ocean_foam_DETAIL_SCALE = 4.7;
static const float wp_naval_ocean_foam_DETAIL_TURN = 1.1;
static const float wp_naval_ocean_foam_DETAIL_GAIN = 0.3;
static const float wp_naval_ocean_foam_FOAM_BLUR_START = 4.0;
static const float wp_naval_ocean_foam_FOAM_BLUR_END = 24.0;


static const float wp_naval_ocean_foam_FOAM_ALBEDO = 0.7;
static const float wp_naval_ocean_foam_FOAM_WRAP = 0.5;
static const float wp_naval_ocean_foam_FOAM_SUN = 0.55;
static const float wp_naval_ocean_foam_FOAM_GLOSS = 0.5;


static const float wp_naval_ocean_foam_CORE_START = 0.45;
static const float wp_naval_ocean_foam_CORE_FULL = 1.4;
static const float wp_naval_ocean_foam_CORE_COVER = 0.8;
static const float wp_naval_ocean_foam_CORE_EDGE = 0.2;

static const float wp_naval_ocean_foam_CORE_TORN = 0.45;

static const float wp_naval_ocean_foam_CORE_THIN = 0.4;
static const float wp_naval_ocean_foam_PATCH_GONE = 0.01;
static const float wp_naval_ocean_foam_PATCH_SOFT = 0.5;
static const float wp_naval_ocean_foam_PATCH_FULL = 0.35;
static const float wp_naval_ocean_foam_RESIDUE_SPARSE = 0.22;
static const float wp_naval_ocean_foam_RESIDUE_COVER = 0.62;
static const float wp_naval_ocean_foam_RESIDUE_FAINT = 0.15;
static const float wp_naval_ocean_foam_RESIDUE_DENSE = 0.6;



static const float wp_naval_ocean_foam_THIN_FOAM_PATH = 1.4;
static const float wp_naval_ocean_foam_THIN_FOAM_TINT = 0.75;
static const float wp_naval_ocean_foam_RESIDUE_STREAKING = 0.55;
static const float wp_naval_ocean_foam_RESIDUE_DIM = 0.7;
static const float wp_naval_ocean_foam_DENSE_OPACITY = 0.97;
static const float wp_naval_ocean_foam_THIN_OPACITY = 0.08;
static const float wp_naval_ocean_foam_THIN_LOW = 0.16;
static const float wp_naval_ocean_foam_THIN_HIGH = 0.3;
static const float wp_naval_ocean_foam_CREASE_LIGHT = 0.62;
static const float wp_naval_ocean_foam_CREASE_LOW = 0.3;
static const float wp_naval_ocean_foam_CREASE_HIGH = 0.8;
static const float wp_naval_ocean_foam_EMBOSS_GAIN = 1.5;
static const float wp_naval_ocean_foam_EMBOSS_METRES = 0.3;
static const float wp_naval_ocean_foam_FLECK_START = 1.5;
static const float wp_naval_ocean_foam_FLECK_END = 4.0;
static const float wp_naval_ocean_foam_FAR_START = 8.0;
static const float wp_naval_ocean_foam_FAR_END = 20.0;
static const float wp_naval_ocean_foam_WHITECAP_DEPTH = 3.0;

static const float wp_naval_ocean_foam_WHITECAP_FACE = 0.4;
static const float wp_naval_ocean_foam_WHITECAP_LENGTH = 8.0;
static const float wp_naval_ocean_foam_LINE_START = 20.0;
static const float wp_naval_ocean_foam_LINE_END = 60.0;
static const float wp_naval_ocean_foam_AREA_OPACITY = 0.26;
static const float wp_naval_ocean_foam_GATHERED_LEAST = 0.3;
static const float wp_naval_ocean_foam_GATHERED_MOST = 2.2;
static const float wp_naval_ocean_foam_GATHERED_MEAN = 1.12;
static const float wp_naval_ocean_foam_BUBBLE_START = 0.12;
static const float wp_naval_ocean_foam_BUBBLE_FULL = 0.7;
static const float wp_naval_ocean_foam_WHITECAP_BUBBLES = 0.2;
static const float wp_naval_ocean_foam_BUBBLE_STRENGTH = 0.6;
static const float wp_naval_ocean_foam_BUBBLE_ALBEDO = 0.42;
static const float wp_naval_ocean_foam_BUBBLE_PATH = 2.6;
static const float wp_naval_ocean_foam_AERATED_MATTE = 0.6;
static const float wp_naval_ocean_foam_WAKE_BUBBLES = 0.6;

static const float wp_naval_ocean_foam_CHURN_START = 0.0;
static const float wp_naval_ocean_foam_CHURN_FULL = 1.0;
static const float wp_naval_ocean_foam_CHURN_EDGE = 0.3;

static const float wp_naval_ocean_foam_CHURN_DENSE_COVER = 0.78;

static const float wp_naval_ocean_foam_CHURN_LACE_COVER = 0.62;
static const float wp_naval_ocean_foam_CHURN_LACE_OPACITY = 0.55;

static const float wp_naval_ocean_foam_CHURN_THIN = 0.4;
#include "water__wp_naval_ocean_foam_DENSE_MEAN_1df98ff75f7c.slang"
