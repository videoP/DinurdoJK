// Generated from Tidewater FishMaterial.js (MIT), see LICENSE-Tidewater-MIT: the upstream swimming deformation and
// procedural skin, with a DinurdoJK forward-lighting adapter. Positions are map units; length and skin detail are metres.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Frame {
    float4x4 vp;
    float4 eye;
    float4 sun;
    float4 light;
};

struct Input {
    [[vk::location(0)]] float3 p : TEXCOORD0;
    [[vk::location(1)]] float3 n : TEXCOORD1;
    [[vk::location(2)]] float4 data : TEXCOORD2;
    [[vk::location(3)]] float4 pos : TEXCOORD3;
    [[vk::location(4)]] float4 q : TEXCOORD4;
    [[vk::location(5)]] float4 swim : TEXCOORD5;
    [[vk::location(6)]] float4 fade : TEXCOORD6;
};

struct Vary {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float3 local : TEXCOORD2;
    [[vk::location(3)]] float4 data : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 info : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float2 fade : TEXCOORD5;
};

struct Surface {
    float3 albedo;
    float roughness;
    float metalness;
    float specularIntensity;
    float3 normal;
    float3 translucency;
};

static const float4 skinRows[168] = {
float4(0.15292615199615017,0.25415209433082675,0.19461783044157582,0.35750000000000004),
float4(0.5520114015120001,0.6038273388553378,0.6172065624196511,0.8),
float4(0.7912979403326302,0.8227857543962835,0.8227857543962835,0.3),
float4(0.39157247774972326,0.45641102318040466,0.4232676699860717,0.006),
float4(0.31398871337571754,0.3712376804741491,0.35153259950043936,0.02),
float4(0.6866853124353134,0.6866853124353134,0.5271151257058131,0.35),
float4(0.417,0.014,0.03,0.3174),
float4(0.05,0.1,0.4419,0.004),
float4(0.008568125618069307,0.042311410620809675,0.18782077230067787,0.0825),
float4(0.0202885630566524,0.12743768043564743,0.4793201831008268,0.15),
float4(0.09084171118340767,0.24620132670783548,0.5520114015120001,0.4),
float4(0.026241221894849898,0.12213877222960187,0.4341536361747489,0.004),
float4(0.003676507324047436,0.006995410187265387,0.017641954488384078,0.028),
float4(0.06847816984440017,0.14412847085805777,0.31398871337571754,0.6),
float4(0.386,0.05,0.033,0.29479999999999995),
float4(0.55,0.15,0.4544,0.0),
float4(0.39157247774972326,0.25415209433082675,0.025186859627361627,0.1375),
float4(0.7156935005064807,0.5028864580325687,0.042311410620809675,0.25),
float4(0.7912979403326302,0.7230551289219693,0.4341536361747489,0.4),
float4(0.6866853124353134,0.41254261348390375,0.0295568344378088,-0.006),
float4(0.5775804404296506,0.32314320911295075,0.017641954488384078,0.02),
float4(0.5775804404296506,0.35153259950043936,0.05126945837404324,0.5),
float4(0.3866,0.048,0.026,0.2732),
float4(0.45,0.15,0.419,-0.012),
float4(0.09305896284668747,0.14412847085805777,0.2874408377269175,0.165),
float4(0.341914424908661,0.3813260114325301,0.5149176653765214,0.35),
float4(0.8631572134541023,0.7912979403326302,0.7758222183174236,0.35),
float4(0.7156935005064807,0.5647115057049292,0.18116424424986022,-0.003),
float4(0.7605245046752924,0.5271151257058131,0.05126945837404324,0.016),
float4(0.6866853124353134,0.39157247774972326,0.0295568344378088,0.45),
float4(0.4076,0.038,0.022,0.29979999999999996),
float4(0.42,0.12,0.423,-0.008),
float4(0.006048833022857055,0.02217388479338738,0.14995978981060856,0.027500000000000004),
float4(0.01599629336550963,0.05448027644244237,0.35153259950043936,0.1),
float4(0.02315336617811041,0.06847816984440017,0.39157247774972326,0.45),
float4(0.017641954488384078,0.04970656598412723,0.3049873140698863,0.006),
float4(0.14412847085805777,0.3613067797835095,0.7156935005064807,0.0),
float4(0.02315336617811041,0.042311410620809675,0.18782077230067787,0.0),
float4(0.364,0.085,0.026,0.284),
float4(0.75,0.1,0.46799999999999997,0.006),
float4(0.5520114015120001,0.41254261348390375,0.04518620438567554,0.0825),
float4(0.5647115057049292,0.5906188409193369,0.5028864580325687,0.1),
float4(0.7912979403326302,0.7912979403326302,0.7156935005064807,0.4),
float4(0.40197777983219574,0.40197777983219574,0.31398871337571754,0.0),
float4(0.25415209433082675,0.25415209433082675,0.21586050011389923,0.026),
float4(0.5271151257058131,0.4341536361747489,0.11697066775851084,0.55),
float4(0.3815,0.055,0.03,0.27879999999999994),
float4(0.6,0.15,0.4526,-0.004),
float4(0.6583748172794486,0.5028864580325687,0.012983032342173012,0.05500000000000001),
float4(0.7758222183174236,0.6038273388553378,0.04518620438567554,0.15),
float4(0.8549926081242338,0.8549926081242338,0.6583748172794486,0.4),
float4(0.7156935005064807,0.5906188409193369,0.3049873140698863,0.0),
float4(0.5775804404296506,0.4341536361747489,0.16202937563911096,0.02),
float4(0.6307571363461468,0.14412847085805777,0.05126945837404324,0.35),
float4(0.3908,0.03,0.02,0.29000000000000004),
float4(0.55,0.25,0.4412,-0.004),
float4(0.012286488356915872,0.14412847085805777,0.07227185068231748,0.027500000000000004),
float4(0.027320891639074897,0.32314320911295075,0.19461783044157582,0.1),
float4(0.14995978981060856,0.5028864580325687,0.33245153634617935,0.4),
float4(0.04518620438567554,0.32314320911295075,0.19461783044157582,-0.012),
float4(0.6038273388553378,0.19461783044157582,0.1022417330881013,0.034),
float4(0.6307571363461468,0.2788942634768104,0.0295568344378088,0.75),
float4(0.39339999999999997,0.052,0.018,0.27859999999999996),
float4(0.55,0.3,0.4508,-0.018),
float4(0.004391442037410293,0.004391442037410293,0.006048833022857055,0.027500000000000004),
float4(0.006048833022857055,0.006048833022857055,0.008023192985384994,0.05),
float4(0.008023192985384994,0.008023192985384994,0.010329823029626938,0.45),
float4(0.004391442037410293,0.004391442037410293,0.006048833022857055,0.006),
float4(0.025186859627361627,0.017641954488384078,0.005181516702338386,0.03),
float4(0.6307571363461468,0.35153259950043936,0.014443843596092545,0.9),
float4(0.35240000000000005,0.075,0.026,0.254),
float4(0.7,0.1,0.459,0.004),
float4(0.03688945040110004,0.06124605423161761,0.07227185068231748,0.30250000000000005),
float4(0.45641102318040466,0.5028864580325687,0.5271151257058131,0.5),
float4(0.7912979403326302,0.8227857543962835,0.83879901174074,0.3),
float4(0.1022417330881013,0.12743768043564743,0.12743768043564743,-0.002),
float4(0.025186859627361627,0.03433980680868217,0.03433980680868217,0.008),
float4(0.4793201831008268,0.5271151257058131,0.4341536361747489,0.25),
float4(0.3956,0.018,0.012,0.2912),
float4(0.2,0.05,0.3782,-0.006),
float4(0.4793201831008268,0.042311410620809675,0.04518620438567554,0.1375),
float4(0.6866853124353134,0.14412847085805777,0.14412847085805777,0.3),
float4(0.8549926081242338,0.6038273388553378,0.5520114015120001,0.33),
float4(0.6038273388553378,0.04518620438567554,0.03433980680868217,-0.004),
float4(0.4793201831008268,0.025186859627361627,0.017641954488384078,0.018),
float4(0.5775804404296506,0.0295568344378088,0.014443843596092545,0.7),
float4(0.3893,0.058,0.022,0.26220000000000004),
float4(0.45,0.15,0.4098,-0.012),
float4(0.19461783044157582,0.12213877222960187,0.06480326669290577,0.0),
float4(0.45641102318040466,0.33245153634617935,0.20155625379439707,0.05),
float4(0.6866853124353134,0.6038273388553378,0.45641102318040466,0.4),
float4(0.1559264637078274,0.1022417330881013,0.05126945837404324,-0.01),
float4(0.04518620438567554,0.0295568344378088,0.017641954488384078,0.011),
float4(0.32314320911295075,0.25415209433082675,0.11697066775851084,0.4),
float4(0.38239999999999996,0.07,0.019,0.2228),
float4(0.55,0.2,0.36560000000000004,-0.022),
float4(0.004391442037410293,0.008023192985384994,0.021219010376003558,0.30250000000000005),
float4(0.13286832155381798,0.17464740365558504,0.25415209433082675,0.9),
float4(0.6724431569576875,0.7011018919329731,0.7304607400903537,0.28),
float4(0.012983032342173012,0.019382360956935723,0.0295568344378088,-0.003),
float4(0.008023192985384994,0.010329823029626938,0.01599629336550963,0.0),
float4(0.5271151257058131,0.35153259950043936,0.05126945837404324,0.0),
float4(0.416,0.03,0.022,0.28159999999999996),
float4(0.3,0.2,0.4286,-0.008),
float4(0.006048833022857055,0.10702310297826761,0.14412847085805777,0.1375),
float4(0.6104955708078648,0.4620769996544071,0.02315336617811041,0.6),
float4(0.8631572134541023,0.7605245046752924,0.32314320911295075,0.3),
float4(0.025186859627361627,0.10702310297826761,0.33245153634617935,-0.02),
float4(0.011612245179743887,0.07227185068231748,0.33245153634617935,0.007),
float4(0.25415209433082675,0.25415209433082675,0.08021982031446831,0.2),
float4(0.42945,0.012,0.017,0.3174),
float4(0.25,0.25,0.43775000000000003,-0.03),
float4(0.06480326669290577,0.09758734714186246,0.09305896284668747,0.30250000000000005),
float4(0.45641102318040466,0.5028864580325687,0.5149176653765214,0.5),
float4(0.7912979403326302,0.8227857543962835,0.8227857543962835,0.33),
float4(0.23074004852434915,0.26225065752969623,0.26225065752969623,0.0),
float4(0.14995978981060856,0.17464740365558504,0.17464740365558504,0.024),
float4(0.5775804404296506,0.4793201831008268,0.2788942634768104,0.6),
float4(0.418,0.024,0.02,0.29500000000000004),
float4(0.3,0.0,0.4549,-0.004),
float4(0.03688945040110004,0.18116424424986022,0.14995978981060856,0.30250000000000005),
float4(0.45641102318040466,0.6038273388553378,0.6038273388553378,0.6),
float4(0.8549926081242338,0.8879231178819663,0.8879231178819663,0.3),
float4(0.18116424424986022,0.3049873140698863,0.2704977910130658,0.0),
float4(0.06124605423161761,0.13286832155381798,0.14995978981060856,0.0),
float4(0.6307571363461468,0.6866853124353134,0.5775804404296506,0.0),
float4(0.2885,0.008,0.012,0.22999999999999998),
float4(-0.7,0.0,0.31999999999999995,0.0),
float4(0.09305896284668747,0.18116424424986022,0.26225065752969623,0.275),
float4(0.5028864580325687,0.5775804404296506,0.6307571363461468,0.7),
float4(0.7912979403326302,0.83879901174074,0.8549926081242338,0.3),
float4(0.238397573812271,0.2961382707983211,0.33245153634617935,-0.002),
float4(0.04518620438567554,0.05780543019106723,0.07227185068231748,0.008),
float4(0.5775804404296506,0.5271151257058131,0.35153259950043936,0.2),
float4(0.4064,0.03,0.024,0.2972),
float4(0.35,0.45,0.4298,-0.006),
float4(0.03688945040110004,0.07227185068231748,0.10702310297826761,0.44000000000000006),
float4(0.6583748172794486,0.7011018919329731,0.7156935005064807,0.3),
float4(0.8549926081242338,0.8713671191987973,0.8879231178819663,0.28),
float4(0.238397573812271,0.2961382707983211,0.33245153634617935,0.018),
float4(0.07227185068231748,0.09305896284668747,0.10702310297826761,0.05),
float4(0.5271151257058131,0.5271151257058131,0.4341536361747489,1.0),
float4(0.428,0.028,0.022,0.32399999999999995),
float4(0.05,0.05,0.396,0.004),
float4(0.14995978981060856,0.11697066775851084,0.07227185068231748,0.0),
float4(0.19461783044157582,0.14995978981060856,0.09305896284668747,0.0),
float4(0.6866853124353134,0.6724431569576875,0.6307571363461468,0.5),
float4(0.07227185068231748,0.05448027644244237,0.03688945040110004,-0.03),
float4(0.25415209433082675,0.20155625379439707,0.13286832155381798,0.0),
float4(0.11697066775851084,0.11697066775851084,0.05126945837404324,0.0),
float4(0.2,0.05,0.012,0.09999999999999998),
float4(0.0,0.0,0.4,-0.03),
float4(0.006995410187265387,0.009134058702220787,0.012983032342173012,0.0),
float4(0.011612245179743887,0.014443843596092545,0.021219010376003558,0.0),
float4(0.7454042095403874,0.7605245046752924,0.7605245046752924,0.35),
float4(0.005181516702338386,0.006995410187265387,0.009134058702220787,-0.03),
float4(0.02315336617811041,0.027320891639074897,0.03688945040110004,0.0),
float4(0.05126945837404324,0.05126945837404324,0.05126945837404324,0.0),
float4(0.3,0.05,0.014,0.2),
float4(0.0,0.0,0.4,-0.03),
float4(0.048171824226889426,0.03189603307301153,0.014443843596092545,0.0),
float4(0.238397573812271,0.13843161503245183,0.042311410620809675,0.0),
float4(0.5775804404296506,0.4793201831008268,0.23074004852434915,0.45),
float4(0.06847816984440017,0.05448027644244237,0.03954623527673283,0.0),
float4(0.32314320911295075,0.2874408377269175,0.21586050011389923,0.0),
float4(0.0295568344378088,0.014443843596092545,0.005181516702338386,0.0),
float4(0.4,0.04,0.013,0.3),
float4(0.0,0.0,0.45,0.0)
};

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);

float3 fishRotateQ(float4 q, float3 v);

float4 fishRow(float pattern, int k);

float fishPartOf(float4 d);

float fishHash(float2 p);

float fishVnoise(float2 p);

float fishOpercleEdge(float zOp, float h);

float fishOpercleMask(float h);

float fishBand(float x, float center, float width, float soft);

float3 fishSwimOffset(float ph, float4 d, float3 p, float env, float amp, float bend, bool eagle);

float3 fishEyeCol(float r, float ang, float3 irisC, float cloudy);

float3 perturbNormalByHeight(float3 p, float3 n, float dx, float dy, float scale);

bool fishFadeReject(Vary i);


float3 fishRotateQ(float4 q, float3 v) {
return v + cross( q.xyz, cross( q.xyz, v ) + v * q.w ) * 2.0;
}


float4 fishRow(float pattern, int k) {
return skinRows[ clamp( int( pattern ), 0, 20 ) * 8 + k ];
}


float fishPartOf(float4 d) {
return floor( d.y + 0.01 );
}


float fishHash(float2 p) {
return frac( sin( dot( p, float2( 127.1, 311.7 ) ) ) * 43758.5453 );
}


float fishVnoise(float2 p) {
let i = floor( p ); let f = frac( p );
	let w = f * f * ( 3.0 - f * 2.0 );
	let a = fishHash( i ); let b = fishHash( i + float2( 1.0, 0.0 ) ); let c = fishHash( i + float2( 0.0, 1.0 ) ); let d = fishHash( i + float2( 1.0, 1.0 ) );
	return lerp( lerp( a, b, w.x ), lerp( c, d, w.x ), w.y );
}


float fishOpercleEdge(float zOp, float h) {
return zOp - 0.028 * ( 1.0 - h * h ) + smoothstep( -0.35, -1.0, h ) * 0.07;
}


float fishOpercleMask(float h) {
return smoothstep( -0.98, -0.9, h ) * ( 1.0 - smoothstep( 0.45, 0.62, h ) );
}


float fishBand(float x, float center, float width, float soft) {
return 1.0 - smoothstep( width, width + soft, abs( x - center ) );
}


float3 fishSwimOffset(float ph, float4 d, float3 p, float env, float amp, float bend, bool eagle) {
let u = d.x;
	let part = fishPartOf( d );
	let isDisc = part == 15.0;
	let isFlip = part == 19.0;
	let turtle = part > 16.5;
	let side = d.z; 
	let lat = sin( ph - u * 5.6 ) * env * amp + bend;
	let flap = djk_select( 0.0, sin( ph * 0.7 + 1.3 ) * d.z * 0.035, part == 5.0 );
	let fish = float3( lat + flap * sign( p.x ), 0.0, 0.0 );
	let k = djk_select( 8.0, 1.2, eagle );
	let disc = float3( 0.0, sin( ph - u * k ) * pow( side, 1.6 ) * amp, 0.0 );
	let front = d.w < 1.5;
	let stroke = float3( 0.0, sin( ph ) * djk_select( 0.07, 0.3, front ), cos( ph ) * djk_select( 0.0, 0.14, front ) ) * side;
	return djk_select( djk_select( djk_select( fish, float3( 0.0 ), turtle ), stroke, isFlip ), disc, isDisc );
}


float3 fishEyeCol(float r, float ang, float3 irisC, float cloudy) {
let streak = sin( ang * 26.0 ) * 0.5 + 0.5;
	let irisL = dot( irisC, float3( 0.3, 0.59, 0.11 ) );
	let iris = irisC * min( 1.0, 0.36 / max( irisL, 1e-3 ) ) * lerp( 0.6, 1.05, streak ) * ( smoothstep( 0.55, 0.72, r ) * 0.45 + 0.5 );
	let ring = smoothstep( 0.8, 0.97, r );
	var e = lerp( iris, float3( 0.025, 0.025, 0.028 ), ring );
	e = lerp( e, float3( 0.004, 0.005, 0.007 ), 1.0 - smoothstep( 0.5, 0.56, r ) );
	
	e = lerp( e, float3( 0.42, 0.44, 0.46 ), cloudy * 0.55 * ( 1.0 - smoothstep( 0.7, 1.0, r ) ) );
	return e;
}


[shader("vertex")]
Vary vs(Input v) {
let u=v.data.x;
 let env=(u*u*0.85+0.08)*(smoothstep(0.0,0.25,u)*0.7+0.3);
 let pat=floor(v.swim.w);
 let off=fishSwimOffset(v.swim.x,v.data,v.p,env,v.swim.y,v.swim.z*u*u,pat==19.0);
 Vary o = (Vary)0;
 o.world=v.pos.xyz+fishRotateQ(v.q,(v.p+off)*v.pos.w*40.0);
 o.clip=mul(float4(o.world,1.0), frame.vp);
 o.normal=fishRotateQ(v.q,v.n);
 o.local=v.p; o.data=v.data; o.info=float4(pat,frac(v.swim.w),v.pos.w,0.0); o.fade=v.fade.xy;
 return o;
}


float3 perturbNormalByHeight(float3 p, float3 n, float dx, float dy, float scale) {
let sx=ddx(p); let sy=ddy(p); let r1=cross(sy,n); let r2=cross(n,sx);
 let det=dot(sx,r1);
 return normalize(max(abs(det),1e-8)*n-sign(det)*(dx*r1+dy*r2)*scale);
}


bool fishFadeReject(Vary i) {
let p=uint2(i.clip.xy);
 let x0=p.x&1u; let x1=(p.x>>1u)&1u;
 let y0=p.y&1u; let y1=(p.y>>1u)&1u;
 let v=((x0^y0)<<3u)|(y0<<2u)|((x1^y1)<<1u)|y1;
 let n=(float(v)+0.5)/16.0;
 if ((i.fade.y > 0.5)) { return n < i.fade.x; }
 return n >= i.fade.x;
}


[shader("fragment")]
float4 fs_wire(Vary i) : SV_Target0 {
if (fishFadeReject(i)) { discard; }
 return float4(0.3,1.0,0.45,1.0);
}


[shader("fragment")]
float4 fs(Vary i, bool front : SV_IsFrontFace) : SV_Target0 {
let N=normalize(djk_select(-i.normal,i.normal,front));
 let V=normalize(frame.eye.xyz-i.world);
 Surface s = (Surface)0;


	let D = i.data; let Lp = i.local; let I = i.info;
	let pattern = floor( I.x + 0.5 );
	let part = fishPartOf( D );
	let scaleSize = fishRow( pattern, 4 ).w; let scaleVis = fishRow( pattern, 5 ).w;
	
	let ss = max( scaleSize, 0.004 );
	
	let warp = ( sin( Lp.z * 23.0 + D.z * 31.0 ) * 0.35 + sin( Lp.z * 41.0 - D.z * 17.0 ) * 0.25 ) * lerp( 1.0, 0.3, smoothstep( 0.015, 0.045, scaleSize ) );
	let sa = ( 0.5 - Lp.z ) / ss + warp; let sb = D.z / ( ss * 0.8 ) + warp * 0.6;
	let rowI = floor( sb );
	let fb = frac( sb ) * 2.0 - 1.0;
	let sf = frac( sa + rowI * 0.5 + fb * fb * 0.32 );
	
	let Pv = i.world / 40.0;
	let px = length( fwidth( Pv ) );
	let sfade = ( 1.0 - smoothstep( 0.25, 0.7, px / ( ss * I.z ) ) ) * djk_select( 0.0, 1.0, scaleSize > 0.001 );

	
	var bumpH = 0.0;
	{
		let isBody = part == 0.0;
		let L = I.z;
		
		let sc = smoothstep( 0.0, 0.9, sf ) * ( 1.0 - smoothstep( 0.9, 1.0, sf ) ) * sfade * scaleVis;
		
		let eyeOp = fishRow( pattern, 6 );
		let h = D.w;
		let zE = fishOpercleEdge( eyeOp.w, h );
		let onOp = fishOpercleMask( h );
		let op = smoothstep( -0.004, 0.004, Lp.z - zE ) * onOp;
		let grainFade = 1.0 - smoothstep( 0.3, 0.8, px / ( 0.004 * I.z ) );
		let grain = ( fishVnoise( float2( Lp.z, D.z ) * 420.0 ) - 0.5 ) * 0.00022 * grainFade;
		let bodyH = sc * 0.0016 + op * 0.0025 + grain;
		
		let isFin = part > 0.5 && part < 7.5;
		let rd = abs( frac( D.w + 0.5 ) - 0.5 );
		let ray = ( 1.0 - smoothstep( 0.0, 0.25, rd ) ) * 0.0004;
		bumpH = djk_select( djk_select( 0.0, ray, isFin ), bodyH, isBody ) * L;
	}
	let dhdx = ddx( bumpH ); let dhdy = ddy( bumpH );

	var rough = 0.4;
	var metal = 0.0;
	var transl = 0.0;
	var coat = 0.0;
	var spec = 0.5;
	let seed = I.y; let L = I.z;
	let pat = pattern;
	let P = part;
	let u = D.x; let h = D.w; let sd = D.z;
	let z = Lp.z; let y = Lp.y;
	let t = D.z; let w = D.w; 
	let isBody = P == 0.0;
	let isFin = P > 0.5 && P < 7.5;
	let bodyK = djk_select( 0.0, 1.0, isBody );
	let r0 = fishRow( pat, 0 ); let r1 = fishRow( pat, 1 ); let r2 = fishRow( pat, 2 ); let r3 = fishRow( pat, 3 );
	let r4 = fishRow( pat, 4 ); let r5 = fishRow( pat, 5 ); let r6 = fishRow( pat, 6 ); let r7 = fishRow( pat, 7 );
	let back = r0.xyz; let flank = r1.xyz; let belly = r2.xyz;
	let finC = r3.xyz; let edgeC = r4.xyz; let irisC = r5.xyz;
	let eye = r6; let lat = r7;
	let flags = float4(0.0);
	let n1 = fishVnoise( float2( z, y ) * 38.0 + seed * 17.0 );
	let n2 = fishVnoise( float2( z, sd ) * 11.0 + seed * 5.0 );
	let fwW = fwidth( w ); let fwH = fwidth( h );

	
	let tBack = smoothstep( 0.2, 0.75, h );
	let tBelly = 1.0 - smoothstep( -0.7, -0.1, h );
	var c = lerp( lerp( flank, back, tBack ), belly, tBelly );
	let silver = 1.0 - tBack * 0.75; 
	metal = r0.w * silver * bodyK;
	rough = r2.w;
	
	
	let scaleShade = smoothstep( 0.3, 0.9, sf ) * sfade * scaleVis;
	let pocket = smoothstep( 0.88, 0.97, sf ) * ( 1.0 - smoothstep( 0.97, 1.0, sf ) ) * sfade * scaleVis;
	let cellK = ( fishHash( float2( floor( sa + floor( sb ) * 0.5 ), floor( sb ) ) ) - 0.5 ) * 0.1 * sfade * scaleVis;
	
	c *= lerp( 1.0, 0.96 + scaleShade * 0.07 - pocket * lerp( 0.14, 0.06, r0.w ) + cellK, bodyK );
	c *= lerp( 1.0, n1 * 0.14 + 0.93, bodyK );
	c *= lerp( 1.0, n2 * 0.2 + 0.9, bodyK );
	rough = lerp( rough, rough * lerp( 0.8, 1.25, n2 ), bodyK );

	
	if (( isFin && P != 7.0 )) {
		var fin = lerp( finC, edgeC, smoothstep( 0.4, 1.0, t ) );
		let rd = abs( frac( w + 0.5 ) - 0.5 );
		let rayW = djk_select( 0.06, 0.1, P == 1.0 );
		let ray = ( 1.0 - smoothstep( rayW, fwW * 1.2 + rayW + 0.04, rd ) ) * ( 1.0 - smoothstep( 0.2, 0.6, fwW ) );
		fin *= lerp( 0.9, 1.06, ray );
		
		fin *= smoothstep( 0.0, 0.15, t ) * 0.2 + 0.8;
		c = fin;
		transl = lerp( 0.8, 0.55, ray ) * ( smoothstep( 0.0, 0.3, t ) * 0.4 + 0.6 );
		
		let paired = P == 5.0 || P == 6.0;
		c = djk_select( c, c * lerp( 0.85, 1.1, smoothstep( 0.2, 1.0, t ) ), paired );
		transl *= djk_select( 1.0, 0.45, paired );
		rough = 0.4;
	}

	
	if (( pat == 0.0 )) {
		
		let bandK = fishBand( h, 0.02, 0.1, fwH + 0.05 ) * bodyK;
		c = lerp( c, float3( 0.78, 0.82, 0.84 ), bandK * 0.8 );
		c = lerp( c, float3( 0.12, 0.2, 0.2 ), fishBand( h, 0.14, 0.015, fwH + 0.02 ) * bodyK * 0.6 );
		metal += bandK * 0.25;
	} else if (( pat == 1.0 )) {
		
		let lobe = djk_select( 0.0, smoothstep( 5.5, 7.5, abs( w - 8.0 ) ), P == 4.0 );
		c = lerp( c, float3( 0.01, 0.015, 0.03 ), lobe );
		let lineK = fishBand( y - ( z - eye.x ) * 0.35, eye.y + 0.015, 0.004, 0.003 ) * smoothstep( eye.x - 0.02, eye.x + 0.05, z ) * bodyK;
		c = lerp( c, float3( 0.3, 0.6, 0.95 ), lineK * 0.7 );
	} else if (( pat == 2.0 )) {
		
		
		let blue = frac( seed * 3.7 ) < 0.4;
		let above = smoothstep( 0.35, 0.45, h );
		let slope = djk_select( lerp( 0.45, 0.0, above ), 0.0, blue );
		let sv = sin( ( y - z * slope ) * djk_select( 150.0, 190.0, blue ) );
		let stripe = smoothstep( 0.45, 0.8, sv ) * bodyK * ( 1.0 - tBelly * 0.7 );
		let lineC = djk_select( float3( 0.52, 0.6, 0.7 ), float3( 0.12, 0.26, 0.55 ), blue );
		c = lerp( c, lineC, stripe * djk_select( 0.7, 0.9, blue ) );
	} else if (( pat == 3.0 )) {
		
		let wS = lerp( 0.006, 0.035, smoothstep( 0.1, -0.25, z ) );
		let stripe = fishBand( y - 0.004, 0.0, wS, 0.004 ) * bodyK;
		let qq = float2( z, y ) * 70.0;
		let cell = floor( qq );
		let j = ( float2( fishHash( cell + 3.1 ), fishHash( cell + 7.7 ) ) - 0.5 ) * 0.5;
		let rr = fishHash( cell + 1.3 ) * 0.14 + 0.1;
		let spots = ( 1.0 - smoothstep( rr, rr + 0.12, length( frac( qq ) - 0.5 - j ) ) ) * step( 0.4, fishHash( cell + seed ) ) * tBack * bodyK;
		c = lerp( c, float3( 0.85, 0.62, 0.05 ), max( stripe, spots * 0.8 ) );
		c = lerp( c, float3( 0.86, 0.66, 0.06 ), djk_select( 0.0, 1.0, P == 4.0 ) );
	} else if (( pat == 4.0 )) {
		
		let lines = smoothstep( 0.75, 0.95, sin( y * 170.0 + z * 30.0 + n1 * 3.0 ) ) * 0.3 * bodyK;
		c *= 1.0 - lines;
		let spine = ( 1.0 - smoothstep( 0.01, 0.02, length( float2( z + 0.27, y * 1.5 ) ) ) ) * bodyK;
		c = lerp( c, float3( 0.85, 0.8, 0.55 ), spine );
		c = lerp( c, edgeC, djk_select( 0.0, smoothstep( 0.8, 1.0, t ), isFin ) );
	} else if (( pat == 5.0 )) {
		
		
		let barsP = smoothstep( 0.45, 0.7, sin( ( z - 0.215 ) * 52.0 + 1.57 ) ) * smoothstep( -0.29, -0.24, z ) * ( 1.0 - smoothstep( 0.225, 0.26, z ) );
		let sixth = fishBand( z, -0.33, 0.012, 0.01 ) * 0.4;
		let bars = max( barsP, sixth ) * ( 1.0 - tBelly * 0.8 );
		c = lerp( c, float3( 0.02, 0.02, 0.03 ), bars * djk_select( djk_select( 0.0, 0.4, isFin ), 0.92, isBody ) );
		let pecSpot = ( 1.0 - smoothstep( 0.012, 0.02, length( float2( z - eye.w + 0.03, y + 0.005 ) ) ) ) * bodyK;
		c = lerp( c, float3( 0.03, 0.035, 0.05 ), pecSpot * 0.8 );
	} else if (( pat == 6.0 )) {
		
		let male = frac( seed * 7.1 ) < 0.15;
		let stripe = fishBand( h, 0.05, 0.1, fwH + 0.04 ) * bodyK * smoothstep( 0.25, 0.1, z );
		let female = lerp( c, float3( 0.04, 0.04, 0.03 ), stripe * 0.9 );
		let head = smoothstep( 0.12, 0.17, z );
		let collar = fishBand( z, 0.13, 0.012, 0.006 );
		let maleC = lerp( lerp( float3( 0.1, 0.42, 0.28 ), float3( 0.05, 0.14, 0.62 ), head ), float3( 0.02, 0.02, 0.02 ), collar * bodyK );
		c = djk_select( female, maleC, male );
	} else if (( pat == 7.0 )) {
		
		
		let queen = frac( seed * 4.3 ) < 0.4;
		let base = djk_select( float3( 0.1, 0.42, 0.26 ), float3( 0.06, 0.34, 0.42 ), queen );
		c = lerp( c, base * lerp( 0.8, 1.1, scaleShade ), bodyK * 0.75 );
		let mark = fishBand( y - ( z - 0.3 ) * 0.4, -0.03, 0.008, 0.008 ) * smoothstep( 0.18, 0.35, z ) * bodyK;
		c = lerp( c, djk_select( float3( 0.85, 0.45, 0.32 ), float3( 0.75, 0.42, 0.28 ), queen ), mark );
		let spot = ( 1.0 - smoothstep( 0.01, 0.02, length( float2( z - eye.w - 0.02, y - 0.05 ) ) ) ) * bodyK;
		c = lerp( c, float3( 0.88, 0.72, 0.12 ), spot * djk_select( 1.0, 0.0, queen ) );
	} else if (( pat == 8.0 )) {
		
		let rims = smoothstep( 0.72, 0.95, sf ) * max( sfade, 0.35 ) * bodyK;
		c = lerp( c, float3( 0.62, 0.48, 0.06 ), rims * 0.6 );
		let face = smoothstep( 0.4, 0.43, z ) * bodyK;
		c = lerp( c, float3( 0.55, 0.45, 0.2 ), face * 0.6 );
		let er0 = length( float2( z - eye.x, y - eye.y ) ) / eye.z;
		let ringA = smoothstep( 1.05, 1.2, er0 ) * ( 1.0 - smoothstep( 1.45, 1.65, er0 ) ) * bodyK;
		c = lerp( c, float3( 0.7, 0.52, 0.06 ), ringA * 0.85 );
	} else if (( pat == 9.0 )) {
		
		let bars = smoothstep( 0.35, 0.8, sin( z * 58.0 + h * 1.5 + n1 ) ) * smoothstep( 0.2, 0.55, h ) * bodyK;
		c *= 1.0 - bars * 0.45;
		let bl = smoothstep( 0.6, 0.78, n2 ) * smoothstep( 0.1, -0.25, z ) * ( 1.0 - smoothstep( -0.3, 0.2, h ) ) * bodyK;
		c = lerp( c, float3( 0.03, 0.03, 0.035 ), bl * 0.9 );
		c = lerp( c, float3( 0.75, 0.78, 0.8 ), djk_select( 0.0, smoothstep( 0.85, 1.0, t ) * smoothstep( 5.0, 7.0, abs( w - 8.0 ) ), P == 4.0 ) );
	} else if (( pat == 10.0 )) {
		
		let rows = smoothstep( 0.6, 0.95, sin( y * 210.0 + z * 120.0 ) ) * max( sfade, 0.3 ) * bodyK * 0.15;
		c *= 1.0 - rows;
	} else if (( pat == 11.0 )) {
		
		
		let zz = 0.5 - z;
		let wob = ( n2 - 0.5 ) * 0.03;
		let bars = smoothstep( 0.2, 0.6, sin( ( zz + wob ) * 34.0 - 1.2 ) ) * smoothstep( 0.3, 0.38, zz ) * smoothstep( 0.86, 0.78, zz ) * ( 1.0 - tBelly * 0.85 );
		let stripe = fishBand( y - eye.y - ( z - eye.x ) * 0.25, 0.0, 0.008, 0.006 ) * smoothstep( eye.x - 0.08, eye.x, z ) * smoothstep( 0.5, 0.45, z );
		let saddle = smoothstep( 0.4, 0.7, h ) * fishBand( zz, 0.8, 0.025, 0.01 );
		let spots = smoothstep( 0.72, 0.85, fishVnoise( float2( z, y ) * 160.0 + seed * 3.0 ) ) * smoothstep( eye.x - 0.12, eye.x, z );
		let dark = max( max( bars * 0.85, stripe * 0.85 ), max( saddle, spots * 0.7 ) ) * bodyK;
		c = lerp( c, float3( 0.13, 0.085, 0.05 ), dark );
		let pale = smoothstep( 0.86, 0.93, fishVnoise( float2( z, y ) * 150.0 + 9.0 ) ) * bodyK * 0.2;
		c = lerp( c, float3( 0.85, 0.8, 0.72 ), pale );
	} else if (( pat == 12.0 )) {
		
		let bronze = fishBand( h, 0.28, 0.05, fwH + 0.06 ) * smoothstep( 0.3, 0.2, z ) * bodyK;
		c = lerp( c, float3( 0.42, 0.34, 0.14 ), bronze * 0.6 );
		c = lerp( c, back, smoothstep( 0.28, 0.4, h ) * bodyK );
		let bars = smoothstep( 0.6, 0.9, sin( z * 95.0 ) ) * smoothstep( 0.0, -0.3, h ) * smoothstep( 0.2, 0.1, z ) * bodyK;
		c = lerp( c, float3( 0.85, 0.88, 0.9 ), bars * 0.35 );
		c = lerp( c, float3( 0.55, 0.48, 0.16 ), djk_select( 0.0, 0.85, P == 7.0 ) );
	} else if (( pat == 13.0 )) {
		
		let cell = floor( float2( z, y ) * 55.0 );
		let jit = float2( fishHash( cell + 3.1 ), fishHash( cell + 7.7 ) ) - 0.5;
		let fc = frac( float2( z, y ) * 55.0 ) - 0.5 - jit * 0.55;
		let rs = lerp( 0.1, 0.24, fishHash( cell + 1.3 ) );
		let spots = ( 1.0 - smoothstep( rs, rs + 0.1, length( fc * float2( 1.0, 1.25 ) ) ) ) * step( 0.45, fishHash( cell + seed * 7.0 ) ) * bodyK * ( 1.0 - tBelly );
		c = lerp( c, float3( 0.08, 0.22, 0.5 ), spots * 0.75 );
		c = lerp( c, float3( 0.2, 0.5, 0.3 ), smoothstep( 0.0, 0.5, h ) * bodyK * 0.35 );
	} else if (( pat == 14.0 )) {
		
		let lines = smoothstep( 0.7, 0.95, sin( sd * 280.0 ) ) * smoothstep( -0.1, 0.3, h ) * bodyK * 0.25;
		c *= 1.0 - lines;
	} else if (( pat == 15.0 )) {
		
		let stripe = fishBand( h, 0.0, 0.06, fwH + 0.05 ) * bodyK;
		c = lerp( c, float3( 0.12, 0.25, 0.45 ), stripe * 0.6 );
		c = lerp( c, float3( 0.12, 0.16, 0.16 ), smoothstep( 0.32, 0.36, z ) * bodyK * 0.7 );
	} else if (( pat == 16.0 )) {
		
		
		let top = fishBand( h, 0.82, 0.06, fwH + 0.05 ) * smoothstep( 0.2, 0.05, z ) * bodyK;
		let blue = fishBand( h, 0.68, 0.05, fwH + 0.05 ) * smoothstep( 0.2, 0.05, z ) * bodyK;
		c = lerp( c, float3( 0.15, 0.45, 0.9 ), blue * 0.5 );
		c = lerp( c, float3( 0.02, 0.03, 0.05 ), top * 0.85 );
		let lobe = djk_select( 0.0, smoothstep( 7.5, 5.5, w ) * smoothstep( 0.1, 0.3, t ), P == 4.0 );
		c = lerp( c, float3( 0.02, 0.03, 0.05 ), lobe * 0.8 );
	} else if (( pat == 17.0 )) {
		
		let rims = smoothstep( 0.8, 0.97, sf ) * sfade * bodyK;
		c *= 1.0 - rims * 0.35;
	}

	
	let hl = lat.x + lat.y * ( 1.0 - smoothstep( 0.12, 0.55, u ) );
	let lineK = fishBand( h, hl, fwH * 0.5 + 0.012, fwH + 0.008 ) * bodyK * smoothstep( 0.18, 0.25, u ) * smoothstep( 0.9, 0.8, u );
	c *= 1.0 - lineK * 0.3;

	
	let zE = fishOpercleEdge( eye.w, h );
	let dOp = z - zE;
	let onOp = fishOpercleMask( h ) * bodyK;
	let crease = ( 1.0 - smoothstep( 0.0015, 0.004, abs( dOp ) ) ) * onOp;
	c *= 1.0 - crease * 0.45;
	let pre = ( 1.0 - smoothstep( 0.001, 0.003, abs( dOp - 0.04 ) ) ) * onOp * smoothstep( 0.6, 0.2, h );
	c *= 1.0 - pre * 0.2;
	let gill = smoothstep( 0.0, -0.0015, dOp ) * smoothstep( -0.007, -0.003, dOp ) * onOp * smoothstep( 0.0, -0.5, h ) * flags.w;
	c = lerp( c, float3( 0.3, 0.03, 0.035 ), gill * 0.8 );

	
	
	let hz = lat.z; let hy = lat.w; let tipY = r3.w;
	let mt = clamp( ( z - hz ) / ( 0.5 - hz ), 0.0, 1.0 );
	let yLip = lerp( hy, tipY, mt );
	let lips = ( 1.0 - smoothstep( 0.0015, 0.0035, abs( y - yLip ) ) ) * step( hz - 0.004, z ) * bodyK;
	c *= 1.0 - lips * 0.55;
	let maxZ = hz + 0.006 - ( y - hy ) * 0.35;
	let maxilla = ( 1.0 - smoothstep( 0.001, 0.0025, abs( z - maxZ ) ) ) * smoothstep( hy - 0.002, hy + 0.002, y ) * smoothstep( hy + 0.04, hy + 0.025, y ) * bodyK;
	c *= 1.0 - maxilla * 0.3;
	let nostril = ( 1.0 - smoothstep( 0.1, 0.2, length( float2( z - eye.x - eye.z * 1.7, y - eye.y - eye.z * 0.25 ) ) / eye.z ) ) * bodyK;
	c *= 1.0 - nostril * 0.6;

	
	let er = length( float2( z - eye.x, y - eye.y ) ) / eye.z;
	let painted = ( 1.0 - smoothstep( 0.95, 1.1, er ) ) * bodyK;
	c = lerp( c, fishEyeCol( er, atan2( y - eye.y, z - eye.x ), irisC, flags.x ), painted );
	metal *= 1.0 - painted;

	
	if (( P == 8.0 )) {
		let r = length( float2( t, w ) );
		c = fishEyeCol( r, atan2( w, t ), irisC, flags.x );
		c = lerp( c, flank * 0.6, smoothstep( 0.93, 1.0, r ) );
		rough = lerp( 0.04, 0.3, flags.x );
		spec = 1.0;
		metal = 0.0;
	} else if (( P == 9.0 )) {
		
		let lip = djk_select( float3( 0.5, 0.3, 0.3 ), float3( 0.6, 0.08, 0.06 ), pat == 2.0 );
		c = lerp( lip, float3( 0.03, 0.012, 0.012 ), smoothstep( 0.05, 0.85, t ) );
		metal = 0.0;
		rough = 0.35;
	} else if (( P == 10.0 )) {
		
		let r = length( float2( t, w * 1.2 ) );
		let dark = djk_select( 0.0, 1.0, pat == 12.0 );
		let meat = lerp( float3( 0.62, 0.36, 0.32 ), float3( 0.3, 0.035, 0.035 ), dark );
		let rings = smoothstep( 0.6, 0.95, sin( r * 520.0 + atan2( w, abs( t ) ) * 2.0 ) ) * 0.12;
		var m = meat * ( 1.0 - rings );
		let bone = 1.0 - smoothstep( 0.006, 0.009, length( float2( t, w - 0.004 ) ) );
		m = lerp( m, float3( 0.75, 0.68, 0.58 ), bone );
		m = lerp( m, float3( 0.3, 0.02, 0.02 ), ( 1.0 - smoothstep( 0.01, 0.03, r ) ) * 0.5 * ( 1.0 - bone ) );
		
		c = m;
		metal = 0.0;
		rough = 0.3;
		transl = 0.3;
	} else if (( P == 14.0 )) {
		
		
		let ax = abs( t );
		let chev = smoothstep( 0.55, 0.9, sin( ( w + ax * 0.35 ) * 160.0 ) ) * 0.1;
		var m = lerp( float3( 0.36, 0.26, 0.13 ), float3( 0.52, 0.42, 0.26 ), smoothstep( 0.35, 1.0, ax ) ) * ( 1.0 - chev );
		let salt = step( 0.94, fishHash( floor( float2( t, w ) * 900.0 ) ) );
		m = lerp( m, float3( 0.8, 0.8, 0.78 ), salt * 0.6 );
		m *= lerp( 0.9, 1.05, n1 );
		c = m;
		metal = 0.0;
		rough = 0.6;
		transl = lerp( 0.25, 0.8, smoothstep( 0.5, 1.0, ax ) );
	} else if (( P == 11.0 )) {
		
		c = float3( 0.3, 0.4, 0.46 ) * lerp( 0.8, 1.15, frac( t * 7.3 ) );
		rough = lerp( 0.04, 0.2, frac( w * 5.1 ) );
		metal = 0.0;
		transl = 0.9;
		spec = 1.0;
	} else if (( P == 12.0 )) {
		
		let ax = abs( t );
		let veins = smoothstep( 0.6, 0.95, sin( w * 420.0 + ax * 60.0 ) ) * 0.12;
		var lc = lerp( float3( 0.025, 0.08, 0.015 ), float3( 0.05, 0.13, 0.025 ), n2 ) * ( 1.0 - veins );
		lc = lerp( lc, float3( 0.25, 0.3, 0.1 ), 1.0 - smoothstep( 0.015, 0.03, ax ) );
		lc = lerp( lc, float3( 0.25, 0.22, 0.08 ), smoothstep( 0.9, 1.0, ax ) * 0.6 );
		c = lc;
		metal = 0.0;
		rough = 0.28;
		transl = 0.25;
	} else if (( P == 15.0 || P == 16.0 )) {
		
		
		let top = w > 0.0;
		let eagleK = djk_select( 0.0, 1.0, pat == 19.0 );
		let qq = float2( Lp.x, Lp.z ) * 20.0;
		let cell = floor( qq );
		let jit = ( float2( fishHash( cell + 1.7 ), fishHash( cell + 5.3 ) ) - 0.5 ) * 0.4;
		let rad = fishHash( cell + 9.1 ) * 0.14 + 0.12;
		let ring = abs( length( frac( qq ) - 0.5 - jit ) - rad );
		let spots = ( 1.0 - smoothstep( 0.035, 0.075, ring ) ) * step( 0.45, fishHash( cell ) );
		let mottle = fishVnoise( float2( Lp.x, Lp.z ) * 60.0 ) * 0.25 + n2 * 0.2 + 0.7;
		var dorsal = lerp( back * mottle, lerp( back, float3( 0.75, 0.78, 0.8 ), spots * 0.85 ), eagleK );
		dorsal = lerp( dorsal, edgeC, smoothstep( 0.8, 1.0, t ) * 0.4 * ( 1.0 - eagleK ) );
		c = djk_select( belly, dorsal, top );
		c = djk_select( c, finC, P == 16.0 );
		metal = 0.0;
		rough = r2.w;
	} else if (( P == 17.0 )) {
		
		
		let X = t; let Y = w;
		let ax = abs( X );
		let rr = length( float2( X, Y ) );
		let vert = ax < 0.3;
		let ySeams = djk_select( float4( -0.42, -0.02, 0.36, 2.0 ), float4( -0.58, -0.22, 0.14, 0.5 ), vert );
		let yc = Y + ax * ax * 0.25;
		let dY = min( min( abs( yc - ySeams.x ), abs( yc - ySeams.y ) ), min( abs( yc - ySeams.z ), abs( yc - ySeams.w ) ) );
		let dX = abs( ax - 0.3 );
		let marg = rr > 0.84;
		let angle = atan2( Y, X );
		let dM = min( abs( rr - 0.84 ), abs( frac( angle * 3.819718634205488 ) - 0.5 ) * 0.25 );
		let seam = min( djk_select( min( dY, dX ), dM, marg ), abs( rr - 0.84 ) );
		let streak = sin( atan2( yc - ( floor( yc * 2.8 ) + 0.5 ) / 2.8, X - sign( X ) * 0.55 ) * 11.0 + n2 * 6.0 ) * 0.5 + 0.5;
		let blotch = smoothstep( 0.45, 0.8, fishVnoise( float2( X, Y ) * 9.0 ) );
		var shell = lerp( back, flank, streak * 0.55 + blotch * 0.45 );
		shell = lerp( shell, float3( 0.2, 0.14, 0.06 ), smoothstep( 0.6, 0.9, n1 ) * 0.4 );
		shell *= lerp( 0.45, 1.0, smoothstep( 0.003, 0.012, seam ) );
		c = shell;
		metal = 0.0;
		rough = 0.35;
	} else if (( P == 18.0 || P == 19.0 )) {
		
		let qq = float2( Lp.x + Lp.y, Lp.z ) * 55.0;
		let rowS = floor( qq.y );
		let q2 = qq + float2( rowS * 0.5, 0.0 );
		let ff = frac( q2 ) - 0.5;
		let scale = smoothstep( 0.32, 0.47, max( abs( ff.x ), abs( ff.y ) ) );
		let tone = fishHash( floor( q2 ) ) * 0.35 + 0.8;
		let skin = lerp( finC * tone, edgeC, scale * 0.45 );
		c = djk_select( skin, belly * lerp( 0.85, 1.05, n1 ), w > 1.5 && P == 18.0 );
		metal = 0.0;
		rough = 0.5;
	} else if (( P == 13.0 )) {
		
		let sp = float2( t, w ) * 12.0;
		let spots = ( 1.0 - smoothstep( 0.18, 0.3, length( frac( sp ) - 0.5 ) ) ) * step( 0.6, fishHash( floor( sp ) ) );
		var sh = lerp( float3( 0.16, 0.045, 0.03 ), float3( 0.32, 0.1, 0.04 ), n1 );
		sh = lerp( sh, float3( 0.7, 0.55, 0.22 ), spots * 0.85 );
		c = sh;
		metal = 0.0;
		rough = 0.35;
	}

	
	let cosV = abs( dot( N, V ) );
	let irid = r1.w * bodyK * silver * ( 1.0 - cosV );
	let hueA = float3( 0.55, 0.95, 0.8 ); let hueB = float3( 0.95, 0.6, 1.0 );
	c = lerp( c, c * lerp( hueA, hueB, cosV ) * 1.25, irid * 0.6 );

	s.albedo = c;
	s.roughness = rough;
	s.metalness = metal;
	
	
	
	
	
	s.specularIntensity = spec;
	s.normal = perturbNormalByHeight( i.world / 40.0, N, dhdx, dhdy, 1.0 );
	
	s.translucency = c * ( transl * 0.5 );

 let lightDir=normalize(frame.sun.xyz);
 let ndl=max(dot(s.normal,lightDir),0.0);
 let halfDir=normalize(lightDir+V);
 let highlight=pow(max(dot(s.normal,halfDir),0.0),lerp(100.0,5.0,s.roughness));
 let rgb=s.albedo*(frame.light.rgb*(0.38+0.62*ndl)) + frame.light.rgb*(lerp(float3(0.04*s.specularIntensity),s.albedo,s.metalness)*highlight+s.translucency*max(dot(-s.normal,lightDir),0.0));
 if (fishFadeReject(i)) { discard; }
 return float4(max(rgb,float3(0.0)),1.0);
}
