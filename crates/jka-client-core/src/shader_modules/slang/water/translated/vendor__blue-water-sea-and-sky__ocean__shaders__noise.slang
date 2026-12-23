// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/noise.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float noise_hash(int x, int y, uint seed_mix) {
    let h0 = (asuint(x) * 0x27d4eb2du) ^ (asuint(y) * 0x165667b1u) ^ seed_mix;
    let h1 = (h0 ^ (h0 >> 15u)) * 0x85ebca6bu;
    let h2 = (h1 ^ (h1 >> 13u)) * 0xc2b2ae35u;
    return float(h2 ^ (h2 >> 16u)) * (1.0 / 4294967296.0);
}

uint noise_seed(uint seed) {
    return seed * 0x9e3779b9u;
}


float value_noise(float2 p, uint seed) {
    let mixed = noise_seed(seed);
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let x = int(cell.x);
    let y = int(cell.y);
    let top = lerp(noise_hash(x, y, mixed), noise_hash(x + 1, y, mixed), s.x);
    let bottom = lerp(noise_hash(x, y + 1, mixed), noise_hash(x + 1, y + 1, mixed), s.x);
    return lerp(top, bottom, s.y);
}


