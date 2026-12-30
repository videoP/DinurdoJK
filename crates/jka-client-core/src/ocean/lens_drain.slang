// ShoreBreak wet-glass drain (main-CIxRMmyv.js `drainGlass`, QT), for every water (lens_drain.rs). Final-image
// adapter, after TAA and bloom.
// Upstream uv has y up (water drains toward y = 0); this fullscreen uv has y down, so work in uvp = (u, 1 - v).
struct FSIn { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };
[shader("vertex")] FSIn vs(uint i : SV_VulkanVertexID) {
    let p = float2(float((i << 1u) & 2u), float(i & 2u));
    FSIn o = {}; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = float2(p.x, 1.0 - p.y); return o;
}
struct LensParams { float elapsed; float seed; float aspect; float gain; float2 light; float2 pad; };
[[vk::binding(0,0)]] ConstantBuffer<LensParams> lensParams;
[[vk::binding(1,0)]] Texture2D<float4> lensSharpTex;
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
static const float LENS_DRAIN = 0.94; // KT: seconds the sheet takes to clear
float3 lensScene(float2 p) { return lensSharpTex.SampleLevel(smpLinearClamp,float2(p.x,1.0-p.y),0.0).rgb; }
float runNoise(float x) {
	let i = floor(x); let f = frac(x);
	var n = frac((i + float2(0.0,1.0)) * 0.1031);
	n *= n + 33.33;
	n = frac(n * (n + n));
	return lerp(n.x,n.y,f*f*(3.0-2.0*f)) - 0.5;
}
// A falling contact line opens patches of clear glass. Thickness gradients turn the image at the meniscus
// and in narrow rivulets.
float3 drainGlass(float3 scene, float2 uv) {
	uint tw; uint th; lensSharpTex.GetDimensions(tw,th);
	let H = float(th);
	let t = lensParams.elapsed;
	let y = uv.y + t*(0.59+1.77*t);
	let x = (uv.x-0.5)*lensParams.aspect;
	let seed = lensParams.seed;
	// The retreating edge sticks to different points on the housing.
	// Low-frequency bends stay on the glass, finer ripples move with the film.
	let curve = runNoise(uv.y*2.61+x*4.7+seed);
	let wrinkle = runNoise(4.1*y-3.75*x+seed*0.72);
	let a = x+0.112*curve+0.038*wrinkle+0.024*runNoise(7.52*y+3.83*x);
	let u = a+seed;
	let slow = runNoise(u*5.1);
	let v = runNoise(u*14.8+wrinkle*0.53);
	let trail = runNoise(u*28.6+0.37*curve+y*2.47);
	let channel = slow+0.5*v+0.24*trail+0.22*curve;
	let bead = runNoise(6.26*y+u*8.54);
	let pinch = 0.49*wrinkle+0.33*bead-0.52*uv.y;
	let gutter = smoothstep(0.08,0.68,channel+pinch*smoothstep(0.03,0.46,t));
	let front = 1.17-1.59*t-2.46*t*t+0.49*channel+0.52*gutter
		-0.22*exp(-11.0*x*x)*smoothstep(0.04,0.28,t);
	let h = front-uv.y;
	let rim = exp(-abs(h)*32.0);
	let sheet = smoothstep(-0.037,0.067,h);
	let wake = gutter*smoothstep(-0.89,-0.075,h)*smoothstep(0.0,0.15,t);
	let depth = sheet*(0.48+0.18*channel+0.20*wrinkle+0.13*bead)+0.22*rim+0.16*wake;
	// Upstream slope is per pixel with y up; the screen y axis here runs the other way (sign of d(uv.y)/dy).
	let slope = float2(ddx(depth), ddy(depth)*sign(ddy(uv.y)))*H;
	let activeArea = (1.0-smoothstep(0.48,LENS_DRAIN,t))*smoothstep(0.0,0.047,t)*lensParams.gain;
	let f = clamp(0.75*sheet+0.68*rim+0.51*wake,0.0,1.0)*activeArea;
	if ( f < 0.001 ) { return scene; }
	let scale = float2(1.0/lensParams.aspect,1.0);
	let bend = 0.0046*slope*rsqrt(1.0+0.009*dot(slope,slope));
	let p = uv+scale*(bend+float2(0.027*channel+0.014*bead,-0.019*depth));
	let aperture = scale*(0.0025+0.006*rim+0.0035*sheet);
	var col = lensScene(p)*0.28
		+0.18*lensScene(p+aperture*float2(0.84,0.31))
		+0.18*lensScene(p+aperture*float2(-0.84,-0.31))
		+0.18*lensScene(p+aperture*float2(-0.31,0.84))
		+0.18*lensScene(p+aperture*float2(0.31,-0.84));
	col *= 1.0+clamp(dot(bend,lensParams.light)*3.3,-0.13,0.15);
	col += float3(0.48,0.72,0.93)*rim*0.067;
	return lerp(scene,col,f);
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 {
	let scene = lensSharpTex.SampleLevel(smpLinearClamp,v.uv,0.0).rgb;
	return float4(drainGlass(scene,float2(v.uv.x,1.0-v.uv.y)),1.0);
}
