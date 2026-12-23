
float pixel_along(float3 direction) {
    let facing = max(dot(direction, sky.forward), 0.2);
    return sky.pixel_angle * (facing * sqrt(facing));
}
