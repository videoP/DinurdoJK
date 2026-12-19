// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
// core/look.js pre-grade skyLut, glsl/common.js and glsl/water.js.
static const float3 uGlowTint=float3(.116,.388,.435), uMilkColor=float3(.55,.615,.696);
static const float3 uWaterAtten=float3(.455,.112,.103), uDeepColor=float3(.008,.1,.156);
static const float3 uSunColor=3.58*float3(1.,.9,.768), uSkyAmb=float3(.246,.311,.406);
struct ExploreSky { float4 profile[256]; };
[[vk::binding(18,0)]] ConstantBuffer<ExploreSky> sbSky;
float3 skyAmbient(float3 N) {
  float3 ground = float3(0.13, 0.12, 0.11);
  return lerp(ground, uSkyAmb, 0.62 + 0.38 * N.y);
}
float fresnelWater(float cosI) {
  cosI = clamp(cosI, 0.0, 1.0);
  float eta = 1.0 / 1.333;
  float cosT = sqrt(max(1.0 - eta * eta * (1.0 - cosI * cosI), 0.0));
  float rs = (cosI - 1.333 * cosT) / (cosI + 1.333 * cosT);
  float rp = (1.333 * cosI - cosT) / (1.333 * cosI + cosT);
  return clamp(0.5 * (rs * rs + rp * rp), 0.0, 1.0);
}
float sb_D_GGX(float NoH, float a) { float a2 = a * a; float d = NoH * NoH * (a2 - 1.0) + 1.0; return a2 / (3.14159265 * d * d); }
float V_SmithGGXCorrelated(float NoV, float NoL, float a) {
  float a2 = a * a;
  float gv = NoL * sqrt(NoV * NoV * (1.0 - a2) + a2);
  float gl = NoV * sqrt(NoL * NoL * (1.0 - a2) + a2);
  return 0.5 / max(gv + gl, 1e-5);
}
float smithG1(float tE, float sigS) {
  if (tE <= 0.0) return 0.0;
  float a = tE / (1.41421 * max(sigS, 1e-3));
  if (a >= 1.6) return 1.0;
  float L = (1.0 - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a);
  return 1.0 / (1.0 + L);
}
float3 shadeFoam(float3 N, float dense, float3 uSunDir) {
  float wrap = clamp((dot(N, uSunDir) + 0.8) / 1.8, 0.0, 1.0);
  float3 albedo = float3(0.91, 0.93, 0.905);
  float3 c = albedo * (uSunColor * wrap / 3.14159 + skyAmbient(N) * 1.0);
  return c * lerp(1.0, 0.93, dense);
}
float highCloudAmount(float3 d) {
  float h = max(d.y, 0.09);
  float2 q = d.xz / h;
  q = mul(q,float2x2(0.92,0.39,-0.39,0.92));
  float broad = sb_vnoise(q * float2(0.38, 0.9) + 31.6);
  float strands = sb_vnoise(q * float2(0.7, 7.0) + float2(4.1, broad * 2.0));
  float fine = sb_vnoise(q * float2(2.1, 21.0) + broad * 3.0);
  float density = smoothstep(0.57, 0.82, broad) * smoothstep(0.24, 0.76, strands * 0.75 + fine * 0.25);
  return density * 0.095 * smoothstep(0.08, 0.22, d.y);
}
float skySunLobe(float g) { return 1.0 + 4.05 * exp(-g / 0.7); }
// Relative sky radiance (rgb) of direction d with respect to the measured profile at azimuth 0.
float3 skyAzimuthGain(float3 d,float3 uSunDir) {
  float sy = clamp(d.y, 0.0, 1.0);
  float ch = sqrt(max(1.0 - sy * sy, 0.0));
  float2 hz = d.xz / max(length(d.xz), 1e-5);
  float3 dd = float3(hz.x * ch, sy, hz.y * ch);
  float g = acos(clamp(dot(dd, uSunDir), -1.0, 1.0));
  float g0 = acos(clamp(sy * uSunDir.y - ch * uSunDir.z, -1.0, 1.0));   // same elevation, azimuth 0 (-z)
  float F = skySunLobe(g) / skySunLobe(g0);
  float fe = clamp(degrees(asin(sy)) / 22.0, 0.0, 1.0);
  return pow((float3)F, lerp(float3(2.03, 1.0, 1.0), float3(2.16, 1.26, 0.88), fe));
}
float3 skyRefl(float3 d,float3 gain,float cloud) {
  float x=sqrt(saturate(d.y))*255.;
  int i=int(x);
  float3 c=lerp(sbSky.profile[i].rgb,sbSky.profile[min(i+1,255)].rgb,frac(x));
  c=lerp(c*gain,float3(.68,.73,.75),cloud);
  return lerp(uDeepColor*1.1+float3(.02,.05,.06),c,smoothstep(-.07,.009,d.y));
}
float4 roughReflection(float3 N, float3 V, float sigV, float sigS, float3 uSunDir) {
  float3 meanR=reflect(-V,N);
  float cloud=highCloudAmount(meanR);
  float3 gain=skyAzimuthGain(meanR,uSunDir);
  float mu0 = clamp(dot(N, V), -1.0, 1.0);
  float3 e = V - N * mu0;
  float le = length(e);
  e = le > 1e-5 ? e / le : float3(0.0, 0.0, 1.0);
  float d0 = asin(clamp(mu0, -1.0, 1.0));
  float sLo = max(-3.0 * sigV, tan(-d0 + 0.002));
  float sHi = 3.2 * sigV;
  if (sHi <= sLo) { sLo = tan(-d0 + 0.002); sHi = sLo + 0.1; }
  float3 acc = (float3)(0.0); float fAcc = 0.0, wAcc = 0.0;
  static const int K = 5;
  float s0 = max(sLo, 0.0);
  float iv = 0.5 / max(sigV * sigV, 1e-6);
  for (int i = 0; i < K; i++) {
    float s = lerp(sLo, sHi, (float(i) + 0.5) / float(K));
    float3 n = normalize(N + s * e);
    float mu = dot(n, V);
    if (mu <= 0.0) continue;
    float g = exp(-min((s * s - s0 * s0) * iv, 60.0));
    float w = g * mu / dot(n, N);
    float3 r = reflect(-V, n);
    float F = fresnelWater(mu);
    float G = smithG1(r.y / max(length(r.xz), 1e-4), sigS);
    acc += w * F * lerp(uDeepColor * 1.1 + float3(0.02, 0.05, 0.06), skyRefl(r,gain,cloud), G);
    fAcc += w * F;
    wAcc += w;
  }
  float4 result = (float4)(0.0);
  if (wAcc < 1e-12) result = float4(skyRefl(meanR,gain,cloud), 1.0);
  else result = float4(acc / wAcc, fAcc / wAcc);
  return result;
}
