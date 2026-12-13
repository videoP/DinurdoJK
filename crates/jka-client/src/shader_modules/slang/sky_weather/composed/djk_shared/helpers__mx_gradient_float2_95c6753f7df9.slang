
float mx_gradient_float2(uint hash, float x, float y) {
    let h = hash & 7u;
    let u = select(h < 4u, x, y);
    let v = 2.0 * select(h < 4u, y, x);
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}
