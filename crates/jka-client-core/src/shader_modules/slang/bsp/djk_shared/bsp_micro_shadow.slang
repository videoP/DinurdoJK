#include "micro_shadow.slang"
// Relit surfaces: the sun's light inside the colour light_bsp_surface returned, and its share of it.
// The share stays negative where no relit sun is known, and the deluxe light direction counts instead.
static float3 relit_sun_light = float3(0.0);
static float relit_sun_share = -1.0;

// After light_bsp_surface: the sun's share of the light it returned.
void set_relit_sun_share(float3 relit_light) {
    if (!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w <= 0.5) { return; }
    // Only what the sun adds above _minlight: a pit in sunlight never goes darker than shade.
    let above_minlight = max(relit_light - lighting_settings.map_minlight.rgb, float3(0.0));
    relit_sun_share = saturate(baked_luminance(min(relit_sun_light, above_minlight)) / max(baked_luminance(relit_light), 1e-4));
}

float bsp_micro_shadow(float ao, float3 n, float3 deluxe_direction) {
    let strength = float(pbr_settings.values.y) * 0.001;
    if (relit_sun_share < 0.0) { return micro_shadow(ao, max(dot(n, deluxe_direction), 0.0), strength); }
    // Only the sun is direct light here; the rest is sky, bounces and lamps without a direction.
    let toward_sun = normalize(lighting_settings.runtime_sun_direction.xyz);
    return micro_shadow(ao, max(dot(n, toward_sun), 0.0), strength * relit_sun_share);
}
