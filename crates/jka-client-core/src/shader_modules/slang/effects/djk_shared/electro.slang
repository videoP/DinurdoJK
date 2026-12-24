// Slang adaptation of the supplied GLSL port of Humus's Electro demo.
// https://www.shadertoy.com/view/4scGWj
// http://humus.name/index.php?page=3D&ID=35
//
// Simplex noise by Nikita Miropolskiy, https://www.shadertoy.com/view/XsX3zB
// Creative Commons Attribution-NonCommercial-ShareAlike 3.0 Unported
// https://creativecommons.org/licenses/by-nc-sa/3.0/
// Attribute the author and link above in source. No commercial use.
// Distribute derivatives only under the same license. This adaptation
// retains those terms. Changes: Slang syntax and normalized ribbon inputs.

float3 electroRandom3(float3 c) {
    float j = 4096.0 * sin(dot(c, float3(17.0, 59.4, 15.0)));
    float3 r;
    r.z = frac(512.0 * j);
    j *= 0.125;
    r.x = frac(512.0 * j);
    j *= 0.125;
    r.y = frac(512.0 * j);
    return r - 0.5;
}

float electroSimplex3D(float3 p) {
    const float F3 = 0.3333333;
    const float G3 = 0.1666667;
    let s = floor(p + dot(p, float3(F3)));
    let x = p - s + dot(s, float3(G3));
    let e = step(float3(0.0), x - x.yzx);
    let i1 = e * (1.0 - e.zxy);
    let i2 = 1.0 - e.zxy * (1.0 - e);
    let x1 = x - i1 + G3;
    let x2 = x - i2 + 2.0 * G3;
    let x3 = x - 1.0 + 3.0 * G3;

    float4 w = float4(dot(x,x), dot(x1,x1), dot(x2,x2), dot(x3,x3));
    w = max(0.6 - w, 0.0);
    let d = float4(dot(electroRandom3(s), x),
                   dot(electroRandom3(s + i1), x1),
                   dot(electroRandom3(s + i2), x2),
                   dot(electroRandom3(s + 1.0), x3));
    w *= w;
    w *= w;
    return dot(d * w, float4(52.0));
}

float electroNoise(float3 m) {
    return 0.5333333 * electroSimplex3D(m)
         + 0.2666667 * electroSimplex3D(2.0 * m)
         + 0.1333333 * electroSimplex3D(4.0 * m)
         + 0.0666667 * electroSimplex3D(8.0 * m);
}

// st = fragCoord / iResolution.xy. The noise uses iResolution.x
// for BOTH axes, independently of the signed edge falloff coordinates.
float3 electroColor(float2 st, float heightOverWidth, float seconds) {
    let uv = st * 2.0 - 1.0;
    let p = st * float2(1.0, heightOverWidth);
    let p3 = float3(p, seconds * 0.4);
    let intensity = electroNoise(p3 * 12.0 + 12.0);
    let t = clamp(uv.x * -uv.x * 0.16 + 0.15, 0.0, 1.0);
    let y = abs(intensity * -t + uv.y);
    let g = pow(y, 0.2);
    float3 col = float3(1.70, 1.48, 1.78);
    col = col * -g + col;
    col *= col;
    col *= col;
    return col;
}
