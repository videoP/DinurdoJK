
float3 sample_sky_faces(float3 direction) {
    let abs_dir = abs(direction);
    float2 uv = {};
    int layer = {};
    if (abs_dir.x >= abs_dir.y && abs_dir.x >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.x;
        if (direction.x >= 0.0) {
            uv = float2(-direction.z, -direction.y) * inv_major;
            layer = 0;
        } else {
            uv = float2( direction.z, -direction.y) * inv_major;
            layer = 1;
        }
    } else if (abs_dir.y >= abs_dir.z) {
        let inv_major = 1.0 / abs_dir.y;
        if (direction.y < 0.0) {

            uv = float2(direction.x, -direction.z) * inv_major;
            return sky_down.SampleLevel(sky_sampler, uv * 0.5 + 0.5, 0.0).rgb;
        }
        uv = float2(direction.x, direction.z) * inv_major;
        layer = 2;
    } else {
        let inv_major = 1.0 / abs_dir.z;
        if (direction.z >= 0.0) {
            uv = float2( direction.x, -direction.y) * inv_major;
            layer = 3;
        } else {
            uv = float2(-direction.x, -direction.y) * inv_major;
            layer = 4;
        }
    }
    return sky_faces.SampleLevel(sky_sampler, float3(uv * 0.5 + 0.5, float(layer)), 0.0).rgb;
}
