// DJK_ROW_MAJOR
// The foam of the vehicles' wakes, laid flat about the camera for the water to draw (tw_vehicle_foam): ported from
// WakeSplashEffects Unity/Assets/Shaders/FoamMap.shader and WakeFoam.cginc, (c) 2026 Matt Chambers, MIT.
// r the foam on the surface, g the bubbles under it, b the share of r that is a splash's whitewater.
struct FoamPatch {
	float2 at;
	float2 size;   // across, along (m)
	float angle;
	float age;     // 0..1
	float alpha;
	float look;    // 0 wake, 1 splash, 2 upwelling; its fraction picks the variant
};
struct FoamWindow { float2 centre; float invExtent; float pad; };
[[vk::binding(0, 0)]] SamplerState smp;
[[vk::binding(1, 0)]] Texture2DArray<float4> sheets;
[[vk::binding(2, 0)]] StructuredBuffer<FoamPatch> patches;
[[vk::binding(3, 0)]] ConstantBuffer<FoamWindow> window;

static const float FOAM_LAYER = 4.0;
// _Crisp, _Under, _Churn
static const float3 LOOKS[3] = { float3(0.0, 0.3, 0.0), float3(0.6, 0.55, 1.0), float3(0.85, 1.0, 0.0) };

struct PatchOut {
	float4 pos : SV_Position;
	[[vk::location(0)]] float2 uv : TEXCOORD0;
	[[vk::location(1)]] nointerpolation float4 state : TEXCOORD1; // age, alpha, variant's corner
	[[vk::location(2)]] nointerpolation float3 look : TEXCOORD2;
};

[shader("vertex")]
PatchOut vs(uint v : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) {
	let p = patches[instance];
	let corner = float2((v == 1u || v == 2u || v == 4u) ? 1.0 : -1.0, (v == 2u || v == 4u || v == 5u) ? 1.0 : -1.0);
	let along = float2(cos(p.angle), sin(p.angle));
	let at = p.at + float2(-along.y, along.x) * (corner.x * 0.5 * p.size.x) + along * (corner.y * 0.5 * p.size.y);
	let uv = (at - window.centre) * window.invExtent;
	PatchOut o;
	o.pos = float4(uv.x * 2.0, -uv.y * 2.0, 0.0, 1.0);
	o.uv = corner * 0.5 + 0.5;
	let variant = uint(frac(p.look) * 3.999);
	o.state = float4(p.age, p.alpha, float(variant & 1u), float(variant >> 1u));
	o.look = LOOKS[min(uint(p.look), 2u)];
	return o;
}

float amountOf(float4 t, float age, float crisp) {
	let sg = pow(saturate(age), lerp(0.6, 1.3, crisp));
	let th = lerp(lerp(0.18, 0.24, crisp), lerp(0.78, 1.02, crisp), sg);
	let w = lerp(0.14, 0.025, crisp);
	let dense = lerp(0.3, 1.0, saturate((t.r - th) * 2.5)) * lerp(0.65, 1.0, t.a);
	let body = smoothstep(th - w, th + w, t.r) * lerp(lerp(1.0, 0.3, sg), dense, crisp);
	let veins = t.g * lerp(0.3, 0.85, sg) * smoothstep(0.15, 0.5, t.r + 0.25 * (1.0 - sg)) * saturate(1.0 - crisp * 3.0);
	let mask = lerp(t.b, smoothstep(0.3, 0.38, t.b), crisp);
	return mask * saturate(max(body, veins)) * lerp(lerp(1.0, 0.8, sg), 1.0, crisp);
}

[shader("fragment")]
float4 fs(PatchOut i) : SV_Target0 {
	let crisp = i.look.x;
	let under = i.look.y;
	let alpha = i.state.y;
	let at = float3((i.uv + i.state.zw) * 0.5, FOAM_LAYER);
	let t = sheets.Sample(smp, at);
	let age = lerp(i.state.x, max(i.state.x, 1.0 - alpha), crisp);
	var a = amountOf(t, age, crisp) * lerp(alpha, sqrt(saturate(alpha)), crisp) * (0.86 + 0.14 * t.a);
	// The bubbles, fading slower than the top. Not the reference's mask: its outline shows in water this clear, a blob
	// for each patch. A soft round falloff runs into its neighbours'.
	let off = i.uv * 2.0 - 1.0;
	let fall = saturate(1.0 - dot(off, off));
	let b = fall * fall * pow(saturate(alpha), 0.8) * lerp(0.2, 0.5, under);
	a *= lerp(1.0, 0.4, under);
	return float4(a, b, a * i.look.z, a);
}
