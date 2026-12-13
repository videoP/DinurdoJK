

float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle) {
let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if ((light.shadow.y > 1.5)) {
        
        
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if ((light.shadow.y > 0.5)) {
        
        
        
        
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}


bool q3map_fast_contribution_visible(float light_scalar) {
return light_scalar > (1.0 / 255.0);
}
