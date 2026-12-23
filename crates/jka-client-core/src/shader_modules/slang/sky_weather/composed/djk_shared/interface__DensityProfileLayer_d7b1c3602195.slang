
struct DensityProfileLayer {
    float width;
    float exp_term;
    float exp_scale;
    float linear_term;
    float constant_term;
    float padding_a;
    float padding_b;
    float padding_c;
};

struct DensityProfile {
    DensityProfileLayer lower;
    DensityProfileLayer upper;
};

struct AtmosphereParameters {
    float3 solar_irradiance;
    float sun_angular_radius;
    float bottom_radius;
    float top_radius;
    float mie_phase_function_g;
    float mu_s_min;
    float3 rayleigh_scattering;
    float padding_a;
    float3 mie_scattering;
    float padding_b;
    float3 mie_extinction;
    float padding_c;
    float3 absorption_extinction;
    float padding_d;
    float3 ground_albedo;
    float padding_e;
    DensityProfile rayleigh_density;
    DensityProfile mie_density;
    DensityProfile absorption_density;
};
