

static const float SKIRT_ROWS = 6.0;
static const float BEYOND_DEPTH = 0.995;

static const float OPEN_DEEP = 1.0e4;

static const float CREST_BEYOND = 20.0;

static const float FAN_BLOCK_ROWS = 32.0;
#include "interface__vertex_c3d82498283d.slang"
#include "interface__gust_gain_5b5e00df4af5.slang"
#include "water__WaveSample_f87e0928499c.slang"
#include "water__crest_transmission_c7a130adbde3.slang"
#include "atmosphere__apply_fog_c95d5f8bc418.slang"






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


[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input, bool front : SV_IsFrontFace) : SV_Target0 {
    
    let grid_dx = ddx(wp_input.grid);
    let grid_dy = ddy(wp_input.grid);
    let pixel_area = abs(grid_dx.x * grid_dy.y - grid_dx.y * grid_dy.x);
    if (!jka_water_contains(wp_input.grid)) { discard; }
