
float mx_bilerp(float v0, float v1, float v2, float v3, float s, float t) {
    let s1 = 1.0 - s;
    return (1.0 - t) * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s);
}
