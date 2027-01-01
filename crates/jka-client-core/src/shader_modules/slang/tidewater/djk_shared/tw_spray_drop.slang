#ifndef TW_SPRAY_DROP
#define TW_SPRAY_DROP
// One physical drop of sea spray, drawn as ShoreBreak's (c) 2026 Christopher Canavan, MIT
// (release-licenses/ShoreBreak-MIT.txt), vsDrop and fsDrop. Its flight and light are ours.
// Needs tw_common, tw_frame and the includer's light: float3 whitened(float3).

static const float SHUTTER = 1.0 / 70.0;

struct DropOut {
	float4 pos : SV_Position;
	[[vk::location(0)]] float2 at : TEXCOORD0;                    // pixels, x along the flight
	[[vk::location(1)]] nointerpolation float4 shape : TEXCOORD1; // radius, half length, opacity, seed
	[[vk::location(2)]] nointerpolation float3 sun : TEXCOORD2;
	[[vk::location(3)]] nointerpolation float2 axis : TEXCOORD3;
};

// Vertex `v` (0..5) of a drop's quad. False: nothing to see, `o` unchanged.
bool dropQuad(inout DropOut o, float3 world, float3 velocity, float radius, float opacity, float seed, uint v) {
	float4 mv = mul(float4(world, 1.0), frame.view);
	if (mv.z > -0.1) { return false; }
	let pxm = -mv.z * 2.0 / (abs(frame.proj[1][1]) * frame.resolution.y);
	let rpx = radius / pxm;
	let R = max(rpx, 0.9);
	// Less than its share of a pixel would take: far off a drop stands for the finer ones about it.
	float alpha = min(1.0, rpx / 0.9) * opacity;
	alpha *= smoothstep(0.16, 0.49, -mv.z) * (1.0 - smoothstep(18.0, 52.0, rpx));
	let flight = mul(float4(velocity, 0.0), frame.view).xyz;
	let onScreen = (flight.xy - flight.z * mv.xy / mv.z) / pxm;
	let speed = length(onScreen);
	let streak = min(speed * SHUTTER, R * 9.0) * (1.0 - 0.71 * smoothstep(2.0, 6.0, R));
	alpha *= sqrt(2.0 * R / (2.0 * R + streak));
	if (alpha < 0.004) { return false; }

	let corner = float2((v == 1u || v == 2u || v == 4u) ? 1.0 : -1.0, (v == 2u || v == 4u || v == 5u) ? 1.0 : -1.0);
	let axis = speed > 1.0e-3 ? onScreen / speed : float2(1.0, 0.0);
	o.at = corner * float2(R + 1.0 + 0.5 * streak, R + 1.0);
	mv.xy += (axis * o.at.x + float2(-axis.y, axis.x) * o.at.y) * pxm;
	o.pos = mul(mv, frame.proj);
	o.shape = float4(R, 0.5 * streak, alpha, seed);
	o.axis = axis;
	return true;
}

// Premultiplied; discards where nothing is seen.
float4 dropColor(DropOut i, float3 sky) {
	let R = i.shape.x;
	let r = length(float2(max(abs(i.at.x) - i.shape.y, 0.0), i.at.y));
	// Its tail thins out behind it.
	let head = lerp(1.0, smoothstep(-1.0, 0.7, i.at.x / (R + i.shape.y)), sat(i.shape.y / R));
	let wide = R * lerp(0.4, 1.0, head);
	let seen = (1.0 - smoothstep(wide - 0.6, wide + 0.6, r)) * lerp(0.2, 1.0, head) * lerp(0.45, 1.0, i.shape.w) * i.shape.z;
	if (seen < 0.004) { discard; }
	// A speck is white water, lit as the foam (WaterMaterial foamLit); now and then one flashes in the sun.
	let glint = smoothstep(0.72, 0.98, i.shape.w) * smoothstep(0.81, 1.0, sin(frame.time * (8.0 + 8.0 * i.shape.w) + i.shape.w * 417.0));
	float3 color = whitened(sky * 0.95 + i.sun * INV_PI * (0.25 + 0.75 * max(frame.sunDir.y, 0.0) + 2.0 * glint)) * 0.95;
	float alpha = seen * (0.7 + 0.3 * glint);
	// Close by it is a lens: the sky upside down, a bright rim and the sun in it.
	let resolved = smoothstep(3.0, 8.0, R);
	if (resolved > 0.0) {
		let q = i.at / float2(R + i.shape.y, R);
		let p = i.axis * q.x + float2(-i.axis.y, i.axis.x) * q.y;
		let sun = mul(float4(frame.sunDir, 0.0), frame.view).xy;
		let rim = smoothstep(0.6, 0.95, r / R);
		let toSun = p - sun * 0.5;
		let pin = exp(-dot(toSun, toSun) / (0.011 + 0.12 / (R * R)));
		let lens = sky * lerp(0.35, 1.1, smoothstep(-0.2, 0.25, -p.y)) * lerp(1.0, 0.6, rim) + i.sun * INV_PI * 2.0 * pin;
		color = lerp(color, lens, resolved);
		alpha = lerp(alpha, seen * sat(0.25 + 0.41 * rim + 0.98 * pin), resolved);
	}
	return float4(color * alpha, alpha);
}
#endif
