

float4 legacy_separate_fog(float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if ((legacy_fog.values.x < 0.5 || drawfog_mode < 0.5)) {
        return float4(0.0);
    }
