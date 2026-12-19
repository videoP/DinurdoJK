// Ray-traced world receivers: their group 3 layout has no reflected water light.
float3 water_caustic_light(float3 world_position, float3 normal) {
    return float3(0.0);
}
