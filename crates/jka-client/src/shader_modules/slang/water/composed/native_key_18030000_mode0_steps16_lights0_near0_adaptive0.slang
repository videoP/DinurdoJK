// WP04 source candidate, offline assembled before translation.
// Source-key specialization: cost mask, pixel scale, reflection steps, light and pass selection; no runtime superset branch
#include "../translated/wp04_compat.slang"








static const float wp_naval_ocean_spray_haze_PI = 3.141592653589793;

static const float wp_naval_ocean_spray_haze_SPRAY_ASYMMETRY = 0.75;

static const float wp_naval_ocean_spray_haze_SPRAY_SKY_SHARE = 0.55;
#include "djk_shared/atmosphere__wp_naval_ocean_spray_haze_spray_column_5e2ad802f854.slang"








static const float wp_naval_ocean_rain_TAU = 6.283185307179586;

static const float wp_naval_ocean_rain_RAIN_SLOPE_VARIANCE = 0.02;

static const float wp_naval_ocean_rain_RESOLVED_SHARE = 0.6;

static const float wp_naval_ocean_rain_RING_SPEED = 0.24;
#include "djk_shared/water__wp_naval_ocean_rain_RainSurface_738fa1844d20.slang"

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
#include "djk_shared/lighting__wp_naval_ocean_point_lights_LightShares_7c3363f765cb.slang"









static const float wp_naval_aerial_volume_AERIAL_SLICES = 32.0;
static const float wp_naval_aerial_volume_AERIAL_NEAR = 20.0;
static const float wp_naval_aerial_volume_AERIAL_FAR = 450000.0;
#include "djk_shared/atmosphere__wp_naval_aerial_volume_AerialSample_b68794d8c51e.slang"







static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;

static const float wp_naval_ocean_underwater_ray_FORWARD = 0.55;

static const float wp_naval_ocean_underwater_ray_SUNLIT = 0.45;
#include "djk_shared/lighting__wp_naval_ocean_underwater_ray_water_light_380f7e02f2fd.slang"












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
#include "djk_shared/water__wp_naval_ocean_foam_DENSE_MEAN_1df98ff75f7c.slang"
#include "djk_shared/water__wp_naval_ocean_foam_foam_blur_ef13b59e80a6.slang"
#include "djk_shared/water__wp_naval_ocean_foam_foam_opacity_1018dfb8ad44.slang"

static const float wp_naval_ocean_foam_TEAR_GAIN = 2.6;
#include "djk_shared/water__wp_naval_ocean_foam_foam_tear_3a25072772f7.slang"





static const float wp_naval_ocean_foam_STREAK_FROM = 0.08;
static const float wp_naval_ocean_foam_STREAK_FULL = 0.6;
static const float wp_naval_ocean_foam_STREAK_COVER = 0.7;
static const float wp_naval_ocean_foam_STREAK_OPACITY = 0.85;
static const float wp_naval_ocean_foam_STREAK_THIN = 0.3;
static const float wp_naval_ocean_foam_STREAK_EDGE = 0.25;
static const float wp_naval_ocean_foam_STREAK_LACE = 0.45;

static const float wp_naval_ocean_foam_STREAK_BROKEN = 0.35;

static const float wp_naval_ocean_foam_STREAK_TEAR_STRETCH = 6.0;
#include "djk_shared/water__wp_naval_ocean_foam_gale_streaks_e3e2887f917f.slang"
#include "djk_shared/water__wp_naval_ocean_water_properties_water_beam_b4469c2716e9.slang"
#include "djk_shared/helpers__float3_6f9d2a6205b8.slang"
static const float wp_naval_ocean_water_body_LEE_G0 = 0.089;
static const float wp_naval_ocean_water_body_LEE_G1 = 0.125;
static const float wp_naval_ocean_water_body_INTERNAL_RETURN = 1.7;

static const float wp_naval_ocean_water_body_SKY_FRESNEL = 0.066;
static const float wp_naval_ocean_water_body_REFRACTION_SQUARED = 1.776889;

static const float wp_naval_ocean_water_body_MEAN_COSINE = 0.85;

static const float wp_naval_ocean_water_body_SUBMERGED_LIGHT = 0.97;
#include "djk_shared/water__wp_naval_ocean_water_body_subsurface_reflectance_1fa72b9b96ec.slang"
#include "djk_shared/water__wp_naval_ocean_mx_noise_mx_rotl_57930cde9933.slang"
#include "djk_shared/water__wp_naval_ocean_mx_noise_mx_bjfinal_243d20eae853.slang"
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
#include "djk_shared/water__wp_naval_ocean_wake_Wake_2a7ada6ccdc9.slang"


static const float wp_naval_ocean_wake_MESH_REACH = 4096.0;
#include "djk_shared/water__wp_naval_ocean_wake_mesh_spacing_1f74a5047653.slang"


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
#include "djk_shared/water__wp_naval_ocean_wake_entrance_breadth_5cf09db476f9.slang"



static const float wp_naval_ocean_wake_TRACK_RANGE = 1.3;
static const float wp_naval_ocean_wake_TRACK_ZERO = 0.1;
#include "djk_shared/water__wp_naval_ocean_wake_track_coordinate_163f71afdc61.slang"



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
#include "djk_shared/water__wp_naval_ocean_wake_wake_streaks_75306dddf885.slang"
static const float wp_naval_ocean_wake_PI = 3.141592653589793;

static const float wp_naval_ocean_wake_SHELTER_FADE = 3.0;
static const float wp_naval_ocean_wake_SHELTER_REACH = 5.0;

static const float wp_naval_ocean_wake_MIRROR_EDGE = 0.02;
#include "djk_shared/water__wp_naval_ocean_wake_side_top_c17a7c8bbf12.slang"



static const float wp_naval_ocean_wake_HULL_ALBEDO = 0.3;
static const float wp_naval_ocean_wake_SIDE_SKY = 0.5;
static const float wp_naval_ocean_wake_SIDE_SUN = 1.0;
#include "djk_shared/water__wp_naval_ocean_wake_HullShelter_4c3a7169653a.slang"
#include "djk_shared/water__wp_naval_ocean_waves_WaveUniforms_48fe4a444ce3.slang"
#include "djk_shared/helpers__declarations_31d791f6f38b.slang"

static const float wp_naval_ocean_waves_PI = 3.141592653589793;
static const uint wp_naval_ocean_waves_GROUP_SEED = 101u;
static const float wp_naval_ocean_waves_GROUP_EDGE = 0.06;

static const float wp_naval_ocean_waves_OLDEST = 6.0;

static const int wp_naval_ocean_waves_INVERSION_STEPS = 6;
static const float wp_naval_ocean_waves_INVERSION_DAMPING = 0.7;
#include "djk_shared/water__wp_naval_ocean_waves_field_uv_725645cc83fa.slang"
static const uint wp_naval_ocean_waves_SCATTER_SEED = 211u;
static const float wp_naval_ocean_waves_SCATTER_FLOOR = 0.02;
#include "djk_shared/water__wp_naval_ocean_waves_Scatter_d4360ec9dea8.slang"
#include "djk_shared/water__wp_naval_ocean_waves_scatter_95f14e565a9e.slang"
#include "djk_shared/water__wp_naval_ocean_waves_Copies_c613f5d6c2e5.slang"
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
#include "djk_shared/water__wp_naval_ocean_waves_shore_inside_50c1314d0d7e.slang"
#include "djk_shared/helpers__declarations_3983ebfd09da.slang"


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
#include "djk_shared/water__wp_naval_ocean_screen_reflection_ScreenReflection_d625ff1fa934.slang"
#include "djk_shared/water__wp_naval_ocean_screen_reflection_screen_space_reflection_a6beb98e1019.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_WATER_F0_6b4b9558281a.slang"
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
#include "djk_shared/water__wp_naval_ocean_reflection_schlick_60a843ce1d03.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_footprint_variance_d76ee04a3397.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_wind_variances_ed431c37610c.slang"


static const float wp_naval_ocean_reflection_GLINT_FACETS = 400.0;

static const float wp_naval_ocean_reflection_GLINT_DISC_SLOPES = 1.17e-4;

static const float wp_naval_ocean_reflection_GLINT_TWINKLE = 4.0;
static const float wp_naval_ocean_reflection_GLINT_HOLD = 0.6;

static const float wp_naval_ocean_reflection_GLINT_DENSE = 4096.0;
static const float wp_naval_ocean_reflection_GLINT_FEWEST = 1e-5;

static const float wp_naval_ocean_reflection_GLINT_FADE_START = 0.1;
static const float wp_naval_ocean_reflection_GLINT_FADE_END = 0.4;
#include "djk_shared/water__wp_naval_ocean_reflection_glint_cell_ec333e9a82e6.slang"
#include "djk_shared/water__wp_naval_ocean_sky_environment_SkyEnvironment_a68f4d5b9ef2.slang"


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/water__wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE_f9d6fb2a706a.slang"
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_a324fb0cb68e.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "djk_shared/water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
#include "djk_shared/shadows__wp_naval_clouds_shadow_CloudShadow_4cb54237c5c4.slang"
static const float wp_naval_clouds_shadow_EDGE = 0.15;

static const float wp_naval_clouds_shadow_FLOOR = 0.0;
#include "djk_shared/shadows__wp_naval_clouds_shadow_shadow_uv_dcb93228c864.slang"
#include "djk_shared/interface__wp_naval_motion_CameraMotion_9e4df9d411d8.slang"
#include "djk_shared/shadows__wp_naval_shadow_ShadowMap_a34f9d658b22.slang"
static const uint wp_naval_shadow_SHADOW_LAND_FIRST = 5u;



static const let wp_naval_shadow_SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint wp_naval_shadow_SHADOW_HELD = 3u;
#include "djk_shared/shadows__wp_naval_shadow_Shadows_5dbf3c31842b.slang"
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;
#include "djk_shared/shadows__wp_naval_shadow_shadows_enabled_a272ded7fc43.slang"




static const float wp_naval_shadow_SHADOW_FILTER_SCALE = 1.5;
#include "djk_shared/shadows__wp_naval_shadow_shadow_bspline_2c2f54335d9f.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "djk_shared/interface__Surface_21459af7fa38.slang"
[[vk::binding(1, 1)]] Texture2D<float4> foam_map : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState foam_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(11, 1)]] Texture2D<float4> cloud_map : register(t11, space1);
[[vk::binding(12, 1)]] SamplerState cloud_sampler : register(s12, space1);
#include "djk_shared/helpers__declarations_414f17d2753f.slang"

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
#include "djk_shared/helpers__declarations_8bef2276b0df.slang"
#include "djk_shared/water__jka_crest_scale_from_bounds_c6e09f897bed.slang"
#include "djk_shared/water__jka_crest_jacobian_3cee7680caa6.slang"
#include "djk_shared/interface__JkaHybridSwell_b783b784b45a.slang"
#include "djk_shared/helpers__jka_player_interaction_a1ee41957ec1.slang"
#include "djk_shared/helpers__jka_hybrid_raw_displacement_01026ac97997.slang"


static const int CASCADES = 3;

static const int REFLECTION_STEPS = 16;
static const float ANISOTROPY = 16.0;

static const float GATE_NONE = -1.0;
static const float GATE_FULL = 0.75;
static const float FOAM_JACOBIAN_MIN = 0.35;
static const float FOAM_JACOBIAN_MAX = 2.5;

static const float CREST_SPREAD = 4.0;
static const float CROSS_SPREAD = 1.5;
static const float MIN_JACOBIAN = 0.1;
static const float SETTLE_START = 0.4;
static const float SETTLE_FULL = 0.1;

static const float STATS_START = 0.2;

static const float GUST_SUM_DEVIATION = 0.2759270;
static const float GUST_TOTAL_WEIGHT = 1.6625;
static const float GUST_FADE_START = 0.12;
static const float GUST_FADE_END = 0.35;

static const float GLITTER_KNEE = 0.25;

static const float GLINT_PEAK = 1.0;



static const float LAMP_KNEE_FLOOR = 0.78;



static const float LAMP_SEEN_LEAST = 1e-4;
static const float LAMP_SEEN_SHARE = 0.03;

static const float CLOUD_SHADOW_FLOOR = 0.0;
static const float SHORE_DEPTH = 0.8;

static const float STREAK_PATCH_ALONG = 170.0;
static const float STREAK_PATCH_ACROSS = 55.0;
static const float SHORE_EDGE = 0.3;

static const float SURF_EDGE = 0.3;

static const float SHORE_COVER = 0.4;
static const float SHORE_TEAR_SCALE = 4.0;

static const float SHORE_HULL = 0.85;
#include "djk_shared/interface__VertexIn_5e0c96de9d8b.slang"


static const float SKIRT_ROWS = 6.0;
static const float BEYOND_DEPTH = 0.995;

static const float OPEN_DEEP = 1.0e4;

static const float CREST_BEYOND = 20.0;

static const float FAN_BLOCK_ROWS = 32.0;
#include "djk_shared/interface__vertex_c3d82498283d.slang"
#include "djk_shared/interface__gust_gain_5b5e00df4af5.slang"

struct WaveSample {
    float3 jka_normal;
    float jka_raw_jacobian;
    float2 slope;
    float jacobian;
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float slope_variance;
    float unresolved_variance;
    float2 breakers;
};WaveSample wave_surface(float2 xz, float calm, float2 at) {
    
    let ddx = ddx(xz);
    let ddy = ddy(xz);
    let across = length(ddx);
    let down = length(ddy);
    let footprint = max(min(across, down), max(across, down) / ANISOTROPY);
    let wide = max(across, down);
    let wind = wp_naval_ocean_waves_waves.wind.xy;
    let crestward = float2(-wind.y, wind.x);
    let grazing = smoothstep(ANISOTROPY / 2.0, ANISOTROPY, wide / max(min(across, down), 1e-6));
    let gain = gust_gain(xz, wide);
    let top = wp_naval_ocean_waves_waves.info.x;
    let shore = wp_naval_ocean_waves_shore_at(xz);
    
    var hulls = wp_naval_ocean_waves_HullSurface(float2(0.0), float3(0.0), float2(0.0), 0.0);
    if (wp_naval_ocean_waves_hull_sea_active()) {
        hulls = wp_naval_ocean_waves_hull_surface(xz, at, footprint, shore);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var fresh = 0.0;
    var foam_soft = 0.0;
    var bubbles = 0.0;
    let still = 1.0 - calm;
    var variance = wp_naval_ocean_waves_waves.tail.x * still * gain;
    var unresolved = wp_naval_ocean_waves_waves.tail.y * still * gain;
    for (var i = 0; i < CASCADES; i++) {
        let tile = wp_naval_ocean_waves_waves.tile[i];
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        let level = log2(footprint * wp_naval_ocean_waves_waves.texels[i]);
        let detail = 1.0 - smoothstep(top - 1.0, top, level);
        if (detail > 0.0) {
        
        let statistical = (1.0 - smoothstep(SETTLE_FULL, STATS_START, wp_naval_ocean_waves_waves.slope_lengths[i] / max(wide, 1e-3))) * grazing;
        var read_derivatives = wp_naval_ocean_waves_Copies(float4(0.0), float4(0.0), float4(0.0));
        if (statistical < 1.0) {
            read_derivatives = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, ddx / tile, ddy / tile);
        }
        let read_extras = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, ddx / tile, ddy / tile);
        
        
        let kept = shore.scales[i];
        let derivatives = wp_naval_ocean_waves_mix_zero(read_derivatives, copies) * (kept * (1.0 - statistical));
        let means = wp_naval_ocean_waves_mix_mean(read_extras, copies) * float4(1.0, kept * kept, 1.0, kept * kept);
        let extras = float4(wp_naval_ocean_waves_mix_zero(read_extras, copies).x * (kept * (1.0 - statistical)), means.y, means.z, means.w);
        
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -(strain.x + strain.y) * wp_naval_ocean_waves_waves.gates[i]), 1.0);
        let shown = crests * wp_naval_ocean_waves_breaking_group(xz, extras.y, extras.w, i) * detail;
        foam = max(foam, extras.y * shown);
        fresh = max(fresh, extras.w * shown);
        
        let spread = float4(0.0);
        let spread_shown = crests * wp_naval_ocean_waves_breaking_group(xz, spread.y, spread.w, i) * detail;
        bubbles = max(bubbles, spread.w * spread_shown);
        foam_soft = max(foam_soft, spread.y * spread_shown);
        let roughened = 1.0 + (gain - 1.0) * wp_naval_ocean_waves_waves.gust_shares[i];
        let stilled = 1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i];
        slope += derivatives.xy * detail * stilled * sqrt(roughened);
        strain += float3(derivatives.zw, extras.x) * detail;
        let filtered = wp_naval_ocean_waves_mix_variance(read_extras, read_derivatives, copies);
        
        let share = wp_naval_ocean_waves_waves.slope_lengths[i] / max(wide, 1e-3);
        let settled = lerp(filtered, wp_naval_ocean_waves_waves.slopes[i] * max(1.0 - share * (1.0 - statistical), 0.0), (1.0 - smoothstep(SETTLE_FULL, SETTLE_START, share)) * grazing);
        let cascade_variance = lerp(wp_naval_ocean_waves_waves.slopes[i], settled, detail) * stilled * roughened * kept * kept;
        variance += cascade_variance;
        unresolved += cascade_variance;
        } else {
            let faded = wp_naval_ocean_waves_waves.slopes[i] * (1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i])
                * (1.0 + (gain - 1.0) * wp_naval_ocean_waves_waves.gust_shares[i]) * shore.scales[i] * shore.scales[i];
            variance += faded;
            unresolved += faded;
        }
        
        if (i == 0) {
            slope += hulls.slope * detail;
            strain += hulls.strain * detail;
        }
    }
    
    var jka_raw_jacobian = 1.0;
    if (jka_hybrid.breaker.x > 0.5) {
        
        
        slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
        let jka_raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
        if (jka_hybrid.breaker.x > 2.5) { jka_raw_jacobian = jka_crest_jacobian(jka_raw_strain); }
        strain = jka_raw_strain * jka_hybrid_crest_scale();
    }
    let xx = strain.x + 1.0;
    let zz = strain.y + 1.0;
    let cross_strain = strain.z;
    let jacobian = xx * zz - cross_strain * cross_strain;
    let world = float2(zz * slope.x - cross_strain * slope.y, xx * slope.y - cross_strain * slope.x) / max(jacobian, MIN_JACOBIAN);
    
    var ripple_slope = float2(0.0);
    var ripple_variance = 0.0;
    var ripple_unresolved = 0.0;
    if (CASCADES > 1) {
        let finest = CASCADES - 1;
        let ripple_level = max(log2(footprint * wp_naval_ocean_waves_waves.tail.w), 0.0);
        let ripple_shown = 1.0 - smoothstep(top - 1.0, top, ripple_level);
        let read = wp_sample(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, xz / wp_naval_ocean_waves_waves.tail.z + 0.5 / wp_naval_ocean_waves_waves.info.z, finest);
        let drawn = -max(1.0 - ripple_level / top, 0.0) * ripple_shown;
        let kept = shore.scales[finest];
        ripple_slope = read.xy * ripple_shown * still * sqrt(gain) * kept;
        ripple_variance = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.x) * drawn * still * gain * kept * kept;
        ripple_unresolved = min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.y) * drawn * still * gain * kept * kept;
    }
    
    let surf_cover = wp_naval_ocean_waves_surf_at(at, wide, footprint);
    bubbles = max(bubbles, surf_cover.x);
    
    let gathered = 1.0 / clamp(jacobian, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX);
    return WaveSample(
        float3(-(zz * slope.x - cross_strain * slope.y), jacobian,
            -(xx * slope.y - cross_strain * slope.x))
            - float3(ripple_slope.x + hulls.world.x, 0.0, ripple_slope.y + hulls.world.y) * jacobian,
        jka_raw_jacobian,
        world + ripple_slope + hulls.world,
        jacobian,
        foam * gathered,
        fresh * gathered,
        foam_soft * gathered,
        wp_naval_ocean_waves_waves.info.w * wp_naval_ocean_waves_shore_whitecaps(shore),
        bubbles,
        variance + ripple_variance + hulls.variance,
        unresolved + ripple_unresolved + hulls.variance,
        surf_cover,
    );
}
#include "djk_shared/water__crest_transmission_c7a130adbde3.slang"
#include "djk_shared/atmosphere__apply_fog_ac2e85445eb4.slang"






static const float WATER_F0 = 0.02;
static const float WATER_IOR = 1.333;

static const float WINDOW_GAIN = WATER_IOR * WATER_IOR;

static const float MIRRORED_DEEP = 1.0e4;




static const float FOAM_BELOW_LIGHT = 0.4;
static const float FOAM_BELOW_TINT = 0.4;
static const float FOAM_BELOW_DENSE = 0.5;
static const float FOAM_BELOW_THIN = 0.25;
static const float FOAM_BELOW_BUBBLES = 0.75;
#include "djk_shared/lighting__water_fresnel_41ea682637c4.slang"
#include "djk_shared/helpers__if_be4d22dc1b21.slang"
#include "djk_shared/helpers__wp_naval_motion_motion_response_8965efd8e64d.slang"
#include "djk_shared/atmosphere__jka_surface_legacy_fog_ca2edaeabd03.slang"
#include "djk_shared/water__JkaWaterBoundary_555c9bde7c66.slang"
#include "djk_shared/water__jka_water_is_admitted_exterior_207b43b5af21.slang"



static const float JKA_WATER_COVER_REACH = 2048.0;
#include "djk_shared/water__jka_water_covered_75cc9664874b.slang"
#include "djk_shared/water__jka_refraction_depth_1d97aacbe281.slang"
#include "djk_shared/helpers__wp_array_070a0c395f_5334b3a64a99.slang"
#include "djk_shared/helpers__wp_array_b7a4d0e81d_0219d79181cb.slang"
#include "djk_shared/helpers__wp_array_3ae58f7b00_f7df8de479f8.slang"
#include "djk_shared/helpers__wp_array_6e5ea2a2e1_97ce708b6825.slang"
#include "djk_shared/helpers__wp_array_9ae7192ab7_0ad0b7d54109.slang"
