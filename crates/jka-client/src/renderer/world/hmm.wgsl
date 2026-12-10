// Tesseract hmmvertexdecl distance fade for streamed HMM vertices.
struct Record {
    base: vec3<f32>,
    base_normal: u32,
    full: vec3<f32>,
    full_normal: u32,
}
struct Params {
    eye: vec3<f32>,
    segment_count: u32,
    distance: f32,
    inverse_blend: f32,
    total: u32,
    groups_x: u32,
}
// Parallel to the pool vertices.
@group(0) @binding(0) var<storage, read> records: array<Record>;
// The pool region of the world vertex buffer; GpuVertex is 15 packed words.
@group(0) @binding(1) var<storage, read_write> vertices: array<f32>;
@group(0) @binding(2) var<uniform> params: Params;
// (first pool vertex, first thread) of each block to fade.
@group(0) @binding(3) var<storage, read> segments: array<vec2<u32>>;

fn decode_normal(packed: u32) -> vec3<f32> {
    let e = unpack2x16snorm(packed);
    var n = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

@compute @workgroup_size(64)
fn fade(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.y * params.groups_x * 64u + id.x;
    if i >= params.total { return; }
    var low = 0u;
    var high = params.segment_count - 1u;
    while low < high {
        let mid = (low + high + 1u) / 2u;
        if segments[mid].y <= i { low = mid; } else { high = mid - 1u; }
    }
    let vertex = segments[low].x + (i - segments[low].y);
    let r = records[vertex];
    // fade = hmmfade.y > 0 ? clamp((hmmfade.x - dist) * hmmfade.y, 0, 1) : step(dist, hmmfade.x)
    let dist = distance(r.base, params.eye);
    var amount: f32;
    if params.inverse_blend > 0.0 {
        amount = clamp((params.distance - dist) * params.inverse_blend, 0.0, 1.0);
    } else {
        amount = step(dist, params.distance);
    }
    let pos = mix(r.base, r.full, amount);
    var packed = r.base_normal;
    if amount > 0.0 { packed = r.full_normal; }
    let normal = decode_normal(packed);
    let offset = vertex * 15u;
    vertices[offset] = pos.x;
    vertices[offset + 1u] = pos.y;
    vertices[offset + 2u] = pos.z;
    vertices[offset + 7u] = normal.x;
    vertices[offset + 8u] = normal.y;
    vertices[offset + 9u] = normal.z;
}
