// DJK_ROW_MAJOR
// ShoreBreak glsl/breaker.js brkLip + LipRibbon.js, adapted for BSP contours.
// Copyright (c) 2026 Christopher Canavan, MIT (release-licenses/ShoreBreak-MIT.txt).
#include "djk_shared/tw_frame.slang"
#include "djk_shared/tw_breaker.slang"
[[vk::binding(0,0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1,0)]] SamplerState smpLinearRepeat;
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] StructuredBuffer<uint2> segments;
[[vk::binding(2,1)]] StructuredBuffer<BreakSlice> slices;
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
[[vk::binding(14,0)]] Texture2D<float4> swashView;
#include "djk_shared/tw_sb_optics.slang"

float lipFinger(float x, float seed) {
  return 0.6 * sb_vnoise(float2(x * 6.3 + seed * 31.0, 0.5)) + 0.4 * sb_vnoise(float2(x * 15.7 - seed * 7.0, 1.5));
}
float lipDrape(Brk b, BrkLip L) { return .026 * b.s * smoothstep(0.0, 0.15, L.fl) * L.grow; }
#define LIP_TGONE 0.32
float2 sheetRaw(Brk b, float r, float t, out float4 meta, out float4 meta2, out float2 knee) {
  // Build the original cross section at unit exposure, then shrink it
  // together with its supporting surface as the front ends.
  float exposure=b.str;
  b.str=1.;
  float tn = brkTnLip(b, t);
  float tnH = tn>=BRK_TB-.01 ? max(tn,BRK_TB) : tn;
  BrkStage gH = sectionStage(b,tnH);
  float2 AH = brkApex(b, gH, tnH);
  meta = float4(0.0, 0.0, tn, 0.0);
  meta2 = float4(1.0, 0.0, 0.0, 0.0);
  knee = (float2)(0.0);
  float seg = floor(r), f = r - seg;
  float2 q = AH;
  if (tn < BRK_TB - 0.01 || tn > LIP_TGONE) {
    meta.y = -2.0;
    q = AH + float2(-0.1, -0.25) * b.s;
  } else {
  BrkLip L=brkLipSection(b,tnH,gH,AH);
  meta.w = L.fl;
  float2 R0 = L.R, t0 = normalize(L.P1 - L.R), n0 = float2(-t0.y, t0.x);
  float4 cK = brkLipCurve(L, 1.0);
  float Ld = lipDrape(b, L);
  float2 Fp = cK.xy + Ld * float2(0.216, -0.976);
  Fp.y -= lipFinger(b.x, b.seed) * .019 * b.s * smoothstep(0.06, 0.2, L.fl);
  float lenJ = 0.5 * (length(L.T - L.R) + length(L.P1 - L.R) + length(L.P2 - L.P1) + length(L.T - L.P2));
  float lenD = length(Fp - cK.xy);
  float sk = lenJ / max(lenJ + lenD, 1e-4);
  meta2 = float4(sk, lenJ + lenD, lenD, 0.0);
  knee = cK.xy;
  if (seg < 1.0) {
    float zb = L.A.x - 0.16 * b.s;
    float3 bp = brkProfileS(b, gH, AH, tnH, zb);
    float2 Bk = float2(zb, bp.x);
    float2 top = R0 + n0 * (0.5 * L.wR + 0.006 * b.s);
    float f2=f*f, f3=f2*f, span=top.x-zb;
    q=float2(lerp(zb,top.x,f), (2.0*f3-3.0*f2+1.0)*Bk.y
      +(f3-2.0*f2+f)*span*bp.y+(-2.0*f3+3.0*f2)*top.y);
    meta.xy = float2(0.0, L.wR);
  } else if (seg < 4.0) {
    float sg = seg < 2.0 ? f : (seg < 3.0 ? 1.0 : 1.0 - f);
    float4 c = (float4)(0.0); float w = 0.0;
    BrkLip fringe=L;
    float2 sag=Fp-cK.xy;
    sag.y+=.035*b.s*smoothstep(-.16,-.012,tn);
    fringe.P2+=sag*.32;
    fringe.T+=sag;
    c=brkLipCurve(fringe,sg);
    float thinning=smoothstep(.46,.98,sg)*smoothstep(.03,.28,L.fl/b.rs);
    float rib=sb_gnoise(float2(b.x*9.8+19.*b.seed,2.23*sg-4.7*L.fl));
    w=brkLipWidth(L,sg)*(1.-thinning*clamp(.121+.29*rib,.016,.38));
    float2 nrm = float2(-c.w, c.z);
    if (seg < 2.0) q = c.xy + nrm * (0.5 * w + 0.006 * b.s*(1.-smoothstep(.05,.86,sg)));
    else if (seg < 3.0) { float th = 3.14159265 * f; q = c.xy + (nrm * cos(th) + c.zw * sin(th)) * 0.5 * w; }
    else q = c.xy - nrm * 0.5 * w;
    float stretch=sg*sg*lerp(.28,1.,smoothstep(.01,.16,L.fl/b.rs))*L.grow;
    float2 ripple = float2(b.x*6.1+b.seed*31.,4.*sg-L.fl*6.);
    float flute = sb_gnoise(ripple)+.49*sb_gnoise(2.36*ripple.yx);
    float capillary=sb_gnoise(float2(26.3*b.x+flute,3.2*sg-L.fl*7.1));
    float runout=stretch*smoothstep(.52,1.,sg)*smoothstep(.02,.23,L.fl/b.rs);
    float fan=sb_gnoise(float2(2.23*b.x-18.*b.seed,sg*1.17-3.7*L.fl));
    q+=b.rs*runout*float2(.022*capillary+.059*fan,
      -.041*max(0.,flute+.45*capillary)-.038*fan);
    float fold=sb_gnoise(float2(b.x*3.23+b.seed*51.,1.9*sg-3.*L.fl));
    float pleat=sin(3.14159265*sg)*smoothstep(.0,.14,L.fl/b.rs)*L.grow;
    q+=nrm*b.rs*(stretch*(.042*fold+.015*capillary)+pleat*(.032*fold+.014*flute));
    q += b.rs*stretch*float2(.04*flute,.039*sb_gnoise(ripple.yx*.67+1.9)-.017*flute);
    float tendon=sb_gnoise(float2(b.x*39.2+21.*b.seed,4.8*sg-flute-L.fl*9.));
    float finger=smoothstep(.08,.74,.82*tendon+.48*capillary+.22*flute);
    float neck=runout*b.rs*finger;
    q+=neck*float2(.023+.024*fan,-.032-.039*finger);
    meta.xy = float2(sg, w);
  } else if (seg >= 5.0) {
    BrkStage g = L.g;
    float hw = max(g.hw, 0.05);
    float h = lerp(hw, 0.02, min(f / 0.65, 1.0));
    float u = 1.0 - (1.0 - g.uw) * pow(h / hw, 1.0 / max(g.m, 1.0));
    u=brkFrontXi(g,h)/g.lf;
    float z = L.A.x + u * g.lf * b.s;
    z = lerp(z, max(b.zI + 0.12 * b.s, z + 0.05), clamp((f - 0.65) / 0.35, 0.0, 1.0));
    q = float2(z, brkProfileS(b, gH, AH, tnH, z).x);
    meta.xy = float2(-1.0 - f, L.wR);
  } else {
    float2 u0 = R0 - n0 * 0.5 * L.wR;
    BrkStage g = L.g;
    float zW = L.A.x + g.uw * g.lf * b.s * 0.999;
    float3 pw = brkProfileS(b, gH, AH, tnH, zW);
    float2 W = float2(zW - 0.01 * b.s, pw.x);
    float2 dW = float2(0.0, -1.0);
    dW=normalize(float2(1.,pw.y));
    float k = 0.9 * length(W - u0);
    float f2 = f * f, f3 = f2 * f;
    q = (2.0 * f3 - 3.0 * f2 + 1.0) * u0 + (f3 - 2.0 * f2 + f) * float2(-k, 0.0) + (-2.0 * f3 + 3.0 * f2) * W + (f3 - f2) * dW * k;
    meta.xy = float2(-f, L.wR);
  }
  if (seg < 4.0) {
    q.y -= 0.012 * b.s * (1.0 - L.grow) * (1.0 - smoothstep(0.4, 0.9, b.spill));
    q.y -= 0.5 * b.s * smoothstep(0.06, 0.5, tn);
  } else if (tn > 0.18) {
    meta.y = -2.0;
    q = AH + float2(-0.1, -0.25) * b.s;
  }
  }
  q.y*=exposure;
  return q;
}

struct LipOut {
    float4 pos:SV_Position;
    [[vk::location(0)]] float3 world:TEXCOORD0;
    [[vk::location(1)]] float3 normal:TEXCOORD1;
    [[vk::location(2)]] float4 lip:TEXCOORD2;
    [[vk::location(3)]] float4 lip2:TEXCOORD3;
    [[vk::location(4)]] float4 lip3:TEXCOORD4;
    [[vk::location(5)]] float2 knee:TEXCOORD5;
    [[vk::location(6)]] float4 wave:TEXCOORD6;
    [[vk::location(7)]] float4 axis:TEXCOORD7;
    [[vk::location(8)]] float3 local:TEXCOORD8;
    [[vk::location(9)]] nointerpolation uint barrel:TEXCOORD9;
};
float rowAt(uint r) {
    if(r<8) return float(r)/8.;
    if(r<40) return 1.+float(r-8)/32.;
    if(r<44) return 2.+float(r-40)/4.;
    if(r<60) return 3.+float(r-44)/16.;
    if(r<68) return 4.+float(r-60)/8.;
    return 5.+float(r-68)/12.;
}
float residual(float2 world,float z,float4 other) {
    float2 uv=(world-control.grid.xy)/(control.grid.z*control.grid.w);
    return swashView.SampleLevel(smpLinearClamp,uv,0).w + brkProfile(brkAt(other),z,control.drive.z).x;
}
float3 localDir(float3 d,float2 n) {
    return float3(dot(d.xz,shoreTangent(n)),d.y,dot(d.xz,n));
}
// Lattice step for a spacing that projects to `px` pixels: about 1.5+ px kept.
uint ribbonLodStep(float px) { return px>=1.5 ? 1u : px>=.75 ? 2u : 4u; }
[shader("vertex")]
LipOut vs(uint vertex:SV_VertexID, uint instance:SV_InstanceID) {
    LipOut o={};
    o.pos=float4(0,0,2,1);
    uint2 ids=segments[instance/2];
    BreakSlice a=slices[ids.x], z=slices[ids.y];
    alignFronts(a,z);
    float4 wa=(instance%2==0)?a.wave:a.tail;
    float4 wz=(instance%2==0)?z.wave:z.tail;
    float t=control.drive.z;
    if(max(wa.w,wz.w)<=0. || !sameFront(wa,wz) || abs(wa.z-wz.z)>.4) return o;
    // Cull whole segments. Sending individual vertices to the clip plane
    // makes stretched triangles across the edge of a curling sheet.
    float span=sqrt(max(wa.y,wz.y)/BRK_HREF);
    if(t>max(wa.x,wz.x)+1.+span || t<min(wa.x,wz.x)-2.-2.5*span) return o;
    // DinurdoJK distance LOD (frame.shoreLod bit 1): columns snap to every 2nd / 4th
    // at a step fixed per segment (its farther slice), rows to every 2nd / 4th at a
    // step fixed per column (its own landing point). The collapsed vertices land on
    // each other exactly (zero-area triangles), the edge columns and the last row are
    // kept, and a slice's edge vertices match in both segments that share it.
    bool lod=(uint(frame.shoreLod)&1u)!=0u;
    let pxPerM=frame.resolution.y*abs(frame.proj[1][1])*.5;
    uint c=vertex%11;
    if(lod) {
        float d=max(length(frame.cameraPos-float3(a.axis.x,frame.seaLevel,a.axis.y)),
            length(frame.cameraPos-float3(z.axis.x,frame.seaLevel,z.axis.y)));
        uint cs=ribbonLodStep(.0195*pxPerM/max(d,.01));
        c=c==10u ? 10u : c/cs*cs;
    }
    float f=float(c)*.1;
    if(wz.z<wa.z) f=1.-f;
    float4 axis=lerp(a.axis,z.axis,f);
    float2 n=normalize(axis.zw);
    float4 wave=lerp(wa,wz,f);
    Brk b=brkAt(wave);
    float4 other=coastWave(instance%2==0?a.tail:a.wave,instance%2==0?z.tail:z.wave,f);
    uint r=vertex/11;
    if(lod) {
        uint rs=ribbonLodStep(.01*pxPerM/max(length(frame.cameraPos-float3(axis.x,frame.seaLevel,axis.y)),.01));
        r=r/81u*81u+r%81u/rs*rs;
    }
    o.barrel=uint(r>=81);
    float row=rowAt(r%81);
    float4 m,m2; float2 knee;
    float2 q=sheetRaw(b,row,t,m,m2,knee);
    float2 xz=axis.xy+n*(q.x-SB_LANDING);
    float h=residual(xz,q.x,other);
    float3 normal=float3(0,1,0);
    if(m.y>=-1.5 && o.barrel==0) {
        float4 tmp,tmp2; float2 k;
        float dr=.004, dx=.04;
        float2 qa=sheetRaw(b,min(row+dr,6.),t,tmp,tmp2,k);
        float2 qb=sheetRaw(b,max(row-dr,0.),t,tmp,tmp2,k);
        float2 qx=sheetRaw(brkAt(wave+float4(0,0,dx,0)),row,t,tmp,tmp2,k);
        float gz=(residual(xz+n*dx,q.x+dx,other)-h)/dx;
        float gx=(residual(xz+shoreTangent(n)*dx,q.x,other+float4(0,0,dx,0))-h)/dx;
        float3 Tp=float3(0.,qa.y-qb.y+gz*(qa.x-qb.x),qa.x-qb.x);
        float3 Tx=float3(dx,qx.y-q.y+gx*dx+gz*(qx.x-q.x),qx.x-q.x);
        float3 N=cross(Tp,Tx);
        if(length(N)>1.e-12) normal=normalize(N);
    }
    o.world=float3(xz.x,q.y+h,xz.y);
    o.local=float3(b.x,q.y+h,q.x);
    o.normal=normal;
    o.axis=axis;
    o.wave=wave;
    o.lip=float4(row,m.x,m.y,q.y-brkProfile(b,q.x,t).x);
    o.lip2=float4(m.z,m.w,h,b.x);
    o.lip3=m2;
    o.knee=knee;
    float3 P=o.world;
    if(row>=4.) P.xz+=.002*n;
    o.pos=mul(float4(P,1),frame.viewProj);
    return o;
}
float2 spillFoam(float3 P, float seed) {
  float n = 0.5 + 0.3 * sb_gnoise(float2(P.x * 3.5 + seed * 9.0, P.y * 22.0 + frame.time * 1.6))
                + 0.2 * sb_gnoise(float2(P.x * 11.0 - frame.time * 0.2, P.y * 45.0 + frame.time * 2.5));
  float holes = 0.5 + 0.5 * sb_gnoise(float2(P.x * 8.0 + 3.1, P.y * 30.0 + frame.time * 2.0));
  return float2(n, holes);
}
float2 spillWhite(Brk b, float3 P, float t) {
  float tn = brkTn(b, t);
  float2 A = brkApex(b, sectionStage(b,tn), tn);
  float drop = A.y - P.y;
  float age = brkArrival(b, t) - brkWhitecapOnset(b);
  float sv = 0.95 * (P.y - A.y) - 0.31 * (P.z - A.x);
  float small = 1.0 - smoothstep(0.35, 0.6, b.s);
  float n = 0.5 + 0.28 * sb_gnoise(float2(P.x + b.seed * 0.7, (sv + 0.3 * t) * 1.3) * lerp(17.0, 14.0, small))
                + 0.16 * sb_gnoise(mul(float2(P.x - b.seed * 0.3, sv + 0.45 * t),float2x2(0.8, -0.6, 0.6, 0.8)) * 41.0)
                + 0.09 * sb_gnoise(mul(float2(P.x, sv + 0.5 * t),float2x2(0.6, 0.8, -0.8, 0.6)) * 97.0);
  float tongue = smoothstep(0.45, 0.9, sb_vnoise(float2(P.x * 7.0 + b.seed * 3.0, 0.5 * t)));
  float reachF = lerp(0.6, 0.9, small);
  float reach = 1.38 * b.H * lerp(0.1, reachF, smoothstep(0.0, 0.7, age)) + 0.08 * (n - 0.5) + 0.07 * b.s * tongue * smoothstep(0.1, 0.5, age);
  float lower = 1.0 - smoothstep(reach - 0.05, reach, drop);
  float lumpB = 0.65 * sb_vnoise(float2(P.x * 5.0 + b.seed * 13.0, 0.5 * t)) + 0.35 * sb_vnoise(float2(P.x * 13.0 - b.seed * 5.0, 0.9 * t));
  float back = smoothstep(-0.07 * b.s - 0.03, -0.02 * b.s, P.z - A.x + 0.1 * (lumpB - 0.5));
  float dd = clamp(drop / max(reach, 0.05), 0.0, 1.0);
  float dens = smoothstep(0.32 - 0.4 * (1.0 - dd), 0.72 - 0.3 * (1.0 - dd), n) * lerp(0.95, 0.5, dd);
  return float2(smoothstep(0.0, 0.12, age) * lower * back * dens * (1.0 - smoothstep(0.05, 0.3, tn)) * 0.9,
              (0.8 + 0.36 * clamp(n - 0.4, 0.0, 0.5)) * lerp(1.06, 0.72, smoothstep(0.15, 0.95, dd)));
}
float4 lipMain(LipOut i) {
  float4 gl_FragColor=(float4)(0.);
  float3 vWorld=i.local, vNrm=i.normal;
  float4 vLip=i.lip,vLip2=i.lip2,vLip3=i.lip3;
  float2 vKnee=i.knee;
  float vViewZ=1./i.pos.w;
  int uPass=int(i.barrel);
  float2 nShore=normalize(i.axis.zw);
  float3 cameraPosition=vWorld+localDir(frame.cameraPos-i.world,nShore);
  float3 uSunDir=localDir(frame.sunDir,nShore);
  float row = vLip.x;
  if (uPass == 1) {
    if (row < 4.0 || vLip.z < -1.5) discard;
    float tn = vLip2.x;
    float cover = smoothstep(-0.33, -0.2, tn) * (1.0 - smoothstep(-0.02, 0.16, tn));
    float fw = clamp(row - 5.0, 0.0, 1.0);
    float foot = row < 5.0 ? 0.0 : smoothstep(0.2, 0.45, fw) * (1.0 - smoothstep(0.82, 1.0, fw));
    float3 viewDir=normalize(cameraPosition-vWorld);
    float facing=smoothstep(0.02,0.32,viewDir.z);
    float k = lerp(0.06, 0.30, foot) * cover * facing;
    k*=smoothstep(4.,4.55,row)*(1.-smoothstep(5.8,6.,row));
    gl_FragColor = float4(float3(.018,.079,.097) * k, k);
    return gl_FragColor;
  }
  float3 P = vWorld;
  Brk b = brkAt(i.wave);
  float spillK = smoothstep(0.3, 0.9, b.spill);
  float2 swv = spillK > 0.0 ? spillWhite(b, P, frame.time) : float2(0.0, 1.0);
  float sw = spillK * swv.x;
  // In Explore the pre-release foam lives on the continuous water.
  if (vLip.z<=0. || row>=4.) discard;
  sw*=.37*smoothstep(BRK_TB,BRK_TE+.055,vLip2.x)*(1.-smoothstep(.0,.125,vLip2.x));
  float tn = vLip2.x, fl = vLip2.y;
  float born = smoothstep(BRK_TB + .02*spillK,BRK_TE+.095,tn);
  float gone=1.-smoothstep(-.012,.17,tn);
  float3 V = normalize(cameraPosition - P);
  float3 N = normalize(vNrm);
  // The closed ribbon already accounts for the full water path in w.
  // Shading its exit skin again puts a second Fresnel rim over the jet.
  // Select the entry skin in local space, including when viewed from below.
  float nv0 = dot(N, V);
  float entry=smoothstep(-.12,.045,nv0);
  if(entry<=0.) discard;
  if (nv0 < 0.05) N = normalize(N + V * (0.05 - nv0));
  float sg = vLip.y, w = vLip.z;
  float sk = vLip3.x, lenT = vLip3.y, lenD = vLip3.z;
  float dK = (sg - sk) * lenT;
  float eF = lenD - dK;
  float pxW = 2.0 * vViewZ / (abs(frame.proj[1][1]) * frame.resolution.y);
  float nearK = 1.0 - smoothstep(1.5, 3.5, vViewZ);
  float late = smoothstep(-0.05, 0.0, tn);
  float wet = lerp(1.,smoothstep(-.012,-.002,vLip.w),smoothstep(.25,.45,sg));
  float nFt = 0.6 * sb_gnoise(float2(P.x * 40.0 + b.seed * 17.0, dK * 22.0 - fl * 3.0)) + 0.4 * sb_gnoise(float2(P.x * 95.0 - b.seed * 5.0, dK * 45.0 + 3.0));

  float edgeTear=smoothstep(.002,.075,lenD);
  float sprayGap=smoothstep(.79,1.,sg)*smoothstep(.13,.31,fl/b.rs)
      *smoothstep(-.28,.36,nFt+.22*sb_gnoise(float2(P.x*62.,P.y*21.-fl*12.)));
  wet*=1.-.25*sprayGap*smoothstep(-.067,.075,tn);
  float softFoot=smoothstep(.0,.061+pxW,eF+.026*nFt);
  float footA=1.-(.16+.36*edgeTear)*(1.-softFoot)*smoothstep(-.07,.07,tn);
  float growth=smoothstep(BRK_TB+.042,BRK_TE+.116,tn);
  wet*=lerp(.26,1.,growth);
  float spillLoad=1.-smoothstep(.22,.69,b.style);
  float localFold=sb_gnoise(float2(P.x*3.8+b.seed*31.,.8*sg-1.3*fl))
                  +.56*sb_gnoise(float2(P.x*9.7-b.seed*17.,2.6*sg-5.1*fl));
  float attached=smoothstep(-.19,.58,localFold+.18*nFt);
  wet*=lerp(1.,.49+.39*attached,spillLoad);
  wet *= footA;
  float edgeK=lerp(.39,1.,softFoot)*lerp(.42,1.,growth);
  float2 bp = float2(P.x, true ? 0.95 * (P.y - vKnee.y) - 0.31 * (P.z - vKnee.x) : dK);
  float th = 0.5 + 0.28 * sb_gnoise(bp * 21.0 + b.seed * 13.0) + 0.16 * sb_gnoise(mul(bp,float2x2(0.8, -0.6, 0.6, 0.8)) * 53.0 - float2(0.0, fl * 3.0))
                 + 0.09 * sb_gnoise(mul(bp,float2x2(0.6, 0.8, -0.8, 0.6)) * 127.0 + float2(b.seed * 5.0, -fl * 6.0));
  float tw = max(0.06, 22.0 * pxW);
  float nOn = sb_vnoise(float2(P.x * 5.0 + b.seed * 19.0, 3.7));
  float on = smoothstep(0.0, 0.07, tn - lerp(-0.30, -0.24, nOn) + 0.08 * (th - 0.5) + 0.04 * sb_gnoise(float2(P.x * 14.0 + b.seed * 3.0, dK * 30.0)));
  float bw = b.s * lerp(0.06, 0.13, sb_vnoise(float2(P.x * 4.0 - b.seed * 7.0, 8.1))) * smoothstep(0.0, 0.15, fl);
  float wide = smoothstep(-0.085, -0.015, tn);
  bw = lerp(bw, (lenT - lenD) * 0.75, wide);
  float eN = sb_gnoise(float2(P.x * 19.0 - b.seed * 9.0, fl * 2.0 + 1.7));
  float band = smoothstep(-bw - 0.045 - 0.08 * wide, -bw + 0.01 + 0.06 * wide, dK + 0.012 * eN)
             * (1.0 - smoothstep(-0.008, 0.03, dK - 0.008 * eN));
  float Dband = band * on * lerp(lerp(0.5, 0.82, smoothstep(0.04, 0.18, fl)), 0.62, wide);
  float drip = smoothstep(0.55, 0.8, sb_vnoise(float2(P.x * 30.0 + b.seed * 5.0, 2.3 + dK * 12.0))) * (1.0 - smoothstep(0.0, 0.06, dK)) * smoothstep(-0.02, 0.0, dK) * on;
  float jetPos = sg / max(sk, 0.05);
  float rootP = lerp(0.35, 1.0, smoothstep(0.25, 0.7, sb_vnoise(float2(P.x * 3.1 + b.seed * 11.0, fl * 1.5))));
  float Djet = max(0.5 * rootP * smoothstep(-0.30, -0.18, tn) * (1.0 - smoothstep(0.1, 0.7, jetPos + 0.25 * (th - 0.5))),
                   0.5 * smoothstep(-0.15, -0.04, tn))
             * (1.0 - smoothstep(-0.03, 0.0, dK)) * smoothstep(0.0, 0.04, fl) * (row < 1.0 ? smoothstep(0.55, 1.0, row) : 1.0);
  float scallop=sb_gnoise(float2(P.x*3.6+b.seed,fl*2.3+6.*dK));
  float torn=sb_gnoise(float2(P.x*12.1,dK*21.-fl*4.)+.98*scallop);
  float holes=smoothstep(-.52,.36,.84*scallop+.67*torn+.23*eN);
  Dband*=lerp(.16,1.04,holes);
  Djet*=lerp(.45,1.13,holes);
  drip*=1.35;
  float Dlip = max(Dband, 0.55 * drip);
  float aerLip = (smoothstep(1.0 - Dlip - tw, 1.0 - Dlip + tw + 0.3, th) * 0.92 + 0.25 * Dlip) * min(Dlip * 10.0, 1.0);
  float thJ = 0.5 + 0.26 * sb_gnoise(float2(bp.x * 34.0 + b.seed * 3.0, bp.y * 15.0 - fl * 4.0)) + 0.16 * sb_gnoise(float2(bp.x * 83.0 - b.seed, bp.y * 38.0 - fl * 7.0))
                  + 0.1 * (th - 0.5) * 2.0;
  aerLip = max(aerLip, (smoothstep(1.0 - Djet - tw, 1.0 - Djet + tw + 0.3, thJ) * 0.85 + 0.25 * Djet) * min(Djet * 10.0, 1.0));
  float xw = P.x + 0.012 * sb_gnoise(float2(P.x * 7.0 + b.seed * 5.0, dK * 9.0 - fl * 1.5));
  float thV = 0.5 + 0.3 * sb_gnoise(float2(xw * 33.0 + b.seed * 9.0, dK * 9.0 - fl * 5.0)) + 0.2 * sb_gnoise(float2(xw * 80.0 - b.seed * 3.0, dK * 22.0 - fl * 7.0));
  float Dveil = smoothstep(-0.035, 0.0, tn) * smoothstep(0.0, 0.03, dK) * lerp(0.3, 0.6, late) * (1.0 - 0.4 * nearK);
  float aerVeil = (smoothstep(1.0 - Dveil - tw, 1.0 - Dveil + tw + 0.25, thV) * 0.75 + 0.35 * Dveil) * min(Dveil * 10.0, 1.0);
  float plunge = smoothstep(0.05 + 0.08 * late, 0.0, vLip.w) * smoothstep(0.15, 0.3, fl) * smoothstep(0.35 - 0.2 * late - tw, 0.6 + tw, th) * lerp(0.45, 0.8, late)
               * smoothstep(-0.06, -0.02, dK) * step(1.0, row);
  float spillW = sw * (1.0 - 0.6 * smoothstep(0.0, 0.06, dK));
  float aer = clamp(max(aerLip, aerVeil) * (1.0 - spillK) + plunge, 0.0, 1.0);
  float3 gn = sb_gnoised(float2(P.x * 23.0 + b.seed * 3.0, dK * 7.0 - frame.time * 1.5));
  float3 gj = sb_gnoised(float2(P.x * 11.0 - b.seed * 5.0, dK * 13.0 - frame.time * 1.1));
  N = normalize(N + lerp(0.1, 0.22, smoothstep(0.0, 0.05, dK)) * float3(gn.y, 0.0, gn.z) * smoothstep(-0.1, 0.05, dK)
                  + 0.09 * float3(gj.y, 0.0, gj.z) * (1.0 - smoothstep(-0.1, 0.0, dK)));
  float jetFine=1.-smoothstep(.0015,.0065,pxW);
  dK+=w*(clamp(row,2.,3.)-2.)*1.57;
  float3 jetGrain=sb_gnoised(P.xy*float2(91.,58.)+float2(1.2*gn.x,P.z*51.-fl*9.+th));
  float3 perturb=float3(jetGrain.y,jetGrain.z,jetGrain.x);
  N=normalize(N+.167*jetFine*(perturb-N*dot(perturb,N)));
  float NoV = max(dot(N, V), 0.0);
  float4 rr = roughReflection(N, V, 0.1, 0.18, uSunDir);
  rr *= edgeK;
  float Fr = rr.a;
  float fwd = 0.42 + 0.72 * pow(max(dot(-V, uSunDir), 0.0), 4.0);
  float3 glow = lerp(uGlowTint * 1.0 * fwd * 1.15, uMilkColor * (uSunColor * 0.25 + skyAmbient(N)) * 0.5, 0.3);
  glow*=float3(.68,.86,1.)*(.93+.24*gj.x+.15*gn.x);
  float str = 0.5 + 0.3 * sb_gnoise(float2(P.x * 38.0 + b.seed * 7.0, dK * 20.0 - fl * 4.0)) + 0.2 * sb_gnoise(float2(P.x * 90.0, dK * 30.0));
  float wv = w * lerp(1.0, 0.85 + 0.3 * str, smoothstep(-0.02, 0.04, dK) * smoothstep(-0.035, 0.0, tn));
  wv *= 1.0 + 0.3 * gj.x;
  float rootL = 0.25 * b.s * (1.0 - smoothstep(0.0, 0.35, sg / max(sk, 0.05)));
  float waterCos=sqrt(.4372+.5628*NoV*NoV);
  float ligament=clamp(1.+.26*gn.x+.34*jetGrain.x+.18*gj.x,.4,1.65);
  float path=max(.002,wv*ligament/waterCos+rootL);
  float white=smoothstep(.06,.83,aer);
  float intact=(1.-white)*(1.-smoothstep(-.11,.077,tn));
  float window=intact*smoothstep(.006,.31,jetPos)*(1.-smoothstep(.077,.35,path));
  float facing=-dot(V.xz,uSunDir.xz)*rsqrt(max(.025,dot(V.xz,V.xz)*dot(uSunDir.xz,uSunDir.xz)));
  float sunward=smoothstep(-.53,.97,facing)*(1.-smoothstep(.49,.96,abs(V.y)));
  float through=clamp(.18*uSunDir.y+.74*sunward+.39*max(0.,-dot(N,uSunDir)),0.,1.);
  float alignment=dot(N,uSunDir);
  float sunCos=sqrt(.4372+.5628*alignment*alignment);
  float lightPath=(wv*ligament+rootL)/sunCos;
  float3 transmit=exp(-max(lightPath,.001)*(2.3*uWaterAtten+float3(.86,.58,.49)+6.4*aer));
  float caustic=smoothstep(.08,.82,.61*gj.x+.45*gn.x+jetGrain.x);
  float3 beam=uSunColor*float3(.111,.284,.304)*transmit*through;
  glow=lerp(glow,.35*glow+beam*(.74+.54*caustic),window);
  glow+=transmit*uGlowTint*(.11+.62*through)*window*1.0;
  float extinction=lerp(4.4+12.*aer,1.63+6.8*aer,window);
  float fill=1.-exp(-extinction*path);
  float Tm = exp(-dot(uWaterAtten, (float3)(0.3333)) * path * 3.0);
  float3 H = normalize(V + uSunDir);
  float NoL = max(dot(N, uSunDir), 0.0), NoH = max(dot(N, H), 0.0);
  float3 spec = uSunColor * sb_D_GGX(NoH, 0.22) * V_SmithGGXCorrelated(max(NoV, 1e-3), NoL, 0.22) * NoL * fresnelWater(max(dot(V, H), 0.0));
  float3 emitW = glow * fill * (1.0 - Fr) + rr.rgb + min(spec * 0.3, (float3)(1.0));
  float opac = 1.0 - (1.0 - Fr) * (1.0 - fill) * Tm;
  float3 fc = shadeFoam(normalize(lerp(N, float3(0.0, 1.0, 0.0), 0.6)), aer,uSunDir);
  fc *= lerp(0.8, 1.04, smoothstep(0.35, 0.85, th));
  float cov = clamp(aer, 0.0, 1.0);
  fc*=float3(.87,.944,1.07)*(.87+.26*holes+.16*torn);
  float flecks=smoothstep(-.16,.43,torn+.91*jetGrain.x+.35*gn.x+.35*wide);
  float tip=smoothstep(.61,1.,sg)*smoothstep(.08,.29,fl);
  cov*=lerp(.16,.82,flecks)*(.69+.31*tip);
  fc*=.87+.26*flecks+.12*tip;
  float veil=jetFine*smoothstep(.025,.155,fl)*smoothstep(.2,1.,row)*(.34+.66*on);
  float beads=smoothstep(.17,.59,jetGrain.x+.35*thV+.24*gn.x);
  cov=lerp(cov,max(cov*(.82+.18*beads),beads*(.1+.28*holes)),veil);
  fc*=1.+.25*jetFine*jetGrain.x;
  emitW+=float3(.17,.215,.23)*pow(max(0.,1.-NoV),3.)*edgeK*opac;
  float edgeAir=smoothstep(.36,.91,sg)*smoothstep(.008,.165,fl)
    *(.29+.71*holes)*(.35+.65*flecks);
  cov=max(cov,clamp(edgeAir*(.54+.8*beads+.35*tip),0.,1.));
  float rayThrough=pow(max(dot(-V,uSunDir),0.),3.);
  emitW*=lerp(float3(.48,.76,.87),float3(1.23,1.09,1.06),th);
  emitW+=opac*rayThrough*float3(.07,.22,.23)*(1.-cov)*edgeK;
  cov*=.76+.24*holes;
  float underside=smoothstep(2.,3.,row);
  emitW*=lerp((float3)(1.),float3(.57,.71,.8),underside);
  float fringe=smoothstep(.44,.97,sg)*smoothstep(.016,.17,fl);
  float crushed=smoothstep(-.12,.06,tn);
  float bubbles=smoothstep(-.35,.59,.55*scallop+.72*torn+.46*jetGrain.x+.19*gn.x);
  cov=max(cov*(1.-.37*underside),fringe*bubbles*(.42+.46*crushed));
  cov=max(cov,crushed*(.065+.83*bubbles)*smoothstep(.12,.61,sg));
  float strands=smoothstep(-.29,.4,.61*scallop+.51*torn+.48*jetGrain.x*jetFine+.31*eN);
  float broken=fringe*(1.-strands)*smoothstep(-.054,.084,tn);
  gone*=(1.-.38*broken)*(1.-smoothstep(.0,.15,tn)*(1.-bubbles)*.74);
  float blow=smoothstep(.018,.22,fl)*smoothstep(.22,.77,sg);
  cov=max(cov,blow*strands*(.21+.45*bubbles+.22*crushed));
  fc*=lerp(float3(.74,.86,.96),float3(1.12,1.09,1.06),.54*strands+.46*holes);
  float2 fil=float2(P.x*24.8+1.06*scallop+.52*torn,
                dK*16.-fl*6.3+.43*thV+b.seed*41.);
  float tear=sb_gnoise(fil)+.48*jetFine*jetGrain.x+.31*eN+.18*gn.x;
  float stretchAir=smoothstep(.52,.96,sg)*smoothstep(.045,.26,fl/b.rs);
  float wound=stretchAir*smoothstep(.02,.39,-tear);
  float fringeLight=stretchAir*(1.-smoothstep(.024,.16+min(pxW*14.,.2),abs(tear+.18)));
  gone*=1.-.86*wound*smoothstep(-.035,.09,tn);
  cov=max(cov,.87*fringeLight);
  cov=max(cov,smoothstep(.18,.78,sg)*blow*smoothstep(.03,.68,torn+.46*jetGrain.x+.26*gn.x)*.74);
  fc*=1.-.18*underside;
  fc+=uSunColor*(.09*fringeLight);
  float seam=smoothstep(3.28,3.96,row);
  wet*=1.-smoothstep(.0,1.,seam);
  float nose=smoothstep(.67,.98,sg)*smoothstep(.05,.26,fl/b.rs);
  float fizz=sb_gnoise(P.xy*float2(187.,143.)+float2(.71*jetGrain.x,P.z*172.-fl*22.));
  float glints=smoothstep(.32,.81,fizz+.48*jetGrain.x+.19*eN);
  cov=lerp(cov,cov*(.44+.29*beads)+.49*glints,nose*jetFine*(1.-.54*crushed));
  cov=clamp(cov*(1.-.48*window*(1.-.65*fringe)),0.,1.);
  emitW+=opac*window*(1.-Fr)*beam*(.42+.37*caustic)*edgeK;
  fc*=1.+jetFine*nose*(.25*fizz+.12*jetGrain.x);
  emitW=lerp(emitW,emitW*float3(.58,.78,.87)+glints*float3(.19,.23,.25)*opac,nose*(.45+.55*jetFine));
  emitW+=float3(.013,.049,.057)*underside*(.4+.6*strands)*opac;
  float draining=nose*smoothstep(-.43,-.105,tn)*(.56+.44*jetFine);
  float holesAtTip=smoothstep(-.13,.34,-tear-.27*eN-.21*jetGrain.x);
  float openJet=draining*holesAtTip;
  gone*=1.-.96*openJet;
  cov*=1.-.52*draining*(1.-beads);
  fc*=1.-.17*nose*(1.-glints);
  emitW+=beam*(opac*openJet*(1.-openJet));
  float alpha = lerp(opac, 1.0, cov);
  float3 emit = emitW * (1.0 - cov) + fc * cov;
  if (row < 1.0) {
    float k = smoothstep(0.35, 1.0, row) * smoothstep(BRK_TB, BRK_TE, tn);
    // Source-over the existing Tidewater shading at the shoulder.
    float shoulder = k*smoothstep(0.0, 0.45, row)*lerp(1.,alpha,k);
    emit *= shoulder/max(alpha, 1e-3);
    alpha = shoulder;
    gone=1.-smoothstep(.008,.18,tn+.024*torn);
  }
  gl_FragColor = float4(emit, alpha) * (born * gone * wet);
  float3 fs = shadeFoam(normalize(lerp(N, float3(0.0, 1.0, 0.0), 0.6)), spillW,uSunDir) * swv.y;
  gl_FragColor = gl_FragColor * (1.0 - spillW) + float4(fs * spillW, spillW) * wet;
  return gl_FragColor*entry;
}
[shader("fragment")]
void fs_back(LipOut i) {
    if(any(i.world.xz<control.bounds.xy) || any(i.world.xz>control.bounds.zw)) discard;
    if(i.lip.x>=4. || i.lip.w<.002 || i.lip.z<=0. || i.wave.w<.01) discard;
    if(i.lip2.x<BRK_TB || i.lip2.x>.18) discard;
}

[shader("fragment")]
float4 fs(LipOut i):SV_Target0 {
    if(any(i.world.xz<control.bounds.xy) || any(i.world.xz>control.bounds.zw)) discard;
    float4 col=lipMain(i)*i.wave.w*smoothstep(.12,.45,1./i.pos.w);
    if(col.a<.003) discard;
    col.rgb*=lerp(float3(1,1,1),frame.skyIrradiance,frame.night);
    return col;
}
