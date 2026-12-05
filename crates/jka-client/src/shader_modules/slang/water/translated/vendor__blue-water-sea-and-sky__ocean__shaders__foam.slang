// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/foam.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



static const float PI = 3.141592653589793;
static const float FOAM_TEXELS = 256.0;
static const float FOAM_ANISOTROPY = 8.0;

static const float FOAM_TILE = 40.0;
static const float STREAK_SCALE = 0.5;
static const float STREAK_STRETCH = 2.5;

static const float BAND_NEAR = 4.0;
static const float BAND_FAR = 6.3922453019264;
static const float BAND_STRETCH = 2.0;
static const float BAND_WARP_CELL = 600.0;
static const float BAND_WARP_ALONG = 100.0;
static const float BAND_WARP_ACROSS = 80.0;
static const float WINDROW_GATHER = 0.35;
static const float WINDROW_PEAK = 0.4;
static const float WINDROW_STREAKING = 0.3;
static const float WINDROW_EDGE = 0.35;
static const float RESIDUE_EDGE = 0.35;

static const float DETAIL_SCALE = 4.7;
static const float DETAIL_TURN = 1.1;
static const float DETAIL_GAIN = 0.3;
static const float FOAM_BLUR_START = 4.0;
static const float FOAM_BLUR_END = 24.0;


static const float FOAM_ALBEDO = 0.7;
static const float FOAM_WRAP = 0.5;
static const float FOAM_SUN = 0.55;
static const float FOAM_GLOSS = 0.5;


static const float CORE_START = 0.45;
static const float CORE_FULL = 1.4;
static const float CORE_COVER = 0.8;
static const float CORE_EDGE = 0.2;

static const float CORE_TORN = 0.45;

static const float CORE_THIN = 0.4;
static const float PATCH_GONE = 0.01;
static const float PATCH_SOFT = 0.5;
static const float PATCH_FULL = 0.35;
static const float RESIDUE_SPARSE = 0.22;
static const float RESIDUE_COVER = 0.62;
static const float RESIDUE_FAINT = 0.15;
static const float RESIDUE_DENSE = 0.6;



static const float THIN_FOAM_PATH = 1.4;
static const float THIN_FOAM_TINT = 0.75;
static const float RESIDUE_STREAKING = 0.55;
static const float RESIDUE_DIM = 0.7;
static const float DENSE_OPACITY = 0.97;
static const float THIN_OPACITY = 0.08;
static const float THIN_LOW = 0.16;
static const float THIN_HIGH = 0.3;
static const float CREASE_LIGHT = 0.62;
static const float CREASE_LOW = 0.3;
static const float CREASE_HIGH = 0.8;
static const float EMBOSS_GAIN = 1.5;
static const float EMBOSS_METRES = 0.3;
static const float FLECK_START = 1.5;
static const float FLECK_END = 4.0;
static const float FAR_START = 8.0;
static const float FAR_END = 20.0;
static const float WHITECAP_DEPTH = 3.0;

static const float WHITECAP_FACE = 0.4;
static const float WHITECAP_LENGTH = 8.0;
static const float LINE_START = 20.0;
static const float LINE_END = 60.0;
static const float AREA_OPACITY = 0.26;
static const float GATHERED_LEAST = 0.3;
static const float GATHERED_MOST = 2.2;
static const float GATHERED_MEAN = 1.12;
static const float BUBBLE_START = 0.12;
static const float BUBBLE_FULL = 0.7;
static const float WHITECAP_BUBBLES = 0.2;
static const float BUBBLE_STRENGTH = 0.6;
static const float BUBBLE_ALBEDO = 0.42;
static const float BUBBLE_PATH = 2.6;
static const float AERATED_MATTE = 0.6;
static const float WAKE_BUBBLES = 0.6;

static const float CHURN_START = 0.0;
static const float CHURN_FULL = 1.0;
static const float CHURN_EDGE = 0.3;

static const float CHURN_DENSE_COVER = 0.78;

static const float CHURN_LACE_COVER = 0.62;
static const float CHURN_LACE_OPACITY = 0.55;

static const float CHURN_THIN = 0.4;

static const float DENSE_MEAN = 0.08 + (0.97 - 0.08) * (1.0 - 0.3 + (0.3 - 0.16) / 2.0);
static const float BILLOW_MEAN = CREASE_LIGHT + (1.0 - CREASE_LIGHT) * (1.0 - CREASE_HIGH + (CREASE_HIGH - CREASE_LOW) / 2.0);


float2 foam_layout(float2 xz, float wind, float stretch, float tile) {
    let along = float2(cos(wind), sin(wind));
    return float2(dot(xz, along) / stretch, dot(xz, float2(-along.y, along.x))) / tile;
}


float2 sunward(float3 sun, float wind, float stretch, float metres, float tile) {
    let along = float2(cos(wind), sin(wind));
    let offset = sun.xz * metres;
    return float2(dot(offset, along) / stretch, dot(offset, float2(-along.y, along.x))) / tile;
}


float foam_blur(float2 uv) {
    let across = length(ddx(uv)) * FOAM_TEXELS;
    let down = length(ddy(uv)) * FOAM_TEXELS;
    let minor = min(across, down);
    let major = max(across, down);
    let resolved = max(minor, major / FOAM_ANISOTROPY);
    let averaged = sqrt(max(minor, FOAM_BLUR_START) * major);
    return smoothstep(FOAM_BLUR_START, FOAM_BLUR_END, max(resolved, averaged));
}

struct FoamFootprint {
    float size;
    float along;
    float across;
};FoamFootprint foam_footprint(float2 xz) {
    let across = length(ddx(xz));
    let down = length(ddy(xz));
    return FoamFootprint(max(min(across, down), max(across, down) / 4.0), max(across, down), min(across, down));
}

struct FoamPatterns {
    float4 pattern;
    float blur;
    float streaks;
    float streaks_blur;
    float lines;
    float gather;
    float4 coarse;
    float coarse_blur;
    float churn_sunward;
};FoamPatterns foam_patterns(Texture2D<float4> map, SamplerState map_sampler, float streak_mean, float2 xz, float wind, float stretch, float3 sun) {
    let uv = foam_layout(xz, wind, stretch, FOAM_TILE);
    let streak_uv = foam_layout(xz, wind, stretch * STREAK_STRETCH, FOAM_TILE * STREAK_SCALE);
    let along = float2(cos(wind), sin(wind));
    let cell = xz / BAND_WARP_CELL;
    let bands_at = xz + along * ((value_noise(cell, 1u) - 0.5) * (2.0 * BAND_WARP_ALONG))
        + float2(-along.y, along.x) * ((value_noise(cell, 2u) - 0.5) * (2.0 * BAND_WARP_ACROSS));
    let near_uv = foam_layout(bands_at, wind, stretch * BAND_STRETCH, FOAM_TILE * BAND_NEAR);
    let far_uv = foam_layout(bands_at, wind, stretch * BAND_STRETCH, FOAM_TILE * BAND_FAR);
    let near_bands = wp_sample(map, map_sampler, near_uv);
    let far_bands = wp_sample(map, map_sampler, far_uv);
    let coarse_blur = foam_blur(near_uv);
    let churn_uv = uv + sunward(sun, wind, stretch, EMBOSS_METRES, FOAM_TILE);
    
    
    let detail_uv = foam_layout(xz, wind + DETAIL_TURN, stretch, FOAM_TILE / DETAIL_SCALE);
    let fray = (wp_sample(map, map_sampler, detail_uv).r - 0.5) * DETAIL_GAIN * (1.0 - foam_blur(detail_uv));
    var lace = wp_sample(map, map_sampler, uv);
    lace.r = clamp(lace.r + fray, 0.0, 1.0);
    return FoamPatterns(
        lace,
        foam_blur(uv),
        clamp(wp_sample(map, map_sampler, streak_uv).r + fray, 0.0, 1.0),
        foam_blur(streak_uv),
        lerp(near_bands.b, streak_mean, coarse_blur),
        lerp((near_bands.g + far_bands.g) * 0.5, 0.5, coarse_blur),
        near_bands,
        coarse_blur,
        wp_sample(map, map_sampler, churn_uv).a,
    );
}


float foam_opacity(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = lerp(1.0 + edge, -edge, share);
    return lerp(smoothstep(threshold - edge, threshold + edge, pattern), share, blur);
}


float foam_share(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(edge, min(share, threshold)), 1e-4);
    return lerp(smoothstep(threshold - width, threshold + width, pattern), share, blur) * smoothstep(0.0, 1e-3, share);
}

float swayed(float amount, float4 pattern, float blur) {
    let sway = lerp(0.6, 1.4, pattern.g) * lerp(0.55, 1.45, pattern.a);
    return amount * lerp(sway, 1.0, blur);
}




static const float3 TEAR_CELLS = float3(9.0, 3.7, 1.5);
static const float3 TEAR_WEIGHTS = float3(0.5, 0.32, 0.18);

static const float TEAR_GAIN = 2.6;

float foam_tear(float2 xz, float size) {
    let turned = float2(xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8);
    let shown = float3(1.0) - smoothstep(TEAR_CELLS * 0.25, TEAR_CELLS * 0.6, float3(size));
    let octaves = float3(
        value_noise(xz / TEAR_CELLS.x, 611u),
        value_noise(turned / TEAR_CELLS.y + 17.0, 612u),
        value_noise(xz.yx / TEAR_CELLS.z + 41.0, 613u),
    );
    return dot(lerp(float3(0.5), octaves, shown), TEAR_WEIGHTS) / dot(TEAR_WEIGHTS, float3(1.0));
}


float torn_amount(float tear) {
    return max(1.0 + (tear - 0.5) * TEAR_GAIN, 0.0);
}


float torn_cover(float tear) {
    return smoothstep(0.25, 0.6, tear) * 1.4;
}

float whitecap_patch(float amount) {
    return smoothstep(PATCH_GONE, PATCH_FULL, amount);
}

float dense_opacity(float churn, float blur) {
    return lerp(lerp(THIN_OPACITY, DENSE_OPACITY, smoothstep(THIN_LOW, THIN_HIGH, churn)), DENSE_MEAN, blur);
}

struct Whitecap {
    float opacity;
    float dense;
    float averaged;
};Whitecap whitecap_foam(float amount, float fresh, float soft, float share, FoamPatterns patterns, FoamFootprint footprint, float2 xz) {
    
    
    let covered = min(1.0, WHITECAP_DEPTH / max(footprint.along, 1e-3));
    let standing = max(covered, min(1.0, WHITECAP_FACE / max(footprint.across, 1e-3)));
    
    
    let to_mean = smoothstep(FLECK_START, FLECK_END, footprint.size);
    let to_coarse = patterns.blur;
    
    
    let in_patch = lerp(amount, soft, PATCH_SOFT * to_coarse) / covered;
    let in_core = fresh / covered;
    let pattern = lerp(patterns.pattern, patterns.coarse, to_coarse);
    let blur = lerp(patterns.blur, patterns.coarse_blur, to_coarse);
    
    var tear = 0.5;
    if (max(in_patch, in_core) > 1e-4) {
        tear = lerp(0.5, foam_tear(xz, footprint.size), to_coarse);
    }
    let core = smoothstep(CORE_START, CORE_FULL, swayed(in_core, pattern, blur) * torn_amount(tear));
    let patch_share = whitecap_patch(swayed(in_patch, pattern, blur) * torn_amount(tear));
    let torn = lerp(pattern.r, pattern.a, CORE_TORN);
    let core_opacity = foam_share(core * CORE_COVER, torn, blur, CORE_EDGE)
        * lerp(CORE_THIN, dense_opacity(pattern.a, blur), core * core);
    
    let lace = lerp(pattern.r, patterns.streaks, (1.0 - patch_share) * RESIDUE_STREAKING * (1.0 - to_coarse));
    let residue = foam_share(lerp(RESIDUE_SPARSE, RESIDUE_COVER, patch_share) * sqrt(patch_share) * torn_cover(tear), lace,
        max(blur, lerp(patterns.streaks_blur, blur, to_coarse)), RESIDUE_EDGE) * lerp(RESIDUE_FAINT, RESIDUE_DENSE, patch_share);
    let drawn = max(core_opacity * standing, residue * covered);
    
    let rows = WHITECAP_DEPTH / max(footprint.along, 1e-4);
    let line_length = WHITECAP_LENGTH / max(footprint.across, 1e-4);
    let wp_line = smoothstep(LINE_START, LINE_END, line_length) * (1.0 - smoothstep(0.5, 1.5, rows));
    let to_far = max(smoothstep(FAR_START, FAR_END, footprint.size), wp_line);
    let far = share * AREA_OPACITY;
    return Whitecap(lerp(drawn, far, to_far), core * (1.0 - to_mean), to_mean);
}


float windrow_opacity(float coverage, float lines, float lines_mean, float gather, float lace, float streaks, float blur, float jacobian) {
    let gathered = coverage * ((gather - 0.5) * (2.0 * WINDROW_GATHER) + 1.0) * lines / lines_mean;
    let density = clamp(1.0 / max(jacobian, 0.05), GATHERED_LEAST, GATHERED_MOST) / GATHERED_MEAN;
    return foam_share(min(gathered, WINDROW_PEAK), lerp(lace, streaks, WINDROW_STREAKING), blur, WINDROW_EDGE) * density;
}





static const float STREAK_FROM = 0.08;
static const float STREAK_FULL = 0.6;
static const float STREAK_COVER = 0.7;
static const float STREAK_OPACITY = 0.85;
static const float STREAK_THIN = 0.3;
static const float STREAK_EDGE = 0.25;
static const float STREAK_LACE = 0.45;

static const float STREAK_BROKEN = 0.35;

static const float STREAK_TEAR_STRETCH = 6.0;

float gale_streaks(float old, float streaks, float lace, float blur, float tear) {
    let thick = smoothstep(STREAK_FROM, STREAK_FULL, old);
    let cover = min(thick * STREAK_COVER * lerp(STREAK_BROKEN, 1.3, smoothstep(0.3, 0.7, tear)), 1.0);
    return foam_share(cover, lerp(streaks, lace, STREAK_LACE), blur, STREAK_EDGE) * lerp(STREAK_THIN, STREAK_OPACITY, thick);
}


float3 thin_foam(float3 absorption) {
    return lerp(float3(1.0), exp(absorption * -THIN_FOAM_PATH), THIN_FOAM_TINT);
}



float3 billows(float churn, float churn_sunward, float lace, float dense, float blur, float3 absorption) {
    let shade = lerp(CREASE_LIGHT, 1.0, smoothstep(CREASE_LOW, CREASE_HIGH, churn)) / BILLOW_MEAN;
    let billowed = max(shade + (churn - churn_sunward) * EMBOSS_GAIN, 0.0);
    let film = lerp(RESIDUE_DIM, 1.0, lace) / ((1.0 + RESIDUE_DIM) / 2.0);
    let brightness = lerp(1.0, lerp(film, billowed, dense), 1.0 - blur);
    return lerp(thin_foam(absorption), float3(1.0), clamp(dense, 0.0, 1.0)) * brightness;
}


float3 foam_radiance(float3 sky, float3 sun_radiance, float3 normal, float3 sun, float lit) {
    let facing = max((dot(normal, sun) + FOAM_WRAP) / (1.0 + FOAM_WRAP), 0.0) * smoothstep(-0.1, 0.05, sun.y);
    return (sky + sun_radiance * facing * lit * (FOAM_SUN / PI)) * FOAM_ALBEDO;
}


float aeration(float bubbles) {
    return smoothstep(BUBBLE_START, BUBBLE_FULL, bubbles) * WHITECAP_BUBBLES;
}


float aeration_with_wake(float bubbles, float wake_bubbles) {
    return max(aeration(bubbles), clamp(wake_bubbles / WAKE_BUBBLES, 0.0, 1.0));
}

struct Churned {
    float opacity;
    float dense;
};Churned churned_water(float energy, float young, float4 pattern, float blur) {
    let cover = smoothstep(CHURN_START, CHURN_FULL, energy);
    
    let body = lerp(CHURN_THIN, 1.0, smoothstep(0.2, 0.85, energy));
    let dense = foam_share(cover * CHURN_DENSE_COVER, pattern.r, blur, CHURN_EDGE) * dense_opacity(pattern.a, blur) * body;
    let lace = foam_share(cover * CHURN_LACE_COVER, pattern.r, blur, CHURN_EDGE) * CHURN_LACE_OPACITY * body;
    return Churned(lerp(lace, dense, young), cover * young);
}

float aerated_reflectance(float reflectance, float aerated) {
    return reflectance * (1.0 - aerated * AERATED_MATTE);
}


float3 bubble_cloud(float3 body, float aerated, float3 light, float3 absorption) {
    let cloud = light * exp(absorption * -BUBBLE_PATH) * (BUBBLE_ALBEDO / FOAM_ALBEDO);
    return lerp(body, max(body, cloud), aerated * BUBBLE_STRENGTH);
}



float3 foam_over(float3 sea, float3 water, float3 foam, float3 mirrored, float reflectance, float opacity) {
    return lerp(sea, max(lerp(foam, mirrored, reflectance * FOAM_GLOSS), water), clamp(opacity, 0.0, 1.0));
}


