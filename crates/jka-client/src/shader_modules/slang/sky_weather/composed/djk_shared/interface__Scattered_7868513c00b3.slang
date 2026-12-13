
struct Scattered {
    float3 rayleigh;
    float3 multiple;
    float3 mie;
    float3 transmittance;
};
Scattered make_Scattered(float3 a0, float3 a1, float3 a2, float3 a3) { Scattered result; result.rayleigh = a0; result.multiple = a1; result.mie = a2; result.transmittance = a3; return result; }
