// Shared model family: model md3 vertex.

[shader("vertex")]
VertexOut vs_main(VertexIn input) {
    VertexOut output;

    let is_predator = input.color.a <= -3.0;
    var world_position = select(bool3(is_predator), input.position, foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind));
    world_position = disintegration_push(input.color.a, world_position, normalize(input.normal),
        float3(input.depth_hack, input.water_wetness, input.foliage_wind));
    output.clip_position = mul(camera.view_proj, float4(world_position, 1.0));
    if (SPEC_ERASE_DEPTH_TOLERANCE > 0.0) {
        let toward_eye = camera.camera_pos_time.xyz - input.position;
        let eye_distance = length(toward_eye);
        let shift = min(SPEC_ERASE_DEPTH_TOLERANCE, eye_distance * 0.5);
        let nearer_position = input.position + toward_eye * (shift / max(eye_distance, 0.0001));
        let nearer_clip = mul(camera.view_proj, float4(nearer_position, 1.0));
        
        output.clip_position.z = nearer_clip.z * (output.clip_position.w / nearer_clip.w);
    }

    if (input.depth_hack > 0.5 && !is_predator) {
        output.clip_position.z = output.clip_position.z * 0.3 + output.clip_position.w * 0.7;
    }
    output.uv = input.uv;
    output.normal = normalize(input.normal);
    output.color = input.color;
#if DJK_ENABLE_TIDEWATER_LIGHTING
    output.tw_excluded = uint(input.depth_hack != 0.0 || input.color.a < 0.0);
#endif
    output.world_position = world_position;
    output.water_wetness = input.water_wetness;
    output.legacy_blob = select(input.depth_hack < 0.0, 1.0, 0.0);
    output.predator_local = select(bool3(is_predator), float3(input.depth_hack, input.water_wetness, input.foliage_wind), input.position);
    output.predator_grid = select(bool2(input.color.a <= -3.0), input.color.rg, float2(60.0, 65.0));
    return output;
}
