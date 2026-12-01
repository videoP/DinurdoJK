// Update only the RGB bytes. The upper byte is static clump data, not alpha.
// References are grouped by resolved GPU lightmap page and storage chunk.
@group(0) @binding(0) var<storage, read_write> blades: array<u32>;
@group(0) @binding(1) var<storage, read> refs: array<vec4<u32>>;
@group(0) @binding(2) var page: texture_2d<f32>;
@group(0) @binding(3) var<uniform> settings: vec4<u32>;

fn sample_page(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(page));
    let p = clamp(uv, vec2(0.0), vec2(1.0)) * vec2<f32>(size) - 0.5;
    let a = vec2<i32>(floor(p));
    let f = fract(p);
    let hi = size - vec2(1);
    let c00 = textureLoad(page, clamp(a, vec2(0), hi), 0).rgb;
    let c10 = textureLoad(page, clamp(a + vec2(1, 0), vec2(0), hi), 0).rgb;
    let c01 = textureLoad(page, clamp(a + vec2(0, 1), vec2(0), hi), 0).rgb;
    let c11 = textureLoad(page, clamp(a + vec2(1, 1), vec2(0), hi), 0).rgb;
    return mix(mix(c00, c10, f.x), mix(c01, c11, f.x), f.y);
}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x + id.y * 65536u;
    if i >= arrayLength(&refs) {
        return;
    }
    let r = refs[i];
    let dst = r.x * 6u + 4u;
    if settings.x != 0u {
        blades[dst] = r.y;
        return;
    }
    let rgb = sample_page(bitcast<vec2<f32>>(r.zw));
    blades[dst] = (r.y & 0xff000000u) | pack4x8unorm(vec4(rgb, 0.0));
}
