// Microshadowing, Naughty Dog "Technical Art of Uncharted 4" (SIGGRAPH 2016): the material's AO
// as a cone around the normal that blocks direct light at low angles. 1 = unshadowed.
float micro_shadow(float ao, float ndotl, float strength) {
    let aperture = 2.0 * ao * ao;
    return lerp(1.0, saturate(ndotl + aperture - 1.0), strength);
}
