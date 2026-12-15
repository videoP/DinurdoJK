// Fallback of bloom.slang (Ponlai's physical bloom and its flare), which it must match. bloom.rs
// takes the common part and one `//#pass` section, and replaces DEPTH_TYPE.
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vertex(@builtin(vertex_index) i: u32) -> Out {
    var uv = vec2<f32>(2.0, 1.0);
    if i == 0u { uv = vec2<f32>(0.0, -1.0); } else if i == 1u { uv = vec2<f32>(0.0, 1.0); }
    var o: Out; o.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0); o.uv = uv; return o;
}
struct Params { land: vec4<f32>, sky: vec4<f32>, flare_at: vec4<f32>, flare: vec4<f32>, disc: vec4<f32>, body: vec4<f32>, render: vec4<f32> };
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
var<private> TAPS: array<vec3<f32>, 13> = array<vec3<f32>, 13>(
    vec3<f32>(0.0, 0.0, 0.125), vec3<f32>(-1.0, -1.0, 0.125), vec3<f32>(1.0, -1.0, 0.125), vec3<f32>(-1.0, 1.0, 0.125), vec3<f32>(1.0, 1.0, 0.125),
    vec3<f32>(0.0, -2.0, 0.0625), vec3<f32>(-2.0, 0.0, 0.0625), vec3<f32>(2.0, 0.0, 0.0625), vec3<f32>(0.0, 2.0, 0.0625),
    vec3<f32>(-2.0, -2.0, 0.03125), vec3<f32>(2.0, -2.0, 0.03125), vec3<f32>(-2.0, 2.0, 0.03125), vec3<f32>(2.0, 2.0, 0.03125));
//#pass visibility
struct Camera { vp: mat4x4<f32>, inverse_vp: mat4x4<f32>, viewport_read_sdr: vec4<f32>, balance0: vec4<f32>, balance1: vec4<f32>, balance2: vec4<f32>, desaturate_cool: vec4<f32>, cloud_blend: vec4<f32>, current_wind: vec4<f32>, previous_wind: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var sky: texture_2d_array<f32>;
@group(0) @binding(2) var previous_sky: texture_2d_array<f32>;
@group(0) @binding(3) var sky_sampler: sampler;
@group(0) @binding(4) var scene_depth: DEPTH_TYPE;
@group(0) @binding(5) var<uniform> params: Params;
fn sample_clouds(tex: texture_2d_array<f32>, d: vec3<f32>) -> vec4<f32> {
    let a = abs(d); var uv: vec2<f32>; var layer: u32;
    if a.x >= a.y && a.x >= a.z {
        if d.x >= 0.0 { uv = vec2<f32>(-d.z, -d.y) / a.x; layer = 0u; } else { uv = vec2<f32>(d.z, -d.y) / a.x; layer = 1u; }
    } else if a.y >= a.z { uv = vec2<f32>(d.x, d.z) / a.y; layer = 2u; }
    else if d.z >= 0.0 { uv = vec2<f32>(d.x, -d.y) / a.z; layer = 3u; } else { uv = vec2<f32>(-d.x, -d.y) / a.z; layer = 4u; }
    var st = uv * 0.5 + 0.5;
    if layer != 2u { let h = f32(textureDimensions(tex).y); st.y = min(st.y, (ceil(h * 0.5) - 0.5) / h); }
    return textureSampleLevel(tex, sky_sampler, st, i32(layer + 5u), 0.0);
}
fn shell_direction(direction: vec3<f32>, offset_height: vec4<f32>) -> vec3<f32> {
    let height = max(offset_height.w, 1.0); let e = offset_height.xyz;
    if direction.y <= 0.0 || height - e.y < 0.05 * height { return direction; }
    let planet = 6360000.0; let b = dot(e, direction) + planet * direction.y;
    let c = dot(e, e) + 2.0 * planet * (e.y - height) - height * height;
    let disc = b * b - c; if disc <= 0.0 { return direction; }
    return normalize(e + direction * max(-b + sqrt(disc), 0.0));
}
fn cloud_transmittance(d: vec3<f32>) -> f32 {
    if camera.cloud_blend.y <= 0.5 || d.y <= 0.0 { return 1.0; }
    let current = clamp(sample_clouds(sky, shell_direction(d, camera.current_wind)).a, 0.0, 1.0);
    if camera.cloud_blend.x >= 1.0 { return current; }
    return mix(clamp(sample_clouds(previous_sky, shell_direction(d, camera.previous_wind)).a, 0.0, 1.0), current, camera.cloud_blend.x);
}
@fragment fn fragment(input: Out) -> @location(0) vec4<f32> {
    var open = 0.0;
    for (var i = 0; i < 16; i++) {
        let r = sqrt((f32(i) + 0.5) / 16.0); let a = f32(i) * 2.39996323;
        let at = params.flare_at.xy + params.disc.xy * vec2<f32>(r * cos(a), r * sin(a));
        let px = vec2<i32>(clamp(at * params.render.zw, vec2<f32>(0.0), params.render.zw - 1.0));
        if DEPTH_LOAD(px) <= 0.0 { open += 1.0; }
    }
    let c = params.body.xyz;
    var tangent = vec3<f32>(c.z, 0.0, -c.x);
    if abs(c.y) > 0.99 { tangent = vec3<f32>(1.0, 0.0, 0.0); }
    tangent = normalize(tangent);
    let bitangent = cross(c, tangent);
    var sum = 0.0;
    for (var j = 0; j < 32; j++) {
        let r = sqrt((f32(j) + 0.5) / 32.0) * params.disc.z; let a = f32(j) * 2.399963;
        sum += cloud_transmittance(normalize(c + tangent * (cos(a) * r) + bitangent * (sin(a) * r)));
    }
    return vec4<f32>(open / 16.0 * (sum / 32.0), 0.0, 0.0, 1.0);
}
//#pass sky
@group(0) @binding(0) var scene_depth: DEPTH_TYPE;
@group(0) @binding(1) var<uniform> params: Params;
fn is_sky(at: vec2<f32>) -> f32 {
    let px = vec2<i32>(clamp(at * params.render.zw, vec2<f32>(0.0), params.render.zw - 1.0));
    return select(0.0, 1.0, DEPTH_LOAD(px) <= 0.0);
}
@fragment fn fragment(input: Out) -> @location(0) vec4<f32> {
    var s = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2<f32>(select(0.5, -0.5, (i & 1) == 0), select(0.5, -0.5, i < 2));
        s = max(s, is_sky(input.uv + params.render.xy * o));
    }
    return vec4<f32>(s, 0.0, 0.0, 1.0);
}
//#pass prefilter
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var mask: texture_2d<f32>;
@group(0) @binding(2) var authored: texture_2d<f32>;
@group(0) @binding(3) var visibility: texture_2d<f32>;
@group(0) @binding(4) var linear_sampler: sampler;
@group(0) @binding(5) var<uniform> params: Params;
fn bloom_knee(x: vec3<f32>, T: f32, K: f32, k: f32, cap: f32) -> vec3<f32> {
    let b = max(x.r, max(x.g, x.b));
    let knee = clamp(b - T, 0.0, K * 2.0);
    let q = knee * knee / (K * 4.0);
    let y = x * (max(q, b - T - K) * k / max(b, 1e-6));
    let Y = luma(y);
    return y * (cap * inverseSqrt(cap * cap + Y * Y));
}
@fragment fn fragment(input: Out) -> @location(0) vec4<f32> {
    let at = input.uv;
    var land = vec3<f32>(0.0); var sky = vec3<f32>(0.0); var lw = 0.0; var sw = 0.0;
    for (var i = 0; i < 13; i++) {
        let p = at + params.render.xy * TAPS[i].xy;
        let c = textureSampleLevel(source, linear_sampler, p, 0.0).rgb;
        let is_sky = select(0.0, 1.0, textureSampleLevel(mask, linear_sampler, p, 0.0).r > 0.0);
        let w = TAPS[i].z / (luma(c) + 1.0);
        let ws = w * is_sky; let wl = w - ws;
        land += c * wl; lw += wl; sky += c * ws; sw += ws;
    }
    let land_glow = bloom_knee(land / max(lw, 1e-30), params.land.x, max(params.land.y, 1e-4), params.land.z, params.land.w);
    let sky_glow = bloom_knee(sky / max(sw, 1e-30), params.sky.x, max(params.sky.y, 1e-4), params.sky.z, params.sky.w);
    var result = (land_glow * lw + sky_glow * sw) / (lw + sw);
    let offset = (at - params.flare_at.xy) * vec2<f32>(params.flare_at.z, 1.0);
    let width = params.flare_at.w;
    result += params.flare.rgb * (textureLoad(visibility, vec2<i32>(0, 0), 0).r / (dot(offset, offset) / (width * width) + 1.0));
    if params.body.w > 0.5 { result += textureSampleLevel(authored, linear_sampler, at, 0.0).rgb * params.flare.w; }
    return vec4<f32>(result, 1.0);
}
//#pass down
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@fragment fn fragment(input: Out) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 13; i++) { sum += textureSampleLevel(source, linear_sampler, input.uv + texel * TAPS[i].xy, 0.0).rgb * TAPS[i].z; }
    return vec4<f32>(sum, 1.0);
}
//#pass up
struct Level { values: vec4<f32> };
@group(0) @binding(0) var small: texture_2d<f32>;
@group(0) @binding(1) var base: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var<uniform> level: Level;
fn tap(at: vec2<f32>, texel: vec2<f32>, x: f32, y: f32) -> vec3<f32> { return textureSampleLevel(small, linear_sampler, at + texel * vec2<f32>(x, y), 0.0).rgb; }
@fragment fn fragment(input: Out) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(small)); let at = input.uv;
    var s = tap(at, texel, 0.0, 0.0) * 4.0;
    s += (tap(at, texel, -1.0, 0.0) + tap(at, texel, 1.0, 0.0) + tap(at, texel, 0.0, -1.0) + tap(at, texel, 0.0, 1.0)) * 2.0;
    s += tap(at, texel, -1.0, -1.0) + tap(at, texel, 1.0, -1.0) + tap(at, texel, -1.0, 1.0) + tap(at, texel, 1.0, 1.0);
    s = s / 16.0 * level.values.y;
    return vec4<f32>((textureSampleLevel(base, linear_sampler, at, 0.0).rgb * level.values.x + s) * level.values.z, 0.0);
}
