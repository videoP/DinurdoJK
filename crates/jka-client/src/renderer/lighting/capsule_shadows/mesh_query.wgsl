enable wgpu_ray_query;
@group(1) @binding(0) var mesh_scene: acceleration_structure;

fn mesh_query_hit(p: vec3<f32>, d: vec3<f32>, reach: f32, mask: u32) -> f32 {
    if reach <= 0.015 { return reach; }
    var q: ray_query;
    rayQueryInitialize(&q, mesh_scene, RayDesc(0u, mask, 0.015, reach, p, d));
    // Opaque, two-sided triangle geometry commits automatically.
    loop { if !rayQueryProceed(&q) { break; } }
    let hit = rayQueryGetCommittedIntersection(&q);
    if hit.kind == 0u { return reach; }
    return hit.t;
}

