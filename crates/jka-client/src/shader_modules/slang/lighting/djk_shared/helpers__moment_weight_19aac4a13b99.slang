

float moment_weight(float2 m, float dist) {
if (dist > m.x) {
        let v = abs(sq(m.x)-m.y);
        return max(0.0,pow(v/(v+sq(max(0.0,dist-m.x))),3.0));
    }
    return 1.0;
}
