
float later_slab_octaves(float optical_depth, float cos_theta) {
    var scale = 0.5;
    var scattering = 0.0;
    for (var i = 1; i < SLAB_OCTAVES; i++) {
        scattering += scale * exp(-optical_depth * scale) * phase_function(cos_theta, scale);
        scale *= 0.5;
    }
    return scattering;
}
