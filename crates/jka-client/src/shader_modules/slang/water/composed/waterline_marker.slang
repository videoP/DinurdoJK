// WP04 source candidate, offline assembled before translation.
// Exact concatenation
#include "../translated/wp04_compat.slang"






uint wp_naval_ocean_mx_noise_mx_rotl(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}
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
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_79c5fb5abe11.slang"

uint wp_naval_ocean_noise_noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}
#include "djk_shared/water__wp_naval_ocean_noise_value_noise_4ff0aeab6ac5.slang"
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
#include "djk_shared/interface__wp_naval_camera_Camera_2467e58af6fc.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"
#include "djk_shared/interface__MarkerVertex_668e0e5835c8.slang"
#include "djk_shared/water__JkaWaterBoundary_555c9bde7c66.slang"
#include "djk_shared/water__jka_water_is_admitted_exterior_207b43b5af21.slang"



static const float JKA_WATER_COVER_REACH = 2048.0;
#include "djk_shared/water__jka_water_covered_75cc9664874b.slang"
#include "djk_shared/water__jka_crest_scale_from_bounds_21e02e1ce8b4.slang"
#include "djk_shared/water__jka_crest_jacobian_3cee7680caa6.slang"
#include "djk_shared/interface__JkaHybridSwell_b783b784b45a.slang"

float3 jka_player_interaction(float2 grid) {
    if (jka_interactions.domains[0].controls.w < 0.5) { return float3(0.0); }
    let pos = grid * jka_boundary.scale.x;
    for (var i = 0u; i < 4u; i++) {
        let domain = jka_interactions.domains[i];
        if (domain.controls.x < 0.5
            || abs(domain.region.w - jka_boundary.sky_plane.x) > 0.5
            || any(abs(domain.bounds - jka_boundary.bounds) > float4(0.1))) { continue; }
        let uv = (pos - domain.region.xy) * domain.region.z;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { return float3(0.0); }
        return wp_sample_level(jka_interaction_field, wake_sampler, uv, int(i), 0.0).xyz
            * domain.controls.z;
    }
    return float3(0.0);
}
#include "djk_shared/helpers__jka_hybrid_raw_displacement_01026ac97997.slang"


