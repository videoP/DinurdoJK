// Wicked Engine Surfel, SH::L1_RGB::Packed, SurfelRayDataPacked and
// SurfelVarianceDataPacked. See LICENSE-WickedEngine.txt.
alias PackedSH = array<u32, 6>;

// 48 bytes, including the full-precision BSP position.
struct PackedSurfel {
    radiance: PackedSH,
    normal: vec2<u32>,
    position: vec3<f32>,
    radius: u32,
}

fn pack_sh(sh: SH) -> PackedSH {
    return PackedSH(pack2x16float(sh.c0.xy), pack2x16float(vec2<f32>(sh.c0.z, sh.c1.x)),
        pack2x16float(sh.c1.yz), pack2x16float(sh.c2.xy),
        pack2x16float(vec2<f32>(sh.c2.z, sh.c3.x)), pack2x16float(sh.c3.yz));
}

fn unpack_sh(sh: PackedSH) -> SH {
    let zw = unpack2x16float(sh[1]);
    let uv = unpack2x16float(sh[4]);
    return SH(vec4<f32>(unpack2x16float(sh[0]), zw.x, 0),
        vec4<f32>(zw.y, unpack2x16float(sh[2]), 0),
        vec4<f32>(unpack2x16float(sh[3]), uv.x, 0),
        vec4<f32>(uv.y, unpack2x16float(sh[5]), 0));
}

fn pack_normal(n: vec3<f32>) -> vec2<u32> {
    return vec2<u32>(pack2x16float(n.xy), pack2x16float(vec2<f32>(n.z, 0)));
}

fn unpack_normal(n: vec2<u32>) -> vec3<f32> {
    return vec3<f32>(unpack2x16float(n.x), unpack2x16float(n.y).x);
}

// Radius is an exact integer in the cache's upstream units at every level.
fn pack_radius(radius: f32) -> u32 {
    return pack2x16float(vec2<f32>(radius / frame.camera_scale.w, 0));
}

fn unpack_radius(radius: u32) -> f32 {
    return unpack2x16float(radius).x * frame.camera_scale.w;
}

// RGBE and R11G11B10 are from Microsoft MiniEngine, via Wicked Engine.
// Copyright (c) Microsoft. All rights reserved. MIT License.
fn pack_rgbe(value: vec3<f32>) -> u32 {
    let rgb = clamp(value, vec3<f32>(0), vec3<f32>(bitcast<f32>(0x477f8000u)));
    let max_channel = max(max(bitcast<f32>(0x37800000u), rgb.r), max(rgb.g, rgb.b));
    let bias_bits = (bitcast<u32>(max_channel) + 0x07804000u) & 0x7f800000u;
    let bits = bitcast<vec3<u32>>(rgb + bitcast<f32>(bias_bits));
    let exponent = (bias_bits << 4u) + 0x10000000u;
    return exponent | (bits.b << 18u) | (bits.g << 9u) | (bits.r & 0x1ffu);
}

fn unpack_rgbe(value: u32) -> vec3<f32> {
    let rgb = vec3<f32>(vec3<u32>(value, value >> 9u, value >> 18u) & vec3<u32>(0x1ffu));
    return ldexp(rgb, vec3<i32>(i32(value >> 27u) - 24));
}

fn pack_r11g11b10(value: vec3<f32>) -> u32 {
    let rgb = clamp(value, vec3<f32>(0), vec3<f32>(bitcast<f32>(0x477c0000u)));
    let rg = pack2x16float(rgb.rg);
    let b = pack2x16float(vec2<f32>(rgb.b, 0));
    return ((((rg & 0xffffu) + 8u) >> 4u) & 0x000007ffu)
        | ((((rg >> 16u) + 8u) << 7u) & 0x003ff800u)
        | (((b + 16u) << 17u) & 0xffc00000u);
}

fn unpack_r11g11b10(value: u32) -> vec3<f32> {
    let r = (value << 4u) & 0x7ff0u;
    let g = (value >> 7u) & 0x7ff0u;
    let b = (value >> 17u) & 0x7fe0u;
    return vec3<f32>(unpack2x16float(r | (g << 16u)), unpack2x16float(b).x);
}

fn pack_variance(v: Variance) -> vec4<u32> {
    return vec4<u32>(pack_rgbe(v.mean_vbbr.xyz), pack_rgbe(v.short_mean_inconsistency.xyz),
        pack_rgbe(v.variance.xyz), pack2x16float(vec2<f32>(v.mean_vbbr.w, v.short_mean_inconsistency.w)));
}

fn unpack_variance(v: vec4<u32>) -> Variance {
    let scalars = unpack2x16float(v.w);
    return Variance(vec4<f32>(unpack_rgbe(v.x), scalars.x),
        vec4<f32>(unpack_rgbe(v.y), scalars.y), vec4<f32>(unpack_rgbe(v.z), 0));
}

// Convert JKA ray lengths to metres so long BSP traces fit in a half.
// Negative miss distances retain their sign through the conversion.
const MAP_UNITS_PER_METRE: f32 = 100.0 / 2.54;

fn pack_ray(direction: vec3<f32>, depth: f32, radiance: vec3<f32>, id: u32) -> vec4<u32> {
    return vec4<u32>(pack2x16float(direction.xy),
        pack2x16float(vec2<f32>(direction.z, depth / MAP_UNITS_PER_METRE)),
        pack_r11g11b10(radiance), id);
}

fn ray_direction_depth(ray: vec4<u32>) -> vec4<f32> {
    let zd = unpack2x16float(ray.y);
    return vec4<f32>(unpack2x16float(ray.x), zd.x, zd.y * MAP_UNITS_PER_METRE);
}
