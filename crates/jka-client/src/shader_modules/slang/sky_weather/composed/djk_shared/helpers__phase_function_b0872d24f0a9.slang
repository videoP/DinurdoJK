
float phase_function(float cos_theta, float attenuation) {
    let g = clouds.phase.xy;
    let weights = float2(1.0 - clouds.phase.z, clouds.phase.z);
    return dot(henyey_greenstein(g * attenuation, cos_theta), weights);
}

RayLight ray_light(float cos_theta) {
    let lobes = henyey_greenstein(clouds.phase.xy, cos_theta) * float2(1.0 - clouds.phase.z, clouds.phase.z);
    let silver = SILVER_INTENSITY * henyey_greenstein(float2(SILVER_ANISOTROPY), cos_theta).x;
    let octaves = int(clouds.phase.w);
    var later = make_DjkArray_float_3(0.0, 0.0, 0.0);
    var contribution = OCTAVE_CONTRIBUTION;
    var anisotropy = OCTAVE_PHASE_ATTENUATION;
    for (var i = 1; i < 4; i++) {
        if (i >= octaves) {
            break;
        }
        later[i - 1] = contribution * phase_function(cos_theta, anisotropy);
        contribution *= OCTAVE_CONTRIBUTION;
        anisotropy *= OCTAVE_PHASE_ATTENUATION;
    }
    let toward = clamp(cos_theta, 0.0, 1.0);
    let toward2 = toward * toward;
    let toward4 = toward2 * toward2;
    return make_RayLight(
        lobes.x,
        lobes.y + max(silver - lobes.x, 0.0),
        float3(later[0], later[1], later[2]),
        1.0 - toward4 * toward4,
        cos_theta);
}
