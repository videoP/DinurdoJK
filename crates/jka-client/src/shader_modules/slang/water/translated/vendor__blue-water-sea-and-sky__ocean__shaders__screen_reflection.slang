// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/screen_reflection.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.







[[vk::binding(15, 1)]] StructuredBuffer<uint> reflection_tiles : register(t15, space1);


static const int REFINEMENTS = 8;

static const int SEARCHES = 3;

static const int MARCH_BATCH = 4;

static const uint REFLECTION_TILE = 16u;

static const float THICKNESS = 0.02;

static const float SUBMERGED = 0.5;


static const float WATERLINE_BELOW = 0.05;
static const float WATERLINE_ABOVE = 0.35;

static const float WATERLINE_SPACING = 0.5;

static const float EDGE = 0.06;

static const float SMEAR_LIMIT = 0.04;




static const float SMEAR_SLACK = 0.5;
static const float SMEAR_TILT = 0.1;
static const float SMEAR_DEPTH = 0.005;

static const float SMEAR_LOWEST = -0.2;
static const float SMEAR_HIGHEST = 1.3;




struct ScreenReflection {
    float3 color;
    float confidence;
};struct Ray {
    float2 s_start;
    float2 s_stop;
    float3 q_start;
    float3 q_stop;
    float k_start;
    float k_stop;
};struct Probe {
    float along;
    float scene;
    bool sky;
    bool behind;
};float depth_at(Texture2D<float> depth, float2 uv) {
    let size = int2(wp_dims(depth));
    let texel = clamp(int2(floor(uv * float2(size))), int2(0), size - int2(1));
    return wp_load(depth, texel, 0);
}


float view_distance(float depth) {
    return camera.near * camera.far / (depth * (camera.far - camera.near) + camera.near);
}


float along_at(Ray ray, float t) {
    return -lerp(ray.q_start.z, ray.q_stop.z, t) / lerp(ray.k_start, ray.k_stop, t);
}


float depth_along(Ray ray, Texture2D<float> depth, float t) {
    return depth_at(depth, lerp(ray.s_start, ray.s_stop, t) * camera.viewport.zw);
}



Probe probe_at(Ray ray, float t, float depth) {
    var wp_out: Probe = (Probe)0;
    wp_out.along = along_at(ray, t);
    wp_out.scene = view_distance(depth);
    
    wp_out.sky = wp_out.scene >= camera.far * 0.999;
    wp_out.behind = wp_out.along > wp_out.scene && !wp_out.sky;
    return wp_out;
}


bool crossed(Probe inner, bool edge, float front_scene) {
    return inner.behind || (edge && inner.along > front_scene);
}


float world_height(float3 wp_point) {
    let world = (camera.inverse_view * float4(wp_point, 1.0)).xyz;
    let across = world.xz - camera.position.xz;
    return world.y + camera.curvature * dot(across, across);
}




float seen(Texture2D<float> depth, float2 uv, float3 origin, float3 up, float water, float3 expected, float rise) {
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, depth_at(depth, uv), 1.0), camera.inverse_projection);
    let wp_point = unprojected.xyz / unprojected.w;
    let above = smoothstep(water - WATERLINE_BELOW, water + WATERLINE_ABOVE, world_height(wp_point));
    let slack = SMEAR_SLACK + abs(rise) * SMEAR_TILT - expected.z * SMEAR_DEPTH;
    let met = 1.0 - smoothstep(slack, slack * 2.0, distance(expected, wp_point));
    return select(-wp_point.z < camera.far * 0.999, smoothstep(-SUBMERGED, 0.0, dot(wp_point - origin, up)) * above * met, 0.0);
}


uint tiles_at(int x, int y, int width) {
    return reflection_tiles[2 + y * width + x];
}




bool surface_between(Texture2D<float> depth, float2 a, float2 b) {
    let size = int2(wp_dims(depth));
    let tile = int(REFLECTION_TILE);
    let counts = (size + int2(tile - 1)) / tile;
    let width = int(reflection_tiles[0]);
    if (width != counts.x + 1 || int(reflection_tiles[1]) != counts.y + 1) {
        return true;
    }
    let scale = camera.viewport.zw * float2(size);
    let low = clamp(int2(floor(min(a, b) * scale)) - 1, int2(0), size - 1);
    let high = clamp(int2(floor(max(a, b) * scale)) + 1, int2(0), size - 1);
    let first = low / tile;
    let last = high / tile + 1;
    
    let marked = tiles_at(last.x, last.y, width) - tiles_at(first.x, last.y, width) - tiles_at(last.x, first.y, width)
        + tiles_at(first.x, first.y, width);
    return marked != 0u;
}

float2 pixel_of(float4 clip, float k) {
    return float2(clip.x * k * 0.5 + 0.5, clip.y * k * -0.5 + 0.5) * camera.viewport.xy;
}

float exit_axis(float d, float start, float stop, float extent) {
    return select(abs(d) < 1e-3, 1.0, (clamp(stop, 0.5, extent - 0.5) - start) / d);
}







ScreenReflection screen_space_reflection(Texture2D<float4> color_copy, SamplerState color_sampler, Texture2D<float> depth_copy, float3 position, float3 direction, bool enabled, float max_distance, int steps, float3 blur_up, float spread, float blur_centre) {
    var result: ScreenReflection = (ScreenReflection)0;
    result.color = float3(0.0);
    result.confidence = 0.0;
    let up = (camera.view * float4(0.0, 1.0, 0.0, 0.0)).xyz;
    
    let reflected = normalize(direction);
    let mirrored = reflected - up * (min(dot(reflected, up), 0.0) * 2.0);
    
    
    let facing = 1.0 - smoothstep(0.0, 0.5, mirrored.z);
    if (!enabled || dot(mirrored, up) <= 0.0 || steps <= 0 || facing <= 0.0) {
        return result;
    }
    let origin = position;
    
    let to_near = (camera.near * -1.001 - origin.z) / mirrored.z;
    let length_along = select(mirrored.z > 1e-6, min(to_near, max_distance), max_distance);
    let end = origin + mirrored * length_along;
    let clip_start = mul(float4(origin, 1.0), camera.projection);
    let clip_end = mul(float4(end, 1.0), camera.projection);
    let k_start = 1.0 / clip_start.w;
    let k_end = 1.0 / clip_end.w;
    let s_start = pixel_of(clip_start, k_start);
    let s_end = pixel_of(clip_end, k_end);
    
    let delta = s_end - s_start;
    let size = camera.viewport.xy;
    let exit = clamp(min(exit_axis(delta.x, s_start.x, s_end.x, size.x), exit_axis(delta.y, s_start.y, s_end.y, size.y)), 0.0, 1.0);
    var ray: Ray = (Ray)0;
    ray.s_start = s_start;
    ray.s_stop = s_start + delta * exit;
    ray.q_start = origin * k_start;
    ray.q_stop = lerp(ray.q_start, end * k_end, exit);
    ray.k_start = k_start;
    ray.k_stop = lerp(k_start, k_end, exit);
    
    
    if (!surface_between(depth_copy, ray.s_start, ray.s_stop)) {
        return result;
    }

    
    var hit = -1.0;
    var front = true;
    var last_front = 0.0;
    var front_scene = camera.far;
    var searches = 0;
    var traced = false;
    
    
    for (var first = 0; first < steps && !traced; first += MARCH_BATCH) {
        var depths = float4(
            depth_along(ray, depth_copy, float(first + 1) / float(steps)),
            depth_along(ray, depth_copy, float(first + 2) / float(steps)),
            depth_along(ray, depth_copy, float(first + 3) / float(steps)),
            depth_along(ray, depth_copy, float(first + 4) / float(steps)),
        );
        for (var k = 0; k < MARCH_BATCH; k += 1) {
            let i = first + k;
            if (i >= steps) {
                break;
            }
            let t = float(i + 1) / float(steps);
            let wp_sample_value = probe_at(ray, t, depths[k]);
            
            
            let edge = wp_sample_value.along > front_scene && wp_sample_value.scene > front_scene * (1.0 + THICKNESS);
            if (front && (wp_sample_value.behind || edge) && searches < SEARCHES) {
                searches += 1;
                var low = last_front;
                var high = t;
                
                var refined = wp_sample_value;
                
                
                
                for (var r = 0; r < REFINEMENTS; r += 2) {
                    let middle = (low + high) * 0.5;
                    let lower = (low + middle) * 0.5;
                    let upper = (middle + high) * 0.5;
                    let at_middle = depth_along(ray, depth_copy, middle);
                    let at_lower = depth_along(ray, depth_copy, lower);
                    let at_upper = depth_along(ray, depth_copy, upper);
                    let centre = probe_at(ray, middle, at_middle);
                    if (crossed(centre, edge, front_scene)) {
                        high = middle;
                        refined = centre;
                        let quarter = probe_at(ray, lower, at_lower);
                        if (crossed(quarter, edge, front_scene)) {
                            high = lower;
                            refined = quarter;
                        } else {
                            low = lower;
                        }
                    } else {
                        low = middle;
                        let quarter = probe_at(ray, upper, at_upper);
                        if (crossed(quarter, edge, front_scene)) {
                            high = upper;
                            refined = quarter;
                        } else {
                            low = upper;
                        }
                    }
                }
                
                let span = refined.along - along_at(ray, low);
                if (refined.behind && refined.along - refined.scene < refined.scene * THICKNESS + span) {
                    hit = high;
                    traced = true;
                    break;
                }
            }
            front = !wp_sample_value.behind;
            if (front) {
                last_front = t;
                front_scene = select(wp_sample_value.sky, camera.far, wp_sample_value.scene);
            }
        }
    }
    if (hit < 0.0) {
        return result;
    }
    let uv = lerp(ray.s_start, ray.s_stop, hit) / size;
    let wp_point = lerp(ray.q_start, ray.q_stop, hit) / lerp(ray.k_start, ray.k_stop, hit);
    
    let unprojected = mul(float4(uv.x * 2.0 - 1.0, uv.y * -2.0 + 1.0, depth_at(depth_copy, uv), 1.0), camera.inverse_projection);
    let wall = unprojected.xyz / unprojected.w;
    
    let struck = (camera.inverse_view * float4(wall, 1.0)).xz;
    let water = displacement(struck, WATERLINE_SPACING).y + wake_height(struck);
    let edges = smoothstep(0.0, EDGE, min(uv.x, 1.0 - uv.x)) * smoothstep(0.0, EDGE, min(uv.y, 1.0 - uv.y));
    let range = 1.0 - smoothstep(0.7, 1.0, distance(wp_point, origin) / max_distance);
    
    
    let reach = wall - origin;
    let climb = dot(reach, up);
    let across = max(length(reach - up * climb), 1e-3);
    let elevation = atan2(climb, across);
    let deviation = across * tan(clamp(elevation + spread, SMEAR_LOWEST, SMEAR_HIGHEST)) - climb;
    let lifted = mul(float4(wall + up * deviation, 1.0), camera.projection);
    let smear = float2(lifted.x / lifted.w * 0.5 + 0.5, lifted.y / lifted.w * -0.5 + 0.5) - uv;
    let shortened = min(1.0, SMEAR_LIMIT / max(length(smear), 1e-6));
    
    let taps = wp_array_070a0c395f(float2(-1.5, 0.1344), float2(-0.5, 0.3656), float2(0.5, 0.3656), float2(1.5, 0.1344));
    var cover = 0.0;
    var color = float3(0.0);
    for (var j = 0; j < 4; j += 1) {
        let turn = (taps[j].x + blur_centre) * shortened;
        let rise = across * tan(clamp(elevation + spread * turn, SMEAR_LOWEST, SMEAR_HIGHEST)) - climb;
        let expected = wall + up * rise;
        let clip = mul(float4(expected, 1.0), camera.projection);
        let at = clamp(float2(clip.x / clip.w * 0.5 + 0.5, clip.y / clip.w * -0.5 + 0.5), float2(0.0), float2(1.0));
        let share = seen(depth_copy, at, origin, up, water, expected, rise) * taps[j].y;
        cover += share;
        color += wp_sample_level(color_copy, color_sampler, at, 0.0).rgb * share;
    }
    result.color = color / max(cover, 1e-4);
    result.confidence = edges * range * facing * cover;
    return result;
}

func wp_array_070a0c395f(a0: float2, a1: float2, a2: float2, a3: float2) -> float2[4] { var a: float2[4] = {a0, a1, a2, a3}; return a; }
