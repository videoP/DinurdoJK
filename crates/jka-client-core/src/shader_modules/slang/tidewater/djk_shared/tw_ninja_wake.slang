#ifndef TW_NINJA_WAKE_WATER
#define TW_NINJA_WAKE_WATER
// The shared Fluid Ninja wake (ocean/ninja_lake.rs) on Tidewater. Every vertex stage raises the mesh
// by it (twNinjaDisplacement). With TW_NINJA_WAKE the fragment stage adds the Source lakes' lookup
// (blue-water-gpu/src/lake.slang jka_lake_ninja_wake, jka_lake_host_foam), for which tidewater.rs
// appends the private `ninja_lake_wake` to the source. Positions are Tidewater metres.

struct TwNinjaWake {
	// centre (JKA x / y cm), 1 / extent (cm), enabled
	float4 window;
	float4 params;
};
[[vk::binding(20, 1)]] Texture2D<float4> twNinjaVd;
[[vk::binding(21, 1)]] Texture2D<float4> twNinjaPd;
[[vk::binding(22, 1)]] Texture2D<float4> twNinjaFlow;
[[vk::binding(23, 1)]] ConstantBuffer<TwNinjaWake> twNinja;
[[vk::binding(24, 1)]] Texture2D<float4> twNinjaFoam;

// Wake window coordinates of a surface point; the fade reaches 0 at the window's edge.
float2 twNinjaUv(float2 world) { return (float2(world.x, -world.y) * 100.0 - twNinja.window.xy) * twNinja.window.z + 0.5; }
float twNinjaFade(float2 uv) {
	if (twNinja.window.w < 0.5) { return 0.0; }
	return smoothstep(0.0, 0.1, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
}

// Extra CDLOD levels of the window (cdlod.rs `wake`), gone 2 m inside its edge.
float twNinjaMeshLevels(float2 world) {
	let e = twDjkClip.wake.x;
	if (e <= 0.0 || twNinja.window.w < 0.5) { return 0.0; }
	let uv = twNinjaUv(world);
	return e * smoothstep(0.04, 0.1, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
}

// World position offset (m) of the Lake material (MI_Water_DENSE_Lagoon_murky_wavetile) over its own
// calm surface: MeshDistortMult 10 cm per unit of pressure, MotionVectorScale 2 cm per unit of
// velocity along the flow and up (the graph is ninja_coast_wpo_cm). Left out: its constant offsets,
// the tile map (Tidewater's own waves) and the low-density sink, which would drop the whole window
// while the field fills. r_tidewaterNinjaWakeHeight scales the upward part (DinurdoJK; 1 = the material).
// `spacing` is the mesh's (m): the field is averaged over one vertex cell.
// The field's pressure has no bound under a large sinking model, so from about 20 cm on the lift only
// grows with its logarithm (never past 80 cm): a hard limit made a flat table with a steep rim.
float twNinjaLift(float pressure, float2 v) {
	let knee = 20.0;
	let raw = (pressure * 10.0 + length(v) * 2.0) * twDjkClip.wake.y;
	return sign(raw) * min(knee * log(1.0 + abs(raw) / knee), 80.0);
}
float3 twNinjaDisplacement(float2 world, float spacing) {
	let uv = twNinjaUv(world);
	let fade = twNinjaFade(uv);
	if (fade <= 0.0 || twDjkClip.wake.y <= 0.0) { return (float3)(0.0); }
	let r = spacing * 25.0 * twNinja.window.z;
	var v = (float2)(0.0);
	// The lift is averaged, not the pressure: a steep front then spreads over the cells it crosses.
	var lift = 0.0;
	for (int i = 0; i < 4; i++) {
		let at = uv + float2((i & 1) != 0 ? r : -r, (i & 2) != 0 ? r : -r);
		let flow = twNinjaVd.SampleLevel(smpLinearClamp, at, 0.0).rg;
		v += flow * 0.25;
		lift += twNinjaLift(twNinjaPd.SampleLevel(smpLinearClamp, at, 0.0).r, flow) * 0.25;
	}
	return float3(v.x * 2.0, lift, -v.y * 2.0) * (0.01 * fade);
}

#if TW_NINJA_WAKE
// Host helpers of the private source (jka-ninja lake_api.rs).
float djk_select(float a, float b, bool c) { return twSelect(a, b, c); }
float2 djk_select(float2 a, float2 b, bool c) { return twSelect(a, b, c); }
float3 djk_select(float3 a, float3 b, bool c) { return twSelect(a, b, c); }
float4 textureSample(Texture2D<float4> tex, SamplerState samp, float2 uv) { return tex.Sample(samp, uv); }
float4 textureSampleLevel(Texture2D<float4> tex, SamplerState samp, float2 uv, float level) { return tex.SampleLevel(samp, uv, level); }
float4 ninja_lake_wake(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map, SamplerState clamp_sampler,
	SamplerState wrap_sampler, float2 uv, float2 world_cm, float time);

float twWakeHash(int x, int y, uint seedMix) {
	let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seedMix;
	let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
	let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
	return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}
float twWakeNoise(float2 p, uint seed) {
	let mixed = seed * 0x9e3779b9u;
	let cell = floor(p);
	let f = p - cell;
	let s = f * f * (3.0 - 2.0 * f);
	let x = int(cell.x);
	let y = int(cell.y);
	let top = lerp(twWakeHash(x, y, mixed), twWakeHash(x + 1, y, mixed), s.x);
	let bottom = lerp(twWakeHash(x, y + 1, mixed), twWakeHash(x + 1, y + 1, mixed), s.x);
	return lerp(top, bottom, s.y);
}
// The foam pattern is carried by the water: two copies ride the solved flow half a period apart, each
// faded out where it jumps back. `fresh` 1: each jump takes another piece of the pattern, so patches
// travel and dissolve instead of coming back in place. xy / zw: where the copies are read (cm), returns
// the second one's weight.
float twFoamRide(float2 cm, float2 uv, float t, float fresh, out float4 at) {
	let v = twNinjaVd.SampleLevel(smpLinearClamp, uv, 0.0).rg * 130.0;
	let flow = v * min(1.0, 200.0 / max(length(v), 1.0));
	let cycle = t * 0.6 + twWakeNoise(cm * 0.003, 77u);
	let phase = frac(cycle);
	let other = frac(phase + 0.5);
	let turn = floor(float2(cycle, cycle + 0.5));
	let piece = (turn - floor(turn / 64.0) * 64.0) * fresh;
	at = float4(cm - flow * ((phase - 0.5) / 0.6) + piece.x * float2(731.0, 417.0),
		cm - flow * ((other - 0.5) / 0.6) + piece.y * float2(-653.0, 859.0));
	return abs(phase * 2.0 - 1.0);
}
float twWakeFoamCoverageAt(float2 cm, float t) {
	let n1 = twWakeNoise(cm * 0.022 + float2(t * 0.11, t * 0.07), 71u);
	let n2 = twWakeNoise(cm * 0.061 - float2(t * 0.19, 0.0), 72u);
	let n3 = twWakeNoise(cm * 0.16 + float2(0.0, t * 0.3), 73u);
	return n1 * 0.5 + n2 * 0.33 + n3 * 0.17;
}
float twWakeFoamCoverage(float4 at, float second, float2 cm, float amount, float t) {
	let n = saturate((lerp(twWakeFoamCoverageAt(at.xy, t), twWakeFoamCoverageAt(at.zw, t), second) - 0.5) * 2.6 + 0.5);
	let threshold = 1.0 - saturate(amount * 1.15);
	let cover = smoothstep(threshold - 0.1, threshold + 0.1, n) * smoothstep(0.02, 0.15, amount);
	let bubbles = twWakeNoise(cm * 0.45 + float2(t * 0.5, -t * 0.4), 74u);
	return cover * lerp(0.72, 0.96, bubbles) * lerp(0.8, 1.0, saturate(amount));
}

// lake.slang jka_lake_broken_foam: foam clipped to white around a large model breaks into patches and lace.
float twBrokenFoam(float2 cm, float2 uv, float foam, float t) {
	let heavy = smoothstep(0.35, 0.9, foam);
	if (heavy <= 0.0) { return foam; }
	float4 at;
	let second = twFoamRide(cm, uv, t, 1.0, at);
	let patches = lerp(twWakeNoise(at.xy * 0.0045, 75u) * 0.62 + twWakeNoise(at.xy * 0.012, 76u) * 0.38,
		twWakeNoise(at.zw * 0.0045, 75u) * 0.62 + twWakeNoise(at.zw * 0.012, 76u) * 0.38, second);
	let amount = lerp(0.05, 0.6, smoothstep(0.3, 0.75, patches));
	return lerp(foam, min(foam, twWakeFoamCoverage(at, second, cm, amount, t) * 0.65 + amount * 0.3), heavy);
}

// xy: tilt of the normal along world X and Z, z: foam coverage. Zero outside the window.
float3 twNinjaWakeAt(float2 world, float time) {
	let uv = twNinjaUv(world);
	let fade = twNinjaFade(uv);
	if (fade <= 0.0) { return (float3)(0.0); }
	let cm = float2(world.x, -world.y) * 100.0;
	let w = ninja_lake_wake(twNinjaVd, twNinjaPd, twNinjaFlow, smpLinearClamp, smpLinearRepeat, uv, cm, time);
	var wake = float3(w.x, -w.y, twBrokenFoam(cm, uv, w.z, time)) * fade;
	// The raised mesh's own slope, over a 25 cm cell.
	if (twDjkClip.wake.y > 0.0) {
		let d = 12.5 * twNinja.window.z;
		float4 h;
		for (int i = 0; i < 4; i++) {
			let at = uv + float2(i == 0 ? d : i == 1 ? -d : 0.0, i == 2 ? d : i == 3 ? -d : 0.0);
			h[i] = twNinjaLift(twNinjaPd.SampleLevel(smpLinearClamp, at, 0.0).r, twNinjaVd.SampleLevel(smpLinearClamp, at, 0.0).rg);
		}
		wake.xy += float2(h.y - h.x, h.z - h.w) * (fade / 25.0);
	}
	let amount = twNinjaFoam.SampleLevel(smpLinearClamp, uv, 0.0).r;
	if (amount > 0.01) {
		float4 at;
		let second = twFoamRide(cm, uv, time, 0.0, at);
		wake.z = max(wake.z, twWakeFoamCoverage(at, second, cm, amount, time) * fade);
	}
	return wake;
}
#endif
#endif
