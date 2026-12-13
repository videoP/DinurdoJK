






uint wp_naval_ocean_mx_noise_mx_rotl(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}
