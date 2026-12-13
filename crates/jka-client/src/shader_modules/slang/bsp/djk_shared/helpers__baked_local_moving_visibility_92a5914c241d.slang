

float baked_local_moving_visibility(PointLight light, float3 position, float3 normal) {
if (!baked_local_moving_maybe(light,position)) { return 1.0; }
    var moving=light;
    let cubes=textureNumLayers(local_shadow_texture);
    if (cubes < 16u) { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}
