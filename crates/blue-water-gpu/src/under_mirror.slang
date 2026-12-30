// What still water mirrors on its underside (under_mirror.rs): for every pixel looking up, the view ray meets
// the flat water plane (y = 0), turns down and is marched through the opaque depth copy. The water shaders look
// the result up where each wave really sends the ray, instead of marching in a shader many times this size.
// Pixels looking down at the plane from above hold what its top reflects instead (r_waterReflectionResolution):
// a pixel only ever sees one of the two sides.
// DJK_ROW_MAJOR
struct Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint sides; // bits 0-3: 1 the underside, 2 the top; 4-7: scene pixels per pixel; 8 up: planar capture layer
};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
[[vk::binding(1, 0)]] Texture2D<float4> scene_color;
[[vk::binding(2, 0)]] Texture2D<float> scene_depth;
[[vk::binding(3, 0)]] Texture2DArray<float4> planar_color;
[[vk::binding(4, 0)]] Texture2D<float> planar_depth;

struct Output {
    float4 seen : SV_Target0;     // color * weight, weight
    float distance : SV_Target1;  // metres from the water to it
};

static const float RANGE = 60.0;
static const int STEPS = 20;

[shader("vertex")]
float4 vertex_main(uint id : SV_VertexID) : SV_Position {
    float2 xy = float2(float((id << 1) & 2), float(id & 2));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}

float2 screen_uv(float4 clip) { return clip.xy / max(clip.w, 1e-4) * float2(0.5, -0.5) + 0.5; }
int2 texel(float2 uv) {
    int2 size = int2(camera.viewport.xy);
    return clamp(int2(uv * camera.viewport.xy), int2(0, 0), size - 1);
}
// Distance along the view axis; the sky is endlessly far.
float depth_at(float2 uv) {
    float d = scene_depth.Load(int3(texel(uv), 0));
    return d > 0.0 ? camera.far * camera.near / (d * (camera.far - camera.near) + camera.near) : 1e9;
}

// What a ray that leaves the screen meets: unseen, so the average of the submerged scene around the edge it left by.
float4 offscreen(float3 origin, float2 uv, float height, out float away) {
    float2 center = clamp(uv, float2(0.07, 0.07), float2(0.93, 0.93));
    float4 sum = float4(0.0, 0.0, 0.0, 0.0);
    away = 0.0;
    for (int i = 0; i < 9; i++) {
        float2 at = center + float2(float(i % 3) - 1.0, float(i / 3) - 1.0) * 0.05;
        int2 pixel = texel(at);
        float d = scene_depth.Load(int3(pixel, 0));
        if (d <= 0.0) { continue; }
        float4 h = mul(float4(at * float2(2.0, -2.0) + float2(-1.0, 1.0), d, 1.0), camera.inverse_view_projection);
        float3 seen = h.xyz / h.w;
        if (seen.y >= height) { continue; }
        sum += float4(scene_color.Load(int3(pixel, 0)).rgb, 1.0);
        away += distance(seen, origin);
    }
    float n = max(sum.a, 1.0);
    away /= n;
    return float4(sum.rgb / n, sum.a / 9.0);
}

static const float TOP_RANGE = 260.0;

// The march of Tidewater's `_waterSSR` (WaterMaterial__depthFull.slang), off the flat plane.
Output top_side(float3 down_ray, float2 uv) {
    Output output;
    output.seen = float4(0.0, 0.0, 0.0, 0.0);
    output.distance = TOP_RANGE;
    // On a crest the eye can be under the plane: the surface it looks down at is then just below it.
    float height = min(0.0, camera.position.y - 0.05);
    float3 origin = camera.position + down_ray * ((height - camera.position.y) / down_ray.y);
    float3 ray = float3(down_ray.x, -down_ray.y, down_ray.z);
    float4 clip0 = mul(float4(origin, 1.0), camera.view_projection);
    float4 clip1 = mul(float4(ray, 0.0), camera.view_projection);
    float z0 = -mul(float4(origin, 1.0), camera.view).z;
    float z1 = -mul(float4(ray, 0.0), camera.view).z;
    // Steep reflections meet nothing, and rays toward the camera leave the screen.
    if (ray.y > 0.6 || z1 < -0.5) { return output; }
    float step_scale = max(z0 / 60.0, 1.0);
    float a = 0.0;
    float b = 0.15 * step_scale;
    float step = 0.25 * step_scale;
    // How far the ray is in front of the scene at the last miss, and behind it at the hit.
    float miss_gap = 1e30;
    float hit_gap = 0.0;
    bool hit = false;
    for (int i = 0; i < 11; i++) {
        a = b;
        if (a >= TOP_RANGE) { break; }
        b += step;
        step *= 1.7;
        float z = z0 + z1 * b;
        float2 at = screen_uv(clip0 + clip1 * b);
        if (z < 0.1 || any(at < float2(0.0, 0.0)) || any(at > float2(1.0, 1.0))) { break; }
        float behind = z - depth_at(at);
        if (behind > 0.0 && behind < max(step * 1.3, max(b * 0.08, 0.3))) { hit = true; hit_gap = behind; break; }
        miss_gap = behind <= 0.0 ? -behind : 1e30;
    }
    if (!hit) { return output; }
    for (int k = 0; k < 3; k++) {
        float m = (a + b) * 0.5;
        float behind = z0 + z1 * m - depth_at(screen_uv(clip0 + clip1 * m));
        if (behind > 0.0) { b = m; hit_gap = behind; } else { a = m; miss_gap = -behind; }
    }
    // Where the two gaps cross, unless that is no closer (the edge of an object).
    float cross_at = lerp(a, b, miss_gap / max(miss_gap + hit_gap, 1e-6));
    float cross_gap = abs(z0 + z1 * cross_at - depth_at(screen_uv(clip0 + clip1 * cross_at)));
    if (cross_gap < hit_gap) { b = cross_at; }
    float gap = min(cross_gap, hit_gap);
    float2 at = screen_uv(clip0 + clip1 * b);
    float edge = min(min(at.x, 1.0 - at.x), min(at.y, 1.0 - at.y));
    float weight = smoothstep(0.0, 0.06, edge) * (1.0 - smoothstep(0.1, 0.5, -z1))
        * (1.0 - smoothstep(max(b * 0.02, 0.2), max(b * 0.04, 0.4), gap))
        * (1.0 - smoothstep(120.0, TOP_RANGE, b))
        * smoothstep(-0.15, 0.35, height + ray.y * b);
    output.seen = float4(scene_color.Load(int3(texel(at), 0)).rgb * weight, weight);
    output.distance = b;
    return output;
}

// The targets are the scene divided by a whole number, rounded up.
float2 target_uv(float2 position) {
    uint divisor = (camera.sides >> 4) & 15;
    return position / float2((uint2(camera.viewport.xy) + divisor - 1) / divisor);
}
float3 world_ray(float2 uv) {
    float4 near_view = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 1.0, 1.0), camera.inverse_projection);
    return mul(float4(normalize(near_view.xyz / near_view.w), 0.0), camera.inverse_view).xyz;
}

// The underside from the renderer's planar capture: the scene mirrored in the plane, on the main view's
// screen, with its own depth. Off-screen parts are there, and nothing is searched for.
[shader("fragment")]
Output planar_main(float4 position : SV_Position) {
    Output output;
    output.seen = float4(0.0, 0.0, 0.0, 0.0);
    output.distance = RANGE;
    float2 uv = target_uv(position.xy);
    float3 up_ray = world_ray(uv);
    if (up_ray.y < 1e-3 || camera.position.y >= 0.0) { return output; }
    uint width, height;
    planar_depth.GetDimensions(width, height);
    int2 pixel = clamp(int2(uv * float2(float(width), float(height))), int2(0, 0), int2(int(width), int(height)) - 1);
    float d = planar_depth.Load(int3(pixel, 0));
    if (d <= 0.0 || d >= 1.0) { return output; }
    float4 h = mul(float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), d, 1.0), camera.inverse_view_projection);
    // The mirror image lies straight on past the surface, as far off as the thing itself.
    float3 origin = camera.position + up_ray * (-camera.position.y / up_ray.y);
    output.distance = distance(h.xyz / h.w, origin);
    output.seen = float4(planar_color.Load(int4(pixel, int(camera.sides >> 8), 0)).rgb, 1.0);
    return output;
}

[shader("fragment")]
Output fragment_main(float4 position : SV_Position) {
    Output output;
    output.seen = float4(0.0, 0.0, 0.0, 0.0);
    output.distance = RANGE;
    float2 uv = target_uv(position.xy);
    float3 up_ray = world_ray(uv);
    if (up_ray.y < -1e-3 && (camera.sides & 2) != 0) { return top_side(up_ray, uv); }
    if (up_ray.y < 1e-3 || (camera.sides & 1) == 0) { return output; }
    // In a trough the eye can be above the plane: the surface it sees is then just over it.
    float height = max(0.0, camera.position.y + 0.05);
    float3 origin = camera.position + up_ray * ((height - camera.position.y) / up_ray.y);
    float3 ray = float3(up_ray.x, -up_ray.y, up_ray.z);

    // Position and depth are linear along the ray.
    float4 clip0 = mul(float4(origin, 1.0), camera.view_projection);
    float4 clip1 = mul(float4(ray, 0.0), camera.view_projection);
    float z0 = -mul(float4(origin, 1.0), camera.view).z;
    float z1 = -mul(float4(ray, 0.0), camera.view).z;
    float a = 0.0;
    float b = 0.0;
    bool hit = false;
    float2 last = uv;
    for (int i = 1; i <= STEPS; i++) {
        a = b;
        float f = float(i) / float(STEPS);
        b = f * f * RANGE;
        float z = z0 + z1 * b;
        if (z < 0.05) { break; }
        last = screen_uv(clip0 + clip1 * b);
        if (any(last < float2(0.0, 0.0)) || any(last > float2(1.0, 1.0))) { break; }
        // Behind what is visible there, but not far behind it (the ray passes behind a player).
        // Rays back toward the camera could only meet the unseen backs of things.
        float behind = z - depth_at(last);
        if (z1 > -0.5 && behind > 0.0 && behind < max((b - a) * 1.3, 0.3)) { hit = true; break; }
    }
    float weight = 0.0;
    float3 color = float3(0.0, 0.0, 0.0);
    if (hit) {
        for (int k = 0; k < 5; k++) {
            float m = (a + b) * 0.5;
            if (z0 + z1 * m > depth_at(screen_uv(clip0 + clip1 * m))) { b = m; } else { a = m; }
        }
        last = screen_uv(clip0 + clip1 * b);
        float gap = abs(z0 + z1 * b - depth_at(last));
        float edge = min(min(last.x, 1.0 - last.x), min(last.y, 1.0 - last.y));
        weight = (1.0 - smoothstep(max(b * 0.02, 0.15), max(b * 0.04, 0.3), gap))
            * smoothstep(0.0, 0.12, edge) * (1.0 - smoothstep(0.1, 0.5, -z1));
        color = scene_color.Load(int3(texel(last), 0)).rgb;
    }
    float away = b;
    if (weight < 0.99) {
        float off_away;
        float4 off = offscreen(origin, last, height, off_away);
        float share = (1.0 - weight) * off.a;
        color = color * weight + off.rgb * share;
        float total = weight + share;
        away = total > 1e-3 ? (b * weight + off_away * share) / total : RANGE;
        weight = total;
    } else {
        color *= weight;
    }
    output.seen = float4(color, weight);
    output.distance = away;
    return output;
}
