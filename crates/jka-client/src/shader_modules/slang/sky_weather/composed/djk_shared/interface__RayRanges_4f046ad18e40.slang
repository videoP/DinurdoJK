
struct RayRanges {
    bool ground;
    float4 first;
    float4 second;
};
RayRanges make_RayRanges(bool a0, float4 a1, float4 a2) { RayRanges result; result.ground = a0; result.first = a1; result.second = a2; return result; }
