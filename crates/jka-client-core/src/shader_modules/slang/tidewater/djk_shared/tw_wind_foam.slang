#ifndef TW_WIND_FOAM_LINES
#define TW_WIND_FOAM_LINES
// DinurdoJK: r_tidewaterWindFoam, long thin lines of foam drawn out by the wind, in place of Tidewater's windrows.
// Drawn with Blue Water's foam texture (blue-water-core foam_texture.rs: r lace, g patches, b soft broken lines along u)
// and its thresholding (ocean/shaders/foam.wgsl foam_layout, foam_blur, foam_share, windrow_opacity), so a line covers
// the same share of the water close up as at the horizon. The scales are ours: its lines are for a gale seen from afar.
// Needs smpAnisoRepeat (8x, as its own sampler), smpLinearRepeat, seaDetailNoise (or WIND_FOAM_BEND) and seaDetailParams.
// WIND_FOAM_BEND(p): -0.5..0.5 in x and y, changing over about 600 m.
#ifndef WIND_FOAM_BEND
#define WIND_FOAM_BEND(p) (seaDetailNoise.SampleLevel(smpLinearRepeat, (p) / 2400.0, 0.0).xz - 0.5)
#endif
[[vk::binding(34, 1)]] Texture2D<float4> twWindFoamMap;

static const float WF_TEXELS = 256.0;
static const float WF_ANISOTROPY = 8.0;
static const float WF_LINES_MEAN = 0.0797727; // FoamTexture::streak_mean, asserted there
// The line layers: metres per tile across the lines (18 lines a tile), and how much longer a tile is along them.
static const float2 WF_WIDE = float2(44.0, 11.0);
static const float2 WF_THIN = float2(15.0, 10.0);
static const float2 WF_PATCH = float2(230.0, 3.0);
static const float2 WF_STREAKED = float2(4.5, 8.0);
static const float2 WF_LACE = float2(6.0, 2.2);
static const float WF_FRAY_TILE = 1.3;
static const float WF_FRAY = 0.45;
static const float WF_EDGE = 0.22;
static const float WF_PEAK = 0.5;

float2 windFoamLayout(float2 at, float2 tile) { return float2(at.x / tile.y, at.y) / tile.x; }

// Share of the texture's contrast that filtering has averaged away.
float windFoamBlur(float2 dx, float2 dy) {
	let across = length(dx) * WF_TEXELS;
	let down = length(dy) * WF_TEXELS;
	let minor = min(across, down);
	let major = max(across, down);
	return smoothstep(4.0, 24.0, max(max(minor, major / WF_ANISOTROPY), sqrt(max(minor, 4.0) * major)));
}
float windFoamBlurAt(float2 dx, float2 dy, float2 tile) { return windFoamBlur(windFoamLayout(dx, tile), windFoamLayout(dy, tile)); }
float4 windFoamTexel(float2 at, float2 dx, float2 dy, float2 tile) {
	return twWindFoamMap.SampleGrad(smpAnisoRepeat, windFoamLayout(at, tile), windFoamLayout(dx, tile), windFoamLayout(dy, tile));
}

// Opacity at grid point `xz` (dx, dy: its screen derivatives). `old`: the whitecaps' foam there, which feeds the lines.
float windFoamLines(float2 xz, float2 dxXZ, float2 dyXZ, float old) {
	let u = seaDetailParams.foamAlong;
	let v = float2(-u.y, u.x);
	// The foam moves downwind with the surface water, slower than the gusts over it.
	let p = xz - seaDetailParams.foamDrift;
	// at.x along the lines, at.y across them. The bend is slow (a cell is 600 m) so that lines stay lines.
	let bend = WIND_FOAM_BEND(p);
	let at = float2(dot(p, u), dot(p, v));
	let bent = at + bend * float2(160.0, 50.0);
	let dx = float2(dot(dxXZ, u), dot(dxXZ, v));
	let dy = float2(dot(dyXZ, u), dot(dyXZ, v));

	let wide = lerp(windFoamTexel(bent, dx, dy, WF_WIDE).b, WF_LINES_MEAN, windFoamBlurAt(dx, dy, WF_WIDE));
	let thin = lerp(windFoamTexel(bent, dx, dy, WF_THIN).b, WF_LINES_MEAN, windFoamBlurAt(dx, dy, WF_THIN));
	let patches = 0.35 + 0.65 * smoothstep(0.15, 0.75, lerp(windFoamTexel(bent, dx, dy, WF_PATCH).g, 0.5, windFoamBlurAt(dx, dy, WF_PATCH))) * 2.0;
	let cover = seaDetailParams.foamCover * (1.0 + old) * patches * max(wide, thin * 0.9) / WF_LINES_MEAN;
	if (cover < 0.004) { return 0.0; }

	// Each line is lace, not a ribbon: drawn out along it, torn by the rounder lace, frayed at its edges up close.
	let turned = float2(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
	let tdx = float2(dxXZ.x * 0.8 - dxXZ.y * 0.6, dxXZ.x * 0.6 + dxXZ.y * 0.8) / WF_FRAY_TILE;
	let tdy = float2(dyXZ.x * 0.8 - dyXZ.y * 0.6, dyXZ.x * 0.6 + dyXZ.y * 0.8) / WF_FRAY_TILE;
	let frayed = 1.0 - windFoamBlur(tdx, tdy);
	var pattern = windFoamTexel(at, dx, dy, WF_LACE).r * 0.45 + windFoamTexel(at, dx, dy, WF_STREAKED).r * 0.55;
	if (frayed > 0.0) { pattern += (twWindFoamMap.SampleGrad(smpAnisoRepeat, turned / WF_FRAY_TILE, tdx, tdy).r - 0.5) * frayed * WF_FRAY; }
	let blur = max(windFoamBlurAt(dx, dy, WF_STREAKED), windFoamBlurAt(dx, dy, WF_LACE));
	// foam_share: opacity of foam covering exactly `share` of the water.
	let share = min(cover, WF_PEAK);
	let threshold = 1.0 - share;
	let width = max(min(WF_EDGE, min(share, threshold)), 1e-4);
	let drawn = lerp(smoothstep(threshold - width, threshold + width, sat(pattern)), share, blur);
	return drawn * lerp(0.4, 0.85, smoothstep(0.0, 0.5, cover)) * smoothstep(0.004, 0.02, cover);
}
#endif
