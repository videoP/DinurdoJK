#include "water__wp_naval_ocean_foam_foam_opacity_1018dfb8ad44.slang"

static const float wp_naval_ocean_foam_TEAR_GAIN = 2.6;
#include "water__wp_naval_ocean_foam_foam_tear_3a25072772f7.slang"





static const float wp_naval_ocean_foam_STREAK_FROM = 0.08;
static const float wp_naval_ocean_foam_STREAK_FULL = 0.6;
static const float wp_naval_ocean_foam_STREAK_COVER = 0.7;
static const float wp_naval_ocean_foam_STREAK_OPACITY = 0.85;
static const float wp_naval_ocean_foam_STREAK_THIN = 0.3;
static const float wp_naval_ocean_foam_STREAK_EDGE = 0.25;
static const float wp_naval_ocean_foam_STREAK_LACE = 0.45;

static const float wp_naval_ocean_foam_STREAK_BROKEN = 0.35;

static const float wp_naval_ocean_foam_STREAK_TEAR_STRETCH = 6.0;
#include "water__wp_naval_ocean_foam_gale_streaks_e3e2887f917f.slang"
#include "water__wp_naval_ocean_water_properties_water_beam_b4469c2716e9.slang"
#include "helpers__float3_6f9d2a6205b8.slang"
static const float wp_naval_ocean_water_body_LEE_G0 = 0.089;
static const float wp_naval_ocean_water_body_LEE_G1 = 0.125;
static const float wp_naval_ocean_water_body_INTERNAL_RETURN = 1.7;

static const float wp_naval_ocean_water_body_SKY_FRESNEL = 0.066;
static const float wp_naval_ocean_water_body_REFRACTION_SQUARED = 1.776889;

static const float wp_naval_ocean_water_body_MEAN_COSINE = 0.85;

static const float wp_naval_ocean_water_body_SUBMERGED_LIGHT = 0.97;
#include "water__wp_naval_ocean_water_body_subsurface_reflectance_1fa72b9b96ec.slang"
#include "water__wp_naval_ocean_mx_noise_mx_rotl_57930cde9933.slang"
#include "water__wp_naval_ocean_mx_noise_mx_bjfinal_243d20eae853.slang"
static const int wp_naval_ocean_wake_TILE_COUNT = 64;
static const float wp_naval_ocean_wake_WAKE_EXTENT = 1536.0;
static const float wp_naval_ocean_wake_SLICK_EXTENT = 4096.0;
static const float wp_naval_ocean_wake_EDGE_FADE = 0.03;
static const int wp_naval_ocean_wake_BOW_SLOTS = 8;
static const float wp_naval_ocean_wake_TAU = 6.283185307179586;

static const int wp_naval_ocean_wake_PROFILE_STATIONS = 32;
static const int wp_naval_ocean_wake_PROFILE_LEVELS = 7;
static const float wp_naval_ocean_wake_PROFILE_LEVEL_STEP = 2.0;
static const float wp_naval_ocean_wake_PROFILE_LOWEST = -6.0;
static const int wp_naval_ocean_wake_HULL_PROFILE = 7;
static const int wp_naval_ocean_wake_HULL_STRIDE = 263;
#include "water__wp_naval_ocean_wake_Wake_2a7ada6ccdc9.slang"


static const float wp_naval_ocean_wake_MESH_REACH = 4096.0;
#include "water__wp_naval_ocean_wake_mesh_spacing_1f74a5047653.slang"


static const float wp_naval_ocean_wake_CLIMB_LEAD = 0.15;
static const float wp_naval_ocean_wake_HEAP_REACH = 0.07;
static const float wp_naval_ocean_wake_HEAP_WIDTH = 0.2;
static const float wp_naval_ocean_wake_HEAP_SPREAD = 0.12;


static const float wp_naval_ocean_wake_CREST_INNER = 2.2;


static const float wp_naval_ocean_wake_CREST_TROUGH = 0.25;
static const float wp_naval_ocean_wake_CREST_TROUGH_INBOARD = 3.2;


static const float wp_naval_ocean_wake_BOW_RESIDUE_LENGTH = 0.16;
static const float wp_naval_ocean_wake_BOW_RESIDUE = 0.75;
static const float wp_naval_ocean_wake_BOW_RESIDUE_YOUNG = 0.7;

static const float wp_naval_ocean_wake_BOW_TEAR = 0.45;
static const float wp_naval_ocean_wake_BOW_LACE_TEAR = 1.0;







static const float wp_naval_ocean_wake_CUSP_T = 0.35355339;
static const float wp_naval_ocean_wake_CUSP_ZETA = 1.9645;
static const float wp_naval_ocean_wake_CUSP_LINE = 1.0;
static const float wp_naval_ocean_wake_CUSP_LINE_WIDTH = 1.2;

static const float wp_naval_ocean_wake_CUSP_LINE_GAIN = 1.15;


static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS = 0.12;



static const float wp_naval_ocean_wake_CUSP_INTERIOR_FROM = 6.0;
static const float wp_naval_ocean_wake_CUSP_INTERIOR_TO = 9.0;


static const float wp_naval_ocean_wake_KELVIN_FINEST = 0.6;
static const float wp_naval_ocean_wake_KELVIN_ROUGHNESS_PATCH = 180.0;
#include "water__wp_naval_ocean_wake_entrance_breadth_5cf09db476f9.slang"



static const float wp_naval_ocean_wake_TRACK_RANGE = 1.3;
static const float wp_naval_ocean_wake_TRACK_ZERO = 0.1;
#include "water__wp_naval_ocean_wake_track_coordinate_163f71afdc61.slang"



static const float wp_naval_ocean_wake_YOUNG_START = 0.45;
static const float wp_naval_ocean_wake_YOUNG_FULL = 0.85;

static const float wp_naval_ocean_wake_YOUNG_STREAKS = 0.35;

static const float wp_naval_ocean_wake_STREAKS_ACROSS = 9.0;
static const float wp_naval_ocean_wake_STREAK_LENGTH = 0.45;


static const float wp_naval_ocean_wake_CORE_COVER = 0.6;
static const float wp_naval_ocean_wake_CORE_WIDTH = 0.32;
static const float wp_naval_ocean_wake_LACE_COVER = 0.1;
static const float wp_naval_ocean_wake_EDGE_AT = 0.9;
static const float wp_naval_ocean_wake_EDGE_WIDTH = 0.09;
static const float wp_naval_ocean_wake_EDGE_COVER = 0.3;

static const float wp_naval_ocean_wake_YOUNG_SIDES = 0.5;

static const float wp_naval_ocean_wake_RESIDUAL_COVER = 0.16;

static const float wp_naval_ocean_wake_EDGE_WANDER = 0.4;
static const float wp_naval_ocean_wake_RESIDUAL_WIDTH = 0.22;


static const float wp_naval_ocean_wake_WAKE_TEAR = 0.3;


static const float wp_naval_ocean_wake_BUBBLES_INSIDE = 0.3;
static const float wp_naval_ocean_wake_OLD_BUBBLES = 0.4;

static const float wp_naval_ocean_wake_SPLASH_YOUNG = 0.7;


static const float wp_naval_ocean_wake_SPLASH_MOTTLE = 2.8;
static const float wp_naval_ocean_wake_SPLASH_THINNEST = 0.3;
#include "water__wp_naval_ocean_wake_wake_streaks_75306dddf885.slang"
static const float wp_naval_ocean_wake_PI = 3.141592653589793;

static const float wp_naval_ocean_wake_SHELTER_FADE = 3.0;
static const float wp_naval_ocean_wake_SHELTER_REACH = 5.0;

static const float wp_naval_ocean_wake_MIRROR_EDGE = 0.02;
#include "water__wp_naval_ocean_wake_side_top_c17a7c8bbf12.slang"



static const float wp_naval_ocean_wake_HULL_ALBEDO = 0.3;
static const float wp_naval_ocean_wake_SIDE_SKY = 0.5;
static const float wp_naval_ocean_wake_SIDE_SUN = 1.0;
#include "water__wp_naval_ocean_wake_HullShelter_4c3a7169653a.slang"
#include "water__wp_naval_ocean_waves_WaveUniforms_48fe4a444ce3.slang"
#include "helpers__declarations_31d791f6f38b.slang"

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;
#include "water__wp_naval_ocean_waves_field_uv_725645cc83fa.slang"
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;
#include "water__wp_naval_ocean_waves_Scatter_d4360ec9dea8.slang"
#include "water__wp_naval_ocean_waves_scatter_95f14e565a9e.slang"
#include "water__wp_naval_ocean_waves_Copies_c613f5d6c2e5.slang"
static const float wp_naval_ocean_waves_SHORE_DEEP = 1.0e4;
static const float wp_naval_ocean_waves_SHORE_OPEN_KM = 100.0;

static const float wp_naval_ocean_waves_SHORE_FETCH_LEAST_KM = 0.05;
static const float wp_naval_ocean_waves_SHORE_FETCH_LAST = 15.0;


static const float wp_naval_ocean_waves_SURF_GRAVITY = 9.81;
static const float wp_naval_ocean_waves_SURF_GENTLEST = 0.005;
static const float wp_naval_ocean_waves_SURF_TEAR = 22.0;

static const float wp_naval_ocean_waves_SURF_RESIDUE = 0.3;


static const float wp_naval_ocean_waves_SURF_LINE_MEAN = 0.434;
static const float wp_naval_ocean_waves_SURF_TORN_MEAN = 0.65;
#include "water__wp_naval_ocean_waves_shore_inside_50c1314d0d7e.slang"
#include "helpers__declarations_3983ebfd09da.slang"


static const int wp_naval_ocean_screen_reflection_REFINEMENTS = 8;

static const int wp_naval_ocean_screen_reflection_SEARCHES = 3;

static const int wp_naval_ocean_screen_reflection_MARCH_BATCH = 4;

static const uint wp_naval_ocean_screen_reflection_REFLECTION_TILE = 16u;

static const float wp_naval_ocean_screen_reflection_THICKNESS = 0.02;

static const float wp_naval_ocean_screen_reflection_SUBMERGED = 0.5;


static const float wp_naval_ocean_screen_reflection_WATERLINE_BELOW = 0.05;
static const float wp_naval_ocean_screen_reflection_WATERLINE_ABOVE = 0.35;

static const float wp_naval_ocean_screen_reflection_WATERLINE_SPACING = 0.5;

static const float wp_naval_ocean_screen_reflection_EDGE = 0.06;

static const float wp_naval_ocean_screen_reflection_SMEAR_LIMIT = 0.04;




static const float wp_naval_ocean_screen_reflection_SMEAR_SLACK = 0.5;
static const float wp_naval_ocean_screen_reflection_SMEAR_TILT = 0.1;
static const float wp_naval_ocean_screen_reflection_SMEAR_DEPTH = 0.005;

static const float wp_naval_ocean_screen_reflection_SMEAR_LOWEST = -0.2;
static const float wp_naval_ocean_screen_reflection_SMEAR_HIGHEST = 1.3;
#include "water__wp_naval_ocean_screen_reflection_ScreenReflection_d625ff1fa934.slang"
#include "water__wp_naval_ocean_screen_reflection_screen_space_reflection_a6beb98e1019.slang"
#include "water__wp_naval_ocean_reflection_WATER_F0_6b4b9558281a.slang"
static const float wp_naval_ocean_reflection_PI = 3.141592653589793;

static const float wp_naval_ocean_reflection_COX_MUNK_ALONG = 3.16e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS = 1.92e-3;
static const float wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM = 3e-3;

static const float wp_naval_ocean_reflection_FOOTPRINT = 0.25;
static const float wp_naval_ocean_reflection_FOOTPRINT_LIMIT = 0.1;

static const float wp_naval_ocean_reflection_SUN_DISC_VARIANCE = 9.37890625e-6;

static const float wp_naval_ocean_reflection_TAP_BLUR = 0.5;
static const float wp_naval_ocean_reflection_TAP_SPREAD = 0.3;

static const float wp_naval_ocean_reflection_TRACE_BELOW = 1.0;
#include "water__wp_naval_ocean_reflection_schlick_60a843ce1d03.slang"
