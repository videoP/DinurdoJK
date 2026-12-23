

float cell_size(uint level) {
return 3.0 * frame.camera_scale.w * float(1u << level);
}


int3 cell_of(float3 p, uint level) {
return int3(floor(p/cell_size(level)));
}


float continuous_level(float3 p) {
let dist = distance(p, frame.camera_scale.xyz);
    let world_per_pixel = 2.0 * dist / (frame.projection.x * frame.projection.y);
    let growth = 1.0 + dist / (50.0 * frame.camera_scale.w);
    return log2(max(32.0 * world_per_pixel * growth / cell_size(0u), 1.0));
}
