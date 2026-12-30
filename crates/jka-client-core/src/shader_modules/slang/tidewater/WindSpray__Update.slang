// DJK_ROW_MAJOR
// The bursts of sea spray (`bursts`) and the mist on the water (`mist`); see djk_shared/tw_wind_spray.slang.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_frame.slang"
#include "djk_shared/tw_ocean_params.slang"
struct WaterSurfaceParams { float amplitude; float slopeScale; float foamCoverage; float foamSharpness; float foamScale; };
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
[[vk::binding(0, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(1, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(2, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(3, 1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
#include "djk_shared/tw_common_a74bdbf8.slang"
#include "djk_shared/tw_hashes_5e5c27b3.slang"
#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"
#include "djk_shared/tw_water_query_height_faf26cdd.slang"
#include "djk_shared/tw_wind_spray.slang"
[[vk::binding(4, 1)]] ConstantBuffer<SprayParams> spray;
#ifdef SPRAY_MIST
[[vk::binding(5, 1)]] RWStructuredBuffer<float> mistHistory;
[[vk::binding(6, 1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> mistLayer; // r water height, g mist 0..1
#else
[[vk::binding(5, 1)]] RWStructuredBuffer<SprayBurst> bursts;
[[vk::binding(6, 1)]] RWStructuredBuffer<uint> live;
[[vk::binding(7, 1)]] RWStructuredBuffer<uint> drawArgs;
#endif

int2 wrapped(int2 v, int n) { return ((v % n) + n) % n; }

bool outsidePool(float2 at) {
	return spray.bounded > 0.5 && (any(at < spray.bounds.xy) || any(at > spray.bounds.zw));
}

// How hard the crest at an undisplaced point folds, 0..1.
float breaking(float2 x0) {
	float2 squeeze = 0.0;
	for (int c = 0; c < 4; c++) {
		squeeze += oceanDerivativesAt(oceanDerivatives, x0, c, 0.0).zw;
	}
	squeeze = squeeze * (waterSurface.amplitude * oceanFoamStrain()) + 1.0;
	return sat((FOLDING - squeeze.x * squeeze.y) * 3.5) * (1.0 - smoothstep(0.0, 0.5, 1.0 - shoreAt(x0).y));
}

#ifdef SPRAY_MIST
static const float MIST_LASTS = 1.8; // seconds to 1/e

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
	let n = int(MIST_CELLS);
	let cell = spray.mistBase + wrapped(int2(id.xy) - spray.mistBase, n);
	let at = (float2(cell) + 0.5) * MIST_CELL + spray.mistOffset;
	// The water over this spot, as waterQueryHeightAtXZ.
	var x0 = at;
	for (int i = 0; i < (oceanSailing() ? 5 : 2); i++) { x0 = at - waterQueryDispAt(x0, 500.0).xz; }
	let height = frame.seaLevel + waterQueryDispAt(x0, 500.0).y;

	let index = id.y * MIST_CELLS + id.x;
	let before = cell + spray.mistMoved - spray.mistBase;
	var mist = all(before >= 0) && all(before < n) ? mistHistory[index] : 0.0;
	mist *= exp(-spray.mistDt / MIST_LASTS);
	let source = outsidePool(at) ? 0.0 : breaking(x0) * spray.emit;
	if (source > mist) { mist = lerp(source, mist, exp(-spray.mistDt * 9.0)); }
	mistHistory[index] = mist;
	mistLayer.Store(id.xy, float4(height, mist, 0.0, 0.0));
}
#else
// Bursts a second over a fully folded cell.
static const float RATE = 9.0;

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
	let index = id.x;
	if (index >= spray.side * spray.side) { return; }
	var b = bursts[index];
	// An evenly filled square of cells about the camera; each index keeps its cell of the world while it stays inside.
	let side = int(spray.side);
	let slot = int2(int(index) / side, int(index) % side);
	let base = int2(floor(frame.cameraPos.xz / spray.cell)) - side / 2;
	let cell = base + wrapped(slot - base, side);
	var age = frame.time - b.start;
	if (b.strength <= 0.0 || any(b.cell != cell) || age < 0.0 || age > BURST_EMIT + DROP_LIFE) {
		let rand = pcg3(uint3(index, frame.frameIndex, asuint(frame.time)));
		let x0 = (float2(cell) + float2(u32ToUnit(rand.x), u32ToUnit(rand.y))) * spray.cell;
		let fold = breaking(x0);
		let was = b.strength;
		b.strength = 0.0;
		if (fold > 0.0 && !outsidePool(x0)
			&& u32ToUnit(rand.z) < 1.0 - exp(-RATE * fold * spray.emit * clamp(frame.dt, 0.0, 0.1))) {
			b.pos = float3(x0.x, frame.seaLevel, x0.y) + waterQueryDispAt(x0, 500.0);
			b.start = frame.time;
			b.cell = cell;
			b.strength = max(fold, 0.05);
			b.seed = rand.x ^ rand.z;
			age = 0.0;
		}
		if (was > 0.0 || b.strength > 0.0) { bursts[index] = b; }
		if (b.strength <= 0.0) { return; }
	}

	// Out of the view.
	let middle = b.pos + float3(spray.windDir.x, 0.0, spray.windDir.y) * (spray.wind * 0.5 * age);
	let clip = mul(float4(middle, 1.0), frame.viewProj);
	let reach = 5.0 + spray.wind * 0.5;
	let span = reach * float2(length(float3(frame.viewProj[0].x, frame.viewProj[1].x, frame.viewProj[2].x)),
		length(float3(frame.viewProj[0].y, frame.viewProj[1].y, frame.viewProj[2].y)));
	if (clip.w < -reach || any(abs(clip.xy) > clip.w + span)) { return; }
	uint at = 0u;
	InterlockedAdd(drawArgs[1], 1u, at);
	live[at] = index;
}
#endif
