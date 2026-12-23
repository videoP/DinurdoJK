
float wp_naval_ocean_foam_foam_tear(float2 xz, float size) {
    let turned = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8);
    let shown = float3(1.0) - smoothstep(wp_naval_ocean_foam_TEAR_CELLS * 0.25, wp_naval_ocean_foam_TEAR_CELLS * 0.6, float3(size));
    let octaves = float3(
        wp_naval_ocean_noise_value_noise(xz / wp_naval_ocean_foam_TEAR_CELLS.x, 611u),
        wp_naval_ocean_noise_value_noise(turned / wp_naval_ocean_foam_TEAR_CELLS.y + 17.0, 612u),
        wp_naval_ocean_noise_value_noise(xz.yx / wp_naval_ocean_foam_TEAR_CELLS.z + 41.0, 613u),
    );
    return dot(lerp(float3(0.5), octaves, shown), wp_naval_ocean_foam_TEAR_WEIGHTS) / dot(wp_naval_ocean_foam_TEAR_WEIGHTS, float3(1.0));
}


float wp_naval_ocean_foam_torn_amount(float tear) {
    return max(1.0 + (tear - 0.5) * wp_naval_ocean_foam_TEAR_GAIN, 0.0);
}


float wp_naval_ocean_foam_torn_cover(float tear) {
    return smoothstep(0.25, 0.6, tear) * 1.4;
}

float wp_naval_ocean_foam_whitecap_patch(float amount) {
    return smoothstep(wp_naval_ocean_foam_PATCH_GONE, wp_naval_ocean_foam_PATCH_FULL, amount);
}

float wp_naval_ocean_foam_dense_opacity(float churn, float blur) {
    return lerp(lerp(wp_naval_ocean_foam_THIN_OPACITY, wp_naval_ocean_foam_DENSE_OPACITY, smoothstep(wp_naval_ocean_foam_THIN_LOW, wp_naval_ocean_foam_THIN_HIGH, churn)), wp_naval_ocean_foam_DENSE_MEAN, blur);
}

struct wp_naval_ocean_foam_Whitecap {
    float opacity;
    float dense;
    float averaged;
};wp_naval_ocean_foam_Whitecap wp_naval_ocean_foam_whitecap_foam(float amount, float fresh, float soft, float share, wp_naval_ocean_foam_FoamPatterns patterns, wp_naval_ocean_foam_FoamFootprint footprint, float2 xz) {
    
    
    let covered = min(1.0, wp_naval_ocean_foam_WHITECAP_DEPTH / max(footprint.along, 1e-3));
    let standing = max(covered, min(1.0, wp_naval_ocean_foam_WHITECAP_FACE / max(footprint.across, 1e-3)));
    
    
    let to_mean = smoothstep(wp_naval_ocean_foam_FLECK_START, wp_naval_ocean_foam_FLECK_END, footprint.size);
    let to_coarse = patterns.blur;
    
    
    let in_patch = lerp(amount, soft, wp_naval_ocean_foam_PATCH_SOFT * to_coarse) / covered;
    let in_core = fresh / covered;
    let pattern = lerp(patterns.pattern, patterns.coarse, to_coarse);
    let blur = lerp(patterns.blur, patterns.coarse_blur, to_coarse);
    
    var tear = 0.5;
    if (max(in_patch, in_core) > 1e-4) {
        tear = lerp(0.5, wp_naval_ocean_foam_foam_tear(xz, footprint.size), to_coarse);
    }
    let core = smoothstep(wp_naval_ocean_foam_CORE_START, wp_naval_ocean_foam_CORE_FULL, wp_naval_ocean_foam_swayed(in_core, pattern, blur) * wp_naval_ocean_foam_torn_amount(tear));
    let patch_share = wp_naval_ocean_foam_whitecap_patch(wp_naval_ocean_foam_swayed(in_patch, pattern, blur) * wp_naval_ocean_foam_torn_amount(tear));
    let torn = lerp(pattern.r, pattern.a, wp_naval_ocean_foam_CORE_TORN);
    let core_opacity = wp_naval_ocean_foam_foam_share(core * wp_naval_ocean_foam_CORE_COVER, torn, blur, wp_naval_ocean_foam_CORE_EDGE)
        * lerp(wp_naval_ocean_foam_CORE_THIN, wp_naval_ocean_foam_dense_opacity(pattern.a, blur), core * core);
    
    let lace = lerp(pattern.r, patterns.streaks, (1.0 - patch_share) * wp_naval_ocean_foam_RESIDUE_STREAKING * (1.0 - to_coarse));
    let residue = wp_naval_ocean_foam_foam_share(lerp(wp_naval_ocean_foam_RESIDUE_SPARSE, wp_naval_ocean_foam_RESIDUE_COVER, patch_share) * sqrt(patch_share) * wp_naval_ocean_foam_torn_cover(tear), lace,
        max(blur, lerp(patterns.streaks_blur, blur, to_coarse)), wp_naval_ocean_foam_RESIDUE_EDGE) * lerp(wp_naval_ocean_foam_RESIDUE_FAINT, wp_naval_ocean_foam_RESIDUE_DENSE, patch_share);
    let drawn = max(core_opacity * standing, residue * covered);
    
    let rows = wp_naval_ocean_foam_WHITECAP_DEPTH / max(footprint.along, 1e-4);
    let line_length = wp_naval_ocean_foam_WHITECAP_LENGTH / max(footprint.across, 1e-4);
    let wp_line = smoothstep(wp_naval_ocean_foam_LINE_START, wp_naval_ocean_foam_LINE_END, line_length) * (1.0 - smoothstep(0.5, 1.5, rows));
    let to_far = max(smoothstep(wp_naval_ocean_foam_FAR_START, wp_naval_ocean_foam_FAR_END, footprint.size), wp_line);
    let far = share * wp_naval_ocean_foam_AREA_OPACITY;
    return wp_naval_ocean_foam_Whitecap(lerp(drawn, far, to_far), core * (1.0 - to_mean), to_mean);
}


float wp_naval_ocean_foam_windrow_opacity(float coverage, float lines, float lines_mean, float gather, float lace, float streaks, float blur, float jacobian) {
    let gathered = coverage * ((gather - 0.5) * (2.0 * wp_naval_ocean_foam_WINDROW_GATHER) + 1.0) * lines / lines_mean;
    let density = clamp(1.0 / max(jacobian, 0.05), wp_naval_ocean_foam_GATHERED_LEAST, wp_naval_ocean_foam_GATHERED_MOST) / wp_naval_ocean_foam_GATHERED_MEAN;
    return wp_naval_ocean_foam_foam_share(min(gathered, wp_naval_ocean_foam_WINDROW_PEAK), lerp(lace, streaks, wp_naval_ocean_foam_WINDROW_STREAKING), blur, wp_naval_ocean_foam_WINDROW_EDGE) * density;
}
