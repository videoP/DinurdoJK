#ifndef TW_VEHICLE_FOAM_WATER
#define TW_VEHICLE_FOAM_WATER
// The foam of the vehicles' wakes on the water (ocean/tidewater/vehicle_wake.rs), ported from WakeSplashEffects
// Unity/Assets/Shaders/OceanFoam.shader (MapFoam, SurfaceFoam, Whitewater), (c) 2026 Matt Chambers, MIT
// (release-licenses/WakeSplashEffects-MIT.txt). Its light is the water's own. Positions are Tidewater metres.
struct TwVehicleFoam {
	// Centre xz and 1 / extent of the near and the far map; w: drawn at all.
	float4 near;
	float4 far;
};
[[vk::binding(35, 1)]] Texture2DArray<float4> twVehicleFoamMap;
[[vk::binding(36, 1)]] Texture2D<float4> twVehicleLace;
[[vk::binding(37, 1)]] ConstantBuffer<TwVehicleFoam> twVehicle;

#if TW_VEHICLE_FOAM
static const float VF_MAP_TEXELS = 2048.0;

// r the foam on the surface, g the bubbles under it, b the part of r that is a splash's whitewater.
float3 vehicleFoamMap(float2 xz, float fw) {
	let f = (xz - twVehicle.far.xy) * twVehicle.far.z;
	let edge = length(f) * 2.0;
	if (edge >= 0.98) { return (float3)(0.0); }
	let n = (xz - twVehicle.near.xy) * twVehicle.near.z;
	let close = 1.0 - smoothstep(0.75, 0.97, max(abs(n.x), abs(n.y)) * 2.0);
	float3 seen = (float3)(0.0);
	if (close < 1.0) {
		let lod = log2(max(fw * VF_MAP_TEXELS * twVehicle.far.z, 1.0));
		seen = twVehicleFoamMap.SampleLevel(smpLinearClamp, float3(f + 0.5, 1.0), lod).rgb * (1.0 - smoothstep(0.6, 0.98, edge));
	}
	if (close > 0.0) {
		let lod = log2(max(fw * VF_MAP_TEXELS * twVehicle.near.z, 1.0));
		seen = lerp(seen, twVehicleFoamMap.SampleLevel(smpLinearClamp, float3(n + 0.5, 0.0), lod).rgb, close);
	}
	return seen;
}

float vfHash(float2 q) { return frac(sin(dot(q, float2(127.1, 311.7))) * 43758.5453); }
float vfNoise(float2 q) {
	let i = floor(q);
	let f = q - i;
	let u = f * f * (3.0 - 2.0 * f);
	return lerp(lerp(vfHash(i), vfHash(i + float2(1.0, 0.0)), u.x), lerp(vfHash(i + float2(0.0, 1.0)), vfHash(i + 1.0), u.x), u.y);
}
float4 vfLace(float2 q, float tile, float fw) {
	return twVehicleLace.SampleLevel(smpLinearRepeat, q / tile, log2(max(fw * 1024.0 / tile, 1.0)));
}

// Churned foam as it lies on water: tufts with wispy edges, `r` setting how much of it is foam.
float vfSurface(float r, float2 q, float fw) {
	let T1 = 6.0;
	let T2 = 1.7;
	let v = smoothstep(0.15 * T1, 0.04 * T1, fw);
	if (v <= 0.0) { return r; }
	let t = frame.time * 0.03;
	let w = (float2(vfNoise(q / (2.0 * T1) + t), vfNoise(q / (2.0 * T1) + 7.1 - t)) - 0.5) * 0.8;
	let q2 = float2(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y) + 13.7;
	let blur = 1.0 - smoothstep(0.15, 0.7, r);
	let fb = max(fw, 0.05 * blur);
	let a = vfLace(q + w, T1, fb);
	let b = vfLace(q2 - 0.6 * w, T2, fb);
	let q3 = float2(0.28 * q.x + 0.96 * q.y, -0.96 * q.x + 0.28 * q.y) - 31.9;
	let big = vfLace(q3 + 3.0 * w, 23.0, fw).g;
	let F = saturate((0.7 * a.r + 0.3 * b.g - 0.5) * 1.6 + 0.5);
	let cover = saturate(r * 1.25 + 0.1);
	let th = 1.0 - cover + 0.22 * (b.b - 0.5) + 0.35 * (big - 0.5);
	let fade = smoothstep(0.0, 0.45, r);
	let tufts = smoothstep(th - 0.16 - 0.14 * blur, th + 0.12 + 0.1 * blur, F) * fade;
	let dens = lerp(0.5, 1.0, saturate((F - th) / 0.35)) * lerp(0.7, 1.0, b.b) * lerp(0.85, 1.0, b.r);
	let threads = smoothstep(0.72, 0.95, a.b) * lerp(0.3, 1.0, b.g) * 0.6 * fade * (1.0 - tufts);
	return lerp(r, saturate(max(tufts * dens, threads)), v);
}

// A splash's whitewater: dense and bright, torn into ropes and small gaps.
float vfWhitewater(float r, float2 q, float fw) {
	let t = frame.time * 0.05;
	let w = (float2(vfNoise(q / 3.0 + t), vfNoise(q / 3.0 + 5.3 - t)) - 0.5) * 0.9;
	let q2 = float2(0.6 * q.x + 0.8 * q.y, -0.8 * q.x + 0.6 * q.y) + 4.1;
	let a = vfLace(q + w, 2.4, fw);
	let b = vfLace(q2 - 0.7 * w, 0.8, fw);
	let F = saturate((0.6 * a.r + 0.4 * b.g - 0.5) * 1.5 + 0.5);
	let q3 = float2(0.28 * q.x + 0.96 * q.y, -0.96 * q.x + 0.28 * q.y) - 17.3;
	let big = vfLace(q3 + 2.0 * w, 9.0, fw).g;
	let cover = saturate(r * 1.35 + 0.08);
	let th = 1.0 - cover + 0.45 * (a.b - 0.5) + 0.4 * (big - 0.5);
	let body = smoothstep(th - 0.2, th + 0.14, F);
	let ropes = smoothstep(0.55, 0.9, b.b) * 0.55 * (1.0 - body) * smoothstep(0.05, 0.4, r);
	let s = max(body * lerp(0.5, 1.0, saturate((F - th) / 0.3)) * lerp(0.7, 1.0, b.r), ropes) * smoothstep(0.0, 0.3, r);
	return lerp(saturate(r * 1.3), s, smoothstep(0.5, 0.12, fw));
}

// The bubbles in the water as one cloud: the map blurred past its patches, swirled and thinned by the lace. `around`:
// the map's bubbles about here.
float vfBubbles(float2 xz, float fw, float around) {
	if (around <= 0.002) { return 0.0; }
	let swirl = (float2(vfLace(xz, 31.0, fw).g, vfLace(xz + 11.5, 31.0, fw).g) - 0.5) * 2.4;
	let turned = float2(0.8 * xz.x - 0.6 * xz.y, 0.6 * xz.x + 0.8 * xz.y);
	let thick = 0.6 * vfLace(xz, 19.0, fw).r + 0.4 * vfLace(turned, 7.0, fw).g;
	let w = saturate(vehicleFoamMap(xz + swirl, max(fw, 0.5)).g * lerp(0.6, 1.3, thick)) * smoothstep(0.002, 0.03, around);
	// The sea's colour takes most of its change from the first few bubbles, which drew every faint edge as a hard one:
	// this undoes that, so the tint grows evenly with them.
	return 0.2 * w / (1.2 - w);
}

// x: how much of the water the foam hides, y: the bubbles in the water under it. `fw`: a pixel's size there (m).
float2 twVehicleFoamAt(float2 xz, float fw) {
	if (twVehicle.near.w < 0.5) { return (float2)(0.0); }
	let mapped = vehicleFoamMap(xz, fw);
	let around = vehicleFoamMap(xz, max(fw, 1.0)).g;
	if (max(mapped.r, around) <= 0.002) { return (float2)(0.0); }
	let r = saturate(mapped.r);
	let churn = saturate(mapped.b / max(mapped.r, 0.01));
	float foam = 0.0;
	if (r > 0.002) {
		foam = churn < 0.99 ? vfSurface(r, xz, fw) : 0.0;
		if (churn > 0.01) { foam = lerp(foam, vfWhitewater(r, xz, fw), churn); }
	}
	// foamCover and the reference's own tone curve: the wake's foam to 77 % white, a splash's to 91 %.
	foam *= 1.0 - exp(-2.9 * lerp(0.5, 0.85, churn));
	return float2(foam, vfBubbles(xz, fw, around));
}
#endif
#endif
