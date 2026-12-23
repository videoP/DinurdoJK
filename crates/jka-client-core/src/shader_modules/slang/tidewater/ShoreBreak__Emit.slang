// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_particles.slang"
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] RWStructuredBuffer<Particle> particles;
[[vk::binding(2,1)]] RWStructuredBuffer<uint> counters;
[[vk::binding(3,1)]] StructuredBuffer<uint2> segments;
[[vk::binding(4,1)]] StructuredBuffer<BreakSlice> slices;
float gauss(float2 r) { return sqrt(-2.0 * log(max(r.x, 1e-6))) * cos(6.2831853 * r.y); }
float sb_vnoise(float3 p) {
  float3 i = floor(p), f = frac(p);
  f = f * f * (3.0 - 2.0 * f);
  float n000 = sb_hash11(dot(i, float3(1.0, 57.0, 113.0))), n100 = sb_hash11(dot(i + float3(1, 0, 0), float3(1.0, 57.0, 113.0)));
  float n010 = sb_hash11(dot(i + float3(0, 1, 0), float3(1.0, 57.0, 113.0))), n110 = sb_hash11(dot(i + float3(1, 1, 0), float3(1.0, 57.0, 113.0)));
  float n001 = sb_hash11(dot(i + float3(0, 0, 1), float3(1.0, 57.0, 113.0))), n101 = sb_hash11(dot(i + float3(1, 0, 1), float3(1.0, 57.0, 113.0)));
  float n011 = sb_hash11(dot(i + float3(0, 1, 1), float3(1.0, 57.0, 113.0))), n111 = sb_hash11(dot(i + float3(1, 1, 1), float3(1.0, 57.0, 113.0)));
  return lerp(lerp(lerp(n000, n100, f.x), lerp(n010, n110, f.x), f.y), lerp(lerp(n001, n101, f.x), lerp(n011, n111, f.x), f.y), f.z);
}
float patchiness(float2 xz, float seed) {
  float n = 0.65 * sb_vnoise(float3(xz.x / 0.4, xz.y / 0.4, frame.time / 0.4 + seed * 17.0)) + 0.35 * sb_vnoise(float3(xz.x / 0.17, xz.y / 0.17, frame.time / 0.25 + 5.3));
  return smoothstep(0.36, 0.54, n);
}
float3 domeCluster(float x, float tl, float seed) {
  float slot = floor(tl / 0.035);
  float j = sb_hash11(slot * 1.37 + seed * 53.1);
  float cw = lerp(0.06, 0.15, sb_hash11(slot * 7.77 + seed * 3.3));
  float cx = floor(x / cw + j);
  return sb_hash33(float3(cx * 1.13 + 0.5, slot * 0.71 + 3.1, seed * 97.0 + 1.7));
}
float4 boreFront(float4 o, float x, float z0, float rnd, out float zLand) {
  float4 a = swState(o,float2(x, z0));
  float4 b = swState(o,float2(x, z0 + 0.1));
  float W = 0.0;
  float4 pick = float4(-99.0, 0.0, 0.0, 0.0);
  zLand = -99.0;
  for (int it = 2; it < 48; it++) {
    float z = z0 + float(it) * 0.1;
    float4 c = swState(o,float2(x, z));
    float drop = a.w - c.w;
    float s = smoothstep(0.035, 0.13, drop) * smoothstep(0.05, 0.18, a.x) * clamp((a.z + 0.3) / 0.8, 0.0, 1.0);
    if (s > 0.02) {
      s *= smoothstep(0.2, 0.9, swFoam(o,float2(x, z - 0.2)));
      W += s;
      if (sb_hash11(rnd * 91.7 + float(it) * 13.13) * W < s) pick = float4(z - 0.1, 0.0, a.z, a.x);
      if (s > 0.2) zLand = z - 0.1;
    }
    a = b; b = c;
  }
  pick.y = W;
  return pick;
}
float surgeZ(Brk b, float tau, out float spd) {
  float P = plungeFactor(b.style);
  float V = 4.2 * sqrt(b.H / 0.45) * lerp(0.5, 1.0, P);
  float D = 2.8 * lerp(0.9, 1.0, P) * lerp(0.78, 1.02, sb_hash11(b.seed * 40.7));
  float q = max(V * tau / D, 0.0);
  float q4 = q * q * q * q;
  float k = pow(1.0 + q4 * q4, -0.125);
  spd = V * pow(1.0 + q4 * q4, -1.125);
  return b.zI + D * q * k;
}
float surgeW(Brk b, float tau) {
  float P = plungeFactor(b.style);
  float t1 = 1.2 + 0.4 * (1.0 - P);
  return smoothstep(0.1, 0.25, tau) * (1.0 - smoothstep(t1, t1 + 0.17, tau)) * smoothstep(0.4, 0.6, b.H / 0.45);
}
#define DEAD return;
void launch(uint id,int kind,float4 wave,float4 o,float uDtS,float lod) {
    float uStepSeed=float(frame.frameIndex%9973u)*.6180339+.123;
    float3 h1=sb_hash33(float3(float(id)*.713,uStepSeed,1.7));
    float3 h2=sb_hash33(float3(float(id)*1.931,uStepSeed*1.37,5.3));
    float3 h3=sb_hash33(float3(float(id)*.377,uStepSeed*.71,9.1));
    float x=wave.z;
    Brk b=brkAt(wave);
    bool hasEvt=wave.w>0.;
    float tau = hasEvt ? frame.time - b.ti : 9.0;
    float hs = hasEvt ? b.H / 0.45 : 1.0;
    float Pl = hasEvt ? plungeFactor(b.style) : 1.0;
    float bseed = hasEvt ? b.seed : 0.5;
    float en0 = clamp(hs * sqrt(max(b.str, 0.0)), 0.6, 1.4);
    float en = en0 * lerp(0.55, 1.0, Pl);
    float enR = en0 * lerp(0.8, 1.0, Pl);
    float A = domeField(x, bseed);
    float Wtop = min(lerp(2.8, 3.95, A) * en, 4.15);
    float g1 = gauss(h2.xy), g2 = gauss(h2.yz), g3 = gauss(h3.xy), g4 = gauss(h3.yz), g5 = gauss(float2(h1.y, h3.z));
    float zI = hasEvt ? b.zI : -1.9;
    float zFr = zI + 0.5, spd = 0.0, zLand = -99.0;
    float4 bf = float4(-99.0, 0.0, 0.0, 0.0);
    float zk = zI, wk = 0.0;
    if (kind == K_BORE || kind == K_BOIL) {
      float scan=hasEvt?zI-.54+clamp(tau-.58,0.,1.9)*1.24:-1.8;
      bf=boreFront(o,x,scan,h3.z,zLand);
      zFr=zLand>-50.?zLand:zI+.31;
    }
    float2 Ap = (float2)(0.0); float cs = 0.0;
    if (kind == K_SPILL || kind == K_FSHEET || kind == K_FDROP) {
      float tn0 = brkTn(b, frame.time), tn1 = brkTn(b, frame.time + 0.02);
      Ap = brkApex(b, sectionStage(b,tn0), tn0);
      cs = (brkApex(b, sectionStage(b,tn1), tn1).x - Ap.x) / 0.02;
    }
    float3 pos, vel;
    float rad, dens, tF = 99.0, fph = 1.0;
    if (kind == K_SPILL) {
      float slot = floor(frame.time / 0.07);
      float cwid = lerp(0.2, 0.4, sb_hash11(slot * 3.7 + bseed * 7.1));
      float xo = sb_hash11(slot * 1.3 + bseed) * cwid;
      float cell = floor((x + xo) / cwid);
      float uc = ((x + xo) / cwid - cell) * 2.0 - 1.0;
      float3 hc = sb_hash33(float3(cell, slot, bseed * 53.0 + 9.0));
      float s = h1.y * h1.y;
      float dn = 0.3 * max(Ap.y, 0.1) * s;
      pos = float3(x + g1 * 0.03, Ap.y - dn + 0.01, Ap.x + 0.02 + 1.3 * dn + 0.03 * g2);
      tF = max(pos.y - waterLevel(o,pos.xz), 0.0);
      float prof = sqrt(max(1.0 - uc * uc, 0.0));
      vel = float3(g3 * 0.1, 0.0, cs * lerp(0.82, 1.0, h2.z) + g5 * 0.05);
      rad = lerp(0.035, 0.07, h1.z) * sqrt(hs);
      dens = 7.0 * lerp(0.45, 1.0, smoothstep(0.2, 0.45, hc.z)) * lerp(0.6, 1.0, prof) * lerp(1.0, 0.45, s);
      fph = lerp(0.1, 1.0, smoothstep(0.2, 0.45, hc.z));
    } else if (kind == K_ROLL) {
      float slot = floor(tau / 0.04);
      float cw = lerp(0.2, 0.4, sb_hash11(slot * 5.1 + bseed * 3.3));
      float3 hc = sb_hash33(float3(floor(x / cw + sb_hash11(slot * 3.1 + bseed)), slot, bseed * 71.0 + 4.0));
      float late = smoothstep(0.08, 0.3, tau);
      float grow = lerp(0.4, 1.0, smoothstep(-0.03, 0.12, tau));
      float w0 = lerp(0.4, 2.0, hc.x * hc.x) * enR * lerp(1.0, 0.55, late) * grow;
      pos = float3(x + g1 * 0.04, 0.0, zI + 0.02 + g2 * 0.08 + late * 0.35 * tau);
      float2 fl = sweVel(o,pos.xz);
      pos.y = max(waterLevel(o,pos.xz), 0.0) + 0.02 + 0.06 * h1.y;
      vel = float3((hc.z - 0.5) * 0.35 + g3 * 0.1, w0 + g4 * 0.15, lerp(b.c * (0.25 + 0.35 * hc.y), fl.y * (0.6 + 0.4 * hc.y), late) + g5 * 0.15);
      if (h2.z < 0.33) vel = float3(vel.x, -lerp(0.2, 0.9, h3.x), b.c * lerp(0.4, 0.8, h1.y));
      rad = lerp(0.035, 0.075, h1.z) * sqrt(hs);
      dens = 16.0 * lerp(0.4, 1.0, smoothstep(0.3, 0.5, hc.z)) * lerp(0.5, 1.0, grow);
      fph = lerp(0.15, 1.0, smoothstep(0.3, 0.5, hc.z));
      tF = 0.18 + 0.15 * h3.x;
      fph *= lerp(1.0, patchiness(pos.xz, bseed), smoothstep(0.1, 0.3, tau));
    } else if (kind == K_DOME || kind == K_DROP || kind == K_LIG) {
      float tl = frame.time - domeLaunch(wave, x, b.ti);
      float3 hc = domeCluster(x, tl, bseed);
      float dAdx = (domeField(x + 0.1, bseed) - domeField(x - 0.1, bseed)) / 0.2;
      float q;
      if (kind == K_DOME) q = lerp(1.0, 0.5, smoothstep(0.0, 0.2, tl)) * lerp(0.5, 1.0, sqrt(h3.z)) * (1.0 + 0.06 * (2.0 * hc.x - 1.0));
      else q = kind == K_LIG ? lerp(0.6, 0.95, sqrt(h3.z)) : lerp(0.55, 1.03, sqrt(h3.z));
      q = min(q, lerp(1.02, 0.42, smoothstep(0.04, 0.22, tl)));
      bool jet = kind == K_DOME && sb_hash11(hc.x * 97.1 + hc.y * 13.3) < 0.25;
      if (jet) q = min(q * 1.06, 1.08);
      bool haze = kind == K_DOME && h2.z < 0.045;
      float w0 = Wtop * q * (1.0 - 0.2 * clamp(tl / 0.15, 0.0, 1.0));
      float vx = -clamp(dAdx, -1.2, 1.2) * 0.35 * q + (hc.z - 0.5) * (kind == K_DOME ? 0.12 : 0.5);
      float vz = 0.45 + 1.0 * hc.y;
      float sv = kind == K_DOME ? (haze ? 0.3 : 0.08) : 0.28;
      float3 Vc = float3(vx, w0, vz);
      pos = float3(x + g1 * 0.02, 0.0, zI + 0.08 + g2 * 0.06);
      pos.y = max(waterLevel(o,pos.xz), 0.0) + 0.04 + 0.06 * h1.y;
      vel = Vc * (1.0 + clamp(g4, -2.0, 1.6) * (kind == K_DOME ? 0.03 : 0.07)) + float3(g3, g5 * 0.5, g1 * 0.7) * sv;
      if (kind == K_DOME) {
        rad = lerp(0.022, 0.05, h1.z * h1.z) * sqrt(hs) * (1.0 + 0.5 * smoothstep(0.6, 1.0, q)) * (jet ? 0.7 : 1.0);
        dens = 7.2 * lerp(0.25, 1.0, smoothstep(0.12, 0.3, hc.z * hc.y + 0.1 * hc.x));
        dens *= lerp(0.35, 1.0, smoothstep(0.35, 0.8, q));
        if (haze) { rad *= 1.4; dens = 1.2; fph = 0.35; }
        float torn=smoothstep(.18,.78,q);
        rad*=lerp(.82,.69,torn);
        dens*=lerp(1.14,1.02,torn);
        vel.x+=.34*g1*torn;
        vel.y*=lerp(.83,1.13,hc.x);
        vel.z+=(.35*g5+.37*hc.z)*torn;
        if (jet) fph = 0.2;
        tF = w0 > 3.1 ? 0.68 * w0 / G_ACC + 0.12 * h3.x : 0.5 + 0.3 * h3.x;
        tF*=.94;
      } else if (kind == K_DROP) {
        rad = lerp(0.0015, 0.0055, pow(h1.z, 2.5));
        dens = 1.0;
        tF = 0.8 * w0 / G_ACC + 0.05 + 0.2 * h3.x;
      } else {
        rad = lerp(0.003, 0.007, h1.z * h1.z);
        dens = lerp(0.04, 0.12, h3.x * h3.x);
        tF = w0 > 2.9 ? lerp(0.55, 0.9, h3.x) * w0 / G_ACC : 99.0;
      }
    } else if (kind == K_VEIL) {
      float sig = pow(h1.y, 1.5) * 0.95;
      sig*=.39*(1.-smoothstep(.0,.16,tau));
      float3 c = brkJet(b, sig, min(frame.time, b.ti));
      pos = float3(x + g1 * 0.04, max(c.y, 0.02) + g2 * 0.03, c.x + g3 * 0.05);
      vel = float3(g4 * 0.2, lerp(-1.2, 1.6, h1.z), b.c * 0.35 + g5 * 0.25);
      rad = lerp(0.04, 0.08, h3.x);
      dens = 0.5;
      tF = 0.1;
      float fog=smoothstep(-.39,.36,sb_gnoise(float2(x*4.6+31.*b.seed,tau*3.3)));
      rad*=.31+.19*fog;
      dens*=.47+.35*fog;
      vel.y-=.85*sig;
      vel.x+=.34*g2;
      vel.z+=.19*g4;
      tF=.043;
    } else if (kind == K_SPRAY) {
      pos = float3(x + g1 * 0.03, 0.0, zI + 0.05 + g2 * 0.1);
      float w = Wtop * lerp(0.2, 0.75, pow(h1.z, 0.6));
      if (tau > 0.2) {
        pos.z = zI - 0.1 + 0.8 * h1.y * h1.y;
        w = lerp(0.8, 2.2, pow(h1.z, 1.5));
      }
      pos.y = max(waterLevel(o,pos.xz), 0.0) + 0.03 + 0.15 * h1.y;
      vel = float3(g3 * 0.55, w, 0.3 + 1.8 * h3.x);
      rad = lerp(0.0015, 0.006, h3.y * h3.y * h3.y);
      dens = 1.0;
      tF = 0.0;
    } else if (kind == K_FSHEET || kind == K_FDROP) {
      pos = float3(x + g1 * 0.02, Ap.y + 0.005, Ap.x + 0.02 + g2 * 0.02);
      float3 hc = sb_hash33(float3(floor(x / 0.2 + sb_hash11(floor(frame.time / 0.06))), floor(frame.time / 0.06), bseed * 37.0 + 2.0));
      float up = clamp(1.75 * exp(0.3 * gauss(hc.xy)), 0.9, 3.0);
      float fan = (hc.z - 0.5) * 0.93;
      vel = float3(fan * up + g3 * 0.12, up * (1.0 + 0.1 * clamp(g4, -2.0, 1.5)), cs * 0.65 + g5 * 0.12);
      if (kind == K_FSHEET) { rad = lerp(0.02, 0.045, h3.x); dens = 2.8 * lerp(0.45, 1.0, hc.y); tF = 0.08; }
      else { rad = lerp(0.0015, 0.0055, pow(h3.x, 2.5)); dens = 1.0; tF = 0.0; }
      float drop=kind==K_FDROP?1.:0.;
      vel.y*=lerp(.78,1.16,drop)*(.79+.32*hc.z);
      vel.x+=.20*g2;
      vel.z+=.22*up+.24*g1;
      rad*=lerp(.55,1.09,drop);
      dens*=lerp(.69,1.,drop);
    } else if (kind == K_LIPDROP) {
      float sig = h1.y * h1.y * 0.3;
      float3 c = brkJet(b, sig, frame.time);
      float3 c2 = brkJet(b, sig, frame.time - 0.01);
      float2 v = (c.xy - c2.xy) / 0.01;
      pos = float3(x + g1 * 0.02, c.y, c.x);
      vel = float3(g3 * 0.25, v.y + g2 * 0.35, v.x + h3.z * 0.5);
      float detach=smoothstep(.16,.88,h3.y);
      float atom=h3.x*h3.x;
      float fan=sb_gnoise(float2(x*5.74+b.seed*13.,tau*3.7));
      float lift=(.72+1.24*h2.y+.62*fan)*lerp(1.,.43,atom);
      vel+=float3(g1*.32+.36*fan,lift,.25+g5*.23+.21*fan)*detach;
      rad=lerp(.00062,.0052,atom);
      vel.xz+=float2(.1391731,.9902681)*(.88*detach*(1.-atom));
      dens = 1.0; tF = 0.0;
    } else if (kind == K_JETB || kind == K_JETD || kind == K_JETL) {
      float xc = jetCentre(x, bseed);
      float m = jetMask(x, bseed);
      float w0 = 4.15 * en * lerp(0.5, 1.0, m) * lerp(0.55, 1.0, h1.z);
      pos = float3(x + g1 * 0.02, 0.0, zI + 0.3 + g2 * 0.05);
      pos.y = max(waterLevel(o,pos.xz), 0.0) + 0.03 + 0.05 * h1.y;
      vel = float3((x - xc) * 1.6 + g3 * 0.2, w0 + g4 * 0.2, 0.25 + g5 * 0.2);
      if (kind == K_JETB) { rad = lerp(0.02, 0.04, h3.x); dens = 4.0; tF = 0.8 * w0 / G_ACC; }
      else if (kind == K_JETD) { rad = lerp(0.001, 0.0035, pow(h3.x, 2.0)); dens = 1.0; tF = 0.7 * w0 / G_ACC + 0.1 * h3.y; }
      else { rad = lerp(0.0018, 0.0035, h3.x); dens = lerp(0.12, 0.35, h3.y); tF = 0.6 * w0 / G_ACC + 0.1 * h3.z; }
    } else if (kind == K_BORE) {
      float zf = bf.x, uB = bf.z, hB = bf.w;
      float accept = min(bf.y / 2.5, 1.0);
      float vFront = 0.3 * uB;
      vFront=.79*uB;
      accept=smoothstep(.08,1.42,bf.y)*smoothstep(.014,.083,hB);
      if (zf < -50.0 || h2.z > accept) DEAD
      float slot = floor(frame.time / 0.06);
      float3 hc = sb_hash33(float3(floor(x / 0.3 + sb_hash11(slot * 2.3 + 7.1)), slot, 5.0 + bseed * 19.0));
      pos = float3(x + g1 * 0.03, 0.0, zf - 0.08 - 0.35 * h2.y);
      pos.y = waterLevel(o,pos.xz) + 0.005;
      float2 fl = sweVel(o,pos.xz);
      float hh = clamp(hB / 0.15, 0.6, 1.4);
      float vz = vFront * lerp(0.5, 1.2, h1.z);
      vel = float3(fl.x * 0.5 + g3 * 0.15, lerp(0.35, 1.1, hc.x * hc.x) * hh + g4 * 0.1, vz + g5 * 0.1);
      rad = lerp(0.03, 0.055, h3.x) * sqrt(clamp(hasEvt ? hs : hh, 0.6, 1.3));
      dens = 24.0 * lerp(0.6, 1.0, smoothstep(0.3, 0.5, hc.z));
      fph = patchiness(pos.xz, bseed + 0.3);
      tF = 0.25 + 0.2 * h3.y;
    } else {
      float zB = zI - 0.2 + 1.3 * max(tau - 0.3, 0.0);
      float zF=zFr;
      zB=min(zB,zF-.23-.29*enR);
      float zz = lerp(zB, zF, pow(h1.y, 0.7));
      float4 sv = swState(o,float2(x, zz));
      if (h2.z > smoothstep(0.02, 0.16, sv.x)) DEAD
      pos = float3(x + g1 * 0.03, 0.0, zz + g2 * 0.05);
      pos.y = waterLevel(o,pos.xz) + 0.01;
      float slot = floor(tau / 0.07);
      float cwid = lerp(0.3, 0.7, sb_hash11(slot * 3.3 + bseed * 9.1));
      float xo = sb_hash11(slot * 5.7 + bseed) * cwid;
      float cell = floor((x + xo) / cwid);
      float uc = ((x + xo) / cwid - cell) * 2.0 - 1.0;
      float3 hc = sb_hash33(float3(cell, slot, floor(zz / 0.35) + bseed * 31.0));
      float prof = sqrt(max(1.0 - uc * uc, 0.0));
      float w0 = lerp(0.45, 1.3, hc.x) * enR * lerp(0.45, 1.0, prof) * lerp(2.3, 1.0, Pl) * lerp(0.8, 1.2, smoothstep(0.05, 0.3, sv.x));
      if (tau > 0.6) w0 = min(w0, 1.2);
      float cyc2 = exp(-0.5 * pow((tau - JET_DELAY) / 0.12, 2.0)) * jetMask(x, bseed) * hasJetG(bseed) * (1.0 - smoothstep(0.3, 0.8, zz - zI));
      w0 += 1.2 * cyc2;
      float2 fl = sweVel(o,pos.xz);
      vel = float3(uc * 0.25 + g3 * 0.12, w0 * (1.0 + 0.08 * clamp(g4, -2.0, 2.0)), fl.y * 0.85 + g5 * 0.2);
      rad = lerp(0.035, 0.065, h3.x) * sqrt(hs);
      dens = 22.0 * lerp(0.5, 1.0, smoothstep(0.25, 0.45, hc.y)) * lerp(1.0, 0.7, smoothstep(0.5, 1.0, tau));
      tF = 0.25 + 0.2 * h3.y;
      fph = min(patchiness(pos.xz, bseed) * 1.25, 1.0);
    }
    if(kind==K_FSHEET||kind==K_FDROP||kind==K_LIPDROP||kind==K_VEIL){
      // The mesh shrinks with front exposure, even when H stays constant.
      // Keep births attached to the local crest instead of the unit profile.
      pos.y=pos.y*b.str+swState(o,pos.xz).w;
      if(kind==K_LIPDROP){
        vel.x+=.28*g2;
        vel.z+=.22*g1;
        vel.y+=.31+.26*g4;
      }
    }
    if(kind==K_JETB){rad*=.61;dens*=.83;}
    if(kind==K_SPILL){
      float cover=smoothstep(-.57,-.14,tau)*(.48+.52*h2.x);
      rad*=.46+.23*cover;
      dens*=.51+.53*cover;
      pos.z+=.05*g3*enR;
      pos.y=waterLevel(o,pos.xz)+rad*(.04+.92*cover);
      tF=0.;
      vel.x+=.29*g1;
    }
    bool rebound=kind==K_DOME||kind==K_DROP||kind==K_LIG||kind==K_SPRAY;
    bool tumble=kind==K_ROLL||kind==K_BOIL||kind==K_BORE;
    if(rebound||tumble){
      float age=hasEvt?clamp(tau,0.,1.):0.;
      float2 uv=float2(x+bseed*31.,age-.23*bseed);
      float jet=sb_gnoise(uv*float2(1.52,2.73));
      float tuft=sb_gnoise(uv*float2(5.52,5.12)+.7*jet);
      float lift=smoothstep(-.36,.47,jet+.42*tuft);
      float spread=(.21*jet+.099*tuft+.07*g4)*enR;
      if(kind==K_ROLL||rebound){
        pos.z+=spread+brkLanding(b,age)+.58*age/(1.+age);
      }else{
        pos.z+=clamp(spread,-.13,.09);
      }
      pos.x+=.059*g2+.05*tuft;
      float surfaceY=waterLevel(o,pos.xz);
      pos.y=surfaceY+.005+(.012+.046*lift)*h1.y;
      if(kind==K_BORE||kind==K_BOIL){
        float4 local=swState(o,pos.xz);
        float depth=smoothstep(.008,.065,local.x);
        if(depth<.03) DEAD
        vel.xz=lerp(vel.xz,local.yz,.59);
        dens*=depth*lerp(.41,1.,smoothstep(.11,.94,local.z));
      }
      vel.x+=.58*tuft+.24*g5;
      vel.z+=.48*jet+.24*g3;
      if(tumble){
        vel.y*=.55+.77*lift;
        rad*=.31+.24*lift;
        dens*=.28+.42*lift;
        tF*=.58+.29*h2.y;
        fph*=.44+.56*lift;
      }else{
        float kick=min(brkImpactSpeed(b)*.23,1.28);
        vel.y*=lerp(.67,1.14,lift)*lerp(.94,kick,.63);
        if(kind==K_DOME||kind==K_LIG||kind==K_DROP){
          float launch=1.-smoothstep(.05,.26,age);
          float up=kick*(1.58+1.83*lift+.31*tuft);
          vel.y=lerp(vel.y,up*(.78+.35*h1.y),.71*launch);
        }
        vel.z+=.63*lift+.22*g2;
        if(h1.y<.12)vel.z*=-.51;
        if(kind==K_DOME){
          dens*=.73+.61*lift;
          vel.x+=.33*g1;
          vel.z+=.27*g4;
        }
        if(kind==K_DROP){
          tF=lerp(.012+.087*h2.y,tF,smoothstep(.52,.93,h3.y));
          rad*=.84+.26*h3.y;
          vel.x+=.22*g2;
          vel.y*=.84+.33*h2.z;
          float fine=1.-smoothstep(.0012,.0057,rad);
          vel.y+=fine*(.15+.48*lift)*h2.x;
          vel.z+=fine*(.26*g1+.28*lift);
          rad*=1.-.23*fine;
        }
        if(kind==K_LIG){
          dens*=.19+.34*h2.y;
          rad*=.83;
        }
      }
    }
    // Rates already scale with swell energy. Scale the footprint of the
    // airborne spray too, since subpixel coverage falls with radius squared.
    // Dome radii already follow sqrt(H), and settled foam stays unchanged.
    bool feather=kind==K_FSHEET || kind==K_FDROP || kind==K_LIPDROP || kind==K_VEIL;
    if(hasEvt && (feather || rebound || kind==K_JETD)) {
        float size=clamp(sqrt(hs*b.str),.55,1.55);
        if(kind!=K_DOME) rad*=lerp(.72,1.85,(size-.55));
        float lift=feather ? clamp(1.18*size,.75,1.48) : .96+.16*size;
        vel.y+=max(vel.y,0.)*(lift-1.);
    }
    // Explore compensates for lower emission density in the distance.
    if (lod < .999) {
        float sc=rsqrt(lod);
        if (isBlob(kind)) { rad*=sc; dens/=sc; }
        else if (!isLig(kind)) rad*=min(sc,2.5);
    }
    float sub = h3.z * uDtS;
    pos += vel * sub;
    Particle pt; pt.origin=o;
    pt.P = float4(pos, sub);
    pt.V = float4(vel, float(kind + (kind == K_SPILL ? 16 : 0)));
    pt.A = float4(rad, dens, tF, floor(frac(h2.x * 7.31 + h3.y) * 4095.0) + clamp(fph, 0.0, 0.999));
    particles[id]=pt;
}
// One workgroup per edge front: NKIND emitters x EMIT_LANES lanes. The lanes
// of one emitter share its reserved interval and split the births, so a large
// request no longer runs serially on a single thread. Each birth j keeps the
// same ring slot and seed as before.
#define EMIT_LANES 16
groupshared uint gsFirst[NKIND];
[shader("compute")]
[numthreads(NKIND*EMIT_LANES,1,1)]
void main(uint3 group:SV_GroupID, uint3 thread:SV_GroupThreadID) {
    uint edge=group.x;
    int k=int(thread.x/EMIT_LANES);
    uint lane=thread.x%EMIT_LANES;
    uint slot=edge*NKIND+uint(k);
    uint offset=6+2*slot;
    uint request=counters[offset+1];
    uint count=request>>1;
    bool tracked=(request&1)!=0;
    uint cls=k<K_SPRAY?0:k<K_LIG?1:2;
    uint cap=cls==0?NB:cls==1?ND:NL, base=cls==0?0:cls==1?NB:NB+ND;
    // Explore shares one fifth of each class across the entire beach per
    // step. Scale both ends of the reserved interval so rounding preserves
    // the budget and dispatch order cannot starve the last beach segments.
    uint total=counters[cls+3], budget=cap/5;
    if(count>0 && total>budget) {
        uint start=counters[offset];
        float scale=float(budget)/float(total);
        count=uint(round(float(start+count)*scale))-uint(round(float(start)*scale));
    }
    // No early return before the barrier: every lane must reach it.
    if(lane==0 && count>0) {
        uint reserved;
        InterlockedAdd(counters[cls],count,reserved);
        gsFirst[k]=reserved;
    }
    GroupMemoryBarrierWithGroupSync();
    if(count==0) return;
    uint first=gsFirst[k];
    uint2 pair=segments[edge/2];
    BreakSlice a=slices[pair.x], b=slices[pair.y];
    alignFronts(a,b);
    float4 u=edge%2==0?a.wave:a.tail, v=edge%2==0?b.wave:b.tail;
    float2 normal=normalize(a.axis.zw+b.axis.zw);
    float2 delta=.5*(a.axis.xy+b.axis.xy)-frame.cameraPos.xz;
    float lod=emissionLod(delta,normal);
    float dt=clamp(frame.dt,0.,.1);
    float seed=float(frame.frameIndex%9973u)*.6180339+.123;
    [loop] for(uint j=lane;j<count;j+=EMIT_LANES) {
        float f=(float(j)+sb_hash12(float2(float(j+first),seed)))/float(count);
        float4 axis=lerp(a.axis,b.axis,f), wave=lerp(u,v,f);
        if(!tracked) wave.w=0.;
        axis.zw=normalize(axis.zw);
        axis.xy-=shoreTangent(axis.zw)*wave.z;
        launch(base+(first+j)%cap,k,wave,axis,dt,lod);
    }
}
