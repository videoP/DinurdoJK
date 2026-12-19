// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_grid.slang"
[[vk::binding(4,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> nextFlow;
[[vk::binding(5,1)]] Texture2D<float4> wetIn;
[[vk::binding(6,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> wetOut;
static const float THETA=1.3, EPS4=1.e-8, VMAX=7.5;
static const float uManning=.028, uFricH=.005, uInfil=.08, uInfLow=.25, uThinN=1.;
static const float2 uInfZ=float2(.105,.26);
static const float4 uRetain=float4(.0015,.17,.28,3.);

float3 St(int2 p) {
    int2 old=ghost(p)+int2(control.scroll.xy);
    if(control.scroll.w>.5 || any(old<0) || any(old>=int(control.grid.w)))
        return float3(max(bed(p),0.),0.,0.);
    return flow.Load(int3(old,0)).xyz;
}
float3 Bd(int2 p) {
    float b=bed(p);
    return float3(b,.5*(b+bed(p+int2(1,0))),.5*(b+bed(p+int2(0,1))));
}
// SwashSim.FLUX. Reconstruct in free surface coordinates.
float mm3(float a, float b, float c) {
  if (a > 0.0 && b > 0.0 && c > 0.0) return min(a, min(b, c));
  if (a < 0.0 && b < 0.0 && c < 0.0) return max(a, max(b, c));
  return 0.0;
}
float3 mmv(float3 l, float3 c, float3 r) {
  float3 a = THETA * (c - l), b = 0.5 * (r - l), d = THETA * (r - c);
  return float3(mm3(a.x, b.x, d.x), mm3(a.y, b.y, d.y), mm3(a.z, b.z, d.z));
}
void recon(float3 Ul, float3 Uc, float3 Ur, float Bm, float Bp, out float3 Um, out float3 Up) {
  float3 s = mmv(Ul, Uc, Ur);
  Up = Uc + 0.5 * s; Um = Uc - 0.5 * s;
  if (Up.x < Bp || Um.x < Bm) {
    Up=Uc;Um=Uc;
  }
}
struct Face { float w, h, u, v; };
Face mkFace(float3 U, float B) {
  Face f; f.h = max(U.x - B, 0.0); f.w = B + f.h;
  float h4 = f.h * f.h * f.h * f.h;
  float den = sqrt(h4 + max(h4, EPS4));
  f.u = clamp(1.41421356 * f.h * U.y / den, -VMAX, VMAX);
  f.v = clamp(1.41421356 * f.h * U.z / den, -VMAX, VMAX);
  return f;
}
float3 kpFlux(Face L, Face R, int dir) {
  float unL = dir == 0 ? L.u : L.v, unR = dir == 0 ? R.u : R.v;
  float cL = sqrt(G_ACC * L.h), cR = sqrt(G_ACC * R.h);
  float ap = max(max(unL + cL, unR + cR), 0.0);
  float am = min(min(unL - cL, unR - cR), 0.0);
  float d = ap - am;
  if (d < 1.0e-7) return (float3)(0.0);
  float pL = 0.5 * G_ACC * L.h * L.h, pR = 0.5 * G_ACC * R.h * R.h;
  float3 FL, FR;
  if (dir == 0) {
    FL = float3(L.h * L.u, L.h * L.u * L.u + pL, L.h * L.u * L.v);
    FR = float3(R.h * R.u, R.h * R.u * R.u + pR, R.h * R.u * R.v);
  } else {
    FL = float3(L.h * L.v, L.h * L.u * L.v, L.h * L.v * L.v + pL);
    FR = float3(R.h * R.v, R.h * R.u * R.v, R.h * R.v * R.v + pR);
  }
  float3 UL = float3(L.w, L.h * L.u, L.h * L.v), UR = float3(R.w, R.h * R.u, R.h * R.v);
  return (ap * FL - am * FR) / d + (ap * am / d) * (UR - UL);
}

[shader("compute")]
[numthreads(8,8,1)]
void main(uint3 id:SV_DispatchThreadID) {
  int2 p=int2(id.xy);
  float4 cell=cellAt(p);
  float B=bed(p);
  if(cell.y<0. || cell.x<-1.55 || cell.x>2.) {
    wetOut.Store(p,0.);
    nextFlow.Store(p,float4(max(B,0.),0.,0.,0.));
    return;
  }
  float uDt=control.drive.w, uDtS=uDt;
  float4 uDom=control.grid.xyzz;
  int2 ex = int2(1, 0), ez = int2(0, 1);
  float3 C = St(p), E = St(p + ex), W = St(p - ex), N = St(p + ez), S = St(p - ez);
  float3 EE = St(p + 2 * ex), WW = St(p - 2 * ex), NN = St(p + 2 * ez), SS = St(p - 2 * ez);
  float3 bC = Bd(p), bE = Bd(p + ex), bW = Bd(p - ex), bN = Bd(p + ez), bS = Bd(p - ez);
  float3 bWW = Bd(p - 2 * ex), bSS = Bd(p - 2 * ez);
  float BeC=bC.y,BwC=bW.y,BnC=bC.z,BsC=bS.z;
  float3 UwC, UeC, UsC, UnC, UwE, UeE, UwW, UeW, UsN, UnN, UsS, UnS;
  recon(W, C, E, BwC, BeC, UwC, UeC);
  recon(C, E, EE, BeC, bE.y, UwE, UeE);
  recon(WW, W, C, bWW.y, BwC, UwW, UeW);
  recon(S, C, N, BsC, BnC, UsC, UnC);
  recon(C, N, NN, BnC, bN.z, UsN, UnN);
  recon(SS, S, C, bSS.z, BsC, UsS, UnS);
  float3 HE = kpFlux(mkFace(UeC, BeC), mkFace(UwE, BeC), 0);
  float3 HW = kpFlux(mkFace(UeW, BwC), mkFace(UwC, BwC), 0);
  float3 GN = kpFlux(mkFace(UnC, BnC), mkFace(UsN, BnC), 1);
  float3 GS = kpFlux(mkFace(UnS, BsC), mkFace(UsC, BsC), 1);
  float4 h0=max((float4)C.x-float4(BeC,BwC,BnC,BsC),(float4)(0.0));
  float Sx=.5*G_ACC*(h0.x*h0.x-h0.y*h0.y)/uDom.z;
  float Sz=.5*G_ACC*(h0.z*h0.z-h0.w*h0.w)/uDom.w;
  float3 U = C - uDt / uDom.z * (HE - HW) - uDt / uDom.w * (GN - GS) + uDt * float3(0.0, Sx, Sz);
  float h = U.x - bC.x;
  if (h < 1.0e-5) { U = float3(bC.x, 0.0, 0.0); }
  else {
    float sp = length(U.yz) / h;
    if (sp > VMAX) U.yz *= VMAX / sp;
  }
  // SOURCES. Rotate local jet and roller momentum onto the BSP normal.
  float2 world=control.grid.xy+(float2(p)+.5)*control.grid.z;
  ShoreSample q=sampleBeach(cell,world);
  float2 xz=q.xz;
  float t=control.drive.z;
  float3 inj=brkInjection(q.a,xz,t)+brkInjection(q.b,xz,t);
  U.x+=inj.x*uDtS;
  U.yz+=(inj.z*shoreTangent(q.n)+inj.y*q.n)*uDtS;
  h = U.x - B;
  if (h > 1.0e-4) {
    float2 vel = U.yz / h;
    float sp = length(vel);
    float n = uManning * lerp(uThinN, 1.0, smoothstep(0.003, 0.012, h));
    float cf = G_ACC * n * n * sp / pow(max(h, uFricH), 1.3333);
    U.yz /= 1.0 + uDtS * cf;
    float dry = max(smoothstep(uInfZ.x, uInfZ.y, B), uInfLow * smoothstep(0.006, 0.0, h) * step(0.0, B));
    float hRet = uRetain.x * (1.0 - smoothstep(uRetain.y, uRetain.z, B)) * step(0.0, B);
    float dh = min(max(h - hRet, 0.0), uInfil * uDtS * dry * (0.4 + 0.6 * smoothstep(0.05, 0.0, h)))
             + min(h, hRet) * uDtS / uRetain.w;
    U.x -= dh;
    h -= dh;
    if (h < 1.0e-4) U.yz = (float2)(0.0);
  } else {
    U = float3(max(U.x, B), 0.0, 0.0);
  }
  float relax=.1*(1.-smoothstep(-6.,-5.1,xz.y));
  if(B<0.) U.x=lerp(U.x,0.,relax);
  U.yz*=1.-relax;
  nextFlow.Store(p,float4(U,0.));

  // SwashSim.WET and WET_INIT. Remap film, dampness and last runup
  // with the same cell offset as the conserved state.
  int2 old=p+int2(control.scroll.xy);
  // RGBA16F cannot resolve exp(-dt/55) near 1 at the solver's 8 ms
  // steps. Store dampness^8 so it keeps drying between run-ups.
  float damp=pow(1.-smoothstep(.35,.75,B),8.);
  float3 wet=float3(0.,damp,B);
  if(control.scroll.w<.5 && all(old>=0) && all(old<int(control.grid.w)))
      wet=wetIn.Load(int3(old,0)).xyz;
  h=max(U.x-B,0.);
  float cover=smoothstep(.0008,.004,h);
  wet.x=max(cover,wet.x*exp(-uDtS/2.6));
  wet.y=max(damp,max(pow(cover,8.),wet.y*exp(-8.*uDtS/55.)));
  wet.z=lerp(B,wet.z,exp(-uDtS/20.));
  if(h>.001) wet.z=max(wet.z,U.x);
  wetOut.Store(p,float4(wet,1.));
}
