// A workgroup integrates one receiver; only the result and exceptional ray mask
// cross to the CPU. The golden-angle sequence matches the CPU reference.
enable wgpu_ray_query;
struct Receiver { position: vec4<f32>, normal: vec4<f32> }
struct SkyResult { visible_count: u32, special: array<u32, 4> }
@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage,read> receivers: array<Receiver>;
@group(0) @binding(2) var<storage,read_write> results: array<SkyResult>;
// count, rays, legacy, special caster present
@group(0) @binding(3) var<uniform> params: vec4<u32>;
var<workgroup> open_count: atomic<u32>;
var<workgroup> exceptional: array<atomic<u32>, 4>;
fn closest(origin: vec3<f32>, direction: vec3<f32>, mask: u32, limit: f32) -> f32 {
    if limit <= 0.001 { return -1.0; }
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(0x200u, mask, 0.001, limit, origin, direction));
    loop {
        if !rayQueryProceed(&q) { break; }
        if rayQueryGetCandidateIntersection(&q).kind == 1u { rayQueryConfirmIntersection(&q); }
    }
    let h = rayQueryGetCommittedIntersection(&q);
    if h.kind == 0u { return -1.0; }
    return h.t;
}
@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    if lane == 0u { atomicStore(&open_count, 0u); }
    if lane < 4u { atomicStore(&exceptional[lane], 0u); }
    workgroupBarrier();
    let r = receivers[group.x];
    let n = r.normal.xyz;
    let t = normalize(cross(n, select(vec3(1.0,0.0,0.0), vec3(0.0,1.0,0.0), abs(n.y) < 0.9)));
    let b = cross(n, t);
    let origin = r.position.xyz + n * 0.5;
    for (var i = lane; i < params.y; i += 64u) {
        let u = (f32(i) + 0.5) / f32(params.y);
        let phi = f32(i) * 2.3999631;
        let radius = sqrt(u);
        let d = normalize(t * (radius * cos(phi)) + b * (radius * sin(phi)) + n * sqrt(1.0-u));
        var dist = 131072.0;
        if params.z == 0u { dist = closest(origin,d,4u,dist); }
        if dist < 0.0 { continue; }
        let limit = max(0.0, dist-0.1);
        if closest(origin,d,1u,limit) >= 0.0 { continue; }
        if params.w != 0u && closest(origin,d,2u,limit) >= 0.0 {
            atomicOr(&exceptional[i/32u], 1u << (i%32u));
        } else { atomicAdd(&open_count, 1u); }
    }
    workgroupBarrier();
    if lane == 0u {
        var result: SkyResult;
        result.visible_count = atomicLoad(&open_count);
        for(var j=0u;j<4u;j++){result.special[j]=atomicLoad(&exceptional[j]);}
        results[group.x] = result;
    }
}
