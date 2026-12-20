// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_grid.slang"
[[vk::binding(4,1)]] Texture2D<float4> uFoamPrev;
[[vk::binding(5,1)]] Texture2D<float4> uUVPrev;
[[vk::binding(6,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> foamOut;
[[vk::binding(7,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> laceOut;
[[vk::binding(8,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> field;
[[vk::binding(9,1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> viewOut;
static const float4 uFoamK=float4(.3,.29,1.65,2.), uFoamS=float4(1.,31.,.3,1.2);
static const float4 uFoamM=float4(1.25,0.,2.5,.18), uFoamK2=float4(4.,.1,3.,11.);
static const float4 uFoamS2=float4(0.,0.,.15,1.45);
static const float uFoamRMax=2.5, uFoamCap=20., uFoamPatch=.35;
float3 st(int2 q) { return flow.Load(int3(ghost(q),0)).xyz; }
float bd(int2 q) { return bed(q); }
float2 velAt(int2 q) {
  float3 U = st(q); float h = max(U.x - bd(q), 0.0);
  float h4 = h * h * h * h;
  return 1.41421356 * h * U.yz / sqrt(h4 + max(h4, 1.0e-8));
}
float hAt(int2 q) { return max(st(q).x - bd(q), 0.0); }
[shader("compute")]
[numthreads(8,8,1)]
void main(uint3 id:SV_DispatchThreadID) {
  int2 p=int2(id.xy), uN=int2(control.grid.ww);
  float4 cell=cellAt(p);
  float4 uDom=control.grid.xyzz;
  float2 world=uDom.xy+(float2(p)+.5)*uDom.zw;
  float edgeWeight=breakEdge(world,control.grid);
  float mask=edgeWeight*(1.-smoothstep(.32,1.55,-cell.x));
  if(cell.y<0. || cell.x<-1.55 || cell.x>2. || edgeWeight==0.) {
    // A known dry column remains dry even beyond the last valid contour.
    field.Store(p,float4(0.,1.-mask,0.,max(-20.,cell.x)));
    viewOut.Store(p,float4(max(0.,-cell.x),0.,0.,0.));
    foamOut.Store(p,0.);
    laceOut.Store(p,0.);
    return;
  }
  ShoreSample q=sampleBeach(cell,world);
  float2 xz=q.xz;
  float time=control.drive.z, uDtS=control.drive.w;
  float3 U = st(p);
  float B = bd(p);
  float h = max(U.x - B, 0.0);
  float2 vel = velAt(p);
  float2 texel = 1.0 / float2(uN);
  float2 uv = (float2(p) + 0.5) * texel;
  float2 back = uv+control.scroll.xy*texel - vel * uDtS / (float2(uN) * uDom.zw);
  float4 F = uFoamPrev.SampleLevel(smpLinearClamp, back, 0.0);
  float4 L = uUVPrev.SampleLevel(smpLinearClamp, back, 0.0);
  float thinF = (1.0 - smoothstep(0.02, 0.05, h)) * step(1.0e-4, h);
  if (thinF > 0.0) {
    float2 t2 = float2(2.0 / float(uN.x), 0.0);
    F = lerp(F, 0.5 * (uFoamPrev.SampleLevel(smpLinearClamp, back + t2, 0.0) + uFoamPrev.SampleLevel(smpLinearClamp, back - t2, 0.0)), 0.3 * thinF);
  }
  L -= float4(vel * uDtS, vel * uDtS);
  {
    float2 tx = float2(1.0 / float(uN.x), 0.0), tz = float2(0.0, 1.0 / float(uN.y));
    float4 LE = uUVPrev.SampleLevel(smpLinearClamp, back + tx, 0.0), LW = uUVPrev.SampleLevel(smpLinearClamp, back - tx, 0.0);
    float4 LN = uUVPrev.SampleLevel(smpLinearClamp, back + tz, 0.0), LS = uUVPrev.SampleLevel(smpLinearClamp, back - tz, 0.0);
    float4 gx = (LE - LW) / (2.0 * uDom.z), gz = (LN - LS) / (2.0 * uDom.w);
    float gA = length(float4(gx.xy, gz.xy)), gB = length(float4(gx.zw, gz.zw));
    float4 avg = 0.25 * (LE + LW + LN + LS) - float4(vel * uDtS, vel * uDtS);
    L.xy = lerp(L.xy, avg.xy, 0.62 * smoothstep(0.48, 1.85, gA));
    L.zw = lerp(L.zw, avg.zw, 0.65 * smoothstep(0.46, 1.65, gB));
  }
  if(control.scroll.w>.5 || any(back<0.) || any(back>=1.)) { F=0.; L=0.; }
  // Recover the local reference only as the sheet moves, stretches or
  // drains. A stranded patch in still water must not slide back uphill.
  float motion=smoothstep(.008,.18,length(vel));
  float dry=1.-smoothstep(.001,.008,h);
  float travel=smoothstep(.5,1.68,length(L.xy));
  float turnover=motion*(.26+1.05*travel)+dry*3.5;
  int2 ex = int2(1, 0), ez = int2(0, 1);
  float2 vE = velAt(p + ex), vW = velAt(p - ex), vN = velAt(p + ez), vS = velAt(p - ez);
  float hE = hAt(p + ex), hW = hAt(p - ex), hN = hAt(p + ez), hS = hAt(p - ez);
  float dhdt = -((hE * vE.x - hW * vW.x) / (2.0 * uDom.z) + (hN * vN.y - hS * vS.y) / (2.0 * uDom.w));
  float sp = length(vel);
  float front = smoothstep(uFoamS.w * 0.25, uFoamS.w, dhdt) * smoothstep(0.012, 0.045, max(h, max(hS, hN))) * max(sp, 0.6);
  front *= smoothstep(-0.1, 0.5, dot(vel,q.n) / max(sp, 0.25));
  float Fr = sp / sqrt(G_ACC * max(h, 0.003));
  front += uFoamM.y * smoothstep(0.4, 1.2, dot(vel,q.n)) * smoothstep(1.1, 2.0, Fr) * smoothstep(0.01, 0.035, h);
  float conv = -((vE.x - vW.x) / (2.0 * uDom.z) + (vN.y - vS.y) / (2.0 * uDom.w));
  float jump = smoothstep(uFoamK2.w * 0.3, uFoamK2.w, conv) * smoothstep(0.008, 0.03, h);
  float2 bedSlope=float2(bd(p+ex)-bd(p-ex),bd(p+ez)-bd(p-ez))/(2.0*uDom.zw);
  float rockRise=max(B-.25*(bd(p+ex)+bd(p-ex)+bd(p+ez)+bd(p-ez)),0.0);
  float contact=clamp(dot(vel,bedSlope),0.0,1.8)*smoothstep(.035,.12,rockRise)*smoothstep(.12,.70,sp)*smoothstep(.008,.035,h);
  front+=.065*contact;
  float toe = smoothstep(0.3, 0.75, 0.5 + 0.5 * sb_gnoise(float2(xz.x * 2.6, time * 0.9 + xz.y * 1.5)));
  front += uFoamM.w * jump * lerp(0.2 + 1.2 * toe, 1.0, smoothstep(0.1, 0.5, vS.y));
  float edge = smoothstep(0.002, 0.006, h) * (1.0 - smoothstep(0.3 * h, 0.7 * h, hN)) * (1.0 - smoothstep(0.9, 1.5, dot(vel,q.n)));
  front += uFoamK2.z * edge * smoothstep(0.1, 0.6, dot(vel,q.n)) * smoothstep(0.2, 0.8, F.b + 0.3 * F.r);
  float3 inj = brkInjection(q.a,xz,time)+brkInjection(q.b,xz,time);
  float splash = brkFoam(q.a,xz,time)+brkFoam(q.b,xz,time);
  float R = F.r, Gf = F.g, K = F.b, Mk = F.a;
  float entrain = uFoamS2.y * smoothstep(0.35, 1.3, K) * smoothstep(0.02, 0.07, h);
  float pn = sb_gnoise(xz * float2(1.1, 1.5) + float2(0.0, time * 0.35)) + 0.5 * sb_gnoise(xz * float2(2.6, 3.2) - float2(time * 0.5, 1.7));
  float prod = 1.0 + uFoamPatch * (2.0 * smoothstep(-0.7, 0.7, pn) - 1.0);
  R += uDtS * prod * (uFoamS.x * inj.x + uFoamS.y * front + splash + entrain);
  R = min(R, uFoamCap * max(h - 0.002, 0.0) + 0.02);
  float persist = smoothstep(0.05, 0.13, h) * (1.0 - smoothstep(0.2, 0.9, xz.y)) * smoothstep(0.15, 0.7, K)
                * smoothstep(-0.9, -0.3, dot(vel,q.n)) * smoothstep(-1.9, -1.2, xz.y);
  float tauR = uFoamK.x * lerp(1.0, uFoamM.z, persist) * (1.0 + uFoamS2.x * max(R - 0.5, 0.0))
             * lerp(uFoamS2.z, 1.0, max(smoothstep(0.15, 0.5, sp), smoothstep(0.03, 0.08, h)));
  float loss = R * (1.0 - exp(-uDtS / tauR));
  R -= loss;
  float tauG = lerp(uFoamK.z, uFoamK.w, smoothstep(0.12, 0.45, h));
  Gf += uFoamK.y * loss;
  Gf *= exp(-uDtS / tauG);
  float drained = 1.0 - smoothstep(0.0004, 0.0022, h);
  R *= exp(-uDtS * 10.0 * drained);
  Gf *= exp(-uDtS * 7.0 * drained);
  float shear = smoothstep(0.1, 0.9, sp) * smoothstep(0.002, 0.012, h) * (1.0 - smoothstep(0.15, 0.4, h));
  K += uDtS * (6.0 * inj.x + 1.5 * front + uFoamK2.x * shear + 2.0 * jump * lerp(1.0, 0.35, smoothstep(0.2, 0.6, -vN.y)));
  K *= exp(-uDtS / lerp(0.7, uFoamS2.w, smoothstep(0.05, 0.2, h)));
  Mk += uFoamS.z * (loss + uDtS * inj.x) + uDtS * uFoamK2.y * shear * smoothstep(0.02, 0.045, h) * (1.0 - smoothstep(0.2, 0.7, -dot(vel,q.n)));
  Mk *= exp(-uDtS / (uFoamM.x * lerp(0.5, 1.0, smoothstep(0.01, 0.04, h)))) * exp(-uDtS * (4.0 * drained + 2.5 * jump * smoothstep(0.1, 0.5, -vN.y)));
  F=float4(clamp(R,0.,uFoamRMax),clamp(Gf,0.,2.),clamp(K,0.,4.),saturate(Mk));
  foamOut.Store(p,any(isnan(F)) ? float4(0.,0.,0.,0.) : F);
  float strain=length(float2((vE.x-vW.x)/uDom.z-(vN.y-vS.y)/uDom.w,
                           (vE.y-vW.y)/uDom.z+(vN.x-vS.x)/uDom.w))*.5;
  // A parcel under shear loses material memory faster than an intact raft.
  turnover+=smoothstep(.9,6.1,strain)*1.45;
  // Retire stretched coordinates as fresh water compresses the thin film
  // against stationary pebbles. Preserve the gas and the actual water flux.
  float folding=smoothstep(3.,16.,max(strain,conv))*smoothstep(-1.7,.4,xz.y)
               *(1.-smoothstep(.074,.29,h));
  turnover+=4.7*folding;
  // Backward Euler relaxation in seconds. Shorter memory for the
  // interstitial bubbles limits stretching without resetting any UVs.
  L.xy/=1.+uDtS*turnover;
  L.zw/=1.+uDtS*(turnover+2.18*motion);
  laceOut.Store(p,any(isnan(L)) ? float4(0.,0.,0.,0.) : L);

  // VIEW and HEIGHT. Retain wet thickness independently of smoothed elevation.
  float ws=.4*U.x+.1*(st(p+ex).x+st(p-ex).x+st(p+ez).x+st(p-ez).x)
           +.05*(st(p+2*ex).x+st(p-2*ex).x+st(p+2*ez).x+st(p-2*ez).x);
  float w=lerp(B+h,max(ws,B+.5*h),smoothstep(.04,.12,h));
  viewOut.Store(p,float4(h,vel,w));
  float3 a=brkProfile(q.a,xz.y,time), b=brkProfile(q.b,xz.y,time);
  float keep=min(brkSweFoamKeep(q.a,xz,time),brkSweFoamKeep(q.b,xz,time));
  // Keep the FFT moving under the developing shoulder. Transfer the
  // remaining displacement by the time the crest starts to pitch.
  float approach=smoothstep(-SB_PROBE_DISTANCE,-3.,xz.y-SB_LANDING);
  float depthFade=1.-smoothstep(1.2,1.55,-B);
  mask=lerp(edgeWeight*approach*depthFade,mask,smoothstep(-.55,-.32,B));
  float eta=w+a.x+b.x;
  if(B<0.) eta=max(eta,B+min(.0015,-B));
  field.Store(p,float4(eta*mask,1.-mask,keep*mask,B));
}
