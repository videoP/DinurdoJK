// Ray-traced world receivers: their group 3 layout has no water light.
void water_caustic_prepare(float3 world_position) {}
float3 water_caustic_light(float3 world_position, float3 normal) {
    return float3(0.0);
}
float water_caustic_bed(float3 world_position, float3 normal) {
    return 1.0;
}
