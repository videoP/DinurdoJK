
float static_ao_visibility(float ao, float2 uv) {
    if (ENABLE_STATIC_BSP_AO_ATLAS && ao > 2.0) {
        return 1.0 - static_ao_atlas.SampleLevel(static_lightgrid_sampler, uv, 0.0).r;
    }
    return clamp(ao, 0.0, 1.0);
}
