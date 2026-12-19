// DJK_ROW_MAJOR
// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "djk_shared/tw_sb_particles.slang"
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] RWStructuredBuffer<Particle> particles;
[[vk::binding(2,1)]] RWStructuredBuffer<uint> counters;
static const float4 uSpillWin=float4(.5,.55,.85,.9);
#define SPILL_HOV 3.5
[shader("compute")]
[numthreads(64,1,1)]
void main(uint3 id:SV_DispatchThreadID) {
  if(id.x<3) counters[id.x+3]=0;
  Particle pt=particles[id.x];
  if(control.scroll.w>.5 || pt.A.x<=0. || pt.P.w>90.) {
      if(control.scroll.w>.5) { pt.P.w=99.; particles[id.x]=pt; }
      return;
  }
  float uDtS=clamp(frame.dt,0.,.1);
  float4 P=pt.P, Vl=pt.V, At=pt.A, o=pt.origin;
  float age=P.w;
  int kd = int(Vl.w + 0.5);
  bool landed = kd >= 16;
  if (landed) kd -= 16;
  age += uDtS;
  float3 pos = P.xyz, vel = Vl.xyz;
  if (landed) {
    if (kd == K_SPILL) {
      float4 sw=swState(o,pos.xz);
      float pickup=smoothstep(.043,.28,age);
      vel.xz=lerp(vel.xz,sw.yz,1.-exp(-uDtS*(1.6+6.8*pickup)));
      pos.xz+=vel.xz*uDtS;
      pos.y=waterLevel(o,pos.xz)+At.x*(.31-.37*pickup);
      age+=uDtS*(.28+.47*pickup+.63*(1.-smoothstep(.01,.055,sw.x)));
    } else {
      float4 sw = swState(o,pos.xz);
      float2 fv = sw.yz;
      bool inW = true;
      vel.xz = lerp(vel.xz, fv, 1.0 - exp(-uDtS * 5.0));
      if (sw.x < 0.02 && inW) age += uDtS * 2.0 * (1.0 - smoothstep(0.008, 0.02, sw.x));
      age += uDtS * 1.5 * smoothstep(0.2, 0.8, -fv.y);
      vel.y = 0.0;
      pos.xz += vel.xz * uDtS;
      pos.y = waterLevel(o,pos.xz) + 0.15 * At.x;
    }
    if (age - (kd == K_SPILL ? 0.0 : At.z) > (kd == K_SPILL ? uSpillWin.w : (kd == K_BORE ? 0.55 : 0.8))) age = 99.0;
  } else {
    float drag = kd == K_BOIL || kd == K_BORE || kd == K_SPILL ? 0.8 : (kd == K_VEIL ? 1.6 : (kd == K_FSHEET ? 1.2 : (kd == K_ROLL ? 0.8 : (isBlob(kd) ? 0.3 : 0.2))));
    vel.y -= (kd == K_BOIL || kd == K_BORE ? 0.86 : 1.0) * G_ACC * uDtS;
    if (!isBlob(kd) && !isLig(kd)) {
      float3 wind = float3(0.35, 0.0, 0.9);
      float mist=1.-smoothstep(.00074,.0038,At.x);
      float2 gust=sin(float2(1.44*pos.x-.83*frame.time+.33*pos.z,
                         2.55*pos.z+.78*pos.x-1.62*frame.time));
      wind.xz=float2(.1391731,.9902681)*(1.14+mist*(1.41+.67*gust.x+.36*gust.y));
      wind.y=mist*(.24+.37*gust.x*gust.y);
      float3 relative = vel - wind;
      float kAir = 3.0 * 1.225 * 0.47 / (8.0 * 1000.0 * max(At.x, 0.00035));
      vel = wind + relative / (1.0 + kAir * length(relative) * uDtS);
    } else vel *= exp(-drag * uDtS);
    pos += vel * uDtS;
    float surf = waterLevel(o,pos.xz);
    if (pos.y < surf && vel.y < 0.0) {
      if (isBlob(kd) && kd != K_VEIL && kd != K_FSHEET) {
        landed = true;
        At.z = age;
        pos.y = surf;
        vel.y = 0.0;
      } else if((kd==K_DROP||kd==K_SPRAY) && vel.y< -1.56 && At.x>.0026
                && frac(floor(At.w)*.41421)<.38 && age<.83){
        float4 flow=swState(o,pos.xz);
        if(flow.x<.008)age=99.;
        else{
          kd=K_FDROP;
          pos.y=surf+.002;
          vel.xz=lerp(vel.xz,flow.yz,.56)+.58*float2(vel.z,-vel.x);
          vel.y=min(1.14,-.29*vel.y);
          At.x*=.58;
          At.z=age-.015;
        }
      } else age = 99.0;
    }
  }
  if (isLig(kd) && !landed && age > At.z + (kd == K_JETL ? 0.08 : 0.12 + 0.2 * frac(At.w * 0.37))) {
    kd = kd == K_LIG ? K_DROP : K_JETD;
    At.x *= 1.3;
    At.y = 1.0;
  }
  if (age > lifeMax(kd)) age = 99.0;
  pt.P=float4(pos,age);
  pt.V=float4(vel,float(kd+(landed?16:0)));
  pt.A=At;
  particles[id.x]=pt;
}
