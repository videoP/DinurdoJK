

float2 ocean_clipmap_center(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = djk_select(clamp(ocean.clipmap.xy,minimum,maximum),ocean.clipmap.xy,sky_enabled);
    return round(origin / step) * step;
}


float3 ocean_clipmap_position(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(input);

    var offset = input.position.xz;
    if ((promoted_dynamic)) {
        
        
        
        
        let spacing = max(input.color.r, 1.0e-4);
        let vertex_half = max(abs(input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = djk_select(
            min(requested_half, vertex_half),
            min(max(32.0, requested_half * 0.5), vertex_half),
            input.color.g < 0.0
        );
        let cell = round(input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if ((on_outer_edge && spacing < step - 0.25)) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = input.color.g;
        if ((snap > 0.0)) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = djk_select(clamp(unfolded, minimum, maximum), unfolded, sky_enabled);
    
    
    let vertex_height = djk_select(input.position.y, ocean.spray_planes[0].x, promoted_dynamic);
    return float3(folded.x, djk_select(vertex_height, ocean.authored_plane.y, ocean.authored_plane.x > 0.0), folded.y);
}
