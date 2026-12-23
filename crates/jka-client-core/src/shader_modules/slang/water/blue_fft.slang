// WP04 source candidate. Reference: vendor/blue-water-sea-and-sky/ocean/shaders/fft.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
struct CascadeParams {
    float4 a;
    float4 b;
    float4 c;
    float4 d;
};

struct FieldParams {
    float4 time;
    float4 wind;
    CascadeParams cascades[3];
    float4 cascade_on;
};

struct PassParams {
    uint radix;
    uint span;
    uint horizontal;
    uint evolve;
};

struct Pair {
    float4 a;
    float4 b;
};

[[vk::binding(0, 0)]] ConstantBuffer<FieldParams> field : register(b0, space0);
[[vk::binding(1, 0)]] ConstantBuffer<PassParams> pass_params : register(b1, space0);

[[vk::binding(2, 0)]] StructuredBuffer<float4> spectrum : register(t2, space0);
[[vk::binding(3, 0)]] StructuredBuffer<Pair> source : register(t3, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<Pair> destination : register(u4, space0);

static const float TAU = 6.283185307179586;

Pair make_pair(float4 a, float4 b) { Pair p; p.a = a; p.b = b; return p; }

float4 rotate(float4 value, float c, float s) {
    return value * c + float4(-value.y, value.x, -value.w, value.z) * s;
}

Pair evolve(int column, int row, int tile) {
    let n = int(field.wind.z);
    let width = n * int(field.wind.w);
    let half_n = n / 2;
    let a = spectrum[row * width + tile * n + column];

    let phase = field.time.x;
    let high = floor(a.z / 256.0);
    let low = a.z - high * 256.0;
    let turn = frac(high * frac(phase * 256.0) + low * phase) * TAU;
    let c = cos(turn);
    let s = sin(turn);
    let h = float2(a.x * c + a.y * s, a.y * c - a.x * s);
    let ih = float2(-h.y, h.x);
    let wavenumber = field.cascades[tile].a.x;
    let kx = float(((column < half_n) ? (column) : (column - n))) * wavenumber;
    let kz = float(((row < half_n) ? (row) : (row - n))) * wavenumber;
    let k = max(sqrt(kx * kx + kz * kz), 1e-6);
    let lambda = field.time.y;
    let x = lambda * kx / k;
    let z = lambda * kz / k;
    return make_pair(
        float4(ih * (x + 1.0), ih * (z * (1.0 - kx))),
        float4(ih * kx - h * kz, (h * (kx * kx) + ih * (kz * kz)) * (-lambda / k)),
    );
}

[shader("compute")]
[numthreads(16, 16, 1)]
void transform(uint3 id : SV_DispatchThreadID) {
    let n = int(field.wind.z);
    let width = n * int(field.wind.w);
    let pixel = int2(id.xy);
    if (pixel.x >= width || pixel.y >= n) {
        return;
    }
    let radix = int(pass_params.radix);
    let span = int(pass_params.span);
    let horizontal = pass_params.horizontal == 1u;
    let tile = pixel.x / n;
    if (field.cascade_on[tile] < 0.5) {
        return;
    }
    let j = ((horizontal) ? (pixel.x - tile * n) : (pixel.y));
    let block = radix * span;
    let first = (j / block) * span + j % span;
    let angle = float(j % block) * (TAU / float(block));
    var sum_a = float4(0.0);
    var sum_b = float4(0.0);
    for (var r = 0; r < radix; r++) {
        let cell_index = first + r * (n / radix);
        var value: Pair;
        if (pass_params.evolve == 1u) {
            value = evolve(cell_index, pixel.y, tile);
        } else if (horizontal) {
            value = source[pixel.y * width + tile * n + cell_index];
        } else {
            value = source[cell_index * width + pixel.x];
        }
        let turn = angle * float(r);
        let c = cos(turn);
        let s = sin(turn);
        sum_a += rotate(value.a, c, s);
        sum_b += rotate(value.b, c, s);
    }
    destination[pixel.y * width + pixel.x] = make_pair(sum_a, sum_b);
}
