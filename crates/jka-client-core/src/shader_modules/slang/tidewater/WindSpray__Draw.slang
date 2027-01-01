// DJK_ROW_MAJOR
// Sea spray over the finished scene: the mist on the waves (mist_vs, mist_fs), then the drops (vs, fs).
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_frame.slang"
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
#include "djk_shared/tw_common_a74bdbf8.slang"
#include "djk_shared/tw_hashes_5e5c27b3.slang"
#include "djk_shared/tw_depth_ca6467fa.slang"
#include "djk_shared/tw_cloud_shadow.slang"
#include "djk_shared/tw_wind_spray.slang"
[[vk::binding(0, 1)]] StructuredBuffer<SprayBurst> bursts;
[[vk::binding(1, 1)]] StructuredBuffer<uint> live;
#ifdef SPRAY_MS
[[vk::binding(2, 1)]] Texture2DMS<float> sceneDepth;
#else
[[vk::binding(2, 1)]] Texture2D<float> sceneDepth;
#endif
[[vk::binding(3, 1)]] Texture2D<float4> wispNoise;     // sea_detail_noise: x, five cells a tile
[[vk::binding(4, 1)]] StructuredBuffer<float4> waterQueryResults; // 64: the sky's light (WaterSkyLight)
[[vk::binding(5, 1)]] ConstantBuffer<SprayParams> spray;
[[vk::binding(6, 1)]] Texture2D<float4> mistLayer;     // WindSpray__Update: r water height, g mist

float3 skyLight() { return spray.roomLight > 0.5 ? frame.skyIrradiance : waterQueryResults[64].xyz; }
float3 sunLight(float3 at) { return frame.sunColor * (twCloudShadow(at) * smoothstep(-0.02, 0.05, frame.sunDir.y)); }
// White water scatters light so often that little of the sky's blue is left.
float3 whitened(float3 light) { return lerp(light, float3(dot(light, float3(0.2126, 0.7152, 0.0722)) * 1.1), 0.6); }
float forward(float cosine, float g) { return (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5)); }

// --- the mist: the march of effects/ground_fog.slang over a layer that lies on the waves ---------------------

static const int STEPS = 28;
static const float EXTINCTION = 1.0; // 1/m in the thickest of it
static const float MOST = 0.65;

struct MistOut { float4 pos : SV_Position; };

[shader("vertex")]
MistOut mist_vs(uint vertex : SV_VulkanVertexID) {
	MistOut o;
	o.pos = float4(float((vertex << 1u) & 2u) * 2.0 - 1.0, 1.0 - float(vertex & 2u) * 2.0, 0.0, 1.0);
	return o;
}

// x density 0..1, y height over the mist's top, z its thickness.
float3 mistAt(float3 at) {
	let here = mistLayer.SampleLevel(smpLinearRepeat, (at.xz - spray.mistOffset) / MIST_SIZE, 0.0).xy;
	let thick = lerp(0.3, MIST_THICK, here.y) * spray.lift;
	let over = at.y - here.x;
	let k = sat(1.0 - over / thick);
	return float3(here.y * k * k * (3.0 - 2.0 * k), over - thick, thick);
}

[shader("fragment")]
float4 mist_fs(MistOut i) : SV_Target0 {
	let pixel = int2(i.pos.xy);
#ifdef SPRAY_MS
	let depth = sceneDepth.Load(pixel, 0);
#else
	let depth = sceneDepth.Load(int3(pixel, 0));
#endif
	let uv = i.pos.xy * frame.invResolution;
	let eye = frame.cameraPos;
	let ray = viewRay(uv);
	float end = depth > 0.0 ? viewDepth(depth) / max(-mul(float4(ray, 0.0), frame.view).z, 1.0e-4) : 1.0e6;

	// The part of the ray over the window, between the troughs and the highest mist.
	let radius = MIST_SIZE * 0.48;
	let flat = max(length(ray.xz), 1.0e-5);
	end = min(end, radius / flat);
	let slab = (frame.seaLevel - eye.y + float2(-1.2 * spray.waves - 1.0, 1.1 * spray.waves + MIST_THICK * spray.lift))
		/ (abs(ray.y) < 1.0e-5 ? 1.0e-5 : ray.y);
	float t = max(min(slab.x, slab.y), 0.0);
	end = min(end, max(slab.x, slab.y));
	if (end <= t) { discard; }

	// Above the mist the steps close in on its top, inside they follow its thickness. A wave may rise to meet them.
	let descent = max(-ray.y, 0.0) + 0.35 * flat;
	var last = mistAt(eye + ray * t);
	float total = 0.0;
	float centre = 0.0;
	for (int n = 0; n < STEPS; n++) {
		let left = end - t;
		if (left < 0.01) { break; }
		float stride = last.y > 0.0 ? last.y / descent * 0.8 : last.z * 0.3 / descent;
		stride = max(stride, 0.08 + 0.02 * t);
		// Never short of steps before the water, or the mist in front of it is lost.
		if (n > STEPS / 2) { stride = max(stride, left / float(STEPS - n)); }
		stride = min(stride, left);
		let next = mistAt(eye + ray * (t + stride));
		let amount = 0.5 * (last.x + next.x) * stride * smoothstep(0.0, 1.5, t + stride);
		total += amount;
		centre += amount * (t + 0.5 * stride);
		t += stride;
		last = next;
	}
	if (total <= 2.0e-3) { discard; }
	let far = centre / total;
	let at = eye + ray * far;

	// Drawn out along the wind and carried with it; far off the wisps are smaller than a pixel.
	let blown = at.xz - spray.mistOffset;
	let along = float2(dot(blown, spray.windDir), dot(blown, float2(-spray.windDir.y, spray.windDir.x)));
	let lod = log2(max(far * 0.05, 1.0));
	let wisps = 0.6 * wispNoise.SampleLevel(smpLinearRepeat, along / float2(34.0, 11.0), lod).x
		+ 0.4 * wispNoise.SampleLevel(smpLinearRepeat, along.yx / float2(4.3, 15.0) + 0.37, lod + 1.0).x;
	total *= lerp(0.15, 1.9, smoothstep(0.25, 0.75, wisps));

	let alpha = MOST * (1.0 - exp(-total * EXTINCTION * spray.mist / MOST)) * (1.0 - smoothstep(0.7, 1.0, far * flat / radius));
	let light = whitened(skyLight() * 0.85 + sunLight(at) * (0.17 * INV_PI + 0.3 * forward(dot(ray, frame.sunDir), 0.7)));
	return float4(light * alpha, alpha);
}

// --- the drops ----------------------------------------------------------------------------------------------

#include "djk_shared/tw_spray_drop.slang"

[shader("vertex")]
DropOut vs(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
	DropOut o = {};
	o.pos = float4(0.0, 0.0, 2.0, 1.0);
	let b = bursts[live[instance]];
	let drop = vertex / 6u;
	let v = vertex % 6u;
	// A burst is a few shreds of water; the drops of one leave together.
	let a = pcg3(uint3(b.seed, drop % 11u, 0x2545f491u));
	let c = pcg3(uint3(b.seed, drop, 0x51ed270bu));
	let d = pcg3(uint3(drop, b.seed, 0x9e3779b9u));
	let shred = float3(u32ToUnit(a.x), u32ToUnit(a.y), u32ToUnit(a.z));
	let own = float3(u32ToUnit(c.x), u32ToUnit(c.y), u32ToUnit(c.z));
	let more = float3(u32ToUnit(d.x), u32ToUnit(d.y), u32ToUnit(d.z));

	let delay = BURST_EMIT * (0.55 * shred.y + 0.45 * own.x);
	let t = frame.time - b.start - delay;
	let life = DROP_LIFE * lerp(0.4, 1.0, more.y) * min(spray.lift, 1.0);
	if (t <= 0.0 || t >= life) { return o; }

	let wind = float3(spray.windDir.x, 0.0, spray.windDir.y);
	let across = float3(-wind.z, 0.0, wind.x);
	let size = own.y * own.y * own.y;
	let radius = lerp(0.004, 0.013, size);
	// Thrown up off the crest, which runs on under it, then slowed to the wind and its own fall.
	let drag = lerp(3.6, 1.1, sqrt(size));
	let thrown = float3(0.0, lerp(1.2, 5.0, shred.z) * (0.55 + 0.6 * own.z) * spray.lift * (0.6 + 0.4 * b.strength), 0.0)
		+ wind * (spray.wind * lerp(0.3, 0.6, more.x)) + across * (1.6 * (more.z - 0.5));
	let settled = wind * (spray.wind * lerp(0.75, 0.95, more.x)) - float3(0.0, 9.81 / drag, 0.0);
	let slowed = exp(-drag * t);
	let from = b.pos + across * ((shred.x - 0.5) * 2.4 + (more.x - 0.5) * 0.4) + wind * (min(spray.wind, 14.0) * 0.55 * delay + (more.z - 0.5) * 0.5);
	let world = from + settled * t + (thrown - settled) * ((1.0 - slowed) / drag);
	let velocity = settled + (thrown - settled) * slowed;

	let alpha = smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.6, 1.0, t / life))
		* (1.0 - smoothstep(0.75, 1.0, length(b.pos.xz - frame.cameraPos.xz) / (spray.extent * 0.5)));
	if (dropQuad(o, world, velocity, radius, alpha, more.y, v)) { o.sun = sunLight(b.pos); }
	return o;
}

[shader("fragment")]
float4 fs(DropOut i) : SV_Target0 { return dropColor(i, skyLight()); }
