#ifndef DJK_BREAKER
#define DJK_BREAKER
// ShoreBreak, Christopher Canavan (MIT, release-licenses/ShoreBreak-MIT.txt).
// Local z points inland, z = -1.9 at the landing contour. Nominal H is 45 cm.
struct BreakParams {
    float4 grid;    // XZ origin, cell width, side in cells
    float4 scroll;  // integer shift xy, contour changed, discard history
    float4 drive;   // point count, gain, simulation seconds, integration dt
    float4 bounds;  // pool clip rectangle, unbounded for horizon
};
struct BreakPoint {
    float4 axis;    // landing XZ, normal XZ
    float4 bank;    // exposure, wall fraction, old index, coast arclength
    float4 links;   // adjacent point ids (-1 at ends), edge lengths
};
struct BreakSlice {
    float4 axis;
    float4 wave; // impact epoch, observed height, alongshore x, exposure
    float4 tail; // preceding event still feeding the roller
};
// A front ending inside this segment must taper with its own clock and
// height. Never interpolate an impact time with an empty history slot.
void extendFront(inout float4 a,inout float4 b) {
    if(a.w<=0.) a.xy=b.xy;
    if(b.w<=0.) b.xy=a.xy;
}
static const float FRONT_TIME_TOLERANCE=.8;
bool sameFront(float4 a,float4 b) {
    return abs(a.x-b.x)<FRONT_TIME_TOLERANCE;
}
float4 coastWave(float4 a,float4 b,float f) {
    if(sameFront(a,b)) return lerp(a,b,f);
    // Only possible for an excess track when more than two distinct
    // arrivals overlap. Never synthesize an impact between distant clocks.
    float4 w=f<.5 ? a : b;
    w.w*=smoothstep(0.,.5,abs(f-.5));
    w.z=lerp(a.z,b.z,f);
    return w;
}
float frontAgreement(float4 a,float4 b) {
    return min(a.w,b.w)*max(0.,FRONT_TIME_TOLERANCE-abs(a.x-b.x));
}
// Compare both complete assignments. A weak tail must not steal the
// stronger match, even if its clock happens to be a little closer.
void alignFronts(inout BreakSlice a, inout BreakSlice b) {
    float direct=frontAgreement(a.wave,b.wave)+frontAgreement(a.tail,b.tail);
    float crossMatch=frontAgreement(a.tail,b.wave)+frontAgreement(a.wave,b.tail);
    // Reserve one slot per side if neither dominant arrival has a
    // counterpart. A faint overlapping tail cannot justify cutting both
    // crests to zero. Keep the actual clocks so even the lip and spray
    // crossfade without inventing an intermediate impact.
    float4 left=a.wave.w>=a.tail.w ? a.wave : a.tail;
    float4 right=b.wave.w>=b.tail.w ? b.wave : b.tail;
    if(left.w>0. && right.w>0. && !sameFront(left,right)
       && max(direct,crossMatch)<.25*FRONT_TIME_TOLERANCE*min(left.w,right.w)) {
        a.wave=left;
        b.tail=right;
        b.wave=float4(left.xy,right.z,0.);
        a.tail=float4(right.xy,left.z,0.);
        return;
    }
    if(crossMatch>direct) {
        float4 tmp=b.wave; b.wave=b.tail; b.tail=tmp;
    }
    extendFront(a.wave,b.wave);
    extendFront(a.tail,b.tail);
}
struct BreakHistory {
    float4 probe; // sample, shoreward gradient, minimum, last trigger
    float4 events; // two impact epochs and heights
    float4 visibleWave, visibleTail; // filtered epoch, H, sample time, exposure
};
float breakEdge(float2 p, float4 grid) {
    float2 q = abs((p-grid.xy)/(grid.z*grid.w)-0.5);
    return 1.0-smoothstep(0.35,0.48,max(q.x,q.y));
}
#include "tw_sb_noise.slang"
#define G_ACC 9.81
#define SB_LANDING (-1.90)
static const float SB_PROBE_DISTANCE=11.;
float brkBirth(float apex,float tn) {
  // Use the same approach distance for all sizes. The first table knot
  // can already be inshore of the probe for a very small swell.
  return smoothstep(-SB_PROBE_DISTANCE,-5.,apex-SB_LANDING)*smoothstep(-6.,-5.,tn);
}
float2 shoreTangent(float2 n) { return float2(n.y,-n.x); }
#define BRK_HREF 0.45
#define BRK_TB (-.61)
#define BRK_TE (-.424)
#define BRK_TEND 0.85
struct Brk {
  float ti;
  float tb;
  float Tj;
  float H;
  float c;
  float cFar;
  float tauS;
  float zI;
  float zB;
  float kap;
  float vy0;
  float Tr;
  float style;
  float spill;
  float str;
  float seed;
  float s;
  float rs;
  float x;
  float D;
  float hold;
  float ledge;
  float variation;
  float pitchBias;
};
struct BrkStage { float za, ya, yt, lf, uw, hw, m, p, st, lb; };
// Explore BK_TABLE with the live T, ZA, YA and shape overrides, ordered by normalized seconds to lip impact.
// T, ZA, YA, YT / LF, UW, HW, M / P, ST, LB, pad.
static const float4 knots[54] = {
float4(-6, -23, 0.2, -0.1), float4(8, 0.3, 0.5, 1.6), float4(2, 0, 4, 0),
float4(-4, -15.5, 0.24, -0.1), float4(7, 0.3, 0.5, 1.6), float4(2, 0, 3.8, 0),
float4(-3, -11.3, 0.28, -0.1), float4(6, 0.3, 0.5, 1.6), float4(2, 0, 3.6, 0),
float4(-2, -7, 0.302, -0.078), float4(4, 0.3, 0.5, 1.6), float4(2, 0, 3.2, 0),
float4(-1.4, -4.3, 0.344, -0.079), float4(2.82, 0.3, 0.5, 1.6), float4(2, 0, 2.9, 0),
float4(-1, -2.66, 0.387, -0.092), float4(2.08, 0.3, 0.5, 1.8), float4(2, 0, 2.7, 0),
float4(-0.8, -2.006, 0.427, -0.111), float4(1.69, 0.48, 0.5, 2), float4(2, 0, 2.6, 0),
float4(-0.645, -1.555, 0.471, -0.124), float4(1.314, 0.437, 0.55, 1.72), float4(2, 0.17, 2.5, 0),
float4(-0.516, -1.244, 0.515, -0.128), float4(0.997, 0.378, 0.581, 2.07), float4(3, 0.52, 2.4, 0),
float4(-0.424, -1.087, 0.556, -0.123), float4(0.805, 0.304, 0.594, 2.63), float4(3, 0.96, 2.4, 0),
float4(-0.22, -0.812, 0.598, -0.105), float4(0.692, 0.234, 0.546, 3.13), float4(3, 1, 2.4, 0),
float4(-0.12, -0.698, 0.585, -0.093), float4(0.635, 0.214, 0.501, 3.29), float4(3, 1, 2.4, 0),
float4(-0.04, -0.622, 0.561, -0.087), float4(0.621, 0.221, 0.463, 3.22), float4(3, 1, 2.4, 0),
float4(0, -0.578, 0.534, -0.085), float4(0.635, 0.242, 0.43, 3.14), float4(3, 1, 2.4, 0),
float4(0.12, -0.349, 0.369, -0.063), float4(0.79, 0.33, 0.41, 2.53), float4(2, 0.72, 2.4, 0),
float4(0.3, -0.078, 0.136, -0.04), float4(0.99, 0.43, 0.44, 1.76), float4(2, 0.26, 2.6, 0),
float4(0.6, 0.116, 0.028, -0.02), float4(1, 0.3, 0.5, 2), float4(2, 0, 3, 0),
float4(0.85, 0.23, 0, 0), float4(1.2, 0.3, 0.5, 2), float4(2, 0, 3, 0),
};
BrkStage brkStage(float t) {
    int i = 0;
    [loop] for(int j=3;j<51;j+=3) { if(t>=knots[j].x) i=j; }
    float4 a = knots[i], d = knots[i+3];
    float4 l = knots[max(i-3,0)], r = knots[min(i+6,51)];
    float dt = d.x-a.x;
    float f = saturate((t-a.x)/dt);
    // Nonuniform Catmull-Rom apex path. The face parameters are linear.
    float2 m0 = (d.yz-l.yz)*dt/(d.x-l.x);
    float2 m1 = (r.yz-a.yz)*dt/(r.x-a.x);
    float2 apex = lerp(a.yz,d.yz,f*f*(3.0-2.0*f)) + f*(1.0-f)*((1.0-f)*m0-f*m1);
    float4 q = lerp(knots[i+1],knots[i+4],f);
    float4 u = lerp(knots[i+2],knots[i+5],f);
    BrkStage g = {apex.x,apex.y,lerp(a.w,d.w,f),q.x,q.y,q.z,q.w,u.x,u.y,u.z};
    return g;
}
float brkEtaC(float H) { return 1.229 * H; }
float brkEtaT(float H) { return -0.151 * H; }
#define BRK_STAIR_L 0.45
#define BRK_STAIR_K 0.25
float brkStairX(float x, float seed) {
  float s = x / BRK_STAIR_L + frac(seed * 3.0 + 0.485);
  return x + BRK_STAIR_K * BRK_STAIR_L * (floor(s) + smoothstep(0.45, 1.0, frac(s)) - s + 0.175);
}
float brkPeel(float4 D, float4 F, float x0, float x) {
  float d = x - x0;
  float ds = sqrt(d * d + 0.25) - 0.5;
  float a1 = d >= 0.0 ? D.x : D.z, a2 = d >= 0.0 ? D.y : D.w;
  if (a2 < 0.0) ds = min(ds, -a1 / (2.0 * a2));
  return a1 * ds + a2 * ds * ds + F.x / (1.0 + exp(-(x - F.y) / max(F.z, 1e-3)));
}
#define BRK_XCLAMP 5.0
#define BRK_XSAT 3.0
float brkClampX(float x) {
  float e = max(abs(x) - BRK_XCLAMP, 0.0);
  return x - sign(x) * (e - BRK_XSAT * e / (e + BRK_XSAT));
}

float2 brkFarSD(float x, float ph) {
  float3 a = float3(0.185, 0.33, 0.57) * x + float3(6.2831853 * ph, 17.1 * ph + 1.3, 41.7 * ph + 2.9);
  float3 da=float3(.185,.33,.57);
  if(abs(x)>54.){
    float q=abs(x)-54.;
    float w=q/(q+13.);
    float u=sign(x)*q*w;
    float3 k=float3(.053,.119,.191);
    float3 spread=float3(2.43,-1.76,1.93);
    a+=spread*sin(k*u);
    da+=spread*k*cos(k*u)*w*(2.-w);
  }
  float3 weight=float3(.55,.30,.15);
  return float2(dot(weight,sin(a)),dot(weight*da,cos(a)));
}
float brkFarW(float far, float x) { return lerp(smoothstep(5.0, 13.0, abs(x)), 1.0, step(1e-9, far)) * step(1e-9, abs(far)); }
#define BRK_FAR_STAND 0.25
#define BRK_FAR_H 0.12
#define BRK_FAR_Z 0.25
#define BRK_TILT_L 12.0
#define BRK_HOLD 0.5
float brkRun(Brk b){
  return lerp(.66,1.,smoothstep(.25,.93,b.style))*(1.+clamp(.72*b.kap,-.12,.12));
}
Brk brkAt(float4 wave) {
  float x = wave.z;
  float4 A = float4(wave.x, max(wave.y,0.0001), SB_LANDING, 0.73);
  float4 B = float4(2.5, 0.0, 0.012, wave.w);
  float4 C = float4(0., 0., 0.03, 1.);
  float4 D = (float4)(0.);
  float4 E = float4(0.18, 0., 0.2, 0.);
  float4 F = float4(0.65,0.75,1.35,0.3);
  float4 G = float4(1.,1.,-1.,0.83);
  Brk b;
  float sd = A.w;
  b.x = x;
  float xs = brkStairX(x, sd);
  float Af = abs(G.z);
  float wS = brkFarW(G.z, x);
  float2 fm = brkFarSD(x, G.w);
  float peelS = Af * fm.x;
  float peel = Af * (fm.x + fm.y * (xs - x));
  float stand = BRK_FAR_STAND * Af * (fm.x + 1.0);
  float lg = 0.;
  if(wS<1.){
    float xc = brkClampX(x);
    float arrival = brkPeel(D, F, B.y, xc);
    peelS = lerp(arrival, peelS, wS);
    peel = lerp(brkPeel(D, F, B.y, brkClampX(xs)), peel, wS);
    stand = lerp(F.w * arrival, stand, wS);
    lg = (F.x / (1.0 + exp(-(xc - F.y) / max(F.z, 1e-3)))) * (1.0 - wS);
  }
  float fS = fm.x * wS;
  b.D = max(max(E.y, (0.05)) + stand + (peel - peelS), 0.0);
  float wob = 0.62 * sin(x * 2.3 + sd * 6.1) + 0.38 * sin(x * 5.1 + sd * 11.7);
  b.ti = A.x + peel + B.z * wob;
  b.H = A.y * (1.0 + C.z * (0.65 * sin(x * 1.1 + sd * 3.3) + 0.35 * sin(x * 2.9 + sd * 8.9)));
  b.H *= (1.0 + E.x * (abs(F.x) > 1e-4 ? lg / F.x : 0.0)) * (1.0 - BRK_FAR_H * fS);
  float2 reef=(float2)(0.);
  // Nice's two reef moments are specific to that beach. The mapped
  // contour already excludes sheltered and vertical BSP banks.
  b.s = b.H / BRK_HREF;
  b.rs = sqrt(b.s);
  b.c = B.x;
  b.cFar = E.x;
  b.tauS = E.y;
  b.spill = E.z;
  b.kap = C.x+.105*reef.x;
  b.ledge=reef.x;
  b.style = C.w;
  b.variation=0.;
  float group=.62*sin((.86+.58*sd)*x+35.2*sd+.53*A.x)+.38*sin((.37+.33*G.w)*x-71.3*sd);
  float variation=min(1.,8.*C.z);
  b.variation=variation;
  b.pitchBias=clamp(variation*(.54*wob-.67*group+.62*reef.x),-1.,1.);
  float feather=variation*smoothstep(.035,.93,.43*reef.x+.78*group+.18*E.z);
  b.style*=1.-(.31+.31*feather*feather)*feather;
  b.spill+=.54*feather*(1.-b.spill);
  b.kap=C.x+variation*(.085*reef.x-.115*group);
  float shear=variation*((.075+.082*E.z)*group+.024*E.z*wob);
  b.ti+=shear;
  float room=max(0.,b.D-(0.05));
  float advance=(0.06)*room/(room+(0.08));
  b.D-=advance;
  b.ti-=advance;
  b.str = B.w;
  b.seed = sd;
  b.Tj = -BRK_TE * b.rs;
  b.tb = b.ti - b.Tj;
  b.Tr = 0.3 * b.rs;
  b.vy0 = (0.7766539622641508) * b.rs;
  b.zI = A.z - .43*reef.y + E.w * BRK_TILT_L * sin(x / BRK_TILT_L) + BRK_FAR_Z * fS + C.y * (0.6 * sin(x * 1.37 + sd * 4.7) + 0.4 * sin(x * 3.1 + sd * 2.3));
  b.zI-=.54*shear;
  b.zB = b.zI + (-1.087) * b.s;
  b.zB += (1.-brkRun(b))*(0.941)*b.s;
  b.hold = 0.;
  return b;
}
float brkTnLip(Brk b, float t) {
  float Dn = b.D / b.rs;
  float dt=(t-b.ti)/b.rs;
  return dt+Dn*(1.-smoothstep(BRK_TE-max(3.65*Dn,.51),BRK_TE,dt));
}
#define BRK_HOLD_R 0.15
float brkTn(Brk b, float t) {
  float tn = brkTnLip(b, t);
  return tn;
}
float brkSurge(Brk b,float tn){
  float longWave=sin(1.73*b.x+32.6*b.seed-1.96*tn);
  return b.variation*(.58*longWave+.42*sin(4.71*b.x-47.3*b.seed+3.18*tn+.87*longWave));
}
BrkStage sectionStage(Brk b,float tn){
  BrkStage g=brkStage(tn);
  float build=b.pitchBias*smoothstep(-1.62,-.76,tn)*(1.-smoothstep(-.76,BRK_TE,tn));
  g.ya+=.051*build;
  g.yt-=.021*build;
  g.lf*=1.-.19*build;
  float lean=b.pitchBias*smoothstep(-.94,-.48,tn)*(1.-smoothstep(-.24,.045,tn));
  g.hw+=.055*lean;
  g.uw-=.027*lean;
  g.m*=1.+.084*lean;
  g.st+=.97*lean*g.st*(1.-g.st);
  float load=smoothstep(-1.1,BRK_TE,tn);
  float fan=(1.-smoothstep(.22,.97,b.style))*load;
  float fold=smoothstep(lerp(-.23,-.058,b.style),.244,tn);
  g.lf*=1.+.36*fan-.24*b.kap*load+(.32+.29*b.spill)*fold;
  g.st*=(1.-.58*fan)*(1.-.68*fold);
  g.m=lerp(g.m*(1.+.53*b.kap*load),1.67,.87*fan);
  g.uw=lerp(g.uw,.47,.72*fan);
  g.hw+=.07*b.kap*load;
  g.lb*=1.+.105*load-.13*fan;
  g.ya*=1.-.34*fan*smoothstep(BRK_TE,.10,tn)-.16*fold;
  return g;
}
float2 brkApex(Brk b, BrkStage g, float tn) {
  float k=lerp(b.s,b.rs,1.-smoothstep(-2.,-.8,tn));
  float correction=(b.zB-b.zI)+(1.087)*b.s;
  float atLaunch=smoothstep(-1.12,BRK_TE,tn)*(1.-smoothstep(BRK_TE,.52,tn));
  return float2(b.zI+g.za*k+atLaunch*correction,g.ya*b.s);
}
float brkCrestZ(Brk b, float t) {
  float tn = brkTn(b, t);
  return brkApex(b, brkStage(tn), tn).x;
}
float brkCrestSpeed(Brk b, float t) { return (brkCrestZ(b, t + 0.01) - brkCrestZ(b, t - 0.01)) / 0.02; }
float brkHeight(Brk b, float t) {
  BrkStage g = brkStage(brkTn(b, t));
  return (g.ya - g.yt) * b.s * (BRK_HREF / 0.621);
}
float brkSteep(Brk b, float t) { return brkStage(brkTn(b, t)).st; }
float2 brkFcos(float u) { u = clamp(u, 0.0, 1.0); return float2(0.5 + 0.5 * cos(3.14159265 * u), -1.5707963 * sin(3.14159265 * u)); }
float2 brkFsteep(float u, float uw, float hw, float m, float p) {
  u = clamp(u, 0.0, 1.0);
  float span=u<uw?uw:1.-uw;
  float dh=u<uw?1.-hw:hw;
  float d=abs(u-uw)/span;
  float a=d*(1.5-.5*d*d);
  float k=(2./3.)*m*span/dh;
  float inv=rsqrt(max(1.+(k*k-1.)*a*a,1.e-6));
  float toe=(1.-d)*(1.-d)*(1.+.5*d)*(1.+a)*inv*inv/(1.+k*a*inv);
  float level=u<uw?1.-dh*toe:dh*toe;
  return float2(level,-m*(1.-d*d)*inv*inv*inv);
}
float2 brkShape(BrkStage g, float xi) {
  if (xi < 0.0) {
    float e = exp(2. * xi / g.lb);
    float inv = 1. / (1. + e);
    float h = g.ya * 4. * e * inv * inv;
    return float2(h, h * (2. / g.lb) * (1. - e) * inv);
  }
  if (xi > g.lf) {
    const float La = 1.5;
    float e = (xi - g.lf) / La;
    float ex = exp(-e * e);
    return float2(g.yt * ex, g.yt * ex * (-2.0 * e / La));
  }
  float u = xi / g.lf;
  float2 F=brkFcos(u);
  if(g.st>0.)F=lerp(F,brkFsteep(u,g.uw,g.hw,g.m,g.p),g.st);
  return float2(g.yt + (g.ya - g.yt) * F.x, (g.ya - g.yt) * F.y / g.lf);
}
float brkFrontXi(BrkStage g, float h) {
  if(g.st>=1.){
    float side=h>g.hw?-1.:1.;
    float span=h>g.hw?g.uw:1.-g.uw;
    float dh=h>g.hw?1.-g.hw:g.hw;
    float gap=clamp((h>g.hw?1.-h:h)/dh,0.,1.);
    float r=1.-gap;
    float k=(2./3.)*g.m*span/dh;
    float angle=atan2(r,k*sqrt(gap*(1.+r)));
    return g.lf*(g.uw+side*span*2.*sin(angle/3.));
  }
  float lo = 0.0, hi = 1.0;
  int nIt = 12;
  for (int k = 0; k < nIt; k++) {
    float u = 0.5 * (lo + hi);
    float F = lerp(brkFcos(u).x, brkFsteep(u, g.uw, g.hw, g.m, g.p).x, g.st);
    if (F > h) lo = u; else hi = u;
  }
  return 0.5 * (lo + hi) * g.lf;
}
float3 brkProfileSection(float4 params, BrkStage g, float apex, float tn, float z) {
  if (params.y <= 0.0 || tn < (-6) || tn > BRK_TEND) return (float3)(0.0);
  float2 e = brkShape(g, (z - apex) / params.x);
  float birth=brkBirth(apex,tn);
  float amp = birth * (1.0 - smoothstep(0.6, BRK_TEND, tn)) * params.y;
  float fade = 1.0 - smoothstep(-1.0, 0.1, z);
  float k = amp * fade;
  float xi = (z - apex) / params.x;
  if(xi<0. && tn>-.56){
    float into=smoothstep(-.56,-.19,tn);
    float span=.71+.28*params.z;
    float q=clamp(-xi/span,0.,1.);
    float weight=into*q*q*(3.-2.*q);
    float dw=-into*6.*q*(1.-q)/span;
    float phase=clamp((tn+.256+.34*params.w)/1.14,0.,1.);
    float shoulder=(.493-.08*params.z)*(1.-phase*phase*(3.-2.*phase));
    float lb=2.48+.23*params.z+.71*phase;
    float slope=tanh(xi/lb),height=shoulder*max(0.,1.-slope*slope);
    e.y=lerp(e.y,-2.*height*slope/lb,weight)+dw*(height-e.x);
    e.x=lerp(e.x,height,weight);
  }
  float tail = min(xi,0.) / (.195 + .19*params.z);
  float drop = max(0.,g.ya-e.x) / (.041+.115*params.z);
  float crestW = exp(-tail*tail-step(0.,xi)*drop*drop);
  return float3(e.x * params.x * k, e.y * k, crestW * k);
}
float3 brkProfileS(Brk b, BrkStage g, float2 A, float tn, float z) {
  return brkProfileSection(float4(b.s,b.str,b.spill,b.kap),g,A.x,tn,z);
}
float3 brkProfile(Brk b, float z, float t) {
  float tn = brkTn(b, t);
  if(tn < -6. || tn>BRK_TEND || b.str<=0.)return (float3)(0.);
  BrkStage g = sectionStage(b,tn);
  return brkProfileS(b, g, brkApex(b, g, tn), tn, z);
}
float brkArrival(Brk b, float t) { return (t - b.ti + b.D) / b.rs; }
float brkWhitecapOnset(Brk b) { return lerp(-0.85, -0.30, smoothstep(0.3, 0.9, b.spill)) - 0.45 * (1.0 - smoothstep(0.35, 0.6, b.s)); }
float brkWhitecap(Brk b, float t) {
  float patchy = smoothstep(0.15, 0.75, 0.5 + 0.5 * sin(b.x * 3.3 + b.seed * 17.0) * sin(b.x * 1.7 + b.seed * 5.0 + 1.0));
  float spill = smoothstep(0.3, 0.9, b.spill);
  float a = brkArrival(b, t) - brkWhitecapOnset(b);
  return lerp(smoothstep(0.0, 0.4, a) * 0.45 * patchy, smoothstep(0.0, 0.12, a), spill);
}
float brkCrestFoam(Brk b, float t, float crestW) {
  float tn = brkTn(b, t);
  float spill=clamp(.65*b.spill+.42*(1.-b.style),0.,1.);
  float band=sin(3.8*b.x+41.*b.seed-tn)*.58+sin(9.41*b.x-17.*b.seed+2.*tn)*.42;
  float gust=smoothstep(-.28,.77,band+.33*spill);
  float cap=smoothstep(-.52-.37*spill-.24*gust-.14*b.pitchBias,-.09,tn);
  float vent=1.-smoothstep(.034,.32+.19*spill,tn);
  float feather=smoothstep(-.95,-.53,tn)*(1.-smoothstep(BRK_TE,-.15,tn));
  float wisp=feather*gust*smoothstep(.19,.87,b.pitchBias+.39*b.ledge);
  return crestW*vent*(cap*(.065+.69*gust)*(.65+.35*spill)+.24*wisp);
}
static const float2 BRK_RELEASE_SLOPE=float2(
  (1.4594594594594594),
  (0.28040540540540543));
struct BrkLip {
  float2 A;
  float2 R;
  float2 T;
  float2 P1, P2;
  float2 pocket;
  float2 vT;
  float wR;
  float wT;
  float fl;
  float grow;
  float tn;
  BrkStage g;
};
float2 brkLipV0(Brk b) {
  float run=brkRun(b);
  return float2((2.219339622641509)*run*b.rs,b.vy0);
}
BrkLip brkLipSection(Brk b, float tn, BrkStage g, float2 apex) {
  BrkLip L;
  L.tn = tn;
  L.g = g;
  L.A = apex;
  L.grow = smoothstep(BRK_TB, BRK_TB + 0.06, tn);
  L.wR = 0.075 * b.s;
  float rootGrowth=smoothstep(BRK_TB,BRK_TE+.107,tn);
  L.wR*=lerp(.84,1.47+1.04*smoothstep(.28,.93,b.style),rootGrowth);
  L.R = L.A + float2(lerp(0.02, 0.10, smoothstep(BRK_TB, BRK_TE + 0.05, tn)) * b.s, -0.5 * L.wR);
  L.R.x=L.A.x+lerp(.009,.084,smoothstep(BRK_TB,BRK_TE+.065,tn))*b.s;
  L.R.y-=.022*b.s*(1.-rootGrowth);
  float2 rel = float2((0.146), (-0.05)) * b.s;
  float2 V0 = brkLipV0(b);
  if (tn < BRK_TE) {
    float f = smoothstep(BRK_TB, BRK_TE, tn);
    float u=(tn-BRK_TB)/(BRK_TE-BRK_TB);
    float2 endSlope=(V0*b.rs-BRK_RELEASE_SLOPE*b.s)*(BRK_TE-BRK_TB);
    float pull=u*(1.-u);
    L.T=L.A+lerp(float2(.012,-.104)*b.s,rel,f)
        +u*u*(u-1.)*endSlope+float2(.23,.12)*b.s*b.pitchBias*pull*pull;
    L.vT=lerp(float2(1.5,.19)*b.rs,V0,f);
    L.fl = 0.0;
  } else {
    float2 Te=float2(b.zB,(0.556)*b.s)+rel;
    L.fl = (tn - BRK_TE) * b.rs;
    float fb = min(L.fl, b.Tj);
    L.T = Te + V0 * fb + float2(0.0, -0.5 * G_ACC * fb * fb);
    L.vT = V0 + float2(0.0, -G_ACC * fb);
    if (L.fl > b.Tj) {
      float a = L.fl - b.Tj;
      L.T += float2(V0.x * a * 0.6, -0.25 * b.s * smoothstep(0.0, 0.25 * b.rs, a));
    }
  }
  float weak=1.-smoothstep(.24,.67,b.style);
  float tongues=.5+.32*sin(4.34*b.x+28.*b.seed)+.18*sin(10.67*b.x-48.*b.seed);
  float slip=weak*smoothstep(.0,.095,L.fl/b.rs)*(1.-smoothstep(-.12,0.,tn));
  if(slip>0.){
    L.T.x+=slip*b.s*(.122*tongues-.058);
    float face=brkShape(g,(L.T.x-L.A.x)/b.s).x*b.s;
    float attach=face+b.s*(.013+.047*tongues);
    L.T.y=lerp(L.T.y,min(L.T.y,attach),slip*(.99-.32*tongues));
  }
  float2 ch = L.T - L.R;
  float len = max(length(ch), 1e-4);
  float2 dT = normalize(ch / len + normalize(L.vT));
  L.P1 = L.R + float2(0.45 * max(ch.x, 0.02 * b.s) + 0.1 * len, 0.0);
  L.P2 = L.T - dT * 0.35 * len;
  float hook=smoothstep(.18,.81,b.style)
            *smoothstep(.0,lerp(.182,.109,b.style)-.029*b.pitchBias,L.fl/b.rs);
  hook*=1.-smoothstep(.0,.13,tn);
  L.P1=lerp(L.P1,L.R+float2(.39*ch.x,.17*ch.y),slip);
  L.P2=lerp(L.P2,L.R+float2(.68*ch.x,.54*ch.y),slip);
  float aspect=clamp(2.68-.67*b.ledge-.24*(b.style-.5)-.22*b.kap-.24*b.pitchBias,1.78,3.08);
  L.pocket=float2(hook*(.24+.11*b.style),1.299038106/aspect);
  L.P1=lerp(L.P1,L.R+float2(.795*max(ch.x,.094*b.s),.133*len),hook);
  L.P2=lerp(L.P2,L.T+float2((.179+.19*b.kap)*len,.81*max(-ch.y,.042*b.s)+.132*len),hook);
  float rim=.109+(.016*sin(b.x*9.2+b.seed*61.)+.011*sin(b.x*21.8-b.seed*78.))*(1.-smoothstep(-.11,.0,tn));
  rim*=1.-(.10+.064*b.pitchBias)*smoothstep(BRK_TB,BRK_TE,tn)*(1.-smoothstep(-.28,-.08,tn));
  L.wT = rim*b.s*lerp(.54,1.,smoothstep(BRK_TB,BRK_TE+.09,tn))
       *(1.-.312*min(L.fl/b.Tj,1.))*L.grow;
  return L;
}
BrkLip brkLip(Brk b, float t) {
  float tn=max(brkTnLip(b,t),BRK_TB);
  BrkStage g=sectionStage(b,tn);
  return brkLipSection(b,tn,g,brkApex(b,g,tn));
}
float4 brkLipCurve(BrkLip L, float sg) {
  float u = 1.0 - sg;
  float2 p = u * u * u * L.R + 3.0 * u * u * sg * L.P1 + 3.0 * u * sg * sg * L.P2 + sg * sg * sg * L.T;
  float2 dp = 3.0 * u * u * (L.P1 - L.R) + 6.0 * u * sg * (L.P2 - L.P1) + 3.0 * sg * sg * (L.T - L.P2);
  float2 axis=L.T-L.R, normal=float2(-axis.y,axis.x)*L.pocket.y;
  float h=sg*sg;
  float2 inside=L.R+h*axis+(sg-sg*h)*normal;
  float ramp=smoothstep(.0,.22,sg);
  float rampD=clamp(sg/.22,0.,1.);
  rampD=6.*rampD*(1.-rampD)/.22;
  dp=lerp(dp,2.*sg*axis+(1.-3.*h)*normal,L.pocket.x*ramp)
    +(inside-p)*L.pocket.x*rampD;
  p=lerp(p,inside,L.pocket.x*ramp);
  float l = length(dp);
  return float4(p, l > 1e-6 ? dp / l : float2(1.0, 0.0));
}
float brkLipWidth(BrkLip L, float sg) { return L.wT + (L.wR - L.wT) * pow(1.0 - clamp(sg, 0.0, 1.0), 0.8); }
float3 brkJet(Brk b, float sigma, float t) {
  BrkLip L = brkLip(b, t);
  float sg = 1.0 - clamp(sigma, 0.0, 1.0);
  float4 c = brkLipCurve(L, sg);
  return float3(c.xy, brkLipWidth(L, sg));
}
float brkImpactSpeed(Brk b) {
  float2 v = brkLipV0(b) + float2(0.0, -G_ACC * b.Tj);
  return length(v);
}
static const float uInjMass=2.4, uInjSpeed=1., uFoamSpill=24.;
static const float4 uInjJ=float4(.17,.15,2.875,3.55), uInjR=float4(.55,.3,1.2,2.2);
static const float4 uInjL=float4(.05,.025,.012,.15), uFoamSrc=float4(6.,.43,2.,1.);
static const float2 uFoamSpillK=float2(1.5,1.8);


float brkGamma(float tau, float T) { return tau > 0.0 ? tau / (T * T) * exp(-tau / T) : 0.0; }
float brkThrow(Brk b) {
  return clamp(brkRun(b)*lerp(.54,1.,smoothstep(.23,.98,b.style)),.33,1.1);
}
float4 brkCollapse(Brk b){
  float pitch=brkThrow(b);
  float loose=clamp(.68*b.spill+.56*(1.-pitch),0.,1.);
  float duration=clamp(.66+.23*b.rs+.26*loose-.41*b.kap,.71,1.24);
  float lag=clamp((.245+.295*pitch-.094*b.ledge)*(.48+.52*b.rs),.245,.72);
  return float4(uInjJ.x*lerp(.52,1.19,pitch),duration,lag,.97+.54*loose);
}
float brkLobes(Brk b) {
  float x = b.x;
  float far = smoothstep(4.0, 8.0, abs(x));
  float ph = far * 2.5 * sin(0.37 * x + b.seed * 5.1 + 1.7 * sin(0.13 * x));
  float am = lerp(1.0, 0.45 + 0.9 * (0.5 + 0.5 * sin(0.29 * x + b.seed * 3.3) * sin(0.71 * x + 1.1)), far);
  float wm = 1.1 * sin(1.9 * x + b.seed * 13.7) + 0.6 * sin(4.4 * x + b.seed * 29.3);
  float fine = 0.6 * sin(24.1 * x + b.seed * 53.3 + 2.1 * sin(3.7 * x + b.seed * 9.0)) + 0.4 * sin(37.9 * x + b.seed * 71.9 + 1.7 * sin(5.9 * x + b.seed * 4.0));
  return am * (uInjL.x * sin(5.236 * x + b.seed * 37.1 + ph) + uInjL.y * sin(14.96 * x + b.seed * 91.7 + wm + 1.9 * ph)
       + uInjL.z * fine);
}
float brkRunupMod(float x, float seed) {
  float far = smoothstep(4.0, 8.0, abs(x));
  float und = 0.6 * sin(0.21 * x + seed * 7.3 + 0.5 * sin(0.09 * x + seed * 3.1)) + 0.4 * sin(0.47 * x + seed * 13.1);
  float cph = x / 17.0 + 0.25 * sin(x / 23.0 + 1.1);
  float horn = 1.0 - abs(sin(3.14159 * cph));
  return far * (0.14 * und + 0.13 * (1.0 - 2.0 * horn * horn));
}
float brkLanding(Brk b,float age){
  float u=b.x+23.*b.seed;
  float sweep=.11*sin(u*2.32-age*2.)+.054*sin(u*5.41+age*3.);
  return b.rs*sweep*(.48+.64*smoothstep(.0,.29,age))*brkThrow(b);
}
float jetTravel(Brk b, float age) {
  float dt=max(0.,age);
  return .045*b.rs+uInjJ.z*brkThrow(b)*dt/(1.+1.48*dt)+brkLanding(b,dt);
}
float3 brkInjection(Brk b,float2 xz, float t) {
  float3 src = (float3)(0.0);
  {
    float crestZ=brkCrestZ(b,t);
    float tau = t - b.ti;
    if (tau < -0.1 || tau > 3.0) return src;
    float hs = sqrt(b.H / 0.45);
    float M = uInjMass * 0.2025 * pow(b.H / 0.45, 1.5) * b.str * 1.0;
    float4 collapse=brkCollapse(b);
    float tJ = tau + 0.04;
    float zJ = b.zI + jetTravel(b,tJ);
    float sJ = 0.22 * hs * collapse.w + 0.20 * tJ;
    float qJ = M * collapse.x * brkGamma(tJ, uInjJ.y*collapse.y) * exp(-0.5 * pow((xz.y - zJ) / sJ, 2.0)) / (2.5066 * sJ);
    float tR = tau - uInjR.x*collapse.z;
    float zR = lerp(crestZ,b.zI,.5) + .79*brkLanding(b,tR) + uInjR.z * max(tR, 0.0);
    float sR = 0.30 * hs * collapse.w + 0.15 * max(tR, 0.0);
    float qR = M * (1.0 - collapse.x) * brkGamma(tR, uInjR.y*collapse.y) * exp(-0.5 * pow((xz.y - zR) / sR, 2.0)) / (2.5066 * sR);
    float thr = brkThrow(b);
    float mz = uInjSpeed * (qJ * uInjJ.w * lerp(0.5, 1.0, thr) + qR * uInjR.w * lerp(0.6, 1.0, thr))
             * (1.0 + brkLobes(b)) * (1.0 + 0.5 * brkRunupMod(b.x, b.seed));
    float sweep = uInjL.w + (.095+.14*b.spill)*sin(2.83*b.x+51.*b.seed-1.91*tau)
                           + .071*sin(7.9*b.x-31.*b.seed+3.11*tau);
    float normal=mz*rsqrt(1.+sweep*sweep);
    src += float3(qJ+qR,normal,normal*sweep);
  }
  return src;
}
float brkFoam(Brk b,float2 xz, float t) {
  float f = 0.0;
  {
    float crestZ=brkCrestZ(b,t);
    float tau = t - b.ti;
    float spl = smoothstep(0.5, 0.9, b.spill) * (1.0 - smoothstep(0.1, 0.3, b.style)) * b.str;
    if (spl > 0.0 && tau > -0.3 && tau < 2.4) {
      float on = smoothstep(-0.3, 0.0, tau) * (1.0 - smoothstep(uFoamSpillK.y - 1.1, uFoamSpillK.y, tau));
      float zc = b.zI + 0.1 + uFoamSpillK.x * max(tau, 0.0);
      f += uFoamSpill * spl * (b.H / 0.45) * on * exp(-0.5 * pow((xz.y - zc) / (0.3 + 0.2 * max(tau, 0.0)), 2.0));
    }
    if (tau < -0.1 || tau > 3.0) return f;
    float E = (b.H * b.H) / (0.45 * 0.45) * b.str * lerp(0.6, 1.0, b.style);
    float2 gain = (float2)1.;
    float4 collapse=brkCollapse(b);
    float pocket = (xz.y-b.zI+.34*b.s)/(.21+.18*b.s);
    float trapped = exp(-.5*pocket*pocket)*brkGamma(tau+.018*b.rs,.16*b.rs);
    f += 1.04 * b.s * b.str * gain.y * trapped * (.54+.46*b.style);
    float tJ = tau + 0.04;
    float zJ = b.zI + jetTravel(b,tJ);
    float sJ = uFoamSrc.w * (0.25*collapse.w + 0.30 * max(tJ, 0.0));
    f += E * gain.y * uFoamSrc.x * brkGamma(tJ, uFoamSrc.y*collapse.y) * exp(-0.5 * pow((xz.y - zJ) / sJ, 2.0));
    float tR = tau - uInjR.x*collapse.z;
    float zR = lerp(crestZ,b.zI,.5)+.79*brkLanding(b,tR)+uInjR.z*max(tR,0.);
    float sR = 0.35*collapse.w + 0.2 * max(tR, 0.0);
    f += E * gain.x * uFoamSrc.z * brkGamma(tR, 0.4*collapse.y) * exp(-0.5 * pow((xz.y - zR) / sR, 2.0));
  }
  return f;
}
float brkSectionKeep(BrkStage g,float apex,float scale,float strength,float tn,float z,float fade){
  float xi = (z - apex) / scale;
  if (xi < -0.8 || xi > g.lf) return 1.;
  float amp = smoothstep(-23.0, -13.0, apex) * (1.0 - smoothstep(0.6, BRK_TEND, tn)) * strength * fade;
  float eta = brkShape(g, xi).x * scale * amp;
  float raised = smoothstep(0.012, 0.06, eta - 0.5 * g.yt * scale * amp);
  float front = smoothstep(-0.8, -0.2, xi);
  float grown = smoothstep(-2.4, -1.5, tn);
  float live = 1.0 - smoothstep(-.047,.23,tn);
  return 1.0 - front * raised * grown * live;
}
float brkSweFoamKeep(Brk b,float2 xz, float t) {
  float keep = 1.0;
  if (xz.y < -9.0 || xz.y > 0.6) return keep;
  float fade = 1.0 - smoothstep(-1.0, 0.1, xz.y);
  {
    if (b.str <= 0.0) return keep;
    float tn = brkTn(b, t);
    if (tn < -2.4 || tn > 0.5) return keep;
    BrkStage g = sectionStage(b,tn);
    float2 A = brkApex(b, g, tn);
    keep=min(keep,brkSectionKeep(g,A.x,b.s,b.str,tn,xz.y,fade));
  }
  return keep;
}
#endif
