#ifndef TW_CLOUD_SHADOW
#define TW_CLOUD_SHADOW
// Upstream Clouds.js `cloudsShadow` (WaterMaterial.js, AirHaze.js), read from the client's Blue Water cloud
// shadow map instead: vendor/blue-water-sea-and-sky/clouds/shaders/shadow.wgsl (shadow_uv, shade, clear_berth,
// cloud_shadow, cloud_shadow_fast). Positions are Tidewater metres, the pool's plane at y = 0, as the map's.
// Needs smpLinearRepeat (the map repeats over its 40 km extent).

// blue_water_clouds::CloudShadowUniforms, 64 bytes. All zero while there are no cloud shadows.
struct TwCloudShadow {
	float3 sun_direction;
	float strength;
	float2 wind_offset;
	float2 camera;
	float size;
	float enabled;
	float2 padding;
	float4 clearing;
};
[[vk::binding(18, 1)]] Texture2D<float4> twCloudMap;
[[vk::binding(19, 1)]] ConstantBuffer<TwCloudShadow> twCloud;

static const float TW_CLOUD_EXTENT = 40000.0;

// xy: map coordinates, z: distance from the camera over the map's half extent.
float3 twCloudUv(float3 P) {
	let sun = twCloud.sun_direction;
	let ground = P.xz - sun.xz * (P.y / max(sun.y, 0.02));
	let edge = max(abs(ground.x - twCloud.camera.x), abs(ground.y - twCloud.camera.y)) / (TW_CLOUD_EXTENT * 0.5);
	return float3((ground - twCloud.wind_offset) / TW_CLOUD_EXTENT, edge);
}

float twCloudShade(float3 P, float value, float edge) {
	let t = clamp((edge - 1.0) / -0.15, 0.0, 1.0);
	let fade = t * t * (3.0 - 2.0 * t);
	let shade = lerp(1.0, value, twCloud.strength * fade);
	if (twCloud.clearing.w <= 0.0) { return shade; }
	let clear = 1.0 - smoothstep(twCloud.clearing.z, twCloud.clearing.w, distance(P.xz, twCloud.clearing.xy));
	return lerp(shade, 1.0, clear);
}

// cloud_shadow: cubic B-spline through four bilinear reads (the map's texels are 40 m).
float twCloudShadow(float3 P) {
	if (twCloud.enabled < 0.5) { return 1.0; }
	let at = twCloudUv(P);
	let size = twCloud.size;
	let coord = at.xy * size - 0.5;
	let base = floor(coord);
	let f = coord - base;
	let f2 = f * f;
	let f3 = f2 * f;
	let one = 1.0 - f;
	let w0 = one * one * one / 6.0;
	let w1 = (f3 * 3.0 - f2 * 6.0 + 4.0) / 6.0;
	let w2 = (f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0) / 6.0;
	let w3 = f3 / 6.0;
	let g0 = w0 + w1;
	let g1 = w2 + w3;
	let p0 = (base - 0.5 + w1 / g0) / size;
	let p1 = (base + 1.5 + w3 / g1) / size;
	let a = twCloudMap.SampleLevel(smpLinearRepeat, float2(p1.x, p1.y), 0.0).r;
	let b = twCloudMap.SampleLevel(smpLinearRepeat, float2(p0.x, p1.y), 0.0).r;
	let c = twCloudMap.SampleLevel(smpLinearRepeat, float2(p1.x, p0.y), 0.0).r;
	let d = twCloudMap.SampleLevel(smpLinearRepeat, float2(p0.x, p0.y), 0.0).r;
	return twCloudShade(P, lerp(lerp(a, b, g0.x), lerp(c, d, g0.x), g0.y), at.z);
}

// cloud_shadow_fast: one bilinear read, for the haze march.
float twCloudShadowFast(float3 P) {
	if (twCloud.enabled < 0.5) { return 1.0; }
	let at = twCloudUv(P);
	return twCloudShade(P, twCloudMap.SampleLevel(smpLinearRepeat, at.xy, 0.0).r, at.z);
}
#endif
