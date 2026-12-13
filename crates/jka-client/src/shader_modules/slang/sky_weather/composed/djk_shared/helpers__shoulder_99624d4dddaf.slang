
float3 shoulder(float3 exposed) {
    let brightness = max(luminance(exposed), 1e-6);
    let over = max(brightness - GRADE_KNEE, 0.0);
    let rolled = select(brightness > GRADE_KNEE, over / (over / (GRADE_CEILING - GRADE_KNEE) + 1.0) + GRADE_KNEE, brightness);
    return max(lerp(float3(brightness), exposed, sky.saturation), float3(0.0)) * (rolled / brightness);
}
