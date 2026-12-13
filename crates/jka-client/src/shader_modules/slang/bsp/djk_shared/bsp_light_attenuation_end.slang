    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}
