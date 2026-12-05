// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.composite.wgsl.composite_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2D<float> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float djk_load(Texture2D<float> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

struct CompositeVertex {
    float4 position : SV_Position;
};

struct CloudUniforms {
    row_major float4x4 view;
    row_major float4x4 previous_view_projection;
    float4 camera;
    float4 forward;
    float4 screen;
    float4 viewport;
    float4 frame;
    float4 planes;
    float4 sun;
    float4 drift;
    float4 medium;
    float4 repeats;
    float4 min_layer_heights;
    float4 max_layer_heights;
    float4 min_interval_heights;
    float4 max_interval_heights;
    float4 density_scales;
    float4 shape_amounts;
    float4 shape_detail_amounts;
    float4 weather_exponents;
    float4 shape_altering_biases;
    float4 coverage_filter_widths;
    float4 heights;
    float4 shadow_layer_mask;
    float4 density_exp_terms;
    float4 density_exponents;
    float4 density_linear_terms;
    float4 density_constant_terms;
    row_major float4x4 channels;
    float4 scattering;
    float4 phase;
    float4 march;
    float4 march_limits;
    float4 secondary;
    float4 shafts;
    float4 haze;
    float4 switches;
    float4 state;
    float4 shadow_map;
    float4 shadow_march;
    float4 shadow_limits;
    float4 shadow_intervals[4];
    row_major float4x4 shadow_matrices[4];
    row_major float4x4 inverse_shadow_matrices[4];
    row_major float4x4 shadow_reprojection[4];
    float4 ground;
    float4 bake;
    float4 cascades;
    float4 ground_light;
    float4 layer_coverages;
    float4 layer_slabs;
    float4 drift_step;
    float4 key_light;
    float4 flash;
    float4 experiments;
};

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;

[[vk::binding(0, 3)]] Texture2D<float> opaque_depth;

float view_depth(float depth) {
    let near = clouds.planes.x;
    let far = clouds.planes.y;
    return far * near / (depth * (far - near) + near);
}

[[vk::binding(8, 2)]] SamplerState clamp_sampler;

bool ray_starts_under_water(Texture2D<float4> probe, float2 uv) {
    return probe.SampleLevel(clamp_sampler, uv, 0.0).r > 0.0;
}

[[vk::binding(1, 3)]] Texture2D<float4> underwater_probe;

float3 pixel_ray(float2 position) {
    let size = clouds.viewport.xy;
    let uv = position / size;
    let ndc = float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let tangent = 1.0 / clouds.forward.w;
    let view_ray = float3(ndc.x * tangent * size.x / size.y, ndc.y * tangent, -1.0);
    let rotation = float3x3(clouds.view[0].xyz, clouds.view[1].xyz, clouds.view[2].xyz);
    return normalize(mul(view_ray, transpose(rotation)));
}

float3 camera_planet() {
    return float3(0.0, clouds.sun.w + clouds.camera.w, 0.0);
}

float ray_sphere_second(float3 origin, float3 direction, float radius) {
    let b = 2.0 * dot(direction, origin);
    let c = dot(origin, origin) - radius * radius;
    let discriminant = b * b - 4.0 * c;
    return select(discriminant < 0.0, -1.0, (-b + sqrt(max(discriminant, 0.0))) * 0.5);
}

float cloud_entry(float3 origin, float3 direction) {
    if (clouds.camera.w >= clouds.heights.x) {
        return 0.0;
    }
    return max(ray_sphere_second(origin, direction, clouds.sun.w + clouds.heights.x), 0.0);
}

float haze_opacity(float3 origin, float3 direction, float distance) {
    if (clouds.switches.z < 0.5) {
        return 0.0;
    }
    let camera_height = clouds.camera.w;
    let modulation = clamp((clouds.medium.z - 0.2) / 0.2, 0.0, 1.0);
    if (camera_height * modulation < 0.0) {
        return 0.0;
    }
    let density = modulation * clouds.haze.x * exp(-camera_height * clouds.haze.y);
    if (density < 1e-7) {
        return 0.0;
    }
    let normal_at_origin = normalize(origin);
    let normal_at_horizon = (origin - dot(origin, direction) * direction) / clouds.sun.w;
    let blend = clamp((dot(normal_at_origin, normal_at_horizon) - 0.9) / 0.1, 0.0, 1.0);
    let normal = lerp(normal_at_origin, normal_at_horizon, blend);
    let angle = max(dot(normal, direction), 1e-5);
    let optical_depth = (1.0 - exp(-distance * angle * clouds.haze.y)) * density / clouds.haze.y / angle;
    return clamp(1.0 - exp(-optical_depth), 0.0, 1.0);
}

[[vk::binding(0, 1)]] Texture2D<float4> cloud_color;

[[vk::binding(1, 1)]] Texture2D<float4> cloud_state;

static const float FILTER_SAMPLES = 8.0;

static const float FILTER_DEVIATION = 2.5;

static const int FILTER_REACH = 2;

static const float FILTER_FLOOR = 0.25;

static const float SURFACE_TOLERANCE = 0.2;

bool same_surface(float other, float own) {
    if (other <= 0.0 || own <= 0.0) {
        return other <= 0.0 && own <= 0.0;
    }
    return abs(other - own) <= SURFACE_TOLERANCE * max(other, own);
}

float4 cloud_at(uint2 pixel) {
    let color = djk_load(cloud_color, pixel, 0);
    let state = djk_load(cloud_state, pixel, 0);
    let samples = state.g;
    if (samples >= FILTER_SAMPLES) {
        return color;
    }
    let deviation = FILTER_DEVIATION / sqrt(max(samples, 1.0));
    let reach = clamp(int(ceil(deviation * 1.5)), 1, FILTER_REACH);
    let falloff = -0.5 / (deviation * deviation);
    let top = int2(djk_dimensions(cloud_color)) - 1;
    var weight = max(samples, FILTER_FLOOR);
    var sum = color * weight;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            if (x == 0 && y == 0) {
                continue;
            }
            let at = clamp(int2(pixel) + int2(x, y), int2(0), top);
            let other = djk_load(cloud_state, at, 0);
            if (!same_surface(other.b, state.b)) {
                continue;
            }
            let w = exp(float(x * x + y * y) * falloff) * max(other.g, FILTER_FLOOR);
            sum += djk_load(cloud_color, at, 0) * w;
            weight += w;
        }
    }
    return sum / weight;
}

float4 cloud_upscaled(float2 uv, float scene_z) {
    let size = djk_dimensions(cloud_color);
    let position = uv * float2(size) - 0.5;
    let base = int2(floor(position));
    let fraction = frac(position);
    var sum = float4(0.0);
    var total = 0.0;
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let at = clamp(base + int2(x, y), int2(0), int2(size) - 1);
            let state = djk_load(cloud_state, at, 0);
            if (!same_surface(state.b, scene_z * 0.001)) {
                continue;
            }
            let wx = select(x == 1, fraction.x, 1.0 - fraction.x);
            let wy = select(y == 1, fraction.y, 1.0 - fraction.y);
            let weight = wx * wy;
            sum += djk_load(cloud_color, at, 0) * weight;
            total += weight;
        }
    }
    if (total > 1e-5) {
        return sum / total;
    }
    let pixel = min(uint2(uv * float2(size)), size - 1u);
    return cloud_at(pixel);
}

[shader("fragment")]
float4 composite_fragment(CompositeVertex djk_in) : SV_Target0 {
    let uv = djk_in.position.xy / clouds.viewport.xy;
    if (clouds.experiments.x > 4.5) {
        let size = djk_dimensions(opaque_depth);
        let pixel = min(uint2(uv * float2(size)), size - 1u);
        let depth = djk_load(opaque_depth, pixel, 0);
        if (depth <= 0.0) { return float4(0.0, 0.05, 0.3, 1.0); }
        let distance = view_depth(depth);
        return float4(float3(1.0 - exp(-distance / 100.0)), 1.0);
    }
    if (ray_starts_under_water(underwater_probe, uv)) {
        return float4(0.0);
    }
    let depth_size = djk_dimensions(opaque_depth);
    let depth_pixel = min(uint2(uv * float2(depth_size)), depth_size - 1u);
    let depth = djk_load(opaque_depth, depth_pixel, 0);
    var scene_z = 0.0;
    var maximum_opacity = 1e20;
    if (depth > 0.0) {
        scene_z = view_depth(depth);
        let direction = pixel_ray(djk_in.position.xy);
        let near = clouds.planes.x;
        let origin = camera_planet() + direction * near;
        let entry = cloud_entry(origin, direction);
        let distance = scene_z / max(dot(direction, clouds.forward.xyz), 1e-4) - near;
        if (entry > 0.0 && distance < entry) {
            maximum_opacity = haze_opacity(origin, direction, max(distance, 0.0));

            if (maximum_opacity <= 0.0) {
                return float4(0.0);
            }
        }
    }
    let size = djk_dimensions(cloud_color);
    float4 color = {};
    if (all(float2(size) == clouds.viewport.xy)) {
        color = cloud_at(min(uint2(djk_in.position.xy), size - 1u));
    } else {
        color = cloud_upscaled(uv, scene_z);
    }
    if (color.a <= 0.0) {
        return color;
    }
    return color * min(maximum_opacity / color.a, 1.0);
}
