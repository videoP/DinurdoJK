

float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap) {
if ((JK2_LEGACY_COLOR)) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}
