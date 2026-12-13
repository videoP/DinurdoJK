// WGSL fallback of ponlai_relight.slang; keep the two identical.
struct Params { face_size: u32, read: f32, night_fill: f32, pad1: u32 }
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var atlas: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var<uniform> params: Params;

fn cube_uv_direction(uv_in: vec2<f32>, face: f32) -> vec3<f32> {
    let uv = uv_in * 2.0 - 1.0;
    if face == 0.0 { return vec3<f32>(1.0, uv.y, uv.x); }
    if face == 1.0 { return vec3<f32>(-uv.x, 1.0, -uv.y); }
    if face == 2.0 { return vec3<f32>(-uv.x, uv.y, 1.0); }
    if face == 3.0 { return vec3<f32>(-1.0, uv.y, -uv.x); }
    if face == 4.0 { return vec3<f32>(-uv.x, -1.0, uv.y); }
    return vec3<f32>(uv.x, uv.y, -1.0);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let s = params.face_size;
    if id.x >= 3u * s || id.y >= 2u * s { return; }
    let face = f32(id.x / s + 3u * (id.y / s));
    let local = vec2<f32>(f32(id.x % s), f32(id.y % s));
    let d = normalize(cube_uv_direction((local - 0.5) / f32(s - 2u), face));
    let e = vec2<f32>(atan2(d.z, d.x) * 0.15915494309189535 + 0.5, asin(clamp(d.y, -1.0, 1.0)) * 0.3183098861837907 + 0.5);
    let rgb = textureSampleLevel(source, source_sampler, e, 0.0).rgb * params.read + vec3<f32>(0.006,0.0105,0.02) * params.night_fill * mix(0.5,1.0,smoothstep(-0.1,0.1,d.y));
    textureStore(atlas, vec2<i32>(id.xy), vec4<f32>(rgb, dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722))));
}
