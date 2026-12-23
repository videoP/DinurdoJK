

float2 static_ao_vertex_uv(uint vertex_index, uint instance_index) {
if ((!ENABLE_STATIC_BSP_AO_ATLAS || instance_index != 0u
        || vertex_index >= djk_length_static_ao_atlas_uv())) {
        return float2(-1.0);
    }
    return static_ao_atlas_uv[vertex_index];
}
