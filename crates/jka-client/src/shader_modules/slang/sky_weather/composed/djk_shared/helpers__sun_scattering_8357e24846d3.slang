
float sun_scattering(float optical_depth, float2 opacity, MediaSample media, RayLight ray) {
    let body = dot(layer_bodies(), media.weight);
    let slab = dot(clouds.layer_slabs, media.weight);
    let a = OCTAVE_ATTENUATION;
    let edge = lerp(EDGE_ALBEDO, 1.0, edge_ramp(opacity));
    var later = lerp(1.0, edge, ray.edge) * dot(ray.later, exp(-optical_depth * float3(a, a * a, a * a * a)));
    if (slab > 0.0) {
        later = lerp(later, later_slab_octaves(optical_depth, ray.cos_theta), slab);
    }
    let first = ray.forward * lerp(VEIL_FORWARD, 1.0, body) + body * ray.body;
    return first * exp(-optical_depth) + body * later;
}
