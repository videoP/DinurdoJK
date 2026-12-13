



struct wp_naval_ocean_screen_reflection_ScreenReflection {
    float3 color;
    float confidence;
};struct wp_naval_ocean_screen_reflection_Ray {
    float2 s_start;
    float2 s_stop;
    float3 q_start;
    float3 q_stop;
    float k_start;
    float k_stop;
};struct wp_naval_ocean_screen_reflection_Probe {
    float along;
    float scene;
    bool sky;
    bool behind;
};float wp_naval_ocean_screen_reflection_depth_at(Texture2D<float> depth, float2 uv) {
    let size = int2(wp_dims(depth));
    let texel = clamp(int2(floor(uv * float2(size))), int2(0), size - int2(1));
    return wp_load(depth, texel, 0);
}


float wp_naval_ocean_screen_reflection_view_distance(float depth) {
    return wp_naval_camera_camera.near * wp_naval_camera_camera.far / (depth * (wp_naval_camera_camera.far - wp_naval_camera_camera.near) + wp_naval_camera_camera.near);
}


float wp_naval_ocean_screen_reflection_along_at(wp_naval_ocean_screen_reflection_Ray ray, float t) {
    return -lerp(ray.q_start.z, ray.q_stop.z, t) / lerp(ray.k_start, ray.k_stop, t);
}


float wp_naval_ocean_screen_reflection_depth_along(wp_naval_ocean_screen_reflection_Ray ray, Texture2D<float> depth, float t) {
    return wp_naval_ocean_screen_reflection_depth_at(depth, lerp(ray.s_start, ray.s_stop, t) * wp_naval_camera_camera.viewport.zw);
}



wp_naval_ocean_screen_reflection_Probe wp_naval_ocean_screen_reflection_probe_at(wp_naval_ocean_screen_reflection_Ray ray, float t, float depth) {
    var wp_out: wp_naval_ocean_screen_reflection_Probe = (wp_naval_ocean_screen_reflection_Probe)0;
    wp_out.along = wp_naval_ocean_screen_reflection_along_at(ray, t);
    wp_out.scene = wp_naval_ocean_screen_reflection_view_distance(depth);
    
    wp_out.sky = wp_out.scene >= wp_naval_camera_camera.far * 0.999;
    wp_out.behind = wp_out.along > wp_out.scene && !wp_out.sky;
    return wp_out;
}


bool wp_naval_ocean_screen_reflection_crossed(wp_naval_ocean_screen_reflection_Probe inner, bool edge, float front_scene) {
    return inner.behind || (edge && inner.along > front_scene);
}


float wp_naval_ocean_screen_reflection_world_height(float3 wp_point) {
    let world = (mul(float4(wp_point, 1.0), wp_naval_camera_camera.inverse_view)).xyz;
    let across = world.xz - wp_naval_camera_camera.position.xz;
    return world.y + wp_naval_camera_camera.curvature * dot(across, across);
}




float wp_naval_ocean_screen_reflection_seen(Texture2D<float> depth, float2 uv, float3 origin, float3 up, float water, float3 expected, float rise) {
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, wp_naval_ocean_screen_reflection_depth_at(depth, uv), 1.0), wp_naval_camera_camera.inverse_projection);
    let wp_point = unprojected.xyz / unprojected.w;
    let above = smoothstep(water - wp_naval_ocean_screen_reflection_WATERLINE_BELOW, water + wp_naval_ocean_screen_reflection_WATERLINE_ABOVE, wp_naval_ocean_screen_reflection_world_height(wp_point));
    let slack = wp_naval_ocean_screen_reflection_SMEAR_SLACK + abs(rise) * wp_naval_ocean_screen_reflection_SMEAR_TILT - expected.z * wp_naval_ocean_screen_reflection_SMEAR_DEPTH;
    let met = 1.0 - smoothstep(slack, slack * 2.0, distance(expected, wp_point));
    return select(-wp_point.z < wp_naval_camera_camera.far * 0.999, smoothstep(-wp_naval_ocean_screen_reflection_SUBMERGED, 0.0, dot(wp_point - origin, up)) * above * met, 0.0);
}


uint wp_naval_ocean_screen_reflection_tiles_at(int x, int y, int width) {
    return wp_naval_ocean_screen_reflection_reflection_tiles[2 + y * width + x];
}




bool wp_naval_ocean_screen_reflection_surface_between(Texture2D<float> depth, float2 a, float2 b) {
    let size = int2(wp_dims(depth));
    let tile = int(wp_naval_ocean_screen_reflection_REFLECTION_TILE);
    let counts = (size + int2(tile - 1)) / tile;
    let width = int(wp_naval_ocean_screen_reflection_reflection_tiles[0]);
    if (width != counts.x + 1 || int(wp_naval_ocean_screen_reflection_reflection_tiles[1]) != counts.y + 1) {
        return true;
    }
    let scale = wp_naval_camera_camera.viewport.zw * float2(size);
    let low = clamp(int2(floor(min(a, b) * scale)) - 1, int2(0), size - 1);
    let high = clamp(int2(floor(max(a, b) * scale)) + 1, int2(0), size - 1);
    let first = low / tile;
    let last = high / tile + 1;
    
    let marked = wp_naval_ocean_screen_reflection_tiles_at(last.x, last.y, width) - wp_naval_ocean_screen_reflection_tiles_at(first.x, last.y, width) - wp_naval_ocean_screen_reflection_tiles_at(last.x, first.y, width)
        + wp_naval_ocean_screen_reflection_tiles_at(first.x, first.y, width);
    return marked != 0u;
}

float2 wp_naval_ocean_screen_reflection_pixel_of(float4 clip, float k) {
    return float2(clip.x * k * 0.5 + 0.5, clip.y * k * -0.5 + 0.5) * wp_naval_camera_camera.viewport.xy;
}

float wp_naval_ocean_screen_reflection_exit_axis(float d, float start, float stop, float extent) {
    return select(abs(d) < 1e-3, 1.0, (clamp(stop, 0.5, extent - 0.5) - start) / d);
}
