
float wp_naval_ocean_foam_gale_streaks(float old, float streaks, float lace, float blur, float tear) {
    let thick = smoothstep(wp_naval_ocean_foam_STREAK_FROM, wp_naval_ocean_foam_STREAK_FULL, old);
    let cover = min(thick * wp_naval_ocean_foam_STREAK_COVER * lerp(wp_naval_ocean_foam_STREAK_BROKEN, 1.3, smoothstep(0.3, 0.7, tear)), 1.0);
    return wp_naval_ocean_foam_foam_share(cover, lerp(streaks, lace, wp_naval_ocean_foam_STREAK_LACE), blur, wp_naval_ocean_foam_STREAK_EDGE) * lerp(wp_naval_ocean_foam_STREAK_THIN, wp_naval_ocean_foam_STREAK_OPACITY, thick);
}


float3 wp_naval_ocean_foam_thin_foam(float3 absorption) {
    return lerp(float3(1.0), exp(absorption * -wp_naval_ocean_foam_THIN_FOAM_PATH), wp_naval_ocean_foam_THIN_FOAM_TINT);
}



float3 wp_naval_ocean_foam_billows(float churn, float churn_sunward, float lace, float dense, float blur, float3 absorption) {
    let shade = lerp(wp_naval_ocean_foam_CREASE_LIGHT, 1.0, smoothstep(wp_naval_ocean_foam_CREASE_LOW, wp_naval_ocean_foam_CREASE_HIGH, churn)) / wp_naval_ocean_foam_BILLOW_MEAN;
    let billowed = max(shade + (churn - churn_sunward) * wp_naval_ocean_foam_EMBOSS_GAIN, 0.0);
    let film = lerp(wp_naval_ocean_foam_RESIDUE_DIM, 1.0, lace) / ((1.0 + wp_naval_ocean_foam_RESIDUE_DIM) / 2.0);
    let brightness = lerp(1.0, lerp(film, billowed, dense), 1.0 - blur);
    return lerp(wp_naval_ocean_foam_thin_foam(absorption), float3(1.0), clamp(dense, 0.0, 1.0)) * brightness;
}


float3 wp_naval_ocean_foam_foam_radiance(float3 sky, float3 sun_radiance, float3 normal, float3 sun, float lit) {
    let facing = max((dot(normal, sun) + wp_naval_ocean_foam_FOAM_WRAP) / (1.0 + wp_naval_ocean_foam_FOAM_WRAP), 0.0) * smoothstep(-0.1, 0.05, sun.y);
    return (sky + sun_radiance * facing * lit * (wp_naval_ocean_foam_FOAM_SUN / wp_naval_ocean_foam_PI)) * wp_naval_ocean_foam_FOAM_ALBEDO;
}


float wp_naval_ocean_foam_aeration(float bubbles) {
    return smoothstep(wp_naval_ocean_foam_BUBBLE_START, wp_naval_ocean_foam_BUBBLE_FULL, bubbles) * wp_naval_ocean_foam_WHITECAP_BUBBLES;
}


float wp_naval_ocean_foam_aeration_with_wake(float bubbles, float wake_bubbles) {
    return max(wp_naval_ocean_foam_aeration(bubbles), clamp(wake_bubbles / wp_naval_ocean_foam_WAKE_BUBBLES, 0.0, 1.0));
}

struct wp_naval_ocean_foam_Churned {
    float opacity;
    float dense;
};wp_naval_ocean_foam_Churned wp_naval_ocean_foam_churned_water(float energy, float young, float4 pattern, float blur) {
    let cover = smoothstep(wp_naval_ocean_foam_CHURN_START, wp_naval_ocean_foam_CHURN_FULL, energy);
    
    let body = lerp(wp_naval_ocean_foam_CHURN_THIN, 1.0, smoothstep(0.2, 0.85, energy));
    let dense = wp_naval_ocean_foam_foam_share(cover * wp_naval_ocean_foam_CHURN_DENSE_COVER, pattern.r, blur, wp_naval_ocean_foam_CHURN_EDGE) * wp_naval_ocean_foam_dense_opacity(pattern.a, blur) * body;
    let lace = wp_naval_ocean_foam_foam_share(cover * wp_naval_ocean_foam_CHURN_LACE_COVER, pattern.r, blur, wp_naval_ocean_foam_CHURN_EDGE) * wp_naval_ocean_foam_CHURN_LACE_OPACITY * body;
    return wp_naval_ocean_foam_Churned(lerp(lace, dense, young), cover * young);
}

float wp_naval_ocean_foam_aerated_reflectance(float reflectance, float aerated) {
    return reflectance * (1.0 - aerated * wp_naval_ocean_foam_AERATED_MATTE);
}


float3 wp_naval_ocean_foam_bubble_cloud(float3 body, float aerated, float3 light, float3 absorption) {
    let cloud = light * exp(absorption * -wp_naval_ocean_foam_BUBBLE_PATH) * (wp_naval_ocean_foam_BUBBLE_ALBEDO / wp_naval_ocean_foam_FOAM_ALBEDO);
    return lerp(body, max(body, cloud), aerated * wp_naval_ocean_foam_BUBBLE_STRENGTH);
}



float3 wp_naval_ocean_foam_foam_over(float3 sea, float3 water, float3 foam, float3 mirrored, float reflectance, float opacity) {
    return lerp(sea, max(lerp(foam, mirrored, reflectance * wp_naval_ocean_foam_FOAM_GLOSS), water), clamp(opacity, 0.0, 1.0));
}




struct wp_naval_ocean_water_properties_WaterArea {
    float4 shape;
    float4 absorption;
    float4 backscatter;
};struct wp_naval_ocean_water_properties_WaterField {
    float4 absorption;
    float4 backscatter;
    wp_naval_ocean_water_properties_WaterArea areas[12];
};struct wp_naval_ocean_water_properties_WaterOptics {
    float3 absorption;
    float3 backscatter;
};wp_naval_ocean_water_properties_WaterOptics wp_naval_ocean_water_properties_sample_water(wp_naval_ocean_water_properties_WaterField field, float2 xz, float3 fallback) {
    var wp_out = wp_naval_ocean_water_properties_WaterOptics(fallback, float3(0.00323, 0.00395, 0.00565));
    if (field.absorption.w < 0.5) { return wp_out; }
    wp_out = wp_naval_ocean_water_properties_WaterOptics(field.absorption.rgb, field.backscatter.rgb);
    for (var i = 0u; i < min(uint(field.backscatter.w), 12u); i++) {
        let area = field.areas[i];
        let p = (xz - area.shape.xy) * area.shape.zw;
        let share = (1.0 - smoothstep(0.15, 1.0, dot(p, p))) * area.absorption.w;
        wp_out.absorption = lerp(wp_out.absorption, area.absorption.rgb, share);
        wp_out.backscatter = lerp(wp_out.backscatter, area.backscatter.rgb, share);
    }
    return wp_out;
}
