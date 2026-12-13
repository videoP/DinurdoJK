

float tc_stretch_wave(uint kind, float phase) {
let x = frac(phase);
    if ((kind == 0u)) { return sin(x * 6.28318530718); }
    if ((kind == 1u)) { return djk_select(djk_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if ((kind == 2u)) { return djk_select(-1.0, 1.0, x < 0.5); }
    if ((kind == 3u)) { return x; }
    if ((kind == 4u)) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}
