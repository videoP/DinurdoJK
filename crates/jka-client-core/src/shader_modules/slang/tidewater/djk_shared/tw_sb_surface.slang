// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
// WaterSurface.js (Explore) and glsl/water.js. Coordinates in the
// simulation are in metres. Evaluate the wave pattern in the mapped beach basis.
// The live application's Explore overrides differ from the clip defaults.
#include "tw_sb_optics.slang"
#include "tw_sb_sand.slang"
// The exit pass keeps the host's reversed-Z projection. Decode to positive
// view distance just like the opaque bed before comparing the two paths.
[[vk::binding(1,2)]] Texture2D<float> sbExitDepth;
static const float4 uOptics=float4(.0145,12.,1.,.4), uSeaTune2=float4(.18,.03,.14,9.);
static const float4 uSeaTune3=float4(.066,.129,.2,.085), uSeaTune6=float4(.2,.03,2.6,11.);
static const float4 uFilm=float4(1.3,.08,.2,0.), uGlint=float4(.69,7.,1.55,.6);
static const float4 uTurbidColor=float4(.016,.212,.208,1.), uAerate=float4(.49,.45,2.95,0.);
static const float3 uTurbidAtten=float3(1.,.55,.55), uBedAlbedo=float3(.48,.63,.605);
static const float4 uFaceGlow=float4(.107,.427,.448,0.), uFaceThick=float4(.038,.247,.267,0.);
static const float4 uFaceSig=float4(.67,.66,.52,.155), uCrestShade=float4(.41,.53,.62,2.2);
static const float4 uMurk=float4(.042,.112,.146,1.3), uSilt=float4(.29,.342,.37,.28);
static const float4 uToe=float4(.096,.151,.19,.87), uFoamShade=float4(.075,.139,.175,.64);
static const float2 uSwashRefl=float2(.42,.2);
static const float uMilkBase=.035, uBedAlbedoLR=.1;
float sbBed(float2 p) { return shoreAt(p).w; }
float3 screenBed(float3 Pb) {
    float4 c=mul(float4(Pb.x,Pb.y+frame.seaLevel,Pb.z,1.),frame.viewProj);
    if(c.w<=0.) return float3(-1,-1,-1);
    float2 uv=c.xy/c.w*float2(.5,-.5)+.5;
    if(any(uv<0.) || any(uv>1.)) return float3(-1,-1,-1);
    uv=clamp(uv,.5*frame.invResolution,1.-.5*frame.invResolution);
    if(viewDepth(_waterSceneDepthAt(uv))<c.w-.05-.03*c.w) return float3(-1,-1,-1);
    float3 dry=waterSceneColor.SampleLevel(smpLinearClamp,uv,0).rgb;
  float h=uSweView.SampleLevel(smpLinearClamp,sweUV(Pb.xz),0).x;
  float3 V=normalize(frame.cameraPos-Pb-float3(0,frame.seaLevel,0));
  return sbSand(Pb,float3(0.,1.,0.),V,dry,h);
}
struct WIn {
  float3 P;
  float3 N;
  float3 V;
  float viewZ;
  float thickHint;
  float foam;
  float foamDense;
  float turb;
  float crest;
  float rough;
  float milk;
  float aer;
  float murk;
  float film;
  float silt;
  float swash;
  float under;
};
float3 bedRadiance(float3 Pb, float hCol, float3 sigT,float z) {
  float3 uSunDir=frame.sunDir;
  float cs = sqrt(1.0 - (1.0 - uSunDir.y * uSunDir.y) / (1.333 * 1.333));
  float e = 0.08;
  float2 g = float2(sbBed(Pb.xz+float2(e,0.))-sbBed(Pb.xz-float2(e,0.)),sbBed(Pb.xz+float2(0.,e))-sbBed(Pb.xz-float2(0.,e)))/(2.*e);
  float3 Nb=normalize(float3(-g.x,1.,-g.y));
  float ndl = max(dot(Nb, uSunDir), 0.0);
  float patchy = 0.7 + 0.25 * sb_vnoise(Pb.xz * float2(0.35, 0.5) + 3.7);
  float uL = clamp((frame.cameraPos.x-Pb.x) / (0.36 * max(4.1 - z, 1.0)), -1.0, 1.0);
  float3 alb = uBedAlbedo * patchy * (1.0 + uBedAlbedoLR * uL);
  alb *= lerp(float3(0.48, 0.72, 0.72), (float3)(1.0), smoothstep(-5.5, -9.5, z));
  float3 Tsun = exp(-sigT * hCol / cs);
  float3 Tsky = exp(-sigT * hCol * 1.25);
  return alb * (uSunColor * ndl * Tsun / 3.14159 + uSkyAmb * Tsky * 0.85);
}
float3 shadeWaterFull(float shoreZ, float shadow, WIn s, float2 fragXY, float2 sig2, float rough, float4 crest, float facetTilt,float bedDepth,float foamShadow,float4 sunPath,float beachX) {
  float3 uSunDir = frame.sunDir;
  float3 N = s.N, V = s.V, L = uSunDir;
  float NoV = max(dot(N, V), 1e-4);
  float micro = uOptics.x + clamp(s.turb, 0.0, 2.0) * 0.05;
  float2 var2 = max(sig2, (float2)(0.0)) + micro * micro;
  float3 e = normalize(V - N * dot(N, V) + float3(0.0, 1e-5, 0.0));
  float sigV = sqrt(var2.x * e.x * e.x + var2.y * e.z * e.z + micro * micro * e.y * e.y);
  float graze = 1.0 - smoothstep(uSeaTune2.y, uSeaTune2.z, V.y);
  float xr = rough * graze;
  float skewH = uSeaTune6.x * (1.0 - smoothstep(0.0, uSeaTune6.y, V.y));
  float3 Nr = normalize(N + e * ((uSeaTune3.z + facetTilt) * graze + skewH));
  float4 rr = roughReflection(Nr, V, sqrt(sigV * sigV + xr * xr), uSeaTune2.x,uSunDir);
  float3 refl = rr.rgb;
  float F = rr.a;
  float3 H = normalize(V + L);
  float NoL = max(dot(N, L), 0.0);
  float cH = max(dot(H, N), 0.05);
  float3 Ht = H / cH - N;
  float3 tangentX=normalize(float3(1.0,0.0,0.0)-N*N.x+float3(0.0,0.00001,0.0));
  float3 tangentZ=normalize(cross(tangentX,N));
  float2 sl = float2(dot(Ht,tangentX),dot(Ht,tangentZ));
  float sGmin = lerp(uSeaTune3.x, uSeaTune3.w, graze), sGmax = lerp(uSeaTune3.y, uSeaTune3.w, graze);
  float crestG = 1.0 + uGlint.z * clamp(s.crest, 0.0, 1.0);
  sGmin *= crestG; sGmax *= crestG;
  sGmin = lerp(sGmin, uFilm.y, s.film); sGmax = lerp(sGmax, 0.4, s.film);
  float2 varG = clamp(var2, float2(sGmin * sGmin), float2(sGmax * sGmax));
  float ex = min(0.5 * (sl.x * sl.x / varG.x + sl.y * sl.y / varG.y), 80.0);
  float Dsun = exp(-ex) / (6.2831853 * sqrt(varG.x * varG.y) * cH * cH * cH * cH);
  float Fs = fresnelWater(max(dot(V, H), 0.0));
  float sG = sqrt(max(varG.x, varG.y));
  float Gs = smithG1(NoV / sqrt(max(1.0 - NoV * NoV, 1e-4)), sG) * smithG1(NoL / sqrt(max(1.0 - NoL * NoL, 1e-4)), sG);
  float3 sunMean = uSunColor * min(Dsun * Fs * Gs * 0.25 / max(NoV, 0.05), 2000.0);
  float3 sunSpec = sunMean;
  {
    float footprint=max(length(ddx(s.P)),length(ddy(s.P)));
    float keep=1.0-smoothstep(.038,.20,footprint);
    float pattern=.56;
    if(keep>0. && s.film<1. && any(sunMean>1.e-6)){
      float3 q=s.P*31.0+float3(.11,-.32,-.24)*frame.time;
      float n=.68*sb_vnoise3(q)+.32*sb_vnoise3(q.yzx*1.73+float3(13.2,7.1,21.9));
      float sparkle=pow(smoothstep(.48,.87,n),3.)*7.2;
      pattern=lerp(.56,.095+sparkle,keep);
    }
    float glintGain=lerp(.75,.89,s.film);
    sunSpec=min(sunMean*glintGain*lerp(pattern,1.0,s.film),(float3)(uSeaTune2.w));
  }
  float2 suv=fragXY*frame.invResolution;
  float dScene = viewDepth(_waterSceneDepthAt(suv));
  float ib=shoreGrid.domain.w>0. ? sbExitDepth.Load(int3(int2(fragXY),0)) : 0.;
  float dBack=ib>0. ? viewDepth(ib) : 1.e6;
  bool exitsBack=dBack>s.viewZ+.003 && dBack<dScene;
  float thick=max((exitsBack?dBack:dScene)-s.viewZ,0.);
  if(s.thickHint>0.) { thick=min(thick,s.thickHint); exitsBack=true; }
  float turbid = smoothstep(-5.0, -3.2, shoreZ) * uTurbidColor.w;
  turbid *= .24+.76*smoothstep(-3.1,-1.1,shoreZ);
  float3 sigT = lerp(uWaterAtten, uTurbidAtten, turbid);
  float3 Lin = lerp(uDeepColor, uTurbidColor.rgb, turbid);
  float aer = clamp(s.aer, 0.0, 1.0);
  float silt = clamp(s.silt * uSilt.w, 0.0, 1.0);
  float thinSheet=clamp(s.swash,0.,1.)*(1.-smoothstep(.018,.086,bedDepth));
  float clearSheet=thinSheet*(1.-smoothstep(.03,.75,max(s.foam,aer*.73+silt)));
  // A grazing back-face hit can disappear in one pixel. Keep the bed
  // path for the body until the exit also contributes to transmission.
  // Sky pixels may have infinite depth under reversed Z.
  float opticalDepth=clamp(dScene-s.viewZ,0.,20.);
  float rimLight=crest.w*smoothstep(.04,.61,crest.y)*(1.-smoothstep(.09,.73,crest.x))
    *(1.-smoothstep(.04,.57,max(aer,s.foam)))*(1.-smoothstep(.022,.29,crest.z));
  float sunward=-dot(V.xz,L.xz)*rsqrt(max(.025,dot(V.xz,V.xz)*dot(L.xz,L.xz)));
  float skylight=smoothstep(-.45,.97,sunward)*(1.-smoothstep(.5,.95,abs(V.y)));
  sigT += uAerate.z * aer + 12.0 * silt;
  float3 body;
  float3 Tr = refract(-V, N, 1.0 / 1.333);
  {
    float hC = max(s.P.y - sbBed(s.P.xz), 0.0);
    float ty = max(-Tr.y, 0.12);
    float3 Pb = s.P + Tr * (hC / ty);
    float hB = max(s.P.y - sbBed(Pb.xz), 0.0);
    Pb = s.P + Tr * (hB / ty);
    float sPath = length(Pb - s.P);
    opticalDepth=lerp(opticalDepth,min(opticalDepth,sPath),thinSheet);
    float3 Lbed = (float3)(-1.0);
    float nearW = smoothstep(-6.0, -4.5, shoreZ);
    if (nearW > 0.0) {
      float rb = clamp(hB * 0.22, 0.0015, 0.03);
      float3 b0 = screenBed(Pb);
      if (b0.x >= 0.0) {
        float3 b1 = screenBed(Pb + float3(rb, 0.0, 0.5 * rb));
        float3 b2 = screenBed(Pb - float3(0.5 * rb, 0.0, rb));
        float3 acc = b0; float n = 1.0;
        if (b1.x >= 0.0) { acc += b1; n += 1.0; }
        if (b2.x >= 0.0) { acc += b2; n += 1.0; }
        Lbed = acc / n;
      } else if (dScene > s.viewZ) {
        Lbed = waterSceneColor.SampleLevel(smpLinearClamp, suv, 0.0).rgb;
      }
    }
    float3 T = exp(-(sigT + uCrestShade.w * crest.w * crest.w * crest.w) * sPath);
    float3 Lan = T.g > 0.004 ? bedRadiance(Pb,s.P.y-Pb.y,sigT,shoreZ) : (float3)(0.0);
    if (Lbed.x < 0.0) Lbed = Lan; else Lbed = lerp(Lan, Lbed, nearW);
    float fw = crest.w;
    float3 top = lerp(uFaceThick.rgb, uFaceGlow.rgb, smoothstep(0.1, 0.9, crest.y));
    if(fw>.001){
      float level=clamp(crest.x,0.,1.);
      float roll=level-.38;
      float2 wall=float2(beachX-.14*frame.time-.63*roll*roll+.11*shoreZ,
                     s.P.y-.23*frame.time-.37*shoreZ-.37*level);
      float flutes=sb_gnoised(wall*float2(4.2,3.1)+shoreZ*.71).x;
      float flow=sb_gnoised(wall*float2(23.,10.8)+float2(.93,.53)*flutes).x;
      float lace=smoothstep(.06,.64,.57*flutes+flow);
      float height=smoothstep(.03,.58,s.P.y-0.);
      float pitch=smoothstep(.03,.86,crest.y+.17*flutes);
      float crown=1.-smoothstep(.05,.72,level-.059*flow);
      float thin=height*crown*(.49+.51*pitch);
      float bend=clamp(-dot(N,L),0.,1.);
      float toward=.32+.68*skylight;
      float sunlight=clamp(.19*uSunDir.y+.68*toward+.34*bend,0.,1.);
      float lipShade=sunPath.y;
      float optical=max(.016,sunPath.x*(1.+.24*flutes)+.12+.92*level*level
                        +.34*crown*(1.-pitch)-.13*thin);
      float3 tr=exp(-optical*(uWaterAtten*1.94+float3(.72,.50,.54)+1.62*aer));
      float air=clamp(.54*aer+.46*s.foam+.38*lace*sunPath.z,0.,1.);
      float3 inner=lerp(float3(.013,.083,.118),uFaceThick.rgb,.38+.27*height);
      inner*=.64+.36*max(dot(N,L),0.)+.12*flow;
      float3 direct=uSunColor*float3(.057,.218,.249)*sunlight;
      direct*=max(.03,.42+.87*thin+.26*flutes+.15*flow);
      float3 scattered=float3(.086,.142,.152)*(.49+.54*sunlight)*air;
      float beam=smoothstep(.09,.67,.49*flutes+.57*flow+.34*bend);
      direct+=uSunColor*float3(.089,.121,.107)*beam*thin*(.28+.72*toward);
      top=inner+tr*(direct+scattered)*uOptics.z;
      top*=lerp(float3(.82,.89,.94),(float3)(1.),thin);
      top*=lerp((float3)(1.),float3(.38,.58,.69),lipShade);
      top+=tr*float3(.036,.061,.068)*air;
    }
    float3 faceIn = top * max(1.0 - uFaceSig.rgb * crest.x * crest.x, (float3)(0.15));
    float3 LinF = lerp(Lin, faceIn, fw);
    LinF = lerp(float3(dot(LinF, float3(0.2126, 0.7152, 0.0722))), LinF, 1.0 - exp(-sPath * 2.5));
    float3 shade = lerp((float3)(1.0), uCrestShade.xyz, (1.0 - exp(-crest.z / uFaceSig.w)) * (1.0 - fw));
    float shadeBed=1.-(1.-foamShadow)*(1.-sunPath.y);
    Lbed*=lerp((float3)(1.),float3(.39,.54,.68),shadeBed);
    body = (Lbed * T + LinF * (1.0 - T)) * shade;
  }
  if(exitsBack) {
    float path=thick/max(NoV*.55+.45,.25);
    float3 T=exp(-sigT*path);
    float phase=.18+.82*pow(max(dot(-V,L),0.),5.);
    float3 scatter=lerp(Lin,uGlowTint*uOptics.z*.30*phase,.55);
    float3 behind=waterSceneColor.SampleLevel(smpLinearClamp,suv,0.).rgb;
    float3 sheet=behind*T+scatter*(1.-T);
    float confidence=smoothstep(.004,.055,thick)*(1.-smoothstep(.12,.65,path));
    confidence*=smoothstep(.01,.16,dScene-dBack);
    if(s.thickHint>0.) confidence=1.;
    float filmWindow=rimLight*(1.-sunPath.y)*exp(-1.6*sunPath.x);
    confidence*=1.-(.91-.81*filmWindow)*smoothstep(.12,.53,crest.w);
    body=lerp(body,sheet,confidence);
    opticalDepth=lerp(opticalDepth,min(opticalDepth,thick),confidence);
  }
  float skyLum = dot(skyAmbient(N), float3(0.2126, 0.7152, 0.0722));
  float3 lit = uSunColor * 0.25 + float3(skyLum);
  thick=opticalDepth;
  float dW = s.P.y - sbBed(s.P.xz);
  float swFilm = smoothstep(-1.8, -0.6, shoreZ) * (1.0 - smoothstep(0.02, 0.25, dW));
  float milkAmt = max(clamp(s.milk * uAerate.y, 0.0, 1.0), uAerate.x * aer);
  milkAmt = max(milkAmt, uMilkBase * swFilm);
  body*=lerp((float3)1.,float3(.52,.70,.81),smoothstep(.06,.62,crest.z)*crest.w);
  milkAmt *= 1.0 - crest.w;
  float toe = smoothstep(uToe.w, uToe.w + 0.9, s.turb) * smoothstep(0.04, 0.1, dW) * (1.0 - crest.w);
  milkAmt *= 1.0 - 0.6 * toe;
  body = lerp(body, uMurk.rgb, clamp(s.murk * uMurk.w, 0.0, 1.0) * (1.0 - crest.w));
  body = lerp(body, uSilt.rgb * lit * 0.5, silt * (1.0 - exp(-thick * 25.0)));
  body = lerp(body, uMilkColor * lit * 0.5, milkAmt * (1.0 - exp(-thick * 7.0)));
  body = lerp(body, uToe.rgb, 0.7 * toe);
  body = lerp(body, uFoamShade.rgb, clamp(s.under, 0.0, 1.0) * uFoamShade.w);
  float mute=(1.-clearSheet)*clamp(.75*aer+.43*s.under+.26*silt,0.,1.);
  refl*=1.-uFilm.z*s.film*mute;
  float swS = clamp(s.swash, 0.0, 1.0) * uSwashRefl.x;
  swS*=mute;
  refl = lerp(refl, float3(dot(refl, float3(0.2126, 0.7152, 0.0722))) * float3(1.04, 1.0, 0.92), swS) * (1.0 - uSwashRefl.y * swS);
  float nearWater=1.-smoothstep(12.,42.,s.viewZ);
  float shore=nearWater*smoothstep(-7.,-.25,shoreZ);
  body*=lerp((float3)(1.),float3(.79,.89,.98),shore*mute);
  sunSpec*=lerp(.49,.24,shore*mute)*(1.-.91*foamShadow);
  refl*=1.-.12*shore*mute;
  float arch=nearWater*crest.w*smoothstep(.14,.74,crest.y);
  float horizon=dot(reflect(-V,N),float3(0.,1.,0.));
  float skyStrip=smoothstep(-.07,.08,horizon)*(1.-smoothstep(.1,.43,horizon));
  refl+=float3(.66,.81,.90)*skyStrip*arch*F*.42;
  sunSpec*=(1.+.51*arch)*(1.-.91*sunPath.y)*(1.-.70*smoothstep(.04,.45,crest.z));
  // r_waterReflections off
  F *= mat.reflectionStrength;
  refl *= mat.reflectionStrength;
  float3 col = body * (1.0 - F) + refl + shadow*sunSpec;
  float3 fc = shadeFoam(normalize(lerp(N, float3(0.0, 1.0, 0.0), 0.3)), s.foamDense,uSunDir);
  float dns = clamp(s.foamDense, 0.0, 1.0);
  fc = lerp(lerp(fc, body, 0.12), fc, dns) * lerp(0.82, 1.1, dns);
  float wrapSky=clamp(.24+.56*N.y+.21*dot(N,uSunDir)+.11*sunSpec.g,0.,1.);
  fc*=lerp(float3(.56,.69,.80),float3(1.08,1.065,1.05),wrapSky);
  fc*=lerp((float3)(1.),float3(.48,.61,.73),max(sunPath.y,smoothstep(.035,.45,crest.z)));
  fc*=1.-.12*(1.-wrapSky)*dns;
  col = lerp(col, fc, clamp(s.foam, 0.0, 1.0));
  return col;
}
float2 sbRotate(float2 p,float a) { return float2(dot(p,float2(cos(a),sin(a))),dot(p,float2(-sin(a),cos(a)))); }
float2 rippleGrad(float2 p, float t, float dist, float strength) {
  float2 g = (float2)(0.0);
  float px = max(dist * (2.*frame.invResolution.y/abs(frame.proj[1][1])), 0.5 * max(length(fwidth(p)), 1e-5));
  float L = 1.6;
  for (int i = 0; i < 6; i++) {
    float keep = smoothstep(px * 3.0, px * 9.0, L);
    if (keep > 0.0) {
      float2 q = sbRotate(p,float(i)*1.93) / L;
      float c = sqrt(G_ACC * L / 6.2831);
      q += sbRotate(frame.windDir,float(i)*1.93) * t * c / L * 0.7;
      float3 n = sb_gnoised(q + float(i) * 17.3);
      g += n.yz * 0.075 * keep;
    }
    L *= 0.48;
  }
  return g * strength;
}
float3 filmRipple(float2 p, float t, float px, float depth, out float2 ridgeDir) {
  float2 d0=normalize(float2(.18,1.)),d1=normalize(float2(-.43,.90)),d2=normalize(float2(.94,.34));
  float warp=1.68*sb_gnoise(p*1.7)+.95*sb_gnoise(p*6.14);
  p+=float2(.049,.022)*sb_gnoise(p.yx*3.8+12.5);
  float a=dot(p,d0)*44.9-t*14.8+warp;
  float b=dot(p,d1)*89.8-t*27.1+.6*sb_gnoise(p*2.3+7.1);
  float c=dot(p,d2)*157.1-t*43.7-warp;
  float2 g=d0*(.030*sin(a))*(1.-smoothstep(.006,.024,px))
    +d1*(.018*sin(b))*(1.-smoothstep(.003,.012,px))
    +d2*(.009*sin(c))*(1.-smoothstep(.0018,.007,px));
  if(depth < .017) {
    float2 thin=d0*(.015*sin(dot(p,d0)*56.+t*5.6+1.4*warp))*(1.-smoothstep(.005,.020,px))
             +d1*(.010*sin(dot(p,d1)*94.+t*7.8-warp))*(1.-smoothstep(.003,.012,px));
    g=lerp(thin,g,smoothstep(.004,.017,depth));
  }
  ridgeDir=d0;
  return float3(g,0.);
}
float pawFbm(float2 p, float fz, int oct) {
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 5; i++) {
    if (i >= oct) break;
    s += a * sb_gnoise(p) * (1.0 - smoothstep(0.25, 0.5, fz));
    p = mul(p,float2x2(1.6, 1.2, -1.2, 1.6)); a *= 0.5; fz *= 2.0;
  }
  return s;
}
float catsPaw(float2 xz, float t, float fp) {
  float2 q = xz * float2(0.055, 0.16);
  float a = pawFbm(q + float2(0.021, -0.12) * t, fp * 0.16, 4);
  float b = pawFbm(q * 1.7 + float2(-0.05, -0.2) * t + 11.3, fp * 0.27, 3);
  float f = 0.5 + 0.8 * (0.62 * a + 0.38 * b);

  float D = max(4.1 - xz.y, 1.0);
  float r = xz.x / (0.72 * D);
  float lane = clamp(0.45 * sb_gnoise(float2(xz.x * 0.013 + 0.37, xz.y * 0.009 - 1.3)), -0.5, 0.5);
  float u = lerp(clamp(r, -0.5, 0.5), lane, smoothstep(0.6, 1.6, abs(r)));
  float lr = 1.0 - 1.1 * u;
  return lerp(1.0, clamp(f, 0.15, 1.6) * lr, 1.);
}
float facetNoise(float2 xz, float t) {

  float2 rel = xz - frame.cameraPos.xz;
  float D = max(length(rel), 0.5);
  float2 q0 = float2(atan2(rel.x, -rel.y), -D - 0.9 * t);
  float pa = max(max(abs(ddx(q0.x)), abs(ddy(q0.x))), 1e-6);
  pa = min(pa, 0.01);
  float pz = max(abs(ddy(D)), abs(ddx(D)));
  float lz = log2(max(pz * (uSeaTune6.z*min(frame.resolution.x,frame.resolution.y)/1080.), 1e-4));
  float l0 = floor(lz), f = lz - l0;
  float2 s0 = float2(pa * (uSeaTune6.w*min(frame.resolution.x,frame.resolution.y)/1080.), exp2(l0)), s1 = float2(pa * (uSeaTune6.w*min(frame.resolution.x,frame.resolution.y)/1080.), exp2(l0 + 1.0));
  const float2x2 FSH = float2x2(0.955, -0.296, 0.296, 0.955);
  float n0 = sb_vnoise3(float3(mul(q0/s0,FSH), t * 2.5)) - 0.5;
  float n1 = sb_vnoise3(float3(mul(q0/s1,transpose(FSH)) + float2(17.0, 31.0), t * 2.5 + 7.3)) - 0.5;
  return (n0 * (1.0 - f) + n1 * f) / sqrt(max((1.0 - f) * (1.0 - f) + f * f, 1e-3)) * 5.5;
}
float3 shoreBreakSurface(float3 P,float3 N,float3 V,float2 pixel,float2 flowUV,float turb,
    float4 foam,float4 crest,float4 swash,float depth,float wIn,float keep,float shoreZ,
    float2 sig2,float chopW,float shadow,float crestFoam,float edgeCoverage,
    float2 bankDir,float4 section,float4 sunPath) {
  // Evaluate the deployed Explore material in the local beach basis.
  float2 tangentX=shoreTangent(bankDir);
  float3 beachP=float3(section.w,P.y,shoreZ);
  float2 localFlow=beachP.xz+float2(dot(flowUV-P.xz,tangentX),dot(flowUV-P.xz,bankDir));
  float spilling=section.x,crestOffset=section.y,settled=section.z;
  float2 surfSlope=0.;
  float dist=-mul(float4(P.x,P.y+frame.seaLevel,P.z,1.),frame.view).z;
  float pxFoot=max(length(fwidth(P.xz)),1.e-4);
  float crestProx=crest.w*exp(-crest.x*crest.x/.05)*smoothstep(.03,.12,P.y);
  float2 uv=sweUV(P.xz), e=uSweTexel;
  float2 g=0.;
  if(wIn>0.) {
  float wE=uSweView.SampleLevel(smpLinearClamp,uv+float2(e.x,0.),0.).w;
  float wW=uSweView.SampleLevel(smpLinearClamp,uv-float2(e.x,0.),0.).w;
  float wN=uSweView.SampleLevel(smpLinearClamp,uv+float2(0.,e.y),0.).w;
  float wS=uSweView.SampleLevel(smpLinearClamp,uv-float2(0.,e.y),0.).w;
  float2 gs=.35*wIn*float2(wE-wW,wN-wS)/(2.*shoreGrid.domain.z);
  surfSlope=gs/.35;
  g=gs*min(1.,.3/max(length(gs),1.e-5))*smoothstep(.3,.7,N.y);
  }
  float shallowCalm = smoothstep(0.02, 0.5, depth);
  float rw = 1.0 - chopW;
  rw=max(rw,.62*smoothstep(.06,.96,turb)*wIn);
  float swashCoverage=wIn;
  float film = swashCoverage * (1.0 - smoothstep(0.04, 0.14, depth)) * (1.0 - smoothstep(0.3, 0.8, foam.y));
  float rippleStrength = (0.7 * lerp(0.35, 1.0, shallowCalm) + turb * 0.6) * rw * (1.0 - film) * smoothstep(0.3, 0.7, N.y);
  float2 rp = lerp(P.xz, flowUV, swashCoverage * (1.0 - shallowCalm * 0.5));
  if (rippleStrength > 0.0) g += rippleGrad(rp, frame.time, dist, rippleStrength);
  float ridge = 0.0; float2 ridgeDir = float2(0.0, 1.0);
  if (film > 0.0 && pxFoot<.024) { float3 fr = filmRipple(
      float2(dot(rp,tangentX),dot(rp,bankDir)),frame.time,pxFoot,depth,ridgeDir);
    fr.xy=tangentX*fr.x+bankDir*fr.y;
    ridgeDir=tangentX*ridgeDir.x+bankDir*ridgeDir.y;
    fr*=smoothstep(.0005,.006,depth);
    g += film * uFilm.x * fr.xy; ridge = film * fr.z; }
  sig2 += float2(0.0025 + turb * 0.01 * (1.0 - 0.8 * film)) * rw + uFilm.w * ridge;
  float offshore=(1.-smoothstep(-7.1,-3.9,shoreZ))*smoothstep(-23.,-14.,shoreZ)
    *(1.-smoothstep(.028,.10,pxFoot))*smoothstep(.42,.9,N.y);
  if(offshore>.001){
    float2 drift=P.xz+float2(.17,-.49)*frame.time;
    float3 cap=sb_gnoised(drift*float2(2.6,3.9));
    float3 crossSea=sb_gnoised(P.zx*float2(6.7,9.7)+float2(2.41,.98)*frame.time+cap.x*.76);
    float thin=1.-smoothstep(.012,.046,pxFoot);
    g+=offshore*(.044*cap.yz+.033*crossSea.zy*thin);
    sig2+=float2(offshore*.0013*(1.-thin));
  }
  N = normalize(N - float3(g.x, 0.0, g.y));
  float3 vRaft=(float3)(0.);
  if(shoreZ> -5.85 && shoreZ<6. && wIn>.001){
    float2 st=uv;
    float keep=wIn;
    float4 state=uSweView.SampleLevel(smpLinearClamp,st,0.);
    float2 mass=uSweFoam.SampleLevel(smpLinearClamp,st,0.).rg;
    float cap=smoothstep(.09,1.19,mass.x+.15*mass.y)
       *smoothstep(.007,.061,state.x)*keep;
    float ao=0.,sunMask=0.;
    if(cap>.01 || (shoreZ> -3.8 && state.x>.003 && state.x<.32)){
      float2 d=frame.sunDir.xz/(shoreGrid.domain.z*shoreGrid.domain.w)*.055;
      float a=uSweView.SampleLevel(smpLinearClamp,st+d,0.).w-state.w;
      float b=uSweView.SampleLevel(smpLinearClamp,st-d,0.).w-state.w;
      float c=uSweView.SampleLevel(smpLinearClamp,st+d*2.7,0.).w-state.w;
      float wall=max(a-frame.sunDir.y*.055,c-frame.sunDir.y*.1485);
      if(wall>-.023){
        float air=uSweFoam.SampleLevel(smpLinearClamp,st+d,0.).r;
        sunMask=smoothstep(-.023,.029,wall)*smoothstep(.08,.78,air)*keep;
      }
      ao=.55*smoothstep(-.040,.032,wall)+.45*smoothstep(.001,.047,a+b);
    }
    vRaft=float3(cap,ao,sunMask);
  }
  N.xz=float2(dot(N.xz,tangentX),dot(N.xz,bankDir));
    if(spilling>.001){
      float wake=smoothstep(.052,.32,abs(crestOffset));
      float2 adv=float2(beachP.x+.17*beachP.z,beachP.z-.29*frame.time)+float2(.28,-.5)*crestOffset;
      float wash=sb_gnoise(adv*float2(3.9,2.7));
      float torn=sb_gnoise(adv*float2(10.1,7.4)+1.6*wash);
      spilling*=1.-wake*(1.-smoothstep(-.14,.46,wash+.57*torn))*.94;
    }
  float roll=smoothstep(.18,.96,length(surfSlope))*(1.-crest.w)
    *smoothstep(.015,.108,depth)*smoothstep(-3.3,-1.44,beachP.z)
    *smoothstep(.05,.71,turb+.71*foam.x);
  if(roll>.001){
    float2 r=float2(beachP.x+.36*(localFlow.x-beachP.x),beachP.z-beachP.y-.94*frame.time);
    float curl=sb_gnoised(r*float2(5.7,7.4)).x;
    float3 swirl=sb_gnoised(r*float2(19.,21.)+.96*curl);
    float3 froth=sb_gnoised(r*58.+.84*swirl.x+1.17*curl);
    float fizz=1.-smoothstep(.004,.019,pxFoot);
    float air=smoothstep(-.41,.54,.54*curl+.62*swirl.x+.4*fizz*froth.x);
    foam.xy=max(foam.xy,float2(.32+.66*air,.49+.45*air)*roll);
    N=normalize(N+roll*float3(swirl.y,froth.y*fizz,swirl.z)*.153);
  }
  float resolved=1.-smoothstep(.012,.065,pxFoot);
  float brokenCap=spilling*settled;
  spilling*=1.-settled;
  float faceDetail=max(crest.w*(1.-settled),spilling)*resolved;
  if(faceDetail>.001){
    float h=clamp(crest.x,0.,1.);
    float back=1.-smoothstep(-.13,.015,crestOffset);
    float travel=back*min(crestOffset,0.);
    float across=.87*clamp(crestOffset,-1.0,.64);
    float along=.55*h-.43*beachP.y+.072*beachP.z+across+.30*travel-1.03*back*h;
    float shelter=smoothstep(-.65,-.02,crestOffset);
    faceDetail*=lerp(.51,1.,shelter);
    float side=beachP.x-.17*frame.time;
    float drift=sb_gnoised(float2(side*2.6,along*2.3+frame.time*.68)).x;
    float shear=sb_gnoised(float2(side*1.67+.48*drift,along*1.86+.52*frame.time)).x;
    float turn=h-.41+.18*shear;
    float sweep=crest.y*(.092*drift+.135*shear);
    float2 q=float2(side+.13*beachP.z+.18*travel*drift-(.76+.58*drift)*turn*turn
                  +.058*drift+.13*shear*(h-.04),
                along+.66*frame.time+.064*drift+.11*shear);
    float2 streams=float2(q.x+.043*drift+.16*shear*turn+sweep*turn,
                      q.y+sweep*(.46-h));
    float cut=smoothstep(-.56,.46,drift-.53*shear);
    float fold=sb_gnoised(q*float2(4.8,4.1)).x;
    float3 ridges=sb_gnoised(streams*float2(13.4,6.9)+float2(fold*.65,.41*drift));
    float3 ripple=sb_gnoised(streams*float2(51.,17.8)+float2(fold*1.38+1.07*ridges.x,1.07*drift));
    float3 wrinkles=sb_gnoised(streams*float2(151.,57.)+float2(.96*ripple.x+1.17*fold,ridges.x));
    float cap=1.-smoothstep(.04,.31,h);
    float foot=smoothstep(.48,.92,h);
    float strand=ridges.x+.72*ripple.x+.30*fold;
    float rim=(.093+1.08*cap+.11*foot)*(.5+.5*crest.y);
    float fleck=smoothstep(.30,.68,strand)+.68*smoothstep(.41,.83,-strand);
    float3 T=normalize(float3(1.,.0,.0)-N*N.x+float3(0.,.0001,.0));
    float fine=1.-smoothstep(.005,.022,pxFoot);
    float micro=1.-smoothstep(.0012,.0058,pxFoot);
    float choppy=smoothstep(-.41,.47,drift+.68*shear+fold*.51);
    float facet=faceDetail*(.69+.51*choppy+.16*cap);
    float3 chop=sb_gnoised(float2(beachP.x-.092*frame.time,.73*beachP.y-.43*beachP.z-.39*frame.time)*float2(8.6,18.)+.58*fold);
    N=normalize(N+faceDetail*(.027+.044*cut)*(T*chop.y+cross(N,T)*chop.z));
    N=normalize(N+facet*(T*(ridges.y*.114+.09*fine*ripple.y+.052*micro*wrinkles.y)
      +cross(N,T)*(.073*ridges.z+.108*fold+.067*fine*ripple.z+.047*micro*wrinkles.z)));
    float froth=faceDetail*rim*fleck*(.55+.45*fine);
    float glaze=smoothstep(.26,.97,ripple.x+.58*ridges.x+.28*fold);
    float threads=smoothstep(.30,.74,wrinkles.x+.32*ridges.x-.52*ripple.x);
    froth+=faceDetail*(glaze*(.085+.21*cap)*fine
      +threads*(.145+.36*cap+.13*foot)*micro);
    float strandMask=smoothstep(-.36,.52,drift+.68*fold);
    float veins=smoothstep(.33,.76,abs(.73*ripple.x+.53*ridges.x+.39*fold));
    froth+=veins*faceDetail*fine*(.095+.47*cap+.17*foot);
    froth*=.49+.58*strandMask;
    float streak=1.-smoothstep(.018,.117,abs(ripple.x+.39*ridges.x+.27*wrinkles.x*micro));
    float suction=(1.-smoothstep(.26,.87,h))*crest.y*faceDetail;
    float vein=ripple.x+.36*ridges.x+.15*wrinkles.x*micro;
    float filament=1.-smoothstep(.018,.076+min(.19,pxFoot*15.),abs(vein-.24));
    float carried=smoothstep(.05,.55,.61*drift+.44*fold+.29*wrinkles.x*micro);
    froth+=faceDetail*fine*filament*carried*(.51+.53*cap+.28*foot);
    froth+=streak*strandMask*fine*suction*.78;
    float flutter=faceDetail*(.022+.053*choppy)*(.41+.59*cap);
    float2 skew=float2(wrinkles.z,-wrinkles.y)*micro+.54*float2(ripple.z,-ripple.y)*fine;
    N=normalize(N+T*((.093*micro*wrinkles.y+.095*fold)*suction+flutter*skew.x)
                +cross(N,T)*flutter*skew.y);
    sig2+=(float2)(.004*suction*(fine-micro)+.6*flutter*flutter*(1.-micro));
    foam.xy=max(foam.xy,min((float2)(1.),froth*float2(.83,.68)));
    float roil=.57*fold+.88*ridges.x+.66*ripple.x*fine+.45*wrinkles.x*micro;
    float wisps=spilling*(.51+.49*shelter)*(.18+.82*smoothstep(-.52,.46,roil));
    float filaments=smoothstep(.16,.62,abs(ridges.x+.36*fold))*streak;
    float2 arc=streams*float2(19.8,6.1)+float2(.99*fold+.64*ridges.x,.31*ripple.x);
    float arcD=membraneDistance(arc);
    float ribbing=1.-smoothstep(.015,.058+min(.096,pxFoot*8.),arcD);
    float lace=faceDetail*fine*ribbing*smoothstep(-.19,.61,roil+.37*drift);
    float strandLight=(.085+.47*strandMask)*filaments*fine*faceDetail*crest.y;
    strandLight+=lace*(.24+.61*cap+.13*foot);
    foam.xy=max(foam.xy,float2(strandLight,.42*strandLight));
    float2 strands=float2(wisps,spilling*(.29+.30*strandMask));
    foam.xy=max(foam.xy,lerp(spilling*float2(.36,.31),strands,resolved));
    N=normalize(N+T*spilling*.16*roil*resolved);
  }else if(spilling>0.){
    foam.xy=max(foam.xy,spilling*float2(.36,.31));
  }
  if(brokenCap>.001){
    float2 wash=lerp(beachP.xz,localFlow,.63)+float2(-.093,-.57)*frame.time;
    float2 uv=wash*float2(5.1,6.7);
    float2 curl=float2(sb_gnoise(uv),sb_gnoise(uv+float2(12.41,21.17)));
    float bead=sb_gnoise(uv*2.72+curl*1.41);
    float rim=membraneDistance(uv*2.72+curl*1.41);
    float flecks=1.-smoothstep(.013,.088+min(.09,pxFoot*4.),rim);
    float holes=smoothstep(-.46,.57,curl.x+.65*curl.y+.56*bead);
    float pocketsWide=sb_gnoise(wash*float2(2.55,2.92)+curl*.61);
    float mass=lerp(.21+.52*smoothstep(-.34,.48,pocketsWide+.32*bead),.14+.75*holes+.16*flecks,resolved);
    foam.xy=max(foam.xy,brokenCap*float2(mass,.38+.34*holes+.21*flecks));
    N=normalize(N+float3(curl.x,bead,curl.y)*(.19*brokenCap*resolved));
  }
  WIn s;
  s.P = P; s.N = N; s.V = V; s.viewZ = dist; s.thickHint = -1.0;
  float2 current=float2(dot(swash.yz,tangentX),dot(swash.yz,bankDir))*wIn;
  float retreat=smoothstep(.028,.47,-current.y)*(1.-crest.w)
      *smoothstep(-5.4,-2.92,beachP.z)*(1.-smoothstep(.31,.81,depth));
  float remain=1.;
  if(retreat>.001){
    float2 stream=lerp(beachP.xz,localFlow,.55);
    float2 q=float2(stream.x+.21*stream.y,stream.y+.14*frame.time);
    float pool=raftNoise(q*float2(.41,.54)).x;
    float tongue=raftNoise(q*float2(1.87,.86)+float2(1.5*pool,-.73*pool)).x;
    float rip=raftNoise(stream*float2(6.7,3.4)+float2(1.1*tongue,1.67*pool)).x;
    float holes=smoothstep(-.51,.47,.81*pool+.63*tongue+.36*rip-.08);
    remain=1.-retreat*holes*.94;
    foam.xy*=float2(remain,.34+.66*remain);
  }
  float2 loc=lerp(beachP.xz,localFlow,.64)+float2(-.21,-.79)*beachP.y;
  float cellSize=max(pxFoot,.44*length(fwidth(loc)));
  float massCap=vRaft.x*(1.-smoothstep(.012,.086,pxFoot))*(1.-crest.w)*remain;
  float supported=massCap*smoothstep(-3.8,-2.,beachP.z)*(1.-chopW);
  float head=max(0.,depth-swash.x);
  float stack=supported*smoothstep(.002,.035,head);
  float bank=stack*(.055+.945*smoothstep(.022,.41,foam.x));
  foam.x+=bank*(1.-foam.x)*.49;
  foam.y=lerp(foam.y,.83,bank*.43);
  float raised=0.;
  float cavity=0.;
  float pores=(1.-smoothstep(.007,.032,pxFoot))*smoothstep(.13,.52,foam.x);
  pores*=smoothstep(-5.2,-4.46,beachP.z);
  if(pores>.002){
    float3 tuft=sb_gnoised(loc*float2(13.1,17.3));
    float curl=tuft.x;
    float speck=sb_gnoise(loc*63.8+float2(.42,-.31)*frame.time+1.27*curl);
    float films=smoothstep(.06,.54,speck+.36*curl);
    raised=massCap*pores*smoothstep(-.55,.24,curl+.42*speck);
    raised=lerp(raised,bank,.38*bank);
    cavity=raised*(.52*films+.33*smoothstep(-.64,.13,-curl));
    foam.x=lerp(foam.x,1.,(.55+.18*films)*raised);
    foam.x*=1.-pores*(.64-.24*raised)*films;
    s.N=normalize(s.N+float3(tuft.y,0.,tuft.z)*(.24*raised));
    foam.y=lerp(foam.y,1.,.78*raised)*(1.-pores*.34*films);
    float small=pores*(1.-smoothstep(.0014,.006,cellSize));
    if(small>.002){
      float2 cellUV=loc*113.+float2(.66*curl,.32*speck);
      float3 cells=sb_worley(cellUV);
      float2 roundness=(float2)(.5);
      float radius=.11+.26*frac(8.7*cells.z);
      float aa=clamp(96.*cellSize,.036,.31);
      float ring=1.-smoothstep(.025,.079+aa,abs(cells.x-radius));
      float openCell=1.-smoothstep(radius-aa,radius+aa,cells.x);
      float activeFoam=small*(.61+.39*smoothstep(.12,.8,turb))*(.81+.19*speck);
      float grit=1.-smoothstep(.0005,.0026,cellSize);
      float3 fizz=sb_gnoised(2.71*cellUV+float2(.1,-.19)*frame.time);
      float froth=clamp(.60+.36*ring+.45*grit*fizz.x-.43*openCell,0.,1.);
      foam.x=clamp(foam.x+activeFoam*(froth-.57),0.,1.);
      foam.y=lerp(foam.y,froth,activeFoam);
      cavity+=activeFoam*(.34+.53*stack)*openCell;
      float3 normalShift=float3(fizz.y,0.,fizz.z)*(.26*grit)
          +float3(roundness.x,-.18,roundness.y)*(.44*ring-.14*openCell);
      s.N=normalize(s.N+activeFoam*normalShift);
    }
  }
  s.N.xz=tangentX*s.N.x+bankDir*s.N.z;
  s.foam = foam.x; s.foamDense = foam.y; s.turb = turb * (1.0 - 0.8 * film); s.film = film;
  s.crest = clamp(max(crestFoam * 1.5 + smoothstep(0.1, 0.6, P.y) * 0.6, crestProx), 0.0, 1.0);
  s.rough = 0.05;
  float4 fmS = wIn * uSweFoam.SampleLevel(smpLinearClamp, sweUV(P.xz), 0.0);
  float clearW = keep;
  fmS*=remain*(1.-.83*foam.z);
  if(beachP.z< -3.35){
    float fringe=beachP.z< -6.5 ? 0. : smoothstep(-6.0,-3.35,beachP.z+.32*sb_gnoise(beachP.xz*.93));
    fmS*=fringe;
    s.turb*=fringe;
  }
  float deepW = smoothstep(0.2, 0.5, depth);
  s.milk = fmS.a * clearW * (1.0 - deepW);
  s.murk = fmS.a * deepW * clearW;
  float spd = length(swash.yz)*wIn;
  s.silt = smoothstep(0.35, 1.3, spd) * smoothstep(0.015, 0.06, depth) * keep;
  s.swash = wIn * (1.0 - smoothstep(0.06, 0.25, depth)) * clearW * (1.0 - crest.w);
  s.aer = (smoothstep(0.05, 0.8, fmS.r) * 0.7 + smoothstep(0.8, 2.0, fmS.b) * 0.35 * smoothstep(0.06, 0.2, depth)) * clearW;
  s.under = smoothstep(0.2, 0.9, fmS.r) * clearW;
  float airDepth=smoothstep(.002,.035,depth);
  s.under*=airDepth;s.aer*=airDepth;
  s.foam*=smoothstep(.0015,.010,depth);
  float paw=catsPaw(P.xz,frame.time,pxFoot);
  float tilt=0.;
  if(V.y<uSeaTune2.z && shoreZ< -9.) {
    float fnz=clamp(facetNoise(P.xz,frame.time),-2.5,2.5);
    float threshold=1.3-.45*clamp(paw-1.,-1.,1.);
    tilt=(.075*.6*fnz+.25*smoothstep(threshold,threshold+.4,fnz))*(1.-smoothstep(-22.,-9.,shoreZ));
  }
  float bubbly=clamp(.62*s.foam+.41*s.foamDense+.42*s.aer,0.,1.);
  sig2+=float2(.005,.008)*bubbly*(1.-.74*film);
  float foamShadow=vRaft.z*(1.-smoothstep(.014,.09,pxFoot))*(1.-crest.w)*remain;
  float3 col=shadeWaterFull(shoreZ,shadow,s,pixel,sig2,.068*clamp(paw,.3,1.8),crest,tilt,depth,foamShadow,sunPath,beachP.x);
  float lightCap=clamp(dot(s.N,frame.sunDir),0.,1.);
  float valley=vRaft.y*massCap+.23*(massCap-raised)*s.foam;
  float side=1.-smoothstep(.12,.82,lightCap);
  float shade=clamp(.85*valley+.78*side*raised+.66*cavity,0.,1.);
  col*=lerp((float3)(1.),float3(.44,.56,.68),shade*smoothstep(.0,.46,s.foam));
  if (ridge > 0.0) {
    float3 Hs = normalize(V + frame.sunDir);
    float2 hs = -Hs.xz / max(Hs.y, 0.2);
    float along = dot(hs, ridgeDir), across = abs(hs.x * ridgeDir.y - hs.y * ridgeDir.x);
    float on = (0.35 + 0.65 * exp(-across * across / 0.03)) * (1.0 - smoothstep(0.6, 1.0, abs(along)));
    col = lerp(col, col + uSunColor * .018, ridge * on * (1.0 - clamp(s.foam, 0.0, 1.0)));

    float mir = exp(-along * along / 0.02) * exp(-across * across / 0.012);
    float brk = smoothstep(0.45, 0.8, sb_vnoise(rp * 55.0 + float2(frame.time * 2.3, -frame.time * 1.7)));
    col += uSunColor * .4 * mir * brk * ridge * (1.0 - clamp(s.foam, 0.0, 1.0));

  }
  col*=lerp(float3(1,1,1),frame.skyIrradiance,frame.night);
  return lerp(waterSceneColor.SampleLevel(smpLinearClamp,pixel*frame.invResolution,0.).rgb,col,edgeCoverage);
}
