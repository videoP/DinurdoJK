
float4 sky_box_clip(float3 d) {
    let position = camera.camera_pos_time.xyz + float3(d.x, d.z, -d.y) * 1024.0;
    var clip = mul(float4(position, 1.0), camera.view_proj);
    clip.z = 0.0;
    return clip;
}
