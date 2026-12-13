
float3 to_galactic(float3 direction) {
    return float3(dot(sky.galactic_x, direction), dot(sky.galactic_y, direction), dot(sky.galactic_z, direction));
}
