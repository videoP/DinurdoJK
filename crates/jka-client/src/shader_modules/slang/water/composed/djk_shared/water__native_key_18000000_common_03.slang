#include "water__wp_naval_ocean_reflection_wind_variances_ed431c37610c.slang"


static const float wp_naval_ocean_reflection_GLINT_FACETS = 400.0;

static const float wp_naval_ocean_reflection_GLINT_DISC_SLOPES = 1.17e-4;

static const float wp_naval_ocean_reflection_GLINT_TWINKLE = 4.0;
static const float wp_naval_ocean_reflection_GLINT_HOLD = 0.6;

static const float wp_naval_ocean_reflection_GLINT_DENSE = 4096.0;
static const float wp_naval_ocean_reflection_GLINT_FEWEST = 1e-5;

static const float wp_naval_ocean_reflection_GLINT_FADE_START = 0.1;
static const float wp_naval_ocean_reflection_GLINT_FADE_END = 0.4;
#include "water__wp_naval_ocean_reflection_glint_cell_ec333e9a82e6.slang"
#include "water__wp_naval_ocean_sky_environment_SkyEnvironment_a68f4d5b9ef2.slang"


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
#include "water__wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE_f9d6fb2a706a.slang"
#include "water__wp_naval_ocean_noise_noise_hash_a324fb0cb68e.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
#include "shadows__wp_naval_clouds_shadow_CloudShadow_4cb54237c5c4.slang"
static const float wp_naval_clouds_shadow_EDGE = 0.15;

static const float wp_naval_clouds_shadow_FLOOR = 0.0;
#include "shadows__wp_naval_clouds_shadow_shadow_uv_dcb93228c864.slang"
#include "interface__wp_naval_motion_CameraMotion_9e4df9d411d8.slang"
#include "shadows__wp_naval_shadow_ShadowMap_a34f9d658b22.slang"
static const uint wp_naval_shadow_SHADOW_LAND_FIRST = 5u;



static const let wp_naval_shadow_SHADOW_ORDER = wp_array_3ae58f7b00(0u, 2u, 1u, 3u, 4u);
static const uint wp_naval_shadow_SHADOW_HELD = 3u;
#include "shadows__wp_naval_shadow_Shadows_5dbf3c31842b.slang"
static const int wp_naval_shadow_SUN_OCCLUDER_SIZE = 256;


static const float wp_naval_shadow_SHADOW_EDGE_START = 0.9;
static const float wp_naval_shadow_SHADOW_EDGE_END = 0.98;
#include "shadows__wp_naval_shadow_shadows_enabled_a272ded7fc43.slang"




static const float wp_naval_shadow_SHADOW_FILTER_SCALE = 1.5;
#include "shadows__wp_naval_shadow_shadow_bspline_2c2f54335d9f.slang"
#include "interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "interface__Surface_21459af7fa38.slang"
[[vk::binding(1, 1)]] Texture2D<float4> foam_map : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState foam_sampler : register(s2, space1);

[[vk::binding(3, 1)]] Texture2D<float4> scene_color : register(t3, space1);
[[vk::binding(4, 1)]] Texture2D<float> scene_depth : register(t4, space1);

[[vk::binding(11, 1)]] Texture2D<float4> cloud_map : register(t11, space1);
[[vk::binding(12, 1)]] SamplerState cloud_sampler : register(s12, space1);
#include "helpers__declarations_414f17d2753f.slang"

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
#include "helpers__declarations_8bef2276b0df.slang"
#include "water__jka_crest_scale_from_bounds_c6e09f897bed.slang"
#include "water__jka_crest_jacobian_3cee7680caa6.slang"
#include "interface__JkaHybridSwell_b783b784b45a.slang"
#include "helpers__jka_player_interaction_a1ee41957ec1.slang"
#include "helpers__jka_hybrid_raw_displacement_01026ac97997.slang"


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
#include "interface__VertexIn_5e0c96de9d8b.slang"


static const float SKIRT_ROWS = 6.0;
static const float BEYOND_DEPTH = 0.995;

static const float OPEN_DEEP = 1.0e4;

static const float CREST_BEYOND = 20.0;

static const float FAN_BLOCK_ROWS = 32.0;
#include "interface__vertex_c3d82498283d.slang"
#include "interface__gust_gain_5b5e00df4af5.slang"
