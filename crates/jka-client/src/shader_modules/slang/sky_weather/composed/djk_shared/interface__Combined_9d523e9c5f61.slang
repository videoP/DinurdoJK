
struct Combined {
    float3 scattering;
    float3 single_mie;
    float3 higher_order;
};
Combined make_Combined(float3 a0, float3 a1, float3 a2) { Combined result; result.scattering = a0; result.single_mie = a1; result.higher_order = a2; return result; }
