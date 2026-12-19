// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "tw_frame.slang"
#include "tw_breaker.slang"
[[vk::binding(0,0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1,0)]] SamplerState smpLinearRepeat;
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
#include "tw_shore_field.slang"
struct Particle { float4 P,V,A,origin; };
float2 worldAt(float4 o,float2 p) { return o.xy+shoreTangent(o.zw)*p.x+o.zw*(p.y-SB_LANDING); }
float2 worldVelocity(float4 o,float2 v) { return shoreTangent(o.zw)*v.x+o.zw*v.y; }
float waterLevel(float4 o,float2 p) { return shoreAt(worldAt(o,p)).x; }
float4 swState(float4 o,float2 p) {
    float4 s=uSweView.SampleLevel(smpLinearClamp,sweUV(worldAt(o,p)),0);
    return float4(s.x,dot(s.yz,shoreTangent(o.zw)),dot(s.yz,o.zw),s.w);
}
float swFoam(float4 o,float2 p) { return uSweFoam.SampleLevel(smpLinearClamp,sweUV(worldAt(o,p)),0).r; }
float2 sweVel(float4 o,float2 p) { return swState(o,p).yz; }
#define NB 163840
#define ND 81920
#define NL 16384
float emissionLod(float2 delta,float2 normal) {
    float d=length(delta+(-2.-SB_LANDING)*normal);
    return clamp(pow(6.5/max(d,.001),1.75),.07,1.);
}
bool isBlob(int k) { return k <= 7; }
#define K_ROLL 0
#define K_DOME 1
#define K_VEIL 2
#define K_FSHEET 3
#define K_JETB 4
#define K_BOIL 5
#define K_BORE 6
#define K_SPILL 7
#define K_SPRAY 8
#define K_DROP 9
#define K_FDROP 10
#define K_LIPDROP 11
#define K_JETD 12
#define K_LIG 13
#define K_JETL 14
#define NKIND 15
#define JET_DELAY .5
#define VEIL_LEAD .01
#define DOME_S 2.25
float plungeFactor(float style) { return smoothstep(0.35, 0.75, style); }
float gpulse(float tau, float T) { return tau <= 0.0 ? 0.0 : tau / (T * T) * exp(-tau / T); }
float boilEnvG(float tau, float dec, float t0) { return tau <= t0 ? 0.0 : min((tau - t0) / 0.15, 1.0) * exp(-max(tau - t0 - 0.15, 0.0) / dec); }
float spillStart(float D, float hs) { return clamp(-D - 0.1, -0.9, -0.3) - 0.3 * (1.0 - smoothstep(0.4, 0.7, hs)); }
float spillEnd(float hs) { return 0.05 - 0.4 * (1.0 - smoothstep(0.4, 0.7, hs)); }
float domePhase(float seed) { return DOME_S * frac(seed * 3.7) - 2.8273; }
float domeField(float x, float seed) {
  float ph = domePhase(seed);
  float k0 = floor((x - ph) / DOME_S + 0.5);
  float a = 0.0;
  for (int j = -1; j <= 1; j++) {
    float k = k0 + float(j);
    float c = ph + k * DOME_S + 0.2 * (sb_hash11(k * 7.13 + seed * 91.7) - 0.5);
    bool even = (k-2.*floor(.5*k)) < 0.5;
    float amp = (even ? 1.0 : 0.85) * (0.92 + 0.16 * sb_hash11(k * 3.71 + seed * 17.3));
    float sg = even ? (x < c ? 0.3 : 0.6) : (x < c ? 0.4 : 0.6);
    a = max(a, amp * exp(-0.5 * sb_square((x - c) / sg)));
  }
  return a;
}
float jetCentre(float x, float seed) {
  float ph = domePhase(seed);
  float c1 = ph + floor((x - ph - 2.15) / (2.0 * DOME_S) + 0.5) * 2.0 * DOME_S + 2.15;
  float c2 = ph + floor((x - ph - 0.35) / (2.0 * DOME_S) + 0.5) * 2.0 * DOME_S + 0.35;
  return abs(x - c1) < abs(x - c2) ? c1 : c2;
}
float jetMask(float x, float seed) {
  float ph = domePhase(seed);
  float c1 = ph + floor((x - ph - 2.15) / (2.0 * DOME_S) + 0.5) * 2.0 * DOME_S + 2.15;
  float c2 = ph + floor((x - ph - 0.35) / (2.0 * DOME_S) + 0.5) * 2.0 * DOME_S + 0.35;
  return max(exp(-0.5 * sb_square((x - c1) / 0.17)), 0.6 * exp(-0.5 * sb_square((x - c2) / 0.17)));
}
float hasJetG(float seed) { return step(0.35, sb_hash11(seed * 131.9)); }
float featherPatch(float x, float tau, float seed) {
  // Explore adds a continuous windblown plume between the patch bursts.
  float r = tau>-.6 && tau<-.055 ? 1.3*sin((tau+.6)*(3.14159265/.545)) : 0.;
  for (int slot = 0; slot < 3; slot++) {
    float fs = float(slot);
    float xo = sb_hash11(fs * 5.3 + seed * 13.1) * 1.9;
    float cell = floor((x + xo) / 1.9);
    float h1 = sb_hash11(cell * 1.91 + fs * 7.7 + seed * 31.3);
    float h2 = sb_hash11(cell * 3.17 + fs * 2.9 + seed * 11.9);
    float h3 = sb_hash11(cell * 0.73 + fs * 4.1 + seed * 5.7);
    float cx = (cell + 0.3 + 0.4 * h1) * 1.9 - xo;
    float half_ = 0.2 + 0.2 * h2;
    float t0 = -0.75 + 0.25 * h3 + fs * 0.12;
    float dur = 0.2 + 0.2 * h2;
    if (abs(x - cx) < half_ && tau > t0 && tau < t0 + dur) r += 1.0 / dur;
  }
  return r;
}
float domeLaunch(float4 i, float x, float ti) {
  float tR = brkAt(i+float4(0.,0.,.45,0.)).ti, tL = brkAt(i-float4(0.,0.,.45,0.)).ti;
  float dtdx = (tR - tL) / .90;
  // Explore uses 98 ms for a closing front. Both emission and launch
  // evaluate this clock, so a late peak also weakens the initial impulse.
  return 0.25 * (tL + tR) + 0.5 * ti + max(.098 - 2.5 * abs(dtdx), .03);
}
bool isLig(int k) { return k >= K_LIG; }
bool isRoller(int k) { return k == K_ROLL || k == K_BOIL || k == K_BORE || k == K_SPILL; }
float fragT(int k) { return isRoller(k) ? 0.35 : k == K_DOME ? 0.22 : (k == K_VEIL ? 0.25 : (k == K_FSHEET ? 0.10 : (k == K_JETB ? 0.12 : 0.3))); }
float lifeMax(int k) {
  if (k == K_ROLL || k == K_DOME) return 1.7;
  if (k == K_VEIL) return 0.6;
  if (k == K_FSHEET) return 0.55;
  if (k == K_JETB) return 1.2;
  if (k == K_BOIL) return 1.3;
  if (k == K_BORE) return 0.95;
  if (k == K_SPILL) return 1.2;
  return 2.0;
}
float sheetness(int k) { return k == K_DOME ? 0.68 : (k == K_VEIL || k == K_FSHEET || k == K_JETB ? 1.0 : 0.35); }
