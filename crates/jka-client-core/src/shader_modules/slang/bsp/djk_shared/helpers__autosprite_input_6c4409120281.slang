

VertexIn autosprite_input(VertexIn original) {
var input = original;
    if ((original.normal.z == -1337.0)) {
        let right = normalize(float3(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(float3(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        input.position = original.position + right * original.normal.x + up * original.normal.y;
        input.normal = -normalize(camera.camera_forward.xyz);
    }
    return input;
}


float3 billboard_oct_decode(float2 e) {
var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    if ((n.z < 0.0)) {
        n.x = (1.0 - abs(e.y)) * djk_select(-1.0, 1.0, e.x >= 0.0);
        n.y = (1.0 - abs(e.x)) * djk_select(-1.0, 1.0, e.y >= 0.0);
    }
    return normalize(n);
}


VertexIn autosprite2_input(VertexIn original) {
var input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    
    
    if ((!prepared && original.normal.z > 2048.0)) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if ((prepared)) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if ((length_sq > 0.000001)) {
            input.position = original.position + minor * (half_width * rsqrt(length_sq));
            input.normal = normalize(cross(major, minor));
        } else {
            input.normal = normalize(major);
        }
    }
    return input;
}
