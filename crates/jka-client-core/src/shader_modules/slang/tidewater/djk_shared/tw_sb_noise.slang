// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#ifndef DJK_SB_NOISE
#define DJK_SB_NOISE
float sb_square(float x) { return x*x; }
float sb_hash11(float p) { p = frac(p * 0.1031); p *= p + 33.33; p *= p + p; return frac(p); }
float sb_hash12(float2 p) { float3 p3 = frac(float3(p.xyx) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return frac((p3.x + p3.y) * p3.z); }
float2  sb_hash22(float2 p) { float3 p3 = frac(float3(p.xyx) * float3(0.1031, 0.1030, 0.0973)); p3 += dot(p3, p3.yzx + 33.33); return frac((p3.xx + p3.yz) * p3.zy); }
float3  sb_hash32(float2 p) { float3 p3 = frac(float3(p.xyx) * float3(0.1031, 0.1030, 0.0973)); p3 += dot(p3, p3.yxz + 33.33); return frac((p3.xxy + p3.yzz) * p3.zyx); }
float3  sb_hash33(float3 p3) { p3 = frac(p3 * float3(0.1031, 0.1030, 0.0973)); p3 += dot(p3, p3.yxz + 33.33); return frac((p3.xxy + p3.yxx) * p3.zyx); }
float sb_vnoise(float2 p) {
  float2 i = floor(p), f = frac(p);
  float2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float a = sb_hash12(i), b = sb_hash12(i + float2(1, 0)), c = sb_hash12(i + float2(0, 1)), d = sb_hash12(i + float2(1, 1));
  return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}
float3 sb_gnoised(float2 p) {
  float2 i = floor(p), f = frac(p);
  float2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float2 du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
  float2 ga = sb_hash22(i) * 2.0 - 1.0, gb = sb_hash22(i + float2(1, 0)) * 2.0 - 1.0;
  float2 gc = sb_hash22(i + float2(0, 1)) * 2.0 - 1.0, gd = sb_hash22(i + float2(1, 1)) * 2.0 - 1.0;
  float va = dot(ga, f), vb = dot(gb, f - float2(1, 0)), vc = dot(gc, f - float2(0, 1)), vd = dot(gd, f - float2(1, 1));
  float v = va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * (va - vb - vc + vd);
  float2 d = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
         + du * (u.yx * (va - vb - vc + vd) + float2(vb, vc) - va);
  return float3(v * 1.6, d * 1.6);
}
float sb_gnoise(float2 p) { return sb_gnoised(p).x; }
float sb_fbm(float2 p, int oct) {
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 8; i++) { if (i >= oct) break; s += a * sb_gnoise(p); p = mul(p,float2x2(1.6, 1.2, -1.2, 1.6)); a *= 0.5; }
  return s;
}
float sb_vnoise3(float3 p) {
  float3 i = floor(p), f = frac(p);
  float3 u = f * f * (3.0 - 2.0 * f);
  float n000 = sb_hash33(i).x, n100 = sb_hash33(i + float3(1,0,0)).x, n010 = sb_hash33(i + float3(0,1,0)).x, n110 = sb_hash33(i + float3(1,1,0)).x;
  float n001 = sb_hash33(i + float3(0,0,1)).x, n101 = sb_hash33(i + float3(1,0,1)).x, n011 = sb_hash33(i + float3(0,1,1)).x, n111 = sb_hash33(i + float3(1,1,1)).x;
  return lerp(lerp(lerp(n000, n100, u.x), lerp(n010, n110, u.x), u.y), lerp(lerp(n001, n101, u.x), lerp(n011, n111, u.x), u.y), u.z);
}
float3 sb_worley(float2 p) {
  float2 i = floor(p), f = frac(p);
  float f1 = 8.0, f2 = 8.0, id = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    float2 g = float2(x, y);
    float2 o = sb_hash22(i + g);
    float2 r = g + o - f;
    float d = dot(r, r);
    if (d < f1) { f2 = f1; f1 = d; id = sb_hash12(i + g); } else if (d < f2) { f2 = d; }
  }
  return float3(sqrt(f1), sqrt(f2), id);
}
float sb_sech2(float x) { float e = exp(-2.0 * abs(x)); float s = 2.0 * exp(-abs(x)) / (1.0 + e); return s * s; }
#endif
