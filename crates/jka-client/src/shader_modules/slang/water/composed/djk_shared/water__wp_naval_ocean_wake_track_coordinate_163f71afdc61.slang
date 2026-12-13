float wp_naval_ocean_wake_track_coordinate(float encoded) {
    return select(encoded > wp_naval_ocean_wake_TRACK_ZERO * 0.5, (1.0 - (encoded - wp_naval_ocean_wake_TRACK_ZERO) / (1.0 - wp_naval_ocean_wake_TRACK_ZERO)) * wp_naval_ocean_wake_TRACK_RANGE, -1.0);
}
