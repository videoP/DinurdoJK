
float promoted_ocean_edge_weight(float3 position, float2 mesh_center) {
    if (floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5) { return 1.0; }

    let radius = ocean.appearance_c.w;
    if (radius <= 0.0) { return 1.0; }

    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}
