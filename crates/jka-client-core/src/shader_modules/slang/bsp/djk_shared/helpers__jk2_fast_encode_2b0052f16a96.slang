

float3 jk2_fast_encode(float3 djk_linear) {
let x = clamp(djk_linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return djk_select(high, 12.92 * x, x <= float3(0.0031308));
}


float3 jk2_fast_decode(float3 encoded) {
let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return djk_select(high, x / 12.92, x <= float3(0.04045));
}
