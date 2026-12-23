

uint surface_material_id(uint material_word) {
return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
}


bool is_authored_snow(uint material_word) {
return surface_material_id(material_word) == MATERIAL_SNOW_WORD;
}


bool ninja_snow_composite_mode() {
return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}


float ninja_snow_weight(float3 position) {
let radius = surface_deformation.snowflow_params2.z;
    let distance_to_focus = distance(position.xz, surface_deformation.legacy_bounds.xy);
    return 1.0 - smoothstep(radius * 0.8, radius, distance_to_focus);
}
