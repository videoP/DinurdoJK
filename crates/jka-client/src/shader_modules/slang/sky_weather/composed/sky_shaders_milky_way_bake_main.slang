// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.milky_way.wgsl.bake_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }

[[vk::binding(0, 0)]] [vk::image_format("rgba8")] RWTexture2D<float4> band;

static const float PI = 3.141592653589793;

static const float DEGREES = 0.017453292519943295;

float blob(float l, float b, float2 centre, float size, float aspect, float tilt) {
    let c = cos(tilt * DEGREES);
    let s = sin(tilt * DEGREES);
    let dl = l / DEGREES - centre.x;
    let db = b / DEGREES - centre.y;
    let along = (dl * c + db * s) / aspect;
    let across = db * c - dl * s;
    return exp((along * along + across * across) / (-2.0 * size * size));
}

float mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float mx_trilerp(float v0, float v1, float v2, float v3, float v4, float v5, float v6, float v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}

float mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float mx_gradient_float3(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

uint mx_rotl32(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b; c -= mx_rotl32(b, 14u);
    a ^= c; a -= mx_rotl32(c, 11u);
    b ^= a; b -= mx_rotl32(a, 25u);
    c ^= b; c -= mx_rotl32(b, 16u);
    a ^= c; a -= mx_rotl32(c, 4u);
    b ^= a; b -= mx_rotl32(a, 14u);
    c ^= b; c -= mx_rotl32(b, 24u);
    return c;
}

uint mx_hash_int3(int x, int y, int z) {
    let start = 0xdeadbeefu + (3u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start + uint(z));
}

float mx_noise_float3(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let f = p - cell;
    let u = mx_fade(f.x);
    let v = mx_fade(f.y);
    let w = mx_fade(f.z);
    let result = mx_trilerp(
        mx_gradient_float3(mx_hash_int3(X, Y, Z), f.x, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z), f.x - 1.0, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z), f.x, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z), f.x - 1.0, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y, Z + 1), f.x, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z + 1), f.x - 1.0, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z + 1), f.x, f.y - 1.0, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z + 1), f.x - 1.0, f.y - 1.0, f.z - 1.0),
        u, v, w);
    return 0.982 * result;
}

float mx_fractal_noise_float(float3 p_in, int octaves, float lacunarity, float diminish) {
    var p = p_in;
    var result = 0.0;
    var amplitude = 1.0;
    for (var i = 0; i < octaves; i++) {
        result += amplitude * mx_noise_float3(p);
        amplitude *= diminish;
        p *= lacunarity;
    }
    return result;
}

float3 mx_trilerp3(float3 v0, float3 v1, float3 v2, float3 v3, float3 v4, float3 v5, float3 v6, float3 v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}

float3 mx_gradient_vec3(uint3 hash, float x, float y, float z) {
    return float3(mx_gradient_float3(hash.x, x, y, z), mx_gradient_float3(hash.y, x, y, z), mx_gradient_float3(hash.z, x, y, z));
}

uint3 mx_hash_vec3(int x, int y, int z) {
    let h = mx_hash_int3(x, y, z);
    return uint3(h & 0xffu, (h >> 8u) & 0xffu, (h >> 16u) & 0xffu);
}

float3 mx_noise_vec3(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let f = p - cell;
    let u = mx_fade(f.x);
    let v = mx_fade(f.y);
    let w = mx_fade(f.z);
    let result = mx_trilerp3(
        mx_gradient_vec3(mx_hash_vec3(X, Y, Z), f.x, f.y, f.z),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y, Z), f.x - 1.0, f.y, f.z),
        mx_gradient_vec3(mx_hash_vec3(X, Y + 1, Z), f.x, f.y - 1.0, f.z),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y + 1, Z), f.x - 1.0, f.y - 1.0, f.z),
        mx_gradient_vec3(mx_hash_vec3(X, Y, Z + 1), f.x, f.y, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y, Z + 1), f.x - 1.0, f.y, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X, Y + 1, Z + 1), f.x, f.y - 1.0, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y + 1, Z + 1), f.x - 1.0, f.y - 1.0, f.z - 1.0),
        u, v, w);
    return 0.982 * result;
}

float ridges(float3 p, float sharpness) {
    return pow(max(1.0 - abs(mx_noise_float3(p)), 0.0), sharpness);
}

float lane(float b_degrees, float centre, float width, float strength) {
    let t = (b_degrees - centre) / width;
    return exp(-(t * t)) * strength;
}

float3 milky_way(float3 g) {
    let l = atan2(g.y, g.x);
    let b = asin(clamp(g.z, -1.0, 1.0));
    let height = abs(b);
    let l_degrees = l / DEGREES;
    let b_degrees = b / DEGREES;
    let toward = pow(cos(l) * 0.5 + 0.5, 1.6);
    let thickness = (toward * 4.2 + 2.4) * DEGREES;
    let disc = (toward * 0.62 + 0.14) * exp(-(height / thickness));
    let thick = (toward * 0.7 + 0.3) * 0.07 * exp(-(height / (15.0 * DEGREES)));
    let bulge = blob(l, b, float2(0.0, -1.0), 5.5, 1.45, 0.0) * 1.05 + blob(l, b, float2(0.0, -1.0), 12.0, 1.3, 0.0) * 0.3;
    let star_clouds = blob(l, b, float2(3.0, -4.5), 3.2, 1.3, 0.0) * 0.55
        + blob(l, b, float2(27.0, -2.0), 2.6, 1.5, 0.0) * 0.4
        + blob(l, b, float2(75.0, 1.0), 5.0, 2.2, 0.0) * 0.28
        + blob(l, b, float2(-73.0, -1.0), 4.0, 2.0, 0.0) * 0.3
        + blob(l, b, float2(-30.0, -1.0), 4.0, 2.5, 0.0) * 0.22;
    let lumps = smoothstep(-0.5, 0.8, mx_fractal_noise_float(g * 5.5, 5, 2.1, 0.55)) * 0.8 + 0.5;
    let fine = mx_fractal_noise_float(g * 30.0 + 7.3, 4, 2.2, 0.55) * 0.3 + 1.0;
    let grain = mx_noise_float3(g * 430.0) * 0.25 + 1.0;
    let light = ((disc * lumps + star_clouds * (lumps * 0.5 + 0.6)) * fine + bulge * (lumps * 0.25 + 0.8)) * grain + thick;
    let warped = g + mx_noise_vec3(g * 3.3) * 0.065 + mx_noise_vec3(g * 9.1 + 3.0) * 0.018;
    let along = warped * float3(1.0, 1.0, 4.0);
    let filaments = ridges(along * 10.0, 4.0) * 0.6 + ridges(along * 21.0 + 1.9, 4.0) * 0.4;
    let mottled = smoothstep(-0.2, 0.7, mx_fractal_noise_float(along * 7.0 + 2.7, 4, 2.1, 0.55));
    let wander = mx_fractal_noise_float(float3(l * 2.2, 3.1, 0.0), 3, 2.0, 0.5) * 1.3;
    let rift = lane(b_degrees, wander + smoothstep(80.0, 10.0, l_degrees) * -1.4 + 2.0, toward * 1.6 + 1.4,
        smoothstep(92.0, 78.0, l_degrees) * smoothstep(-22.0, -4.0, l_degrees) * 2.1);
    let central = lane(b_degrees, wander * 0.4 - 0.6, 1.1, smoothstep(-30.0, -10.0, l_degrees) * smoothstep(20.0, 8.0, l_degrees) * 1.6);
    let southern = lane(b_degrees, wander - 0.4, 1.4, smoothstep(-160.0, -120.0, l_degrees) * smoothstep(-20.0, -40.0, l_degrees) * 1.1);
    let breakup = smoothstep(-0.35, 0.45, mx_fractal_noise_float(float3(l * 3.4, b_degrees * 0.05, 7.7), 3, 2.0, 0.5)) * 0.75 + 0.25;
    let lanes = (rift + central + southern) * (filaments * 0.8 + 0.35) * breakup;
    let clouds = blob(l, b, float2(-57.0, -0.6), 1.9, 1.0, 0.0) * 1.8
        + blob(l, b, float2(3.0, 6.5), 2.0, 3.4, 58.0) * 1.5
        + blob(l, b, float2(-4.0, 16.0), 2.4, 2.4, 38.0) * 1.0
        + blob(l, b, float2(173.0, -15.0), 4.5, 1.8, -25.0) * 0.8;
    let patches = mottled * filaments * 0.9 * exp(-(height / (7.0 * DEGREES))) * (toward * 0.7 + 0.3);
    let depth = lanes + clouds * (filaments * 0.7 + 0.5) + patches;
    let transmit = exp(-(float3(1.0, 1.25, 1.6) * depth));
    let warm = clamp(max(bulge * 1.5, toward * toward * 0.5), 0.0, 1.0);
    let tint = lerp(float3(0.82, 0.89, 1.0), float3(1.0, 0.82, 0.6), warm);
    let nebulae = blob(l, b, float2(6.0, -1.2), 0.8, 1.0, 0.0) + blob(l, b, float2(-72.4, -0.6), 1.1, 1.0, 0.0)
        + blob(l, b, float2(85.0, -1.0), 1.5, 1.0, 0.0) * 0.7 + blob(l, b, float2(-151.0, -19.0), 3.0, 1.6, 40.0) * 0.5;
    return light * tint * transmit + float3(1.0, 0.3, 0.4) * nebulae * 0.06;
}

static const float ENCODING = 2.0;

[shader("compute")]
[numthreads(8, 8, 1)]
void bake_main(uint3 id : SV_DispatchThreadID) {
    let size = djk_dimensions(band);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let uv = (float2(id.xy) + 0.5) / float2(size);
    let longitude = (uv.x - 0.5) * (2.0 * PI);
    let sine = uv.y * 2.0 - 1.0;
    let ring = sqrt(max(1.0 - sine * sine, 0.0));
    let radiance = milky_way(float3(ring * cos(longitude), ring * sin(longitude), sine));
    djk_store(band, int2(id.xy), float4(sqrt(clamp(radiance / ENCODING, float3(0.0), float3(1.0))), 1.0));
}
