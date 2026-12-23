// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "tw_breaker.slang"
[[vk::binding(15,0)]] StructuredBuffer<float4> cells;
[[vk::binding(16,0)]] StructuredBuffer<BreakSlice> slices;
#include "tw_sb_sample.slang"
static const float4 uFoamLook=float4(10.5,.042,.30,1.);
static const float4 uFoamLook2=float4(6.,1.6,.45,.14);
#define uSweTexel (float2(1.,1.)/max(1.,shoreGrid.domain.w))

// lightStride: the light column's sample stride (1 = upstream's 8 steps; DinurdoJK
// distance LOD, beachCrest): the same 0..1.58 m column in 8 / stride steps.
float4 crestGeometry(ShoreSample q, float4 waveA, float4 waveB, float3 uSunDir, float2 xz, float t, float etaR, int lightStride, out float3 aux, out float3 faceNormal, out float spilling,out float crestOffset,out float4 sunPath) {
  spilling=crestOffset=0.;sunPath=0.;
  aux = float3(0.0, 1.0, 0.0); faceNormal=float3(0.0,1.0,0.0);
  int best = -1; float bestD = 2.5;
  for (int i = 0; i < 2; i++) {
    Brk b = i==0?q.a:q.b;
    if (b.str <= 0.0 || t < b.tb - 9.0 || t > b.ti + 0.6) continue;
    float dC = abs(xz.y - brkCrestZ(b, t));
    if (dC < bestD) { bestD = dC; best = i; }
  }
  if (best < 0) return (float4)(0.0);
  Brk b = best==0?q.a:q.b;
  float tn = brkTn(b, t);
  if (tn < -6.0 || tn > BRK_TEND) return (float4)(0.0);
  BrkStage g = sectionStage(b,tn);
  float2 A = brkApex(b, g, tn);
  crestOffset=xz.y-A.x;
  float birth=brkBirth(A.x,tn);
  float amp = birth * (1.0 - smoothstep(0.6, BRK_TEND, tn)) * b.str;
  float2 sh0 = brkShape(g, (xz.y - A.x) / b.s);
  float eta0 = sh0.x * b.s * amp * (1.0 - smoothstep(-1.0, 0.1, xz.y));
  aux.z = max(-sh0.y * amp * (1.0 - smoothstep(-1.0, 0.1, xz.y)), 0.0);
  float fd = 1.0 - smoothstep(-1.0, 0.1, xz.y);
  float ya = g.ya * b.s * amp * fd, yt = g.yt * b.s * amp * fd;
  eta0 = clamp(etaR, yt, ya);
  float sFace = clamp((ya - eta0) / max(ya - yt, 0.05), 0.0, 1.2);
  float tilt=0.;
  if(g.st>.12){
  float dzSlope=sh0.y*amp*fd;
  float crestTilt;
  {
  float zLeft=0.0,zRight=0.0;
  for(int n=0;n<2+0;n++){
    Brk nb=brkAt((best==0?waveA:waveB)+float4(0.,0.,(float(n)-.5)*.5,0.));
    float zc=nb.zI-b.c*(nb.ti-nb.D-b.ti);
    if(n==0)zLeft=zc;else zRight=zc;
  }
  crestTilt=clamp((zRight-zLeft)/.5,-.6,.6);
  }
  tilt=crestTilt*smoothstep(.12,.36,g.st);
  faceNormal=normalize(float3(crestTilt*dzSlope,1.0,-dzSlope));
  }
  float3 inWater=-refract(-uSunDir,float3(0.,1.,0.),1./1.333);
  float run=max(.035,tilt*inWater.x-inWater.z);
  float rise=inWater.y/run;
  float occ=0.,lightColumn=0.,last=0.;
  for(int k=lightStride;k<=8+0;k+=lightStride){
    float dz=.022*float(k*(k+1));
    float zk=xz.y-dz;
    float y=brkShape(g,(zk-A.x)/b.s).x*b.s*amp*(1.-smoothstep(-1.,.1,zk));
    float gap=y-eta0-rise*dz;
    occ=max(occ,gap);
    float halfStep=(dz-last)*.53*rise+.006;
    lightColumn+=(dz-last)*smoothstep(-halfStep,halfStep,gap);
    last=dz;
    if(eta0+rise*dz>ya+.025 && zk<=-1.)break;
  }
  float shadeLip=0.;
  float hitAge=(t-b.ti)/b.rs;
  float liveLip=smoothstep(BRK_TB,BRK_TE+.045,tn)*(1.-smoothstep(-.012,.19,hitAge));
  if(liveLip>0. && crestOffset>-.22 && crestOffset<2.25 && xz.y> -9.5){
    BrkLip lip=brkLip(b,t);
    float forward=max(.02,tilt*uSunDir.x-uSunDir.z)/max(.10,uSunDir.y);
    float lo=10.,hi=-10.;
    for(int j=0;j<5;j++){
      float u=.25*float(j);
      float2 point=brkLipCurve(lip,u).xy;
      float radius=.55*brkLipWidth(lip,u);
      float z=point.x-xz.y+forward*(point.y-eta0);
      lo=min(lo,z-radius);
      hi=max(hi,z+radius);
    }
    float width=.035+.072*max(lip.R.y-eta0,0.);
    shadeLip=liveLip*smoothstep(-width,width,min(-lo,hi))
             *smoothstep(.006,.16,lip.R.y-eta0)*smoothstep(.22,.74,b.style);
  }
  float horizon=(ya-eta0)*crestOffset/(.033+crestOffset*crestOffset);
  sunPath=float4(min(3.,lightColumn/run),shadeLip,liveLip*smoothstep(.12,.67,b.style),horizon);
  float retire=1.-smoothstep(.51,BRK_TEND,tn);
  float support=(1.0-smoothstep(1.45,2.48,bestD))*retire*b.str*birth;
  sunPath*=support;
  aux.z *= support;
  float xi = (xz.y - A.x) / b.s;
  if (xz.y > -9.0 && xz.y < 0.5 && tn > -1.6 && tn < 0.25 && xi > -0.3) {
    float ahead = (xi - g.lf) * b.s;
    float fa = smoothstep(-0.1, 0.1, ahead);
    float contact=tn;
    contact=(t-b.ti)/b.rs;
    float live = lerp(1.0 - smoothstep(-0.05, 0.25, contact), 0.85 * (1.0 - smoothstep(-0.45, -0.15, tn)), fa);
    aux.y = 1.0 - smoothstep(-0.3, 0.0, xi) * smoothstep(0.55, 0.1, ahead) * smoothstep(-1.6, -0.9, tn) * live;
  }
  aux.y=lerp(1.0,aux.y,support);
  float age=brkArrival(b,t)-brkWhitecapOnset(b);
  float impact=(t-b.ti)/b.rs;
  float loss=smoothstep(-.065,.235,impact);
  aux.x=smoothstep(-.035,.19,impact);
  float width=.064+.41*b.spill*smoothstep(.01,.54,age)+.73*loss;
  width*=1.+.28*sin(3.21*b.x+17.*b.seed+3.3*tn);
  float edge=1.-smoothstep(width*.3,width+.09,sFace);
  float shoulderFall=smoothstep(-.35-.21*loss,-.035-.12*loss,xi);
  shoulderFall*=1.-smoothstep(max(.08,g.lf*.64)+.06*loss,g.lf+.21+.29*loss,xi);
  float breakup=sin(4.1*b.x+31.*b.seed)*sin(8.7*b.x-7.2*b.seed+xi*3.);
  float waning=1.-smoothstep(.13,.70,impact+.095*loss*breakup);
  float aeration=.24+.76*smoothstep(-.62,.53,breakup+.34*loss);
  aeration=lerp(aeration,1.,smoothstep(.68,1.,b.spill)*(1.-smoothstep(.19,.48,b.style)));
  spilling=edge*shoulderFall*support*waning*aeration
    *max(.82*brkWhitecap(b,t),.94*loss);
  float overhang=smoothstep(-.34,-.15,tn)*(1.-smoothstep(.01,.24,tn));
  float hollow=overhang*smoothstep(.04,.35,sFace)*(1.-smoothstep(.12,.65,xi-g.lf));
  occ+=hollow*b.s*lerp(.038,.105,b.style);
  return float4(sFace, g.st*retire, occ*support, support);
}

bool beachFrame(float2 world, out ShoreSample q, out float4 wa, out float4 wb) {
    int side=int(shoreGrid.domain.w);
    int2 p=clamp(int2(sweUV(world)*side),0,side-1);
    float4 data=cells[p.y*side+p.x];
    if(data.y<0.) {
        q=(ShoreSample)0; wa=wb=float4(0,0,0,0);
        return false;
    }
    BreakSlice a=slices[int(data.y)], b=slices[int(data.z)];
    float2 ab=b.axis.xy-a.axis.xy;
    data.w=saturate(dot(world-a.axis.xy,ab)/max(dot(ab,ab),1.e-9));
    q=sampleBeach(data,world,wa,wb);
    return true;
}

// WaterSurface vertex stage. The ribbon and its supporting face share an
// analytic apex. Only the swash elevation is filtered on the flow grid.
float2 beachVertex(float2 world, float4 beach, float fft, inout float height) {
    float2 grad=shoreSlope(world);
    ShoreSample q;
    float4 wa,wb;
    if(beach.y>=1. || beach.w>=0. || !beachFrame(world,q,wa,wb)) return grad;
    float t=frame.time, z=q.xz.y;
    float3 p=brkProfile(q.a,z,t)+brkProfile(q.b,z,t);
    float4 dx=float4(0.,0.,.04,0.);
    float etaX=brkProfile(brkAt(wa+dx),z,t).x+brkProfile(brkAt(wb+dx),z,t).x;
    float2 d=q.n*p.y+shoreTangent(q.n)*((etaX-p.x)/.04);
    float2 uv=sweUV(world);
    float2 ex=float2(1.5*uSweTexel.x,0.), ez=ex.yx;
    float2 flow=float2(
        uSweView.SampleLevel(smpLinearClamp,uv+ex,0).w-uSweView.SampleLevel(smpLinearClamp,uv-ex,0).w,
        uSweView.SampleLevel(smpLinearClamp,uv+ez,0).w-uSweView.SampleLevel(smpLinearClamp,uv-ez,0).w
    )/(3.*shoreGrid.domain.z);
    d+=flow*(.6/max(.6,length(flow)));
    float4 profile=beach;
    profile.x=(uSweView.SampleLevel(smpLinearClamp,uv,0).w+p.x)*(1.-beach.y);
    height=shoreHeight(profile,fft);
    return lerp(d,grad,beach.y);
}

float4 beachCrest(float2 world, float eta, out float3 N, out float clear, out float2 dir, out float shoreZ,out float crestFoam,out float4 sunPath,out float4 section) {
    sunPath=section=0.;
    shoreZ=-10.; crestFoam=0.;
    N=float3(0,1,0); clear=1.; dir=float2(0,1);
    ShoreSample q;
    float4 wa,wb;
    if(!beachFrame(world,q,wa,wb)) return float4(0,0,0,0);
    dir=q.n;
    shoreZ=q.xz.y;
    crestFoam=brkCrestFoam(q.a,frame.time,brkProfile(q.a,shoreZ,frame.time).z)
             +brkCrestFoam(q.b,frame.time,brkProfile(q.b,shoreZ,frame.time).z);
    float3 aux, nf;
    float3 sun=float3(dot(shoreTangent(dir),frame.sunDir.xz),frame.sunDir.y,dot(dir,frame.sunDir.xz));
    // DinurdoJK (frame.shoreLod bit 2): fewer light-column steps once its first
    // 4.4 cm step spans under about 2 / 1 pixels.
    int lightStride=1;
    if((uint(frame.shoreLod)&2u)!=0u) {
        let footprint=length(frame.cameraPos-float3(world.x,frame.seaLevel+eta,world.y))
            *2./max(frame.resolution.y*abs(frame.proj[1][1]),1.);
        lightStride=footprint>.044 ? 4 : footprint>.022 ? 2 : 1;
    }
    float4 crest=crestGeometry(q,wa,wb,sun,q.xz,frame.time,eta,lightStride,aux,nf,section.x,section.y,sunPath);
    section.z=aux.x; section.w=q.xz.x;
    clear=aux.y;
    N.xz=nf.x*shoreTangent(dir)+nf.z*dir;
    N.y=nf.y;
    float faceSlope=max(aux.z,max(0.,dot(shoreSlope(world),-dir)));
    float shoulder=1.-smoothstep(.05,.80,crest.y);
    crest.w*=smoothstep(.62*.04+.021*shoulder,1.7*.25+.038*shoulder,faceSlope);
    return crest;
}
float foamHoles(float2 q, float2 t, float k) {
  float2 i = floor(q), f = frac(q);
  float acc = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    float2 g = float2(float(x), float(y));
    float3 hh = sb_hash32(i + g);
    float2 r = g + hh.xy - f;
    float a = dot(r, t);
    float d = sqrt(max(dot(r, r) - k * a * a, 0.0)) + 0.9 * hh.z;
    acc += exp(-d * 12.5);
  }
  return -0.08 * log(max(acc, 1e-30));
}
float laceWall(float2 q, float2 t, float k) {
  float2 i = floor(q), f = frac(q);
  float f1 = 8.0, f2 = 8.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    float2 g = float2(float(x), float(y));
    float2 r = g + sb_hash22(i + g) - f;
    float a = dot(r, t);
    float d = dot(r, r) - k * a * a;
    if (d < f1) { f2 = f1; f1 = d; } else if (d < f2) { f2 = d; }
  }
  return 0.5 * (sqrt(f2) - sqrt(f1));
}
struct FoamSet { float tear; float net; float grain; float clump; float wall; };
FoamSet foamSet(float2 p, float seed, float fp, float2 t, float an, float anL, bool tearOn, bool netOn, float wmul) {
  FoamSet s = {0.5, 0.0, 0.0, 0.0, 0.5};
  float2 pw = p + uFoamLook2.w * float2(sb_gnoise(p * 1.3 + float2(seed, 1.7)), sb_gnoise(p * 1.3 + float2(4.1 - seed, -2.3)));
  if (tearOn) {
    float2 q = pw * uFoamLook2.x;
    q += 0.6 * float2(sb_gnoise(q * 0.7 + float2(seed * 1.3, 0.0)), sb_gnoise(q * 0.7 + float2(5.2 - seed, 0.0)));
    float h = foamHoles(q + seed * 7.3, t, 1.0 - 1.0 / (an * an)) * sqrt(an);
    float raw = h + 0.25 * sb_gnoise(p * 1.7 + float2(seed * 2.3, -seed)) - (0.78 + 0.11 * (an - 1.0));
    float ca = 0.57 + 0.092 * (an - 1.0);
    s.tear = smoothstep(-ca, ca, raw);
    float cw = 0.545 + 0.1 * (an - 1.0);
    s.wall = smoothstep(-cw, cw, h - (0.781 + 0.112 * (an - 1.0)));
  }
  if (netOn) {
    float2 q = pw * uFoamLook.x;
    q += 0.55 * float2(sb_gnoise(q * 0.55 + float2(seed, 0.0)), sb_gnoise(q * 0.55 + float2(5.2 - seed, 0.0)))
       + 0.2 * float2(sb_gnoise(q * 1.9 - float2(seed * 1.3, 0.0)), sb_gnoise(q * 1.9 + float2(seed + 1.7, 0.0)));
    float lf = laceWall(q + seed * 13.1, t, 1.0 - 1.0 / (anL * anL));
    float w0 = uFoamLook.y * wmul;
    float we = max(w0, 0.7 * fp * uFoamLook.x);
    float core = exp(-(lf * lf) / (we * we)) * (w0 / we);
    float seg = smoothstep(0.34, 0.62, 0.5 + 0.5 * sb_gnoise(p * 13.0 + seed * 2.9));
    float pch = smoothstep(-0.25, 0.65, sb_gnoise(p * 2.1 + float2(seed * 1.7, 3.1)) + 0.5 * sb_gnoise(p * 4.7 - float2(seed, 0.0)));
    s.net = core * seg * (0.5 + 0.5 * smoothstep(-0.6, 0.6, sb_gnoise(p * 27.0 - seed * 4.1))) * lerp(0.02, 1.55, pch*pch);
  }
  float ga = 1.0 - smoothstep(0.0015, 0.004, fp);
  if (ga > 0.0) s.grain = ga * (1.4 * (sb_vnoise(p * 380.0 + seed * 17.0) - 0.5) + 0.9 * (sb_vnoise(p * 760.0 - seed * 9.0) - 0.5) * (1.0 - smoothstep(0.0008, 0.002, fp)));
  float gc = 1.0 - smoothstep(0.006, 0.014, fp);
  if (gc > 0.0) s.clump = gc * (0.45 * sb_gnoise(p * 19.0 - seed * 5.3) + 0.25 * sb_gnoise(p * 43.0 + seed * 3.1));
  return s;
}
float lumpField(float2 p, float seed, float t) {
  float n1 = sb_gnoise(p * 4.5 + seed), n2 = sb_gnoise(p * 10.0 + float2(0.9 * t, -0.6 * t) - seed);
  float fold = 1.0 - abs(sb_gnoise(p * float2(6.0, 4.0) + float2(-0.5 * t, 0.7 * t) + seed * 0.3));
  return 0.5 + 0.5 * (0.6 * n1 + 0.4 * n2) - 0.35 * fold * fold * fold * fold;
}
float membraneDistance(float2 q) { return laceWall(q,float2(0.,0.),0.); }
float2 sbMod42(float2 v,float d) { return v-d*floor(v/d); }
float foamBend(float2 p) {
  float2 i=floor(p), f=frac(p);
  float2 a=sb_hash22(sbMod42(i,42.))*2.-1.;
  float2 b=sb_hash22(sbMod42(i+float2(1,0),42.))*2.-1.;
  float2 d=sb_hash22(sbMod42(i+float2(0,1),42.))*2.-1.;
  float2 e=sb_hash22(sbMod42(i+(float2)(1),42.))*2.-1.;
  float2 w=f*f*f*(f*(f*6.-15.)+10.);
  return 1.6*lerp(lerp(dot(a,f),dot(b,f-float2(1,0)),w.x),
                 lerp(dot(d,f-float2(0,1)),dot(e,f-1.),w.x),w.y);
}
float2 raftNoise(float2 p){
  return float2(foamBend(p),foamBend(p+float2(12.41,21.17)));
}

float raftScore(float mass,float fresh,float supply){
  return mass+.52*supply+.094*fresh-.66;
}
float2 foamDrift(float4 offsets) {
  return lerp(offsets.xy,offsets.zw,.43);
}
float3 washPattern(float2 p, float seed, float fp, float amount) {
  float2 uv=p+float2(seed,-.71*seed);
  float eddy=sb_gnoise(uv*float2(1.37,1.63));
  float2 q=uv*float2(3.26,3.96)+float2(1.1*eddy,-.64*eddy);
  float billow=sb_gnoise(q);
  float curl=sb_gnoise(q*float2(2.36,1.88)+float2(1.86*billow,.95*eddy));
  float2 folds=float2(curl+.74*billow,eddy-.65*curl);
  float rim=membraneDistance(q*float2(1.67,1.31)+.91*folds);
  float micro=membraneDistance(q*float2(4.82,3.8)-1.18*folds);
  float fine=1.-smoothstep(.013,.049,fp);
  float width=.024+.048*amount;
  float aa=clamp(fp*4.1,.018,.23);
  float fillet=1.-smoothstep(width-aa,width+aa,rim);
  float islands=smoothstep(-.34,.46,eddy+.61*billow+.27*curl);
  float seeds=(1.-smoothstep(.026,.101+aa,micro))*smoothstep(-.22,.28,billow+.48*curl);
  return float3(fillet*(.36+.64*islands),islands,seeds*fine);
}
float4 swashRafts(float2 parcel,float2 film,float3 P,float R,float G,float fp,
                float strain,float edge,float cf,float shoreSpeed,float shoreZ) {
  float2 p=lerp(parcel,film,.41);
  float2 fold=raftNoise(p*float2(2.11,3.03));
  float2 lobe=raftNoise(p*float2(5.73,8.17)+.72*fold);
  float2 tuft=raftNoise(p*float2(15.6,19.3)+.76*fold+.44*lobe);
  float2 q=film*float2(38.1,44.7)+.84*lobe+.51*tuft;
  float2 froth=raftNoise(q);
  float fresh=1.-exp(-2.42*R);
  float supply=1.-exp(-2.42*R-1.16*G);
  float fine=1.-smoothstep(.003,.013,fp*(1.+.52*strain));
  float mass=.59*fold.x+.42*lobe.y+.31*tuft.x+.235*fine*froth.y;
  float score=raftScore(mass,fresh,supply);
  float recede=smoothstep(-2.7,-.48,shoreZ)*(1.-smoothstep(-.48,.45,shoreSpeed))
     *(1.-smoothstep(.21,1.03,R));
  float gap=smoothstep(-.42,.36,.84*fold.y-.68*lobe.x+.59*tuft.y+.34*fine*froth.x);
  score-=recede*(.034+.20*gap);
  float lip=1.-smoothstep(.019,.105,abs(score+.065));
  float body=smoothstep(-.045,.235,score);
  float fringe=smoothstep(-.33,.055,score+.13*tuft.y);
  float crowd=smoothstep(-.37,.36,lobe.x+.68*tuft.y+.43*froth.x);
  float filling=body*(.51+.295*crowd+.22*froth.y*fine);
  float foam=filling+.16*fringe*crowd*crowd*(1.-body);
  foam+=.32*lip*(.18+.82*crowd)*(1.-body);
  if(fine>.001) {
    float2 skin=lerp(P.xz,film,.67)+P.y*float2(.14,-.54);
    float2 cells=skin*83.3+.48*tuft+.28*froth;
    float3 b=sb_worley(cells);
    float radiusToCentre=b.x;
    float seed=b.z;
    float glint=.43;
    float radius=.074+.313*seed*seed;
    float aa=clamp(36.*fp*(1.+.46*strain),.022,.28);
    float rim=1.-smoothstep(.019,.061+aa,abs(radiusToCentre-radius));
    float hole=1.-smoothstep(radius-aa,radius+aa,radiusToCentre);
    float grain=1.-smoothstep(.0013,.005,fp);
    float fizz=grain>0.?raftNoise(cells*2.17+1.29*tuft).x:0.;
    float bead=clamp((.31+.66*glint)*rim+.14*hole+.63*fizz*grain,0.,1.);
    foam*=1.-fine*(.59*hole-.19*rim*glint-.43*grain*fizz);
    foam+=(1.-foam)*fine*bead*(.025*crowd*crowd+fringe*(.23+.72*crowd));
  }
  float wet=edge*smoothstep(.012,.48,supply);
  float flecks=smoothstep(.21,.67,tuft.x-.33*fold.y+.41*fine*froth.y);
  float residue=recede*flecks*smoothstep(.045,.5,G);
  foam=lerp(foam,foam*(.69-.49*gap),recede);
  float cover=wet*clamp(foam+.19*residue*(1.-body),0.,1.);
  float density=clamp(.135+.245*body+.184*fresh+.24*crowd+.28*tuft.y+.21*fine*froth.y,0.,1.);
  float dense=lerp(density,.85,cf);
  return float4(1.-(1.-cover)*(1.-cf),dense,.31*wet*(1.-cover),cf);
}

float4 surfaceFoam(float3 P, float t, float crestFoam, float2 shoreDir,float shoreZ, out float2 flowUV, out float turb) {
  float2 suv = sweUV(P.xz);
  float wIn = shoreAt(P.xz).z;
  float4 fm = uSweFoam.SampleLevel(smpLinearClamp, suv, 0.0) * wIn;
  float4 lo = uSweLace.SampleLevel(smpLinearClamp, suv, 0.0) * wIn;
  float4 handoffDelta = (float4)(0.0);
  float4 svw = uSweView.SampleLevel(smpLinearClamp, suv, 0.0);
  float hE = uSweView.SampleLevel(smpLinearClamp, suv + float2(2.0 * uSweTexel.x, 0.0), 0.0).x, hW = uSweView.SampleLevel(smpLinearClamp, suv - float2(2.0 * uSweTexel.x, 0.0), 0.0).x;
  float hw = (2.0 * svw.x + hE + hW) * 0.25;
  float hMin = min(svw.x, min(hE, hW));
  float2 fvel = svw.yz;
  float wf = 0.0;
  float2 farVel = (float2)(0.0);
  turb = fm.b;
  float2 parcel=P.xz+foamDrift(lo);
  flowUV=P.xz+lo.zw*.68;
  float3 dPx = ddx(P), dPy = ddy(P);
  float fp = max(max(length(dPx), length(dPy)), 1.0e-4);
  float ny = abs(normalize(cross(dPx, dPy)).y);
  float fpXZ = max(length(dPx.xz) + length(dPy.xz), 1.0e-5);
  float4 frameDx = ddx(lo) - handoffDelta * ddx(wf);
  float4 frameDy = ddy(lo) - handoffDelta * ddy(wf);
  float strA = (length(frameDx.xy) + length(frameDy.xy)) / fpXZ;
  float strB = (length(frameDx.zw) + length(frameDy.zw)) / fpXZ;
  float cf = 0.;
  if(crestFoam>.001) {
    float2 qs=P.xz*float2(6.4,9.1)-float2(.31,6.5)*t;
    float patchiness=sb_gnoise(qs)+.51*sb_gnoise(qs*3.76);
    cf=crestFoam*smoothstep(.24,.71,ny)*smoothstep(-.24,.39,patchiness+.27*crestFoam);
  }
  if (fm.r < 0.01 && fm.g < 0.01) return float4(cf, cf > 0.0 ? 0.85 : 0.0, 0.0, cf);
  float R = fm.r, G = clamp(fm.g, 0.0, 1.5);
  float spd = length(fvel);
  float2 dir = spd > 1.0e-3 ? fvel / spd : float2(0.0, 1.0);
  float fast = smoothstep(0.3, 1.2, spd) * smoothstep(-0.2, 0.4, dot(fvel,shoreDir) / max(spd, 0.1));
  float an = lerp(1.0, uFoamLook2.y, fast), anL = lerp(1.0, 1.65, smoothstep(.25,1.4,spd));
  float amtG = 1.0 - exp(-G / 0.9);
  float flatW = smoothstep(0.5, 0.8, ny);
  float stretch=lerp(strA,strB,.43);
  float strain=smoothstep(.26,1.47,stretch);
  float sup=flatW*(1.-.9*strain);
  float edgeFade=smoothstep(.002,.009,hw)*smoothstep(.0005,.004,hMin);
  if(edgeFade<=0.) return float4(cf,.85*cf/max(cf,.001),0.,cf);
  float nearWash=smoothstep(-4.65,-2.6,shoreZ)*(1.-smoothstep(.55,.95,hw))
                *(1.-smoothstep(.008,.024,fp))*smoothstep(.36,.64,ny);
  float4 rafts=(float4)(0.);
  if (nearWash>.001) {
    rafts=swashRafts(parcel,flowUV,P,R,G,fp,strain,edgeFade,cf,dot(fvel,shoreDir),shoreZ);
    if (nearWash>.999) return rafts;
  }
  float ribVis = 1.0 - smoothstep(0.022, 0.12, fp);
  float netVis = 1.0 - smoothstep(0.16, 0.60, fp * uFoamLook.x);
  float tearVis = ribVis * (1.0 - smoothstep(1.05, 1.4, R));
  bool torn = tearVis > 0.0;
  bool laced = G > 0.02 && R < 0.7;
  bool netOn = laced && R < 0.45 && netVis > 0.0;
  float thin = 1.0 - smoothstep(0.3, 1.0, R);
  FoamSet cells={.5,0.,0.,0.,.5};
  if(sup>0.) cells=foamSet(parcel,3.71,fp*(1.+.36*stretch),dir,an,anL,torn,netOn,1.+2.5*amtG*amtG);
  float clump=cells.clump*sup;
  float rib=.5+(cells.tear-.5)*sup*tearVis+.09*clump;
  float wall=.5+(cells.wall-.5)*sup*tearVis+.08*clump;
  float net=cells.net*sup;
  float grain=cells.grain*sup*uFoamLook2.z;
  float lump=.5;
  if(R>.3 && flatW>0.)
    lump=lerp(.5,lumpField(parcel,3.71,t),flatW*smoothstep(.3,.55,R));
  float strVis = sup * ribVis;
  float cB = (1.0 - exp(-pow(R / 0.42, 1.4))) * smoothstep(0.02, 0.1, R);
  float ew = lerp(0.16, 0.36, smoothstep(0.3, 0.8, cB));
  float th = cB >= ew ? 1.0 - cB : 1.0 + ew - 2.0 * sqrt(ew * cB);
  float rbHi = clamp(1.0 - 2.0 * (1.0 - cB) * (1.0 - rib), 0.0, 1.0);
  float rbLo = clamp((rib - th) / (2.0 * ew) + 0.5, 0.0, 1.0);
  rbLo = rbLo * rbLo * (3.0 - 2.0 * rbLo);
  float rb = lerp(cB * (1.0 - 0.65 * ribVis * (1.0 - sup)), lerp(rbLo, rbHi, smoothstep(0.6, 0.8, cB)), strVis);
  float pocket = (1.0 - smoothstep(0.0, 0.3, rib)) * smoothstep(0.5, 1.2, R) * strVis;
  float aR = lerp(0.7, 0.94, smoothstep(0.3, 1.2, R)) * (1.0 - 0.45 * pocket);
  float haze = 0.12 * smoothstep(0.02, 0.5, R + 0.12 * G) * thin;
  float blanket = rb * aR * lerp(lerp(0.62, 0.85, smoothstep(0.5, 0.9, cB)), 1.0, smoothstep(th, th + 0.45, rib))
                * (1.0 + (0.8 * grain + 0.3 * clump) * thin);
  blanket = clamp(blanket + haze * (1.0 - blanket), 0.0, 1.0) * uFoamLook.w;
  float lace = 0.0, laceD = 0.25;
  if (laced) {
    float amt = amtG;
    float cL = 0.07 * amt * amt;
    float ewL = 0.2;
    float thL = cL >= ewL ? 1.0 - cL : 1.0 + ewL - 2.0 * sqrt(ewL * cL);
    float rl = clamp((wall - thL) / (2.0 * ewL) + 0.5, 0.0, 1.0);
    float ribL = lerp(cL * (1.0 - 0.65 * ribVis * (1.0 - sup)), rl * rl * (3.0 - 2.0 * rl), strVis);
    float netMean = 0.09 * (1.0 + 2.5 * amt * amt);
    float netL = lerp(netMean * (1.0 - 0.65 * netVis * (1.0 - sup)), net, sup * netVis)
               * min(1.3 * amt, 1.0) * (1. - smoothstep(.1, .45, R));
    float sL = 0.8 * clamp(ribL * (1.0 + grain + 0.35 * clump), 0.0, 1.0);
    float nL = lerp(uFoamLook.z, 0.85, smoothstep(0.45, 0.8, amt)) * clamp(netL * (1.0 + grain + 0.3 * clump), 0.0, 1.0);
    lace = max(sL, nL) * smoothstep(0.02, 0.12, G) * (1.0 - smoothstep(0.3, 0.7, R));
    laceD = lerp(lerp(0.25, 0.5, smoothstep(0.45, 0.8, amt)), 0.6, sL / max(sL + nL, 1e-3));
  }
  float milkyBack = smoothstep(0.25, 0.55, fm.a) * smoothstep(.15, .5, -dot(fvel,shoreDir)) * (1.0 - smoothstep(0.2, 0.5, R)) * sup;
  milkyBack *= smoothstep(0.0, 0.025, milkyBack);
  if (milkyBack > 0.0 && fp < 0.008) {
    float2 rq = parcel / .07;
    float3 wr = sb_worley(rq+float2(.62,-.74)*t);
    float rr = lerp(0.1, 0.17, frac(wr.z * 7.31));
    float rw = max(0.035, 0.6 * fp / 0.07);
    float radial = (wr.x - rr) / rw;
    float ring = exp(-radial*radial) * step(wr.z, 0.22) * min(1.0, 0.035 / rw);
    lace = max(lace, 0.55 * ring * milkyBack * (1.0 - smoothstep(0.005, 0.008, fp)));
  }
  float dBl = lerp(0.6, 0.95, smoothstep(0.3, 1.2, R)) + 1.1 * (lump - 0.5) * (1.0 - thin) + (0.35 * grain + 0.1 * clump) * (1.0 - thin)
            - 0.3 * (1.0 - rb) * (1.0 - thin) - 0.35 * pocket;
  dBl = lerp(clamp(dBl, 0.0, 1.0), lerp(0.3, 0.6, rb) * (1.0 + 0.5 * grain + 0.3 * clump), thin);
  float ventilation=0.;
  float wash=smoothstep(-4.2,-1.32,shoreZ)*(1.-smoothstep(.34,.84,hw));
  float air=smoothstep(.02,.17,R+G);
  float trace=smoothstep(.003,.026,hw)*smoothstep(.015,.24,R+G+fm.z*.48)*air;
  if(wash*trace>.001 && fp<.09 && ny>.45){
    float amount=smoothstep(.045,.85,R+.71*G);
    float3 rafts=washPattern(parcel,3.71,fp*(1.+stretch),amount);
    float w=wash*trace*(1.-smoothstep(.028,.09,fp))*smoothstep(.45,.91,ny);
    float bubbles=clamp(.56+.33*grain+.18*clump+.28*rafts.z,0.,1.);
    float islands=rafts.y;
    float border=membraneDistance(flowUV*float2(9.2,12.6)+float2(.89*clump,.88*grain));
    float fringe=(1.-smoothstep(.02,.094+min(.11,fp*3.),border))*bubbles;
    float film=lerp(rafts.x*bubbles,fringe*(.41+.7*islands),.79*strain);
    float beads=rafts.z*smoothstep(.06,.54,amount)*(.38+.62*islands);
    float necklace=clamp(1.28*film+.32*beads,0.,1.);
    float drain=smoothstep(.04,.7,-dot(fvel,shoreDir));
    float edge=smoothstep(.005,.019,hw)*(1.-smoothstep(.024,.07,hw));
    float loose=clamp(.26+.71*amount+.28*edge+.11*drain,0.,1.);
    float cluster=clamp(.47+.41*islands+.38*rafts.z+.51*grain+.32*clump,.05,1.);
    float threads=max(lace*(.57+.39*islands),necklace*loose)*cluster;
    lace=lerp(lace,threads,w);
    laceD=lerp(laceD,.31+.39*islands+.25*beads,w);
    float windows=(1.-film)*(.14+.73*(1.-islands));
    blanket*=1.-w*windows;
    blanket=max(blanket,beads*bubbles*w*amount*.71);
    blanket=max(blanket,fringe*w*(.31+.39*strain)*amount);
    blanket*=1.-.42*w*edge*(1.-film);
    dBl=clamp(dBl+w*(.31*beads+.23*film-.18*(1.-islands)),0.,1.);
  }
  float shoulder=smoothstep(.006,.045,fp)*(1.-smoothstep(.17,.49,fp));
  float margin=smoothstep(-5.8,-3.6,shoreZ)*(1.-smoothstep(.39,.96,hw));
  float medium=shoulder*margin*edgeFade*smoothstep(.46,.83,ny);
  if(medium>.001){
    float2 p=parcel+float2(.12*flowUV.y,-.053*t);
    float2 u=p*float2(1.22,1.59);
    u+=float2(.16*u.y,.081*u.x);
    float2 bend=float2(sb_gnoise(u*.86+4.6),sb_gnoise(u*.86-1.3));
    float2 lobes=float2(sb_gnoise(u*1.71+1.19*bend),sb_gnoise(u*1.71+1.19*bend+3.7));
    float2 rq=u*4.12+1.36*lobes-.77*bend;
    float2 fleck=float2(sb_gnoise(rq),membraneDistance(rq));
    float clots=smoothstep(-.38,.51,bend.x+.62*lobes.x-.33*lobes.y);
    float border=membraneDistance(u*1.91+1.06*bend+lobes*.69);
    float aa=min(.23,.026+1.28*fp);
    float rim=1.-smoothstep(.047-aa,.089+aa,border);
    float bubbles=smoothstep(-.49,.36,lobes.y-.38*bend.y+.18*lobes.x);
    float fine=1.-smoothstep(.048,.16,fp);
    float patchLife=smoothstep(-.39,.49,.89*bend.x-.67*bend.y+.60*lobes.y+.57*fleck.x*fine);
    float offshoot=fine*(1.-smoothstep(.028-aa,.062+aa,fleck.y))*clots;
    rim=clamp(rim*(.13+.93*patchLife)+.46*offshoot,0.,1.);
    float exposed=(1.-rim)*(.50+.50*(1.-clots));
    float fill=smoothstep(.046,.97,R+.69*G);
    ventilation=medium*exposed;
    float bead=rim*(.28+.54*bubbles+.34*clots);
    float flecks=smoothstep(.14,.53,lobes.x+.45*bend.y)*bubbles;
    lace*=1.-.55*ventilation;
    lace=max(lace,medium*fill*clamp(.70*bead+.22*flecks,0.,.94));
    laceD=lerp(laceD,.35+.41*clots+.17*bubbles,medium);
    blanket*=1.-.63*ventilation;
  }
  float wBl = blanket * edgeFade, wLa = lace * edgeFade * (1.0 - wBl);
  float dense = clamp((dBl * wBl + laceD * wLa + 0.85 * cf) / max(wBl + wLa + cf, 1e-3), 0.0, 1.0);
  float cov = 1.0 - (1.0 - blanket * edgeFade) * (1.0 - lace * edgeFade) * (1.0 - cf);
  float4 result=float4(clamp(cov, 0.0, 1.0), dense, ventilation, cf);
  result=lerp(result,rafts,nearWash);
  return result;
}
