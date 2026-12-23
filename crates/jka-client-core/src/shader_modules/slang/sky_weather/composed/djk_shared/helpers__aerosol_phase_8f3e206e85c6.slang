
float aerosol_phase(float nu) {
    let lobe = sky.phase_lobe;
    let core = sky.phase_core;
    let x = rsqrt(max(lobe.y - lobe.z * nu, 1e-4));
    let y = rsqrt(max(core.y - core.z * nu, 1e-4));
    return lobe.x * (nu * nu + 1.0) * (x * x * x) + core.x * (y * y * y);
}

float3 lit(Scattered s, float nu) {
    return (s.rayleigh + s.multiple * (sky.multiple * SUN_TINT)) * rayleigh_phase_function(nu)
        + s.mie * aerosol_phase(nu) * SUN_TINT;
}
