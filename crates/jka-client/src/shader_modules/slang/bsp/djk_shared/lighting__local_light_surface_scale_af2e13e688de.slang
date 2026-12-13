

float local_light_surface_scale(PointLight light) {
if ((light.shadow.y < 0.0)) {
        return 0.318309886; 
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        return 1.0;
    }
    return 0.35;
}
