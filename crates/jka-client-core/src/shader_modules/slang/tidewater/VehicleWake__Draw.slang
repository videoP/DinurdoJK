// DJK_ROW_MAJOR
// The spray of vehicles meeting the water, over the finished scene: the sheets, drop clouds and mist (vs, fs), ported
// from WakeSplashEffects Unity/Assets/Shaders/Spray.shader (c) 2026 Matt Chambers, MIT
// (release-licenses/WakeSplashEffects-MIT.txt), then the drops (drops_vs, drops_fs), drawn as the sea spray's.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_frame.slang"
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
#include "djk_shared/tw_common_a74bdbf8.slang"
#include "djk_shared/tw_hashes_5e5c27b3.slang"
#include "djk_shared/tw_depth_ca6467fa.slang"
#include "djk_shared/tw_cloud_shadow.slang"

struct Sprite {
	float3 pos;
	float width;    // m
	float3 vel;     // m/s
	float along;    // m; 0: turned by `angle` instead of drawn out along its flight
	float alpha;
	float age;      // 0..1
	float angle;
	uint look;      // kind, variant << 8, seed << 16
};
struct VehicleSpray { float roomLight; float3 pad; };
[[vk::binding(0, 1)]] StructuredBuffer<Sprite> sprites;
#ifdef SPRAY_MS
[[vk::binding(1, 1)]] Texture2DMS<float> sceneDepth;
#else
[[vk::binding(1, 1)]] Texture2D<float> sceneDepth;
#endif
[[vk::binding(2, 1)]] Texture2DArray<float4> sheets;
[[vk::binding(3, 1)]] StructuredBuffer<float4> waterQueryResults; // 64: the sky's light (WaterSkyLight)
[[vk::binding(4, 1)]] ConstantBuffer<VehicleSpray> spray;

float3 skyLight() { return spray.roomLight > 0.5 ? frame.skyIrradiance : waterQueryResults[64].xyz; }
float3 sunLight(float3 at) { return frame.sunColor * (twCloudShadow(at) * smoothstep(-0.02, 0.05, frame.sunDir.y)); }
// White water scatters light so often that little of the sky's blue is left.
float3 whitened(float3 light) { return lerp(light, float3(dot(light, float3(0.2126, 0.7152, 0.0722)) * 1.1), 0.6); }
#include "djk_shared/tw_spray_drop.slang"

// By kind (vehicle_wake/sim.rs): the material's _Erode; layer, _Bright, _Rim, _Fade.
static const uint CLOUD = 4u;
static const uint HAZE = 7u;
static const float4 ERODE[5] = { float4(0.0), float4(0.1, 0.5, 0.3, 0.4), float4(0.12, 0.75, 0.25, 0.4), float4(0.06, 0.55, 0.45, 0.6), float4(0.06, 0.55, 0.4, 0.6) };
static const float4 SURFACE[8] = { float4(0.0), float4(0.0, 1.1, 1.0, 0.0), float4(0.0, 1.04, 0.0, 1.0), float4(1.0, 1.15, 1.0, 0.0), float4(1.0, 1.1, 1.0, 0.6),
	float4(2.0, 1.0, 0.0, 0.0), float4(3.0, 1.0, 0.0, 0.0), float4(3.0, 1.0, 0.0, 0.0) };

struct SpriteOut {
	float4 pos : SV_Position;
	[[vk::location(0)]] float3 uv : TEXCOORD0;                     // sheet, layer
	[[vk::location(1)]] float4 world : TEXCOORD1;                  // w: view depth
	[[vk::location(2)]] nointerpolation float4 state : TEXCOORD2;  // alpha, age, soft depth (m), kind
	[[vk::location(3)]] nointerpolation float3 light : TEXCOORD3;
	[[vk::location(4)]] nointerpolation float3 sun : TEXCOORD4;
};

[shader("vertex")]
SpriteOut vs(uint v : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
	SpriteOut o = {};
	o.pos = float4(0.0, 0.0, 2.0, 1.0);
	let s = sprites[instance];
	let kind = min(s.look & 255u, HAZE);
	let toEye = frame.cameraPos - s.pos;
	let away = max(length(toEye), 1.0e-3);
	let facing = toEye / away;
	// One the eye is nearly inside of only veils the view.
	let alpha = s.alpha * smoothstep(0.15, 0.8, away / s.width);
	if (alpha < 0.002) { return o; }

	// Up on the screen, then turned, or along the flight as far as that is seen from the side.
	let right = float3(frame.view[0][0], frame.view[1][0], frame.view[2][0]);
	float3 axis = normalize(right - facing * dot(right, facing));
	float along = s.width;
	if (s.along > 0.0) {
		let speed = length(s.vel);
		let flight = s.vel / max(speed, 1.0e-3);
		let across = flight - facing * dot(flight, facing);
		let side = length(across);
		if (side > 0.02) { axis = across / side; }
		along = max(s.along * side, s.width);
	} else {
		axis = axis * cos(s.angle) + cross(facing, axis) * sin(s.angle);
	}
	let corner = float2((v == 1u || v == 2u || v == 4u) ? 1.0 : -1.0, (v == 2u || v == 4u || v == 5u) ? 1.0 : -1.0);
	let world = s.pos + axis * (corner.x * 0.5 * along) + cross(facing, axis) * (corner.y * 0.5 * s.width);
	let mv = mul(float4(world, 1.0), frame.view);
	o.pos = mul(mv, frame.proj);
	let variant = s.look >> 8u;
	o.uv = float3((corner * 0.498 + 0.5 + float2(float(variant & 1u), float((variant >> 1u) & 1u))) * 0.5, SURFACE[kind].x);
	o.world = float4(world, -mv.z);
	o.state = float4(alpha, s.age, clamp(0.5 * s.width, 0.1, 1.0), float(kind));
	o.sun = sunLight(s.pos) * INV_PI;
	o.light = whitened(skyLight() * 0.95 + o.sun * (0.25 + 0.75 * max(frame.sunDir.y, 0.0))) * 0.95;
	return o;
}

[shader("fragment")]
float4 fs(SpriteOut i) : SV_Target0 {
	let kind = uint(i.state.w + 0.5);
	let surface = SURFACE[kind];
	let alpha = i.state.x;
	let age = i.state.y;
	let t = sheets.Sample(smpLinearClamp, i.uv);
	float a = 0.0;
	float3 color = i.light;
	if (kind <= CLOUD) {
		// The threshold rises as its alpha falls and a little with age: it breaks up instead of going see-through.
		let erode = ERODE[kind];
		let th = erode.x + erode.y * (1.0 - alpha) + erode.z * age;
		let w = max(fwidth(t.r) * 0.8, 0.01);
		let thick = sat((t.r - th) * 5.0);
		a = smoothstep(th - w, th + w, t.r) * lerp(erode.w, 0.85, thick) * lerp(0.6, 1.0, t.g);
		a *= (1.0 - surface.w * smoothstep(0.25, 1.0, age)) * sat(alpha * 6.0);
		// Thick parts a touch darker, thin parts glowing with the sun behind them.
		let back = pow(sat(dot(normalize(i.world.xyz - frame.cameraPos), frame.sunDir)), 5.0);
		let shade = lerp(lerp(0.78, 1.0, t.g), lerp(0.66, 1.0, sat(t.g * 0.6 + 0.4 * (1.0 - thick))), surface.z);
		color = (i.light * shade + i.sun * (back * (1.0 - 0.6 * thick) * 0.7)) * surface.y;
	} else {
		a = t.a * alpha;
		color *= t.r;
	}
	if (a < 0.002) { discard; }
	let pixel = int2(i.pos.xy);
#ifdef SPRAY_MS
	let depth = sceneDepth.Load(pixel, 0);
#else
	let depth = sceneDepth.Load(int3(pixel, 0));
#endif
	if (depth > 0.0) { a *= sat((viewDepth(depth) - i.world.w) / i.state.z); }
	// The haze only adds light.
	return float4(color * a, kind == HAZE ? 0.0 : a);
}

// --- the drops: each of the simulation's particles is a cluster of them --------------------------------------

static const float LARGEST = 0.016;

[shader("vertex")]
DropOut drops_vs(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
	DropOut o = {};
	o.pos = float4(0.0, 0.0, 2.0, 1.0);
	let s = sprites[instance];
	let seed = s.look >> 16u;
	let a = pcg3(uint3(seed, vertex / 6u, 0x51ed270bu));
	let b = pcg3(uint3(vertex / 6u, seed, 0x9e3779b9u));
	let spot = float3(u32ToUnit(a.x), u32ToUnit(a.y), u32ToUnit(a.z));
	let own = float3(u32ToUnit(b.x), u32ToUnit(b.y), u32ToUnit(b.z));
	let polar = acos(1.0 - 2.0 * spot.x);
	let turn = TWO_PI * spot.y;
	let offset = float3(sin(polar) * cos(turn), cos(polar), sin(polar) * sin(turn)) * pow(spot.z, 1.0 / 3.0);
	// The reference's droplet sheet: 9 to 16 drops of 1.2 to 3.4 texels of 64, within 0.36 of the sprite.
	let radius = clamp(lerp(1.2, 3.4, own.x * own.x) / 64.0 * s.width, 0.003, LARGEST);
	let world = s.pos + offset * (0.36 * s.width);
	if (dropQuad(o, world, s.vel + offset, radius, s.alpha * lerp(0.6, 1.0, own.y), own.z, vertex % 6u)) { o.sun = sunLight(s.pos); }
	return o;
}

[shader("fragment")]
float4 drops_fs(DropOut i) : SV_Target0 { return dropColor(i, skyLight()); }
