

float q3map_effective_distance(PointLight light, float distance_to_light) {
let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}


float q3map_surface_angle(PointLight light, float ndotl) {
if ((light.shadow.y <= 0.5)) {
        return ndotl;
    }
    
    
    if ((light.emitter.w > -1.5)) {
        return 1.0;
    }
    var angle = ndotl;
    if ((light.emitter.w < -2.0001)) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}
