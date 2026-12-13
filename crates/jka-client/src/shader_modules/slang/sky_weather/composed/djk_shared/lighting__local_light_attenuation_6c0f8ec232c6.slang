
float local_light_attenuation(PointLight light, float distance_to_light) {

    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {

        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}
