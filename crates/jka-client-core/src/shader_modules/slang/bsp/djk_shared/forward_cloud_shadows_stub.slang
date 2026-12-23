// Ray-traced world receivers keep the fullscreen cloud-shadow pass; their
// group 3 layout has no forward cloud map.
float forward_cloud_gain(float3 world_position, float3 normal) {
    return 1.0;
}
