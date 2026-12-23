// WP04 source candidate, offline assembled before translation.
// Source-key specialization: cost mask, pixel scale, reflection steps, light and pass selection; no runtime superset branch
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__native_surface_common_210ac6479eff.slang"
#include "djk_shared/water__wp_naval_ocean_foam_foam_blur_ef13b59e80a6.slang"
#include "djk_shared/water__native_surface_common_c22b6d4cac87.slang"
#include "djk_shared/water__wp_naval_ocean_reflection_footprint_variance_d76ee04a3397.slang"
#include "djk_shared/water__native_key_18000000_common_03.slang"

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
        
        var spread = means;
        var spread_shown = shown;
        if (statistical < 1.0) {
            let read_spread = wp_naval_ocean_waves_mix_mean(wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, crestward * max(wide, CREST_SPREAD) / tile,
                wind * max(wide, CROSS_SPREAD) / tile), copies) * (kept * kept);
            spread = lerp(read_spread, means, statistical);
            spread_shown = crests * wp_naval_ocean_waves_breaking_group(xz, spread.y, spread.w, i) * detail;
        }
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
#include "djk_shared/water__native_surface_common_31f785bf3275.slang"
#include "djk_shared/helpers__if_be4d22dc1b21.slang"
#include "djk_shared/helpers__wp_naval_motion_motion_response_8965efd8e64d.slang"
#include "djk_shared/atmosphere__jka_surface_legacy_fog_ca2edaeabd03.slang"
#include "djk_shared/water__JkaWaterBoundary_555c9bde7c66.slang"
#include "djk_shared/water__native_surface_common_1e134414f1fd.slang"
