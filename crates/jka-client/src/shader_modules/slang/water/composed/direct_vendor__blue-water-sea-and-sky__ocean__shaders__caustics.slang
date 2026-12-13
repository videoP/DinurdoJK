// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__wp_naval_ocean_noise_noise_hash_28de8cbb0220.slang"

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




















struct Caustics {
    float4 centre;
    float4 level;
};[[vk::binding(0, 3)]] ConstantBuffer<Caustics> caustics : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> caustics_out : register(u1, space3);


static const float BEND = 0.25;


float2 slope(float2 xz, float step) {
    var sum = float2(0.0);
    for (var i = int(caustics.level.w); i < int(wp_naval_ocean_waves_waves.info.y); i++) {
        let level = log2(step * wp_naval_ocean_waves_waves.texels[i]);
        
        if (level < wp_naval_ocean_waves_waves.info.x) {
            sum += wp_sample_level(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, wp_naval_ocean_waves_field_uv(xz, i), i, max(level, 0.0)).xy;
        }
    }
    return sum;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void caustics_main(uint3 id : SV_DispatchThreadID) {
    let texels = uint(caustics.centre.w);
    if (id.x >= texels || id.y >= texels) {
        return;
    }
    let span = caustics.centre.z;
    let held = (float2(id.xy) + 0.5) * (span / float(texels));
    let xz = caustics.centre.xy + (frac((held - caustics.centre.xy) / span + 0.5) - 0.5) * span;
    let step = caustics.level.y;
    let s = BEND * caustics.level.x;
    
    var entered = xz - s * slope(xz, step);
    entered = xz - s * slope(entered, step);
    let east = slope(entered + float2(step, 0.0), step);
    let west = slope(entered - float2(step, 0.0), step);
    let south = slope(entered + float2(0.0, step), step);
    let north = slope(entered - float2(0.0, step), step);
    let hxx = (east.x - west.x) / (2.0 * step);
    let hzz = (south.y - north.y) / (2.0 * step);
    let hxz = ((south.x - north.x) + (east.y - west.y)) / (4.0 * step);
    let spread = abs(1.0 + s * (hxx + hzz) + s * s * (hxx * hzz - hxz * hxz));
    let gain = 1.0 / max(spread, 1.0 / caustics.level.z);
    wp_store(caustics_out, int2(id.xy), float4(gain, 0.0, 0.0, 1.0));
}


