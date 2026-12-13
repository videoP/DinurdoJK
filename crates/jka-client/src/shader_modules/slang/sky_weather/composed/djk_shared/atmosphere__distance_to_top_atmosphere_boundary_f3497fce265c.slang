
float distance_to_top_atmosphere_boundary(AtmosphereParameters atmosphere, float r, float mu) {
    let discriminant = r * r * (mu * mu - 1.0) + atmosphere.top_radius * atmosphere.top_radius;
    return clamp_distance(-r * mu + safe_sqrt(discriminant));
}
