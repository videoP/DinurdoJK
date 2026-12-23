
float rayleigh_phase_function(float nu) {
    let k = 3.0 / (16.0 * naval_sky_bruneton_PI);
    return k * (1.0 + nu * nu);
}
