// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
[shader("vertex")]
VertexOut vs_main(VertexIn input) {
    VertexOut output = (VertexOut)0;

    let is_predator = input.color.a <= -3.0;
    let world_position = select(bool3(is_predator), input.position, foliage_model_position(input.position, input.foliage_wind, camera.foliage_wind));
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
    output.raw_color = input.raw_color;
    output.world_position = world_position;
    output.water_wetness = input.water_wetness;
    output.legacy_blob = select(input.depth_hack < 0.0, 1.0, 0.0);
    output.predator_local = select(bool3(is_predator), float3(input.depth_hack, input.water_wetness, input.foliage_wind), input.position);
    output.predator_grid = select(bool2(input.color.a <= -3.0), input.color.rg, float2(60.0, 65.0));
    return output;
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    let color = fogged(
        model_wet_color_with_water(rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return float4(color.rgb,select(CAPTURE_OPAQUE_ALPHA, 1.0, color.a));
}

float4 masked_color(VertexOut input, bool authored_stage) {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        if (tex.a < 0.5) { discard; }
        let lit = fogged(
            model_wet_color_with_water(studio_light_color(lit_color(input.normal, input.world_position, tex) * float4(input.color.rgb, 1.0), tex * float4(input.color.rgb, 1.0), input.normal, input.world_position), input.normal, input.world_position, 0.0),
            input.world_position, false);
        return disintegration_body_color(lit, input.color.a,
            input.world_position, input.predator_local);
    }
    let coverage = select(authored_stage, tex.a * input.color.a, tex.a);
    if (coverage < 0.5) {
        discard;
    }
    let color = fogged(
        model_wet_color_with_water(rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness),
        input.world_position,
        false
    );
    return float4(color.rgb,select(CAPTURE_OPAQUE_ALPHA, 1.0, color.a));
}

[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
    return masked_color(input, false);
}
