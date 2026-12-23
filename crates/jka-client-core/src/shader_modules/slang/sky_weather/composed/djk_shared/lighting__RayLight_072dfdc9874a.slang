
struct RayLight {
    float forward;
    float body;
    float3 later;
    float edge;
    float cos_theta;
};
RayLight make_RayLight(float a0, float a1, float3 a2, float a3, float a4) { RayLight result; result.forward = a0; result.body = a1; result.later = a2; result.edge = a3; result.cos_theta = a4; return result; }
