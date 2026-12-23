
// JKA-space view direction of face point (p, q) in [-1, 1]^2: the inverse of
// sample_outer_sky, so (p, q) are that face's sky_uv inputs.
float3 sky_box_direction(uint face, float p, float q) {
    switch (face) {
        case 0u: { return float3(1.0, -p, q); }   // rt: +X, sky_uv(-d.y, d.z)
        case 1u: { return float3(p, 1.0, q); }    // bk: +Y, sky_uv(d.x, d.z)
        case 2u: { return float3(-1.0, p, q); }   // lf: -X, sky_uv(d.y, d.z)
        case 3u: { return float3(-p, -1.0, q); }  // ft: -Y, sky_uv(-d.x, d.z)
        case 4u: { return float3(-q, -p, 1.0); }  // up: +Z, sky_uv(-d.y, -d.x)
        default: { return float3(q, -p, -1.0); }  // dn: -Z, sky_uv(-d.y, d.x)
    }
}

// Renderer space is JKA [x, z, -y]. Any box size works: depth is forced to the
// far value exactly as sky_vertex does for the BSP sky polygons.
float4 sky_box_clip(float3 d) {
    let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(camera.view_proj, float4(position, 1.0));
    clip.z = 0.0;
    return clip;
}
