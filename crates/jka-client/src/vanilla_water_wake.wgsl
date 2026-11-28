// Same Source-lake bounded normal atlas. Authored texture stages are never replaced.
struct VanillaWakePlanes {
    info: vec4<f32>,
    planes: array<vec4<f32>, 8>,
};
@group(0) @binding(3) var vanilla_wake_atlas: texture_2d_array<f32>;
@group(0) @binding(4) var<uniform> vanilla_wake_planes: VanillaWakePlanes;

fn vanilla_wake_slope(position: vec3<f32>, flags_w: u32, flags_z: u32, tcgen: u32) -> vec2<f32> {
    if (flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0 { return vec2<f32>(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return vec2<f32>(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < u32(vanilla_wake_planes.info.w); layer++) {
        if abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0 {
            return textureSampleLevel(vanilla_wake_atlas, base_sampler, uv, i32(layer), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return vec2<f32>(0.0);
}
// A normal-only field on an unlit id Tech 3 stage has no visible response.
// Use the field as a small UV deflection, keeping the authored tcMods and blending.
fn vanilla_wake_uv(uv: vec2<f32>, slope: vec2<f32>) -> vec2<f32> {
    return uv + slope * 0.12;
}
fn vanilla_wake_normal(normal: vec3<f32>, slope: vec2<f32>) -> vec3<f32> {
    if all(slope == vec2<f32>(0.0)) { return normal; }
    return normalize(normal + vec3<f32>(slope.x, 0.0, slope.y) * sign(normal.y));
}
