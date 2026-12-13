
float2 ocean_clipmap_center(VertexIn input) {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(use_uniform_bounds, ocean.authored_bounds.xy, input.uv);
    let maximum = select(use_uniform_bounds, ocean.authored_bounds.zw, input.lightmap_uv);
    let static_step = select(input.color.b > 0.0, input.color.b, max(ocean.clipmap.z,1.0));
    let step = select(promoted_dynamic, max(ocean.wind_motion.w,1.0), static_step);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = select(sky_enabled, ocean.clipmap.xy, clamp(ocean.clipmap.xy,minimum,maximum));
    return round(origin / step) * step;
}

float3 ocean_clipmap_position(VertexIn input) {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(use_uniform_bounds, ocean.authored_bounds.xy, input.uv);
    let maximum = select(use_uniform_bounds, ocean.authored_bounds.zw, input.lightmap_uv);
    let static_step = select(input.color.b > 0.0, input.color.b, max(ocean.clipmap.z,1.0));
    let step = select(promoted_dynamic, max(ocean.wind_motion.w,1.0), static_step);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(input);

    var offset = input.position.xz;
    if (promoted_dynamic) {

        let spacing = max(input.color.r, 1.0e-4);
        let vertex_half = max(abs(input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = select(input.color.g < 0.0, min(max(32.0, requested_half * 0.5), vertex_half), min(requested_half, vertex_half));
        let cell = round(input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if (on_outer_edge && spacing < step - 0.25) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = input.color.g;
        if (snap > 0.0) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = select(sky_enabled, unfolded, clamp(unfolded, minimum, maximum));

    let vertex_height = select(promoted_dynamic, ocean.spray_planes[0].x, input.position.y);
    return float3(folded.x, select(ocean.authored_plane.x > 0.0, ocean.authored_plane.y, vertex_height), folded.y);
}
