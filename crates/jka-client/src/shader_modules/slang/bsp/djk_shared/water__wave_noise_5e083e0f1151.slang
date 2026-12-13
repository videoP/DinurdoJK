

float wave_noise(float t) {
let i = floor(t);
    let u = frac(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = frac(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, s);
}


float wave_value(uint func, float4 p, float time) {
let x = frac(p.z + time * p.w);
    var v = 0.0;
    if ((func == 0u)) {
        v = sin(x * 6.28318530718);
    } else if ((func == 1u)) {
        v = djk_select(djk_select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if ((func == 2u)) {
        v = djk_select(-1.0, 1.0, x < 0.5);
    } else if ((func == 3u)) {
        v = x;
    } else if ((func == 4u)) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}


float rgb_wave_glow(uint func, float4 p, float time) {
var v = wave_value(func, p, time);
    if ((func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u)) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}
