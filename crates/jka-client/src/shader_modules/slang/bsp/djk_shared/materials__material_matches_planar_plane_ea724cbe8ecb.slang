

bool material_matches_planar_plane(float4 selected_plane) {
let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if ((material_len2 <= 0.5)) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = djk_select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}


int planar_slot_for_surface(VertexOut input, bool promoted_environment) {
if ((!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5)) {
        return -1;
    }
    let active_count = min(uint(planar_reflection.viewport.z + 0.5), 4u);
    for (var slot = 0u; slot < 4u; slot = slot + 1u) {
        if ((slot >= active_count)) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        let selected_n_len2 = dot(selected_plane.xyz, selected_plane.xyz);
        if ((selected_n_len2 <= 0.5)) {
            continue;
        }
        if ((promoted_environment)) {
            
            
            
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
            if ((distance_to_plane < 0.5)) {
                return int(slot);
            }
        } else if ((material_matches_planar_plane(selected_plane))) {
            return int(slot);
        }
    }
    return -1;
}


float4 load_planar_texel(int2 pixel, int2 maximum, int slot) {
return textureLoad(
        planar_reflection_texture,
        clamp(pixel, int2(0), maximum),
        slot,
        0
    );
}


float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment) {
let dimensions_u = textureDimensions(planar_reflection_texture);
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, float2(1.0));
    let pixel = int2(floor(fragment_position * dimensions / main_viewport));
    let maximum = int2(
        max(int(dimensions_u.x) - 1, 0),
        max(int(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if ((!soften_environment)) {
        return center;
    }

    
    
    
    
    
    
    let uv = clamp(
        fragment_position / main_viewport,
        float2(0.0),
        float2(1.0)
    );
    let texel = 1.0 / max(dimensions, float2(1.0));
    let radius = texel * 3.0;
    let softened =
        textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(0.0, radius.y), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(0.0, radius.y), slot, 0.0) * 0.16;
    return float4(softened.rgb * 0.90, softened.a);
}
