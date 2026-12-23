

Geometry load_geometry(uint id) {
return djk_make_Geometry(float4(surfels[id].position, unpack_radius(surfels[id].radius)),
        float4(unpack_normal(surfels[id].normal), 0));
}


State load_state(uint id) {
let ray_data = states[id].ray_data;
    return djk_make_State(ray_data & 0xffffffu, ray_data >> 24u, states[id].properties, states[id].max_inconsistency);
}
