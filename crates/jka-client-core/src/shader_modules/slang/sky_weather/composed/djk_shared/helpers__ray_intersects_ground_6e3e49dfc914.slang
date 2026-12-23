
bool ray_intersects_ground(float3 origin, float3 direction) {
    let r = length(origin);
    let mu = dot(origin, direction) / r;
    let bottom = clouds.sun.w;
    return mu < 0.0 && r * r * (mu * mu - 1.0) + bottom * bottom >= 0.0;
}

RayRanges ray_ranges(float3 camera, float3 direction) {
    let spheres = ray_spheres(camera, direction, clouds.sun.w + float4(0.0, clouds.heights.x, clouds.heights.y, clouds.heights.z));
    return make_RayRanges(ray_intersects_ground(camera, direction), spheres.first, spheres.second);
}

float layers_floor(RayRanges ranges) {
    let to_sea = ranges.first.x;
    return min(select(ranges.first.y < 0.0, to_sea, ranges.first.y), to_sea);
}

float2 clouds_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    float2 near_far = {};
    if (camera_height < clouds.heights.x) {

        if (ranges.ground) {
            near_far = float2(-1.0);
        } else {
            near_far = float2(ranges.second.y, min(ranges.second.z, clouds.march.w));
        }
    } else if (camera_height < clouds.heights.y) {

        near_far = float2(clouds.planes.x, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    } else {

        near_far = float2(ranges.first.z, select(ranges.ground, layers_floor(ranges), ranges.second.z));
    }
    return near_far;
}

float2 shadow_near_far(RayRanges ranges) {
    let camera_height = clouds.camera.w;
    float2 near_far = {};
    if (camera_height < clouds.heights.z) {
        near_far = float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.w));
    } else {
        near_far = float2(ranges.first.w, select(ranges.ground, ranges.first.x, ranges.second.w));
    }
    near_far.y = min(near_far.y, clouds.shafts.z);
    return near_far;
}

float2 haze_near_far(RayRanges ranges) {
    return float2(clouds.planes.x, select(ranges.ground, ranges.first.x, ranges.second.z));
}
