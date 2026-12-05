// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/spindrift.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.









struct Spray {
    float4 wind;
    float4 spray;
    float4 haze;
    float4 levels[4];
    float4 fog_color;
    float4 fog;
};[[vk::binding(0, 1)]] ConstantBuffer<Spray> spray : register(b0, space1);

[[vk::binding(1, 1)]] Texture2D<float> scene_depth : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> cloud_map : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState cloud_sampler : register(s3, space1);
[[vk::binding(4, 1)]] ConstantBuffer<CloudShadow> cloud_params : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> foam_map : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState foam_sampler : register(s6, space1);

[[vk::binding(0, 3)]] Texture2D<float4> sky_atlas : register(t0, space3);
[[vk::binding(1, 3)]] SamplerState sky_sampler : register(s1, space3);
[[vk::binding(2, 3)]] ConstantBuffer<SkyEnvironment> sky_env : register(b2, space3);


static const uint GRID = 48u;
static const uint SLOTS = 3u;

static const float FINEST_CELL = 2.5;

static const float LIFE = 1.8;

static const float DRIFT_SHARE = 0.5;

static const float LIFT = 0.5;
static const float LIFT_SEA = 0.08;
static const float LIFT_TIME = 0.3;


static const float WIDTH_BORN = 0.5;
static const float WIDTH_GONE = 1.8;
static const float STRETCH = 2.0;
static const float STREAK_TIME = 0.35;


static const float LEVEL_GROWTH = 0.75;

static const float SOURCE_FROM = 0.12;
static const float SOURCE_FULL = 0.55;

static const float GATE_NONE = -1.0;
static const float GATE_FULL = 0.75;

static const float OPACITY = 0.42;

static const float SOFT_EDGE = 0.6;


static const float SKY_ALBEDO = 0.677;
static const float SKY_GAIN = 2.2;
static const float DIRECT_SCALE = 1.25 / 5.8;


float3 spray_hash(int2 cell, uint slot, uint life) {
    var v = uint3(asuint(cell.x), asuint(cell.y), slot * 0x9e3779b9u ^ life);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> uint3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return float3(v >> uint3(8u)) * (1.0 / 16777216.0);
}



float breaking_at(float2 xz, float footprint) {
    var strain = 0.0;
    var fresh = 0.0;
    for (var i = 0; i < int(waves.info.y); i++) {
        let copies = scatter(xz, i);
        let level = clamp(log2(footprint * waves.texels[i]), 0.0, waves.info.x);
        let derivatives = mix_zero(copies_level(field_derivatives, copies, i, level), copies);
        let extras = mix_mean(copies_level(field_extras, copies, i, level), copies);
        let crests = select(i > 0, smoothstep(GATE_NONE, GATE_FULL, -strain * waves.gates[i]), 1.0);
        fresh = max(fresh, extras.w * crests * breaking_group(xz, extras.y, extras.w, i));
        strain += derivatives.z + derivatives.w;
    }
    return fresh;
}

struct SprayVertex {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float3 color : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float opacity : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float thin : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float soft : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float2 seed : TEXCOORD5;
    [[vk::location(6)]] float view_z : TEXCOORD6;
};SprayVertex culled() {
    var wp_out: SprayVertex = (SprayVertex)0;
    wp_out.clip = float4(2.0, 2.0, 2.0, 1.0);
    wp_out.uv = float2(0.0);
    wp_out.color = float3(0.0);
    wp_out.opacity = 0.0;
    wp_out.thin = 0.0;
    wp_out.soft = 1.0;
    wp_out.seed = float2(0.0);
    wp_out.view_z = 0.0;
    return wp_out;
}



float3 spray_fog(float3 color, float3 world) {
    if (spray.fog.w < 0.5) {
        return color;
    }
    return aerial_apply(color, world);
}




float3 wisp_radiance(float3 centre, float thin) {
    let to_camera = normalize(camera.position - centre);
    let normal = normalize(to_camera + float3(0.0, 0.6, 0.0));
    let sun = sky_env.light_direction;
    let sky_mean = env_radiance(sky_atlas, sky_sampler, sky_env, float3(0.0, 1.0, 0.0), 1.0);
    let fill = sky_mean * SKY_ALBEDO * (1.0 + spray.spray.y) * SKY_GAIN * (thin * 0.4 + 0.6) * (0.82 + normal.y * 0.18);
    
    
    let ships = lerp(1.0, water_sun_shadow(centre, uint(spray.spray.w)), clamp(sky_env.light_intensity / 2.0, 0.0, 1.0));
    let sunlit = cloud_shadow_fast(cloud_map, cloud_sampler, cloud_params, centre) * smoothstep(-0.1, 0.05, sun.y) * ships;
    let beam = sky_env.light_color * sky_env.light_intensity * sunlit;
    let diffuse = clamp((dot(normal, sun) + 0.5) / 1.5, 0.0, 1.0);
    let toward = clamp(dot(-to_camera, sun), 0.0, 1.0);
    let glow = pow(toward, 4.0) * (thin * thin * 1.6 + 0.08);
    let lit = fill + beam * DIRECT_SCALE * (diffuse + glow);
    let veil = exp(-spray_depth(camera.position, centre, spray.haze));
    return spray_fog(lit * veil + spray_light(sky_mean, beam, to_camera, sun) * (1.0 - veil), centre);
}

[shader("vertex")]
SprayVertex spindrift_vertex(uint corner_index : SV_VertexID, uint instance : SV_InstanceID) {
    let strength = spray.spray.x;
    let per_level = GRID * GRID * SLOTS;
    let level = min(instance / per_level, 3u);
    let rest = instance % per_level;
    let slot = rest % SLOTS;
    let cell_index = rest / SLOTS;
    let frame = spray.levels[level];
    let cell = frame.z;
    let corner = frame.xy + float2(float(cell_index % GRID), float(cell_index / GRID)) * cell;
    
    let distance = length(float3(corner.x + 0.5 * cell, 0.0, corner.y + 0.5 * cell) - camera.position);
    let inner = select(level == 0u, 0.0, spray.levels[max(level, 1u) - 1u].w);
    let outer = frame.w;
    let band = select(level == 0u, 1.0, smoothstep(inner * 0.8, inner, distance))
        * (1.0 - smoothstep(outer * 0.8, outer, distance));
    if (strength <= 0.0 || band <= 0.0) {
        return culled();
    }
    
    let scale = pow(cell / FINEST_CELL, LEVEL_GROWTH);
    let drift = spray.wind.z * DRIFT_SHARE;
    let reach = cell * 2.0 + (WIDTH_GONE * STRETCH + drift * (LIFE * 1.3 + STREAK_TIME * 1.6)) * scale;
    let probe = world_to_clip(float3(corner.x + 0.5 * cell, 1.0, corner.y + 0.5 * cell));
    
    let slack = reach / camera.tan_half_fov_y;
    if (probe.w < -reach || any(abs(probe.xy) > float2(probe.w + slack))) {
        return culled();
    }
    
    let id = int2(floor(corner / cell + 0.5));
    let key = spray_hash(id, slot + level * SLOTS, 0u);
    let life = LIFE * (0.7 + 0.6 * key.x);
    let cycles = spray.wind.w / life + key.y;
    let lived = floor(cycles);
    let t = cycles - lived;
    let h = spray_hash(id, slot + level * SLOTS, uint(int(lived)) + 1u);
    let birth = corner + h.xy * cell;
    let source = smoothstep(SOURCE_FROM, SOURCE_FULL, breaking_at(birth, cell * 0.35));
    let envelope = smoothstep(0.0, 0.08, t) * pow(1.0 - t, 1.3);
    let opacity = OPACITY * min(strength, 1.0) * source * envelope * band;
    if (opacity < 1e-3) {
        return culled();
    }
    
    let age = t * life;
    let wind = spray.wind.xy;
    let gust = 0.75 + 0.5 * h.z;
    let crest = displacement(birth, cell * 0.5);
    let carried = birth + crest.xz + wind * (drift * gust * age)
        + float2(-wind.y, wind.x) * ((h.z - 0.5) * cell * 0.4);
    let lift = (LIFT + LIFT_SEA * spray.spray.z) * (1.0 - exp(-age / LIFT_TIME)) * (1.0 - 0.6 * t);
    let width = lerp(WIDTH_BORN, WIDTH_GONE, sqrt(t)) * scale * (0.8 + 0.4 * key.z) * lerp(1.0, 1.6, saturate(strength - 1.0));
    let below = displacement(carried, cell * 0.5).y;
    let centre = float3(carried.x, max(crest.y + lift, below + width * 0.35), carried.y);
    
    let to_eye = normalize(camera.position - centre);
    let wind3 = float3(wind.x, 0.0, wind.y);
    let flat = wind3 - to_eye * dot(wind3, to_eye);
    let shown = length(flat);
    let along = select(shown > 1e-3, flat / max(shown, 1e-5), normalize(cross(to_eye, float3(0.0, 1.0, 0.0)) + float3(1e-5, 0.0, 0.0)));
    let across = normalize(cross(to_eye, along));
    let streak = width * STRETCH * (0.8 + 0.4 * h.y) + drift * gust * STREAK_TIME * scale;
    let length_m = lerp(width, streak, saturate(shown));
    let uv = float2(float(corner_index & 1u), float(corner_index >> 1u));
    let world = centre + along * ((uv.x - 0.5) * length_m) + across * ((uv.y - 0.5) * width);
    var wp_out: SprayVertex = (SprayVertex)0;
    wp_out.clip = world_to_clip(world);
    wp_out.uv = uv;
    wp_out.color = wisp_radiance(centre, 0.3 + 0.6 * t);
    wp_out.opacity = opacity;
    wp_out.thin = t;
    wp_out.soft = max(width * SOFT_EDGE, 0.2);
    wp_out.seed = h.xy;
    wp_out.view_z = (camera.view * float4(curved(world), 1.0)).z;
    return wp_out;
}

[shader("fragment")]
[[vk::location(0)]] float4 spindrift_fragment(SprayVertex wp_input) : SV_Target0 {
    
    
    let across = (wp_input.uv.y - 0.5) / 0.26;
    let core = exp(-across * across);
    let ends = smoothstep(0.0, 0.25, wp_input.uv.x) * (1.0 - smoothstep(0.35, 1.0, wp_input.uv.x));
    let shape = wp_sample(foam_map, foam_sampler, wp_input.seed + float2(wp_input.uv.x * 0.3, wp_input.uv.y * 1.1));
    let torn = smoothstep(0.25, 0.8, shape.r * 0.65 + shape.a * 0.35 + 0.2 * (1.0 - wp_input.uv.x) - 0.15 * wp_input.thin);
    
    let depth = wp_load(scene_depth, int2(wp_input.clip.xy), 0);
    let near = camera.near;
    let far = camera.far;
    let behind = -near * far / (depth * (far - near) + near);
    let soft = saturate((wp_input.view_z - behind) / wp_input.soft);
    return float4(wp_input.color, wp_input.opacity * core * ends * torn * soft);
}


