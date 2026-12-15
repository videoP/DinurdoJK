#include "tw_wgsl_compat.slang"
#include "tw_frame.slang"
#include "tw_common_a74bdbf8.slang"
#include "tw_hashes_5e5c27b3.slang"
#include "tw_post_fullscreen.slang"
[[vk::binding(0,0)]] ConstantBuffer<Frame> frame;
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
struct HazeParams { float density; float shafts; float enabled; float frame; float2 sunUV; float ssFade; float hasMedium; float histValid; float plane; float csmEnabled; float units; };
[[vk::binding(2,1)]] ConstantBuffer<HazeParams> hazeParams;
#if !TW_HAZE_BLUR
struct HazeCamera { float4x4 camWorld; float3 camPos; float lensDistance; float4 proj; };
[[vk::binding(4,1)]] ConstantBuffer<HazeCamera> underwaterParams;
#if TW_DEPTH_SAMPLES > 1
[[vk::binding(3,1)]] Texture2DMS<float> hazeDepth;
#else
[[vk::binding(3,1)]] Texture2D<float> hazeDepth;
#endif
float hazeDepthAt(float2 uv) {
    uint w,h;
#if TW_DEPTH_SAMPLES > 1
    uint n; hazeDepth.GetDimensions(w,h,n);
#else
    hazeDepth.GetDimensions(w,h);
#endif
    let p = (int2)(clamp(uv,(float2)(0.0),(float2)(0.9999))*float2(w,h));
#if TW_DEPTH_SAMPLES > 1
    var d=0.0; for (int i=0;i<TW_DEPTH_SAMPLES;i++) { d=max(d,hazeDepth.Load(p,i)); } return d;
#else
    return hazeDepth.Load(int3(p,0));
#endif
}
// reversed-Z depth -> view Z (negative)
float underwaterViewZ(float d) {
	let n = underwaterParams.proj.z; let f = underwaterParams.proj.w;
	return n * f / ( ( n - f ) * d - n );
}

// view-space ray for screen uv (unnormalized, z = -1)
float3 underwaterViewRay(float2 uv) {
	let ndc = float2(uv.x * 2.0 - 1.0, ( 1.0 - uv.y ) * 2.0 - 1.0);
	return float3(ndc.x / underwaterParams.proj.x, ndc.y / underwaterParams.proj.y, -1.0);
}

float3 underwaterWorldDir(float2 uv) {
	return normalize( ( mul(float4(underwaterViewRay( uv ), 0.0), underwaterParams.camWorld) ).xyz );
}
static const float HZ_MARINE_SIGMA = 0.00015;
static const float HZ_MARINE_H = 110.0;
static const float HZ_AEROSOL_SIGMA = 0.000032;
static const float HZ_AEROSOL_H = 1400.0;
static const float HZ_FAR_CLAMP = 60000.0;
static const float HZ_NEAR = 900.0;

// optical depth of one exponential layer from height hc along a ray with direction y component
// vy over distance d
float hazeLayerDepth(float sigma, float H, float hc, float vy, float d) {
	let base = exp( hc / - H ) * sigma;
	let k = vy * d / H;
	let fk = twSelect( H * ( 1.0 - exp( - k ) ) / vy, d, abs( k ) < 1e-3 );
	return base * fk;
}

// unshadowed in-scatter depth of both layers from height hc along a ray (direction y component vy)
// over distance d: 1 - their transmittance
float hazeInScatter(float hc, float vy, float d) {
	return 1.0 - exp( - ( hazeLayerDepth( HZ_MARINE_SIGMA, HZ_MARINE_H, hc, vy, d ) + hazeLayerDepth( HZ_AEROSOL_SIGMA, HZ_AEROSOL_H, hc, vy, d ) ) * hazeParams.density );
}

// Cornette-Shanks (strong forward lobe) plus a little isotropic scattering
// (a softer lobe than coastal aerosol's ~0.76: toward the sun the haze glared over everything
// in front of it and washed distant foliage out to white)
float hazePhase(float cosT) {
	let g = 0.62; let g2 = g * g;
	let cs = 3.0 * ( 1.0 - g2 ) / ( 8.0 * PI * ( 2.0 + g2 ) ) * ( cosT * cosT + 1.0 ) / pow( max( 1.0 + g2 - cosT * 2.0 * g, 1e-4 ), 1.5 );
	return cs * 0.7 + 0.3 / ( 4.0 * PI );
}

// The host clears reversed-Z to exactly zero. Extended water writes positive
// depths even beyond the scene far plane; an epsilon would erase that water.
bool hazeIsSky(float d) { return d <= 0.0; }

struct HazeRay { float dist; float3 dir; bool sky; float rayLen; };

// view distance of the pixel (reversed-Z depth, sky = 0) and its world direction
HazeRay hazeRay(float2 uv) {
	let d = hazeDepthAt(uv);
	let ray = underwaterViewRay( uv );
	HazeRay r;
	r.rayLen = length( ray );
	r.sky = hazeIsSky(d);
	if (r.sky) {
		r.dist = HZ_FAR_CLAMP;
	} else {
		let safeDepth = max(d, 1e-20);
		var viewDistance = -underwaterViewZ(safeDepth);
		if (frame.horizonDepth > 0.5) {
			// Water vertices use max(finiteClipZ, near * scale). Both depth
			// branches decrease with distance, so the inverse of their max
			// is the max of the two inverses. This is continuous at the seam.
			// Ordinary geometry is unchanged except in the last 0.1% of
			// the finite depth range in view distance (no water ID in this pass).
			viewDistance = max(viewDistance, frame.twNear * TW_HORIZON_CLIP_Z_SCALE / safeDepth);
		}
		r.dist = min(viewDistance * r.rayLen, HZ_FAR_CLAMP);
	}
	r.dir = normalize( ( mul(float4(ray, 0.0), underwaterParams.camWorld) ).xyz );
	return r;
}
#endif
