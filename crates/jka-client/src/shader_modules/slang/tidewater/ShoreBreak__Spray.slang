// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_particles.slang"
#include "djk_shared/tw_depth_ca6467fa.slang"
[[vk::binding(0,1)]] StructuredBuffer<Particle> particles;
[[vk::binding(1,1)]] Texture2D<float4> uNoise;
#ifdef SB_MS
[[vk::binding(2,1)]] Texture2DMS<float> scene;
#else
[[vk::binding(2,1)]] Texture2D<float> scene;
#endif
[[vk::binding(3,1)]] Texture2D<float4> uFrontZ;
[[vk::binding(4,1)]] Texture2D<float4> uThick;
[[vk::binding(5,1)]] Texture2D<float4> uDetail;
[[vk::binding(6,1)]] Texture2D<float4> uLump;
[[vk::binding(7,1)]] ConstantBuffer<BreakParams> control;

#include "djk_shared/tw_sb_optics.slang"
#include "djk_shared/tw_sb_sand.slang"
[[vk::binding(8,1)]] Texture2D<float4> dryScene;
static const int uHideMask=0;
static const float uBaseH=.18, uFrontSph=.155;
static const float2 uFrontL=float2(.06,.3);
static const float4 uCrev=float4(.135,.03,.15,1.), uLaceK=float4(.09,.2,.15,.36);
static const float4 uFoamK=float4(.71,.86,.043,.24), uFoamK2=float4(1.27,.085,.82,.27);
static const float4 uFoamK3=float4(-.5,.45,.55,.48), uBil=float4(1.,.95,.22,.021);
static const float3 uSplashK=float3(.5,1.,.5), uWaterCol=float3(.36,.46,.46);
static const float3 uAlbedo=float3(.795,.865,.97), uAmbCol=float3(.26,.323,.43);
static const float4 uLight=float4(1.12,.86,.12,1.41), uLaceAx=float4(1.,0.,0.,1.);
static const float uGlass=.7,uShadow=.385,uDetCol=.16,uBilUp=.2,uBilT=.5;
static const float3 uOccK=float3(.71,1.27,.085);
#define uSunDir frame.sunDir
#define uCamPos frame.cameraPos
#define uViewport frame.resolution
#define uViewSize frame.resolution
#define uTanFov (1./abs(float2(frame.proj[0][0],frame.proj[1][1])))
#define uBufSize max(round(frame.resolution*min(.6,1080./frame.resolution.y)),1.)
#define uBufH uBufSize.y
#define uPxScale (2.*uTanFov.y/uBufH)
#define uPxScaleB uPxScale
#define uPxFull (2.*uTanFov.y/frame.resolution.y)
#define uPxScaleFull uPxFull
#define uThickTexel (1./uBufSize)
#define uSunScr normalize(mul(float4(frame.sunDir,0.),frame.view).xy+1.e-6)
#define uSunScreen uSunScr
float3 toWorld(float3 ray) { return mul(float4(ray,0.),frame.invView).xyz; }
float2 upUV(float2 uv) { return float2(uv.x,1.-uv.y); }
float rawDepthAt(float2 uv) {
    int2 p=int2(clamp(uv*frame.resolution,0.,frame.resolution-1.));
#ifdef SB_MS
    float d=scene.Load(p,0);
#else
    float d=scene.Load(int3(p,0));
#endif
    return d;
}
float sceneZAt(float2 uv) {
    float d=rawDepthAt(uv);
    return d>0.?viewDepth(d):1.e5;
}
float2 corner(uint v) {
    uint j=v%6;
    return float2(j==1||j==2||j==4?1.:-1., j==2||j==4||j==5?1.:-1.);
}
float4 finishColor(float4 c) {
    c.rgb*=lerp(float3(1,1,1),frame.skyIrradiance,frame.night);
    return c;
}

struct Blob {
    float4 pos:SV_Position;
    [[vk::location(0)]] float2 vC:TEXCOORD0;
    [[vk::location(1)]] float4 vB:TEXCOORD1;
    [[vk::location(2)]] float4 vN:TEXCOORD2;
    [[vk::location(3)]] float2 vPh:TEXCOORD3;
    [[vk::location(4)]] float vDrop:TEXCOORD4;
    [[vk::location(5)]] float vNw:TEXCOORD5;
    [[vk::location(6)]] float vSheet:TEXCOORD6;
    [[vk::location(7)]] float2 vAsp:TEXCOORD7;
    [[vk::location(8)]] float vLand:TEXCOORD8;
    [[vk::location(9)]] float vFine:TEXCOORD9;
    [[vk::location(10)]] float2 vDir:TEXCOORD10;
};
[shader("vertex")] Blob vsBlob(uint v:SV_VertexID,uint id:SV_InstanceID) {
    Blob o={};

    o.pos=float4(0,0,2,1);
    float2 aCorner=corner(v);
    float2 aLig=float2((float(v/6)+.5+.5*aCorner.x)/7.,aCorner.y);
    Particle pt=particles[id];
    float4 P=pt.P,Vl=pt.V,At=pt.A;
    if(At.x<=0. || P.w>90.) return o;
    P.xz=worldAt(pt.origin,P.xz);
    if(any(P.xz<control.bounds.xy) || any(P.xz>control.bounds.zw)) return o;
    Vl.xz=worldVelocity(pt.origin,Vl.xz);
  float age = P.w;
  int kd = int(Vl.w + 0.5);
  bool landed = kd >= 16;
  if (landed) kd -= 16;
  if (age > 90.0 || kd > K_SPILL) { o.pos = float4(2.0, 2.0, 2.0, 1.0); return o; }
  if (((uHideMask >> kd) & 1) == 1 || (landed && ((uHideMask >> 15) & 1) == 1)) { o.pos = float4(2.0, 2.0, 2.0, 1.0); return o; }
  float seed = floor(At.w) / 4096.0;
  float fph = frac(At.w);
  bool crown = kd == K_DOME && At.z < 0.45;
  float ga = crown && !landed ? min(age, At.z) : age;
  float grow = 1.0 + (kd == K_DOME ? 0.48 : (isRoller(kd) ? 0.38 : 0.45)) * ga;
  float r = At.x * (1.0 + (kd == K_DOME ? 0.48 : (isRoller(kd) ? 0.38 : 0.45)) * age);
  float d = At.y * smoothstep(0.0, kd == K_FSHEET ? 0.09 : 0.02, age) / (grow * grow);
  float ero = 0.0;
  if (landed) {
    float la = age - (kd == K_SPILL ? 0.0 : At.z);
    d *= exp(-la / (kd == K_SPILL ? 0.4 : (kd == K_BORE || kd == K_BOIL ? 0.3 : 0.25)));
    r *= 1.0 + 0.5 * la;
    float settle=smoothstep(.016,.225+.12*seed,la);
    r*=1.-.42*settle;
    d*=1.-.90*settle;
  } else if (age > At.z) {
    float fa = (age - At.z) / fragT(kd);
    ero = isRoller(kd) ? 0.0 : 1.0 - exp(-fa);
    if (!crown) d *= exp(-0.35 * fa);
  }
  if ((kd == K_DOME || kd == K_JETB) && !landed) {
    float tFall = max(-Vl.y / G_ACC, 0.0);
    d *= exp(-pow(tFall / (crown || kd == K_JETB ? 0.13 : 0.2), 2.0));
  }
  d *= 1.0 - smoothstep(0.75, 1.0, age / lifeMax(kd));
  bool churn = isRoller(kd) && !landed;
  if (churn) d *= 0.89 + 0.11 * sin(age * 7.0 + seed * 6.2832);
  float hw = P.y - shoreAt(P.xz).x;
  float sh = landed ? (kd == K_SPILL ? 0.5 : 0.0) : sheetness(kd);
  float wfr;
  if (landed) wfr = kd == K_SPILL ? 0.45 : 0.4;
  else if (kd == K_DOME) wfr = lerp(0.56, 0.79, smoothstep(0.3, -1.2, Vl.y));
  else if (kd == K_VEIL) wfr = 0.7;
  else if (kd == K_FSHEET) wfr = 0.66;
  else if (kd == K_JETB) wfr = 0.74;
  else if (isRoller(kd)) wfr = lerp(0.8, 0.5, smoothstep(0.03, 0.12, hw));
  else wfr = 0.5;
  if (kd == K_DOME && !landed) { float gs = smoothstep(0.45, 0.2, fph); sh = lerp(sh, 1.0, gs); wfr = lerp(wfr, 0.85, gs); }
  float fF = (1.0 - wfr) * (kd == K_DOME ? smoothstep(0.1, 0.9, fph) * 0.8 + 0.2 : fph);
  if(!landed&&isRoller(kd)){
    float shed=smoothstep(.03+.048*seed,.17+.073*seed,hw);
    float frag=shed*lerp(.84,1.,smoothstep(-.3,.6,-Vl.y));
    r*=1.-.68*frag;
    float sink=1.-smoothstep(-.046,.135,hw);
    r*=1.-sink*(.19+.17*seed);
    d*=1.+.25*sink;
    d*=1.-.31*frag;
    ero=max(ero,.87*frag);
    sh=lerp(sh,.84,frag);
  }
  if(kd==K_DOME&&!landed){
    fF=lerp(fF,.65,smoothstep(.06,.36,hw)*.52);
    sh*=.53+.29*seed;
    float shed=smoothstep(.056+.04*seed,.26+.09*seed,hw);
    float tear=max(shed,smoothstep(.105,.34,age)*smoothstep(.065,.19,hw));
    float scale=lerp(.89,.14+.16*seed,tear);
    r*=scale;
    d*=rsqrt(scale)*lerp(1.,.8,tear);
    ero=max(ero,.80*tear);
    sh=lerp(sh,.93,tear);
  }
  if (churn) fF *= smoothstep(-0.01, 0.15, hw);
  else if ((kd == K_DOME && !landed) || (kd == K_SPILL && landed)) fF *= smoothstep(-0.01, uBaseH, hw);
  if (kd == K_DOME) {wfr *= 1.0 - 0.25 * ero;fF *= 1.0 - 0.45 * ero;}
  o.vPh = float2(fF, wfr);
  float4 mv = mul(float4(P.xyz,1.),frame.view);
  float zc = -mv.z;
  d *= smoothstep(0.1, 0.45, zc - 0.5 * r);
  float extent=r/max(zc*uPxScale*uBufH,1e-6);
  d*=1.-smoothstep(.036,.145,extent);
  r*=1.-.34*smoothstep(.013,.063,extent);
  if (d * r < 0.012) { o.pos = float4(2.0, 2.0, 2.0, 1.0); return o; }
  float3 vv = mul(float4(Vl.xyz,0.),frame.view).xyz;
  float sp = length(vv.xy);
  float st = landed ? 1.0 : 1.0 + 0.38 * smoothstep(0.6, 1.0, sh) * smoothstep(0.5, 3.0, sp);
  float2 dir = sp > 1e-3 ? vv.xy / sp : float2(0.0, 1.0);
  float2 perp = float2(-dir.y, dir.x);
  float ra = r * st, rb = r / sqrt(st);
  if (isRoller(kd) && !landed) {
    float an = seed * 71.3, asp = lerp(1.0, 2.2, frac(seed * 29.7));
    dir = float2(cos(an), sin(an)); perp = float2(-dir.y, dir.x);
    ra = r * sqrt(asp); rb = r / sqrt(asp);
  }
  if (landed) {
    float3 upV = frame.view[1].xyz;
    float ratio = clamp(abs(dot(upV, normalize(mv.xyz))), 0.12, 1.0);
    perp = length(upV.xy) > 1e-3 ? normalize(upV.xy) : float2(0.0, 1.0);
    dir = float2(perp.y, -perp.x);
    float ext = kd == K_SPILL ? 1.31 : 1.09;
    ra = r * ext; rb = r * ext * lerp(ratio, 1.0, kd == K_SPILL ? 0.1 : 0.0);
  }
  float pxm = -mv.z * uPxScale;
  o.vFine = smoothstep(7e-3, 2.5e-3, pxm);
  float grow2 = max(1.0, 1.3 * pxm / max(rb, 1e-4));
  ra *= grow2; rb *= grow2; d /= grow2 * grow2;
  mv.xy += dir * aCorner.x * ra + perp * aCorner.y * rb;
  o.vDir = dir;
  o.vC = aCorner;
  o.vB = float4(d, -mv.z, r, ero);
  float ta = landed ? 0.0 : max(age - At.z, 0.0);
  o.vDrop = Vl.y * ta + 0.5 * G_ACC * ta * ta;
  o.vNw = landed ? 0.22 : (kd == K_BORE ? 0.46 : 0.82);
  o.vSheet = sh;
  o.vAsp = float2(ra, rb) / (grow2 * max(r, 1e-4));
  o.vLand = landed ? 1.0 : 0.0;
  float ang = seed * 43.98;
  if (churn || landed) ang += (frac(seed * 17.3) < 0.5 ? -1.0 : 1.0) * lerp(3.0, 6.0, frac(seed * 5.71)) * (landed ? 0.4 : 1.0) * age;
  o.vN = float4(frac(seed * float2(13.7, 71.3)), cos(ang), sin(ang));
  o.pos = mul(mv,frame.proj);
  return o;
}

struct Accum { float4 thick:SV_Target0; float4 detail:SV_Target1; float4 lump:SV_Target2; };
Accum evaluateBlob(Blob o,bool frontPass) {
  Accum res={};
  float d2 = dot(o.vC, o.vC);
  float2 cI = lerp(o.vC * o.vAsp, o.vC, o.vSheet);
  float fineA = 0.0, fineE = 0.0, bubF = 0.5;
  float2 gL=0.;
  float2 bumpG = (float2)(0.0);
if(!frontPass) {
  if (o.vFine > 0.0) {
    float pxb = max(o.vB.y * uPxScaleB, 1e-6);
    float2 pw = mul(cI,float2x2(o.vN.w, -o.vN.z, o.vN.z, o.vN.w)) * o.vB.z * lerp(0.8, 1.25, o.vN.x);
    float4 t1 = uNoise.Sample(smpLinearRepeat, pw / 0.07 + o.vN.yx * 7.3);
    float4 t2 = uNoise.Sample(smpLinearRepeat, mul(pw,float2x2(0.8, -0.6, 0.6, 0.8)) / 0.035 + o.vN.xy * 3.1);
    float b1 = 1.0 - smoothstep(0.35, 1.1, t1.a * 0.25 * 0.007 / pxb);
    float b2 = 1.0 - smoothstep(0.35, 1.1, t2.a * 0.25 * 0.0035 / pxb);
    float wallB = max(b1, 0.75 * b2);
    fineA = o.vFine * 0.9 * (wallB - 0.45);
    fineE = o.vFine * 0.5 * (1.0 - wallB);
    bubF = 0.3 + 0.7 * wallB;
    float cap1 = 1.0 - min(t1.b * 1.4, 1.0), cap2 = 1.0 - min(t2.b * 1.4, 1.0);
    float hb = 0.0025 * cap1 * cap1 + 0.0012 * cap2 * cap2;
    bumpG = float2(ddx(hb), -ddy(hb)) / pxb;
  }
}
  float2 q = mul(cI,float2x2(o.vN.z, o.vN.w, -o.vN.w, o.vN.z)) * (o.vB.z / 0.4) + o.vN.xy;
  float4 nz = uNoise.Sample(smpLinearRepeat, q);
  float prof = sqrt(max(1.0 - d2, 0.0));
if(!frontPass) {
  float hL = o.vB.z * prof * (0.55 + 0.75 * nz.r) * lerp(1.0, 0.35, o.vLand);
  gL = float2(ddx(hL), -ddy(hL)) / max(o.vB.y * uPxScaleB, 1e-6);
}
  if (d2 > 1.0) discard;
  float sM = smoothstep(0.5, 0.9, o.vSheet) * (1.0 - o.vLand);
  float streak = lerp(0.5, uNoise.Sample(smpLinearRepeat, float2(o.vC.x * 0.05, o.vC.y * 0.5) * (o.vB.z / 0.1) + o.vN.yx).a, sM);
  float edge = (1.0 - d2) - 0.45 * (1.0 - nz.g) * (1.0 - 0.6 * o.vSheet) - 0.3 * fineE * (0.3 + 0.7 * d2);
  float sil = smoothstep(0.0, lerp(0.22, 0.75, o.vSheet) * (1.0 - 0.5 * o.vFine), edge);
  float body = lerp((0.45 + 0.9 * nz.r) * (0.55 + 0.9 * streak), (0.5 + 0.7 * nz.r) * (0.4 + 1.0 * streak), o.vSheet);
  body *= max(1.0 + 0.9 * fineA, 0.15);
  float chord = 2.0 * o.vB.z * prof * body * sil;
  float sceneZ = sceneZAt(o.pos.xy / uBufSize);
  float zf = o.vB.y - 0.5 * chord;
if(frontPass) {
  if (o.vB.x * o.vPh.x * chord < uFrontL.y || zf > sceneZ + 0.03) discard;
  res.thick = float4(1.0 / max(zf, 0.05), 0.0, 0.0, 0.0);
} else {
  float chordW = 2.0 * o.vB.z * prof * smoothstep(0.0, 0.45, (1.0 - d2) - 0.3 * (1.0 - nz.r));
  if (max(chord, chordW) <= 1e-5) discard;
  float tauFull = o.vB.x * o.vPh.x * chord;
  float vis = clamp(sceneZ - zf, 0.0, chord);
  float hid = chord - vis;
  float d0 = max(zf - sceneZ, 0.0);
  float seen = 0.12 * exp(-d0 / 0.12) * (1.0 - exp(-hid / 0.12));
  float tau = o.vB.x * o.vPh.x * (vis + 0.55 * seen);
  float zfW = o.vB.y - 0.5 * chordW;
  float visW = clamp(sceneZ - zfW, 0.0, chordW);
  float tauW = o.vB.x * o.vPh.y * (visW + 0.4 * 0.12 * exp(-max(zfW - sceneZ, 0.0) / 0.12) * (1.0 - exp(-(chordW - visW) / 0.12)));
  float keep = smoothstep(-0.25, 0.0, sceneZ - zf);
  res.thick = float4(tau, tauW, (tau + tauW) * o.vB.y, tauFull * keep * o.vNw * (1.0 - 0.6 * o.vSheet));
  float kF = uFrontZ.Sample(smpLinearClamp, o.pos.xy / uBufSize).r;
  float zFr = kF > 0.0 ? 1.0 / kF : 1e4;
  float om = exp(-max(zf - zFr, 0.0) / uFrontL.x) * min(tau, 2.0) * smoothstep(0.0, 0.45, 1.0 - d2);
  float fine = uNoise.Sample(smpLinearRepeat, mul(cI,float2x2(o.vN.z, o.vN.w, -o.vN.w, o.vN.z)) * (o.vB.z / 0.3) + o.vN.yx * 3.7).g;
  float fib = uNoise.Sample(smpLinearRepeat, lerp(float2(o.vC.x * o.vB.z / 0.6, o.vC.y * o.vB.z / 0.1), cI * (o.vB.z / 0.2), o.vLand) + o.vN.xy * 5.3).a;
  float d = 1.1 * (fib - 0.5) + 0.8 * (fine - 0.45) + 1.4 * fineA + 1.2 * o.vFine * (bubF - 0.5);
  float2 nxy = -(gL * uFrontSph + bumpG * 1.4);
  nxy /= sqrt(1.0 + dot(nxy, nxy));
  float tauA = tau + tauW;
  res.detail = float4(om * d, om, tauA * o.vB.w, tauA * o.vDrop);
  res.lump = float4(om * nxy, 0.0, 0.0);
}
  return res;
}

[shader("fragment")] float4 fsFront(Blob o):SV_Target0 { return evaluateBlob(o,true).thick; }
[shader("fragment")] Accum fsBlob(Blob o) { return evaluateBlob(o,false); }

struct Drop {
    float4 pos:SV_Position;
    [[vk::location(0)]] float2 vC:TEXCOORD0;
    [[vk::location(1)]] float4 vD:TEXCOORD1;
    [[vk::location(2)]] float vL:TEXCOORD2;
    [[vk::location(3)]] float2 vAxis:TEXCOORD3;
};
[shader("vertex")] Drop vsDrop(uint v:SV_VertexID,uint id:SV_InstanceID) {
    Drop o={};

    o.pos=float4(0,0,2,1);
    float2 aCorner=corner(v);
    float2 aLig=float2((float(v/6)+.5+.5*aCorner.x)/7.,aCorner.y);
    Particle pt=particles[id];
    float4 P=pt.P,Vl=pt.V,At=pt.A;
    if(At.x<=0. || P.w>90.) return o;
    P.xz=worldAt(pt.origin,P.xz);
    if(any(P.xz<control.bounds.xy) || any(P.xz>control.bounds.zw)) return o;
    Vl.xz=worldVelocity(pt.origin,Vl.xz);
  int kd = int(Vl.w + 0.5);
  if (P.w > 90.0 || kd < K_SPRAY || kd > K_JETD || P.w < At.z || ((uHideMask >> kd) & 1) == 1) { o.pos = float4(2.0, 2.0, 2.0, 1.0); return o; }
  float4 mv = mul(float4(P.xyz,1.),frame.view);
  float pxm = -mv.z * uPxScaleFull;
  float rpx = At.x / pxm;
  float R = max(rpx, 0.9);
  float a = min(1.0, (rpx / 0.9) * (rpx / 0.9));
  a *= smoothstep(0.0, 0.04, P.w - max(At.z, 0.0)) * (1.0 - smoothstep(0.8, 1.0, P.w / lifeMax(kd)));
  a *= smoothstep(.16,.49,-mv.z)*(1.-smoothstep(18.,52.,rpx));
  float seed = floor(At.w) / 4096.0;
  float L = 0.0;
  float2 sdir = float2(1.0, 0.0);
  float3 camV=mul(float4(Vl.xyz,0.),frame.view).xyz;
  float2 vs=(camV.xy-camV.z*mv.xy/min(-.01,mv.z))/max(1e-6,pxm);
  L=min(length(vs)/1150.,min(5.,R*2.8));
  L*=1.-.71*smoothstep(2.,6.,R);
  if(length(vs)>1e-3) sdir=normalize(vs);
  o.vAxis=sdir;
  a *= (2.0 * R) / (2.0 * R + L);
  float2 sq = float2(-sdir.y, sdir.x);
  mv.xy += (sdir * aCorner.x * (R + 1.0 + 0.5 * L) + sq * aCorner.y * (R + 1.0)) * pxm;
  o.vC = float2(aCorner.x * (R + 1.0 + 0.5 * L), aCorner.y * (R + 1.0));
  o.vL = 0.5 * L;
  o.vD = float4(R, a, -mv.z, seed);
  o.pos = mul(mv,frame.proj);
  return o;
}
float occlusion(float myZ,float2 pixel) {
  float2 suv = pixel / uViewport;
  float sceneZ = sceneZAt(suv);
  float o = smoothstep(-0.02, 0.03, sceneZ - myZ);
  float4 T = uThick.Sample(smpLinearClamp, suv);
  if (T.r + T.g > 1e-3) {
    float zA = T.b / (T.r + T.g);
    float f = clamp(0.5 + (myZ - zA) / 0.3, 0.0, 1.0);
    o *= exp(-pow(uOccK.x * T.r * f, uOccK.y) - uOccK.z * T.g * f);
    // A droplet in front of the plume should not be dimmed by the
    // entire integrated column of whitewater behind it.
    o *= 1.0 - 0.8 * f * (1.0 - exp(-pow(uOccK.x * T.r, uOccK.y)));
  }
  return o;
}
[shader("fragment")] float4 fsDrop(Drop o):SV_Target0 {
  float r = length(float2(max(abs(o.vC.x) - o.vL, 0.0), o.vC.y));
  float cov = 1.0 - smoothstep(o.vD.x - 0.6, o.vD.x + 0.6, r);
  float visibility=cov*o.vD.y;
  if (visibility<.004) discard;
  visibility*=occlusion(o.vD.z,o.pos.xy);
  if (visibility<.004) discard;
  float x=r/o.vD.x;
  float phase=sb_hash11(o.vD.w*57.31);
  float flash=smoothstep(.81,1.,sin(frame.time*(8.+8.*phase)+o.vD.w*417.));
  float glint=smoothstep(.72,.98,phase)*flash;
  float3 col=float3(.69,.83,.93)+uSunColor*.96*glint;
  float a=visibility*(.57+.28*glint);
  float resolved=smoothstep(1.,3.7,o.vD.x);
  if(resolved>0.){
    float2 uv=o.vC/float2(o.vD.x+o.vL,o.vD.x);
    float2 p=o.vAxis*uv.x+float2(-o.vAxis.y,o.vAxis.x)*uv.y;
    float cosN=sqrt(max(0.,1.-dot(p,p)));
    float edge=pow(1.-cosN,3.);
    float horizon=smoothstep(-.16,.19,-p.y+.08*sin(frame.time*5.+o.vD.w*27.));
    float3 sky=lerp(float3(.039,.128,.177),float3(.75,.89,1.),horizon);
    float2 gl=p-uSunScr*(.47+.17*phase);
    float pin=exp(-dot(gl,gl)/(.011+.12/(o.vD.x*o.vD.x)));
    float rim=smoothstep(.63,.93,x);
    float focus=pow(max(0.,dot(-p,uSunScr)),4.)*(1.-edge);
    float3 lens=lerp(sky,float3(.12,.32,.40),rim)+float3(.73,.89,1.)*edge
             +uSunColor*(1.92*pin+.77*focus);
    col=lerp(col,lens,resolved);
    a=lerp(a,visibility*clamp(.25+.41*rim+.98*pin+.64*focus+.12*horizon,.0,1.),resolved);
  }
  return finishColor(float4(col*a,a));
}

struct Lig {
    float4 pos:SV_Position;
    [[vk::location(0)]] float2 vW:TEXCOORD0;
    [[vk::location(1)]] float2 vA:TEXCOORD1;
    [[vk::location(2)]] float vS:TEXCOORD2;
};
[shader("vertex")] Lig vsLig(uint v:SV_VertexID,uint id:SV_InstanceID) {
    Lig o={};

    o.pos=float4(0,0,2,1);
    float2 aCorner=corner(v);
    float2 aLig=float2((float(v/6)+.5+.5*aCorner.x)/7.,aCorner.y);
    Particle pt=particles[id];
    float4 P=pt.P,Vl=pt.V,At=pt.A;
    if(At.x<=0. || P.w>90.) return o;
    P.xz=worldAt(pt.origin,P.xz);
    if(any(P.xz<control.bounds.xy) || any(P.xz>control.bounds.zw)) return o;
    Vl.xz=worldVelocity(pt.origin,Vl.xz);
  int kd = int(Vl.w + 0.5);
  if (P.w > 90.0 || kd < K_LIG || kd > K_JETL || P.w < At.z || ((uHideMask >> kd) & 1) == 1) { o.pos = float4(2.0, 2.0, 2.0, 1.0); return o; }
  float age = P.w;
  float3 V = Vl.xyz;
  float seed = floor(At.w) / 4096.0;
  float s = aLig.x;
  float life = max(age - At.z, 0.0);
  float arc = kd == K_LIG ? 1.0 - smoothstep(0.04, 0.12, life) : 0.0;
  float phi = (sb_hash11(seed * 91.7) - 0.5) * 2.4;
  float sgn = sb_hash11(seed * 13.3) < 0.5 ? -1.0 : 1.0;
  float3 T0 = normalize(float3(sgn * cos(phi), sin(phi), 0.35 * (sb_hash11(seed * 5.9) - 0.5)));
  float3 B0 = normalize(float3(T0.y, -T0.x, 0.0) + float3(0.0, -0.4, 0.0));
  float Lr = At.y * (1.0 + 0.8 * life);
  float bend = (sb_hash11(seed * 3.1) - 0.5) * 0.7;
  float uu = s - 0.5;
  float3 Qa = P.xyz + T0 * (Lr * uu) + B0 * (bend * Lr * (uu * uu - 0.25));
  float3 Ta = T0 + B0 * (bend * 2.0 * uu);
  float sp = max(length(V), 0.4);
  float span = min(At.y / sp, max(age - 0.03, 0.0));
  float sg = s * span;
  float3 Qs = P.xyz - V * sg - float3(0.0, 0.5 * G_ACC, 0.0) * sg * sg;
  float3 Ts = -(V + float3(0.0, G_ACC * sg, 0.0));
  float3 T1 = normalize(V + float3(0.0, 0.0, 1e-3));
  float3 B1 = normalize(cross(T1, float3(0.0, 0.0, 1.0)) + float3(0.0, 0.0, 0.3 * (sb_hash11(seed * 7.7) - 0.5)));
  float bend1 = (sb_hash11(seed * 3.1) - 0.5) * 0.7;
  float L1 = min(At.y * (0.6 + 0.6 * life), kd == K_JETL ? 0.35 : 0.3);
  float v1 = s - 0.3;
  float3 Qj = P.xyz - T1 * (L1 * v1) + B1 * (bend1 * L1 * v1 * v1);
  float3 Tj = -T1 + B1 * (bend1 * 2.0 * v1);
  float3 Q = lerp(Qj, Qa, arc);
  float3 Tn = lerp(Tj, Ta, arc);
  float4 mv = mul(float4(Q,1.),frame.view);
  float3 tv = mul(float4(Tn,0.),frame.view).xyz;
  float2 td = length(tv.xy) > 1e-5 ? normalize(tv.xy) : float2(0.0, 1.0);
  float2 nd = float2(-td.y, td.x);
  float pxm = -mv.z * uPxScaleFull;
  float bead = 0.75 + 0.35 * sin(s * 17.0 + seed * 40.0);
  float fing = lerp(1.1, 0.4, s) * (1.0 + 0.5 * (1.0 - smoothstep(0.0, 0.14, s)));
  float wpx = At.x * lerp(fing, (0.35 + 0.65 * sin(3.14159 * s)) * bead, arc) / pxm;
  wpx *= lerp(1.0, 0.45, smoothstep(4.5e-3, 1.8e-3, pxm));
  float W = max(wpx, 0.55);
  float a = min(1.0, wpx / 0.55);
  a *= smoothstep(0.0, 0.03, life);
  a *= .45+.4*seed;
  o.vS = s * (1.0 - arc) + arc;
  a *= smoothstep(0.12, 0.35, -mv.z);
  mv.xy += nd * aLig.y * (W + 1.0) * pxm;
  o.vW = float2(aLig.y * (W + 1.0), W);
  o.vA = float2(a, -mv.z);
  o.pos = mul(mv,frame.proj);
  return o;
}
[shader("fragment")] float4 fsLig(Lig o):SV_Target0 {
  float cov = clamp(o.vW.y + 0.5 - abs(o.vW.x), 0.0, 1.0);
  float side = o.vW.x / max(o.vW.y, 1e-3);
  float hl = smoothstep(0.1, -0.5, side) * smoothstep(-1.1, -0.6, side);
  float a = cov * o.vA.x * lerp(0.6, 0.9, hl);
  if (a < 0.004) discard;
  a *= occlusion(o.vA.y,o.pos.xy);
  if (a < 0.004) discard;
  float3 col = float3(0.74, 0.87, 0.9) + float3(0.25, 0.2, 0.18) * hl;
  col += uSunColor * 0.35 * (1.0 - smoothstep(0.03, 0.1, o.vS)) * hl;
  {
  float lensL = smoothstep(1.2, 2.6, o.vW.y);
  if (lensL > 0.0) {
    float hlN = smoothstep(0.1, -0.25, side) * smoothstep(-0.75, -0.45, side);
    float rimD = smoothstep(0.7, 0.98, abs(side));
    float3 gc = lerp(float3(0.55, 0.74, 0.77), float3(1.05, 1.02, 0.98), hlN) * (1.0 - 0.35 * rimD);
    col = lerp(col, gc, lensL);
    a *= lerp(1.0, lerp(0.4, 1.0, max(hlN, 0.6 * rimD)) / lerp(0.6, 0.9, hl), lensL);
  }
  }
  return finishColor(float4(col * a, a));
}

float hOf(float tau) { return uFoamK.z * log(1.0 + tau); }
float H(float2 uv) { return hOf(uThick.SampleLevel(smpLinearClamp, uv, 0.0).a); }
float HL(float2 uv, float lod) { return hOf(uThick.SampleLevel(smpLinearClamp, uv, lod).a); }
float vn2(float2 p) { return sb_vnoise(p) * 2.0 - 1.0; }
float3 voronoiB(float2 x) {
  float2 n = floor(x), f = frac(x);
  float2 mg = (float2)(0.0), mr = (float2)(0.0);
  float md = 8.0;
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    float2 g = float2(float(i), float(j));
    float2 r = g + sb_hash22(n + g) - f;
    float d = dot(r, r);
    if (d < md) { md = d; mr = r; mg = g; }
  }
  float mb = 8.0;
  for (int j = -2; j <= 2; j++) for (int i = -2; i <= 2; i++) {
    float2 g = mg + float2(float(i), float(j));
    float2 r = g + sb_hash22(n + g) - f;
    float2 dr = r - mr;
    if (dot(dr, dr) > 1e-5) mb = min(mb, dot(0.5 * (mr + r), normalize(dr)));
  }
  return float3(mb, sqrt(md), sb_hash12(n + mg));
}

[shader("vertex")] float4 vsResolve(uint id:SV_VertexID):SV_Position {
    return float4(id==2?3.:-1.,id==1?3.:-1.,0.,1.);
}
[shader("fragment")] float4 fsResolve(float4 frag:SV_Position):SV_Target0 {
  float2 vUv=frag.xy/frame.resolution;
  float4 T = uThick.Sample(smpLinearClamp, vUv);
  float tauF = T.r, tauW = T.g;
  float tauA = tauF + tauW;
  if (tauA < 2e-3) { discard; }
  float zAvg = T.b / tauA;
  float2 e = uThickTexel;
  float pxm = zAvg * uPxScale;
  float px = zAvg * uPxFull;
  float3 ray = float3((upUV(vUv) * 2.0 - 1.0) * uTanFov, -1.0);
  float3 Pw = uCamPos + toWorld(ray) * zAvg;
  float4 Dt = uDetail.Sample(smpLinearClamp, vUv);
  float det = Dt.y > 1e-3 ? clamp(Dt.x / Dt.y, -1.5, 1.5) * uLight.w * smoothstep(0.0, 0.05, Dt.y) : 0.0;
  float tauD = tauF * exp(0.6 * det);
  float eroA = Dt.z / tauA;
  float hole = 0.0, rimL = 0.0, speck = 0.0, ee = 0.0;
  if (eroA > 0.01) {
    float dropA = Dt.w / tauA;
    float ax = dot(Pw.xz, uLaceAx.xy), az = dot(Pw.xz, uLaceAx.zw);
    float2 lq = float2(ax + 0.35 * az, (Pw.y - dropA - 0.2 * az) * 0.8) / uLaceK.x;
    float sheetScale = 0.78 + 0.46 * vn2(lq * 0.18 + 5.4);
    float2 wq = lq * sheetScale + 0.68 * float2(vn2(lq * 0.6 + 3.1), vn2(lq * 0.6 + 17.7)) + 0.18 * float2(vn2(lq * 2.1), vn2(lq * 2.1 + 9.2));
    float3 vb = voronoiB(wq);
    ee = smoothstep(0.025 + vb.z * 0.075, 0.46 + vb.z * 0.23, eroA);
    float hw = lerp(0.04, lerp(0.005, 0.009, vb.z), ee);
    float R = uLaceK.x * lerp(0.08, 0.81, ee) * lerp(0.34, 1.18, vb.z);
    float hd = min(vb.x * uLaceK.x - hw, R - vb.y * uLaceK.x);
    float aa = max(0.6 * px, .7 * fwidth(hd));
    hole = smoothstep(-aa, aa, hd) * smoothstep(0.02, 0.12, eroA);
    rimL = smoothstep(-2.4 * px, -0.6 * px, hd) * (1.0 - smoothstep(-aa, aa, hd)) * ee;
    float2 sq = lq * uLaceK.x / 0.018;
    float2 sc = floor(sq);
    float2 sp = sb_hash22(sc + 7.1);
    float sd = length((frac(sq) - sp) * 0.018) / px;
    speck = hole * step(sb_hash12(sc + 3.7), uLaceK.w) * (1.0 - smoothstep(0.35, 1.1, sd));
  }
  float bil = 0.5, wLow = 0.0;
  float2 bilG = (float2)(0.0);
  float4 sv = uSweView.SampleLevel(smpLinearClamp, sweUV(Pw.xz), 0.0);
  float inW = (1.-shoreAt(Pw.xz).y);
  float splash = smoothstep(0.25, 0.6, Pw.y - sv.w * inW);
  if (uBil.x > 0.0) {
    wLow = inW * (1.0 - smoothstep(0.1, 0.3, Pw.y - sv.w)) * uBil.x;
    if (wLow > 0.01) {
      float2 vf = sv.yz * inW;
      float ph = frame.time / uBilT + 0.8 * uNoise.SampleLevel(smpLinearRepeat, Pw.xz * 0.37 + 0.13, 0.0).r;
      float f1 = frac(ph), f2 = frac(ph + 0.5);
      float w1 = 1.0 - abs(2.0 * f1 - 1.0);
      float2 o1 = -vf * f1 * uBilT, o2 = -vf * f2 * uBilT + float2(0.37, 0.71);
      float2 du = 2.0 / uViewSize;
      float3 b3 = (float3)(0.0);
      for (int k = 0; k < 3; k++) {
        float2 uv = vUv + (k == 1 ? float2(du.x, 0.0) : (k == 2 ? float2(0.0, du.y) : (float2)(0.0)));
        float3 Pk = uCamPos + toWorld(float3((upUV(uv)*2.-1.)*uTanFov,-1.)) * zAvg;
        float2 q1 = Pk.xz + o1, q2 = Pk.xz + o2;
        float keepFine=1.0-smoothstep(.009,.022,pxm);
        float a1 = 0.70 * sb_vnoise(q1 / 0.16) + .30 * lerp(.5,sb_vnoise(q1 / 0.05 + 7.31),keepFine);
        float a2 = 0.70 * sb_vnoise(q2 / 0.16) + .30 * lerp(.5,sb_vnoise(q2 / 0.05 + 7.31),keepFine);
        b3[k] = lerp(a2, a1, w1);
      }
      bil = lerp(0.5, b3.x, wLow);
      bilG = wLow * uBil.w * float2(b3.y - b3.x, b3.z - b3.x) / (2.0 * px);
      tauD *= exp(uBil.y * (b3.x - 0.45) * 2.0 * wLow);
    }
  }
  float aF0 = 1.0 - exp(-pow(uFoamK.x * tauD, uFoamK2.x));
  aF0 = max(aF0, splash * 0.6 * (1.0 - exp(-4.0 * uFoamK.x * tauD)));
  float aF = aF0 * (1.0 - hole);
  float aW = 1.0 - exp(-uFoamK2.y * tauW);
  float r1 = clamp(0.013 / pxm, 1.0, 6.0), r2 = clamp(0.04 / pxm, 2.5, 16.0);
  float2 g1 = (float2)(0.0), g2 = (float2)(0.0), gw = (float2)(0.0);
  float ring1 = 0.0, ring2 = 0.0;
  for (int i = 0; i < 8; i++) {
    float a = float(i) * 0.785398 + 0.3927;
    float2 d = float2(cos(a), sin(a));
    float2 t1 = uThick.SampleLevel(smpLinearClamp, vUv + d * e * r1, 0.0).ag;
    float h1 = hOf(t1.x);
    float h2 = H(vUv + d * e * r2);
    g1 += d * h1; g2 += d * h2;
    ring1 += h1; ring2 += h2;
    gw += d * log(1.0 + uFoamK2.y * t1.y);
  }
  g1 /= 4.0 * r1 * pxm;
  g2 /= 4.0 * r2 * pxm;
  gw /= 4.0 * r1 * pxm;
  float2 gB = (float2)(0.0);
  float lapB = 0.0;
  for (int k = 0; k < 2; k++) {
    float s = k == 0 ? 0.09 : 0.22;
    float rt = s / pxm;
    float lod = log2(max(0.5 * rt, 1.0));
    float c0 = HL(vUv, lod);
    float hxp = HL(vUv + float2(e.x * rt, 0.0), lod), hxm = HL(vUv - float2(e.x * rt, 0.0), lod);
    float hyp = HL(vUv + float2(0.0, e.y * rt), lod), hym = HL(vUv - float2(0.0, e.y * rt), lod);
    float wk = k == 0 ? 0.6 : 0.4;
    gB += wk * float2(hxp - hxm, hyp - hym) / (2.0 * s);
    lapB += wk * (hxp + hxm + hyp + hym - 4.0 * c0) / s;
  }
  float2 grad = (0.6 * g1 + 0.4 * g2) * uFoamK.y + gB * uFoamK2.z * lerp(1.0, uSplashK.y, splash) + bilG;
  float wNear = smoothstep(4.5e-3, 1.8e-3, pxm);
  if (wNear > 0.0) {
    float r0 = clamp(0.0035 / pxm, 1.0, 2.5);
    float2 g0 = (float2)(0.0);
    for (int i = 0; i < 4; i++) {
      float a = float(i) * 1.5707963 + 0.7853982;
      float2 d = float2(cos(a), sin(a));
      g0 += d * H(vUv + d * e * r0);
    }
    g0 /= 2.0 * r0 * pxm;
    grad = lerp(grad, (0.35 * g0 + 0.4 * g1 + 0.25 * g2) * uFoamK.y + gB * uFoamK2.z + bilG, wNear);
  }
  float2 nL = Dt.y > 1e-3 ? uLump.Sample(smpLinearClamp, vUv).xy / Dt.y : (float2)(0.0);
  nL *= smoothstep(0.0, 0.08, Dt.y) * lerp(1.0, uSplashK.x, splash);
  float3 nV = normalize(float3(-grad.x + uFoamK3.w * nL.x, max(grad.y + uFoamK3.w * nL.y, uFoamK3.x), 1.0));
  float3 N = normalize(toWorld(nV) + float3(0.0, 0.35 + uBilUp * wLow, 0.0));
  float lap = (ring2 - ring1) / (8.0 * r2 * pxm);
  float cav = clamp(1.0 - uFoamK.w * lap * 1.5 - uFoamK2.w * lapB, uFoamK3.z, 1.08);
  cav *= 1.0 - uBil.z * (0.5 - bil);
  cav = lerp(cav, 1.0, uSplashK.z * splash);
  float kS = uFrontZ.SampleLevel(smpLinearClamp, vUv, 0.0).r;
  if (kS > 0.0 && uCrev.x > 0.0 && wLow < 0.99) {
    float zS = 1.0 / kS, dzF = 0.0, dzN = 0.0;
    for (int i = 0; i < 6; i++) {
      float a = float(i) * 1.0471976 + 0.3;
      float rr = i < 3 ? 2.5 : 5.0;
      float kN = uFrontZ.SampleLevel(smpLinearClamp, vUv + float2(cos(a), sin(a)) * rr * e, 0.0).r;
      if (kN > 0.0) {
        float dz = zS - 1.0 / kN;
        dzF = max(dzF, dz);
        dzN = max(dzN, -dz);
      }
    }
    float kc = 1.0 - wLow;
    cav *= 1.0 - uCrev.x * kc * (1.0 - 0.5 * splash) * smoothstep(uCrev.z, 3.0 * uCrev.z, dzF);
    cav *= 1.0 + uCrev.y * kc * smoothstep(uCrev.z, 3.0 * uCrev.z, dzN);
  }
  float occ = 0.0;
  for (int i = 1; i <= 4; i++) {
    float dm = 0.02 * float(i * i);
    float2 ts = uThick.SampleLevel(smpLinearClamp, vUv + float2(1.,-1.) * uSunScreen * min(dm / pxm, 60.0) * e, 0.0).rg;
    occ += (1.0 - exp(-0.5 * (ts.x + 0.3 * ts.y))) * (1.2 - 0.2 * float(i));
  }
  float shadow = lerp(uShadow, 1.0, exp(-0.45 * occ));
  float ndl = dot(N, uSunDir);
  float wrap = 0.5 + 0.5 * clamp((ndl + 0.8) / 1.8, 0.0, 1.0);
  wrap *= 1.0 + uLight.z * smoothstep(0.5, 0.9, ndl);
  float3 amb = uAmbCol * lerp(uFoamK3.y, 1.05, 0.5 + 0.5 * N.y);
  static const float SUNVIS = 0.87;
  float3 col = uAlbedo * (uSunColor * (uLight.x / 3.14159) * wrap * SUNVIS * shadow + amb * uLight.y * lerp(0.8, 1.0, shadow)) * cav;
  col *= clamp(1.0 + uDetCol * det * lerp(1.0, 1.6, splash), 0.78, 1.15);
  float3 V = normalize(toWorld(ray));
  float nh = dot(N, normalize(uSunDir - V));
  float2 capQ = (Pw.xz - sv.yz * inW * 0.03) / 0.009;
  float2 gc = floor(capQ);
  float2 gp = sb_hash22(gc + 0.37);
  float gd = length(frac(capQ) - gp) * 0.009 / max(px, 0.0005);
  float glint = uCrev.w * smoothstep(0.985, 0.998, nh) * step(sb_hash12(gc * 1.7 + 0.3), 0.3) * (1.0 - smoothstep(0.4, 1.2, gd)) * shadow;
  col += uSunColor * 0.25 * glint;
  col += uSunColor * uLaceK.z * rimL * shadow;
  float3 colW = uWaterCol * lerp(0.7, 1.0, shadow) * lerp(0.85, 1.05, wrap);
  float sheen = smoothstep(4.0, 16.0, length(gw));
  colW += (float3(0.55, 0.62, 0.66) + 0.25 * uSunColor * shadow) * sheen * uGlass;
  float aH = hole * uLaceK.y * lerp(0.8, 1.2, ee) * smoothstep(0.05, 0.5, aF0);
  aW = max(aW, aH);
  colW = lerp(colW, float3(0.3, 0.5, 0.52) + 0.06 * uSunColor, hole);
  aF = max(aF, 0.85 * speck);
  col = lerp(col, uAlbedo * uSunColor * 0.62 + 0.1, speck);
  float2 material=float2(Pw.x+.46*Pw.z,(Pw.y-frame.seaLevel)+.73*Pw.z)-sv.yz*.05*inW;
  float fold=sb_gnoise(material*12.5+float2(-.49,-1.73)*frame.time);
  float tear=sb_gnoise(material*38.+fold*1.46+float2(-.83,-3.4)*frame.time);
  float mist=clamp(.54+.66*fold+.52*tear,.0,1.);
  float release=smoothstep(.045,.42,(Pw.y-frame.seaLevel)-sv.w*inW);
  float fine=1.-smoothstep(.009,.075,pxm);
  float holes=(.63+.37*release)*lerp(.53,.93,fine);
  float beads=sb_gnoise(material*89.+tear*1.35-float2(.8,6.3)*frame.time);
  float froth=sb_gnoise((Pw.xz+float2(.52,.87)*(Pw.y-frame.seaLevel))*53.+beads*.91);
  holes=clamp(holes+.15*fine*froth,.0,1.);
  aW*=.72+.42*froth;
  col*=1.+.29*fine*froth;
  mist=smoothstep(.07,.93,mist+fine*.46*beads);
  float ligament=smoothstep(.16,.79,.28+.47*tear+.43*beads+.45*froth);
  float lace=smoothstep(.28,.89,mist+.29*ligament);
  aF*=1.-holes*(1.-lerp(mist,lace,.75*fine));
  col*=.91+.16*mist+.15*fine*beads;
  aW*=1.-.62*release;
  float sunlit=clamp(.36*N.y+.4*release+.29*mist+.15*beads,0.,1.);
  col*=lerp(float3(.54,.65,.76),float3(1.13,1.09,1.06),sunlit);
  col*=float3(.934,.967,1.012)*(.87+.17*mist+.17*det);
  float sceneZ = sceneZAt(vUv);
  float vis = smoothstep(-0.6, -0.2, sceneZ - zAvg);
  aF *= vis; aW *= vis;
  float alpha = 1.0 - (1.0 - aF) * (1.0 - aW);
  return finishColor(float4(col*aF+colW*aW*(1.-aF),alpha));

}
[shader("fragment")]
float4 fsMip(float4 p:SV_Position):SV_Target0 {
    uint w,h;
    uThick.GetDimensions(w,h);
    return uThick.SampleLevel(smpLinearClamp,p.xy/max(floor(float2(w,h)*.5),1.),0.);
}

// Wet only exposed BSP bed pixels. Reconstruct with the same reverse-Z
// projection used by the water pass, excluding foreground objects and water.
[shader("fragment")]
float4 fsSand(float4 frag:SV_Position):SV_Target0 {
    float2 uv=frag.xy*frame.invResolution;
    float d=rawDepthAt(uv);
    float3 P=worldFromDepth(uv,max(d,1.e-8));
    float3 N=normalize(cross(ddx(P),ddy(P)));
    if(N.y<0.) N=-N;
    float3 V=normalize(frame.cameraPos-P);
    P.y-=frame.seaLevel;
    // Use the same upper bed limit as Swash. Fade the last cells at
    // pool and solver boundaries instead of cutting a straight tide line.
    float2 margin=min(P.xz-control.bounds.xy,control.bounds.zw-P.xz);
    float bank=smoothstep(0.,.65,min(margin.x,margin.y))*(1.-smoothstep(1.55,2.,P.y));
    if(d<=0. || P.y<-.02 || bank<=0. || N.y<.6) discard;
    float4 coast=shoreAt(P.xz);
    if(coast.y>=1. || abs(coast.w-P.y)>.035) discard;
    float4 wet=uSweWet.SampleLevel(smpLinearClamp,sweUV(P.xz),0);
    float h=uSweView.SampleLevel(smpLinearClamp,sweUV(P.xz),0).x;
    if(wet.w<=0. || h>.004) discard;
    float alpha=bank*(1.-coast.y)*wet.w*(1.-smoothstep(.001,.004,h))*(1.-smoothstep(.01,.035,abs(coast.w-P.y)));
    float3 alb=dryScene.SampleLevel(smpLinearClamp,uv,0).rgb;
    return float4(sbSand(P,N,V,alb,h)*alpha,alpha);
}
