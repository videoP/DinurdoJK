// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"








struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

struct OceanRenderSettings {
    float4 map_scales[3];
    float4 water_color;
    float4 foam_color;
    float4 ocean_info;
    float4 surface;
    float4 clipmap;
    float4 sun_direction_intensity;
    float4 sun_color;
    float4 sky_ambient;
    float4 spray_info;
    float4 spray_bounds[8];
    float4 spray_planes[8];
    float4 swell;
    float4 swell_motion;
    float4 wind_motion;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[8];
    float4 mask_bounds[8];
    uint4 mask_tiles[8];
    float4 mask_triangles[512];
};

struct SplashEvent {
    float4 position;
    float4 motion;
    float4 kind;
};

struct SplashParams {
    float4 controls;
    SplashEvent events[32];
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] Texture2DArray<float4> ocean_displacement : register(t0, space1);
[[vk::binding(1, 1)]] Texture2DArray<float4> ocean_normal : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState ocean_sampler : register(s2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space1);
[[vk::binding(4, 1)]] Texture2D<float4> ocean_spray_albedo : register(t4, space1);
[[vk::binding(8, 1)]] ConstantBuffer<SplashParams> splash : register(b8, space1);

struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float dissolve_factor : TEXCOORD1;
    [[vk::location(2)]] float alpha_fade : TEXCOORD2;
    [[vk::location(3)]] float distance_m : TEXCOORD3;
    [[vk::location(4)]] float active_flag : TEXCOORD4;
    [[vk::location(5)]] float effect_alpha : TEXCOORD5;
};

float3 hash32(uint2 p_in) {
    var p = 1103515245u * ((p_in >> uint2(1u)) ^ p_in.yx);
    let h32 = 1103515245u * (p.x ^ (p.y >> 3u));
    let n = h32 ^ (h32 >> 16u);
    let rz = uint3(n, n * 16807u, n * 48271u);
    return float3((rz >> uint3(1u)) & uint3(0x7fffffffu)) / float(0x7fffffffu);
}

float exp_impulse(float x, float k) {
    let h = k * x;
    return h * exp(1.0 - h);
}

VertexOut hidden_vertex() {
    var wp_out: VertexOut = (VertexOut)0;
    wp_out.clip_position = float4(2.0, 2.0, 2.0, 1.0);
    wp_out.uv = float2(0.0);
    wp_out.dissolve_factor = 0.0;
    wp_out.alpha_fade = 0.0;
    wp_out.distance_m = 0.0;
    wp_out.active_flag = 0.0;
    wp_out.effect_alpha = 0.0;
    return wp_out;
}



struct SprayBillboardVertex {
    float4 clip_position;
    float2 uv;
};

SprayBillboardVertex spray_billboard_vertex(float3 centre, float3 particle_scale, uint vertex_index) {
    let forward = normalize(camera.camera_forward.xyz);
    var right = cross(forward, float3(0.0, 1.0, 0.0));
    if (dot(right, right) < 1.0e-5) {
        right = float3(1.0, 0.0, 0.0);
    } else {
        right = normalize(right);
    }
    let up = normalize(cross(right, forward));
    var corners = wp_array_0b58d1317d(
        float2(-0.5, -0.5), float2(0.5, -0.5), float2(-0.5, 0.5),
        float2(-0.5, 0.5), float2(0.5, -0.5), float2(0.5, 0.5)
    );
    var uvs = wp_array_0b58d1317d(
        float2(0.0, 1.0), float2(1.0, 1.0), float2(0.0, 0.0),
        float2(0.0, 0.0), float2(1.0, 1.0), float2(1.0, 0.0)
    );
    let corner = corners[vertex_index];
    let world = centre + right * corner.x * particle_scale.x + up * corner.y * particle_scale.y;
    return SprayBillboardVertex(mul(float4(world, 1.0), camera.view_proj), uvs[vertex_index]);
}

VertexOut splash_vertex(uint vertex_index, uint splash_instance) {
    let mode = uint(splash.controls.y + 0.5);
    let event_count = min(uint(splash.controls.z + 0.5), 32u);
    let event_index = splash_instance / 30u;
    let particle_index = splash_instance % 30u;
    if (mode == 0u || event_index >= event_count) {
        return hidden_vertex();
    }
    let event = splash.events[event_index];
    let is_wake = event.kind.x > 0.5;
    let is_jet = particle_index >= 24u;
    let entry_droplets = mode == 1u || mode == 3u || mode == 5u;
    let wake_spray = mode == 2u || mode == 3u || mode == 5u;
    let entry_jets = mode == 4u || mode == 5u;
    if ((is_wake && (!wake_spray || is_jet))
        || (!is_wake && ((!is_jet && !entry_droplets) || (is_jet && !entry_jets)))) {
        return hidden_vertex();
    }

    var surface_index = -1;
    let surface_count = min(uint(ocean.spray_info.x + 0.5), 8u);
    for (var i = 0u; i < surface_count; i += 1u) {
        let bounds = ocean.spray_bounds[i];
        if (event.position.x < bounds.x || event.position.z < bounds.y
            || event.position.x > bounds.z || event.position.z > bounds.w
            || abs(event.position.y - ocean.spray_planes[i].x) > 1.0) {
            continue;
        }
        let promoted = ocean.authored_plane.w > 0.5;
        if (promoted && !ocean_mask_contains(int(ocean.spray_planes[i].z), event.position.xz)) {
            continue;
        }
        surface_index = int(i);
        break;
    }
    if (surface_index < 0) {
        return hidden_vertex();
    }

    let random = hash32(uint2(uint(event.kind.y + 0.5) + 17u, particle_index + 101u));
    let intensity = clamp(event.position.w, 0.0, 2.0);
    let normalized_intensity = clamp(intensity / 1.25, 0.0, 1.0);
    let age = splash.controls.x - event.motion.w;
    let entry_life = lerp(0.42, 1.05, random.y) * lerp(0.8, 1.15, normalized_intensity);
    let wake_life = lerp(0.2, 0.62, random.y) * lerp(0.8, 1.15, normalized_intensity);
    let life = select(is_wake, wake_life, entry_life);
    if (age < 0.0 || age > life || intensity < 0.015) {
        return hidden_vertex();
    }
    if (is_wake) {
        let wake_count = uint(round(lerp(4.0, 24.0, normalized_intensity)));
        if (particle_index >= wake_count) {
            return hidden_vertex();
        }
    } else if (is_jet) {
        let jet_count = uint(round(lerp(2.0, 6.0, normalized_intensity)));
        if (particle_index - 24u >= jet_count) {
            return hidden_vertex();
        }
    } else {
        let droplet_count = uint(round(lerp(4.0, 24.0, normalized_intensity)));
        if (particle_index >= droplet_count) {
            return hidden_vertex();
        }
    }

    let angle = random.x * 6.28318530718;
    let random_dir = float2(cos(angle), sin(angle));
    var impact_dir = event.motion.xz;
    if (dot(impact_dir, impact_dir) > 1.0e-5) {
        impact_dir = normalize(impact_dir);
    } else {
        impact_dir = float2(0.0, 0.0);
    }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let root = event.position.xyz;
    var centre = root;
    var particle_scale = float3(4.0 + 7.0 * normalized_intensity);
    if (is_wake) {
        let direction = normalize(random_dir + impact_dir * 0.85);
        let drift = float3(direction.x, 0.0, direction.y)
            * (16.0 + 58.0 * normalized_intensity);
        let launch = float3(drift.x, 24.0 + 82.0 * normalized_intensity, drift.z);
        centre += float3(direction.x * (2.0 + 5.0 * normalized_intensity), 1.5,
            direction.y * (2.0 + 5.0 * normalized_intensity))
            + launch * age - float3(0.0, 80.0 * age * age, 0.0);
        particle_scale = float3(2.5 + 3.5 * normalized_intensity,
            3.0 + 5.0 * normalized_intensity, 2.5 + 3.5 * normalized_intensity);
    } else if (is_jet) {
        let jet_random = random_dir * (5.0 + 12.0 * normalized_intensity);
        let launch = float3(jet_random.x, 115.0 + 235.0 * normalized_intensity, jet_random.y);
        centre += float3(jet_random.x * 0.15, 2.0, jet_random.y * 0.15)
            + launch * age - float3(0.0, 80.0 * age * age, 0.0);
        particle_scale = float3(3.5 + 4.0 * normalized_intensity,
            10.0 + 30.0 * normalized_intensity, 3.5 + 4.0 * normalized_intensity);
    } else {
        let direction = normalize(random_dir + impact_dir * 0.65);
        let ring = sqrt(random.z) * (3.0 + 8.0 * normalized_intensity);
        let launch = float3(direction.x * (30.0 + 105.0 * normalized_intensity),
            45.0 + 145.0 * normalized_intensity + random.y * 45.0,
            direction.y * (30.0 + 105.0 * normalized_intensity));
        centre += float3(direction.x * ring, 2.0, direction.y * ring)
            + launch * age - float3(0.0, 80.0 * age * age, 0.0);
    }

    let billboard = spray_billboard_vertex(centre, particle_scale, vertex_index);
    var wp_out: VertexOut = (VertexOut)0;
    wp_out.clip_position = billboard.clip_position;
    wp_out.uv = billboard.uv;
    wp_out.dissolve_factor = random.x;
    wp_out.alpha_fade = 1.0 - clamp(age / life, 0.0, 1.0);
    wp_out.distance_m = distance(centre.xz, camera.camera_pos_time.xz) / units_per_meter;
    wp_out.active_flag = 1.0;
    wp_out.effect_alpha = 2.5 + 2.0 * normalized_intensity;
    return wp_out;
}

bool ocean_mask_contains(int slot, float2 p) {
    if (slot < 0 || slot >= 8) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    if (count == 0u) {
        return true;
    }
    let bounds = ocean.mask_bounds[slot];
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        return false;
    }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let first = uint(range.x);
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        let tolerance = 0.75;
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}

[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VertexID, uint instance_index : SV_InstanceID) {
    let surface_count = min(uint(ocean.spray_info.x + 0.5), 8u);
    let total_particles = max(uint(ocean.spray_info.y + 0.5), 1u);
    if (surface_count == 0u) {
        return hidden_vertex();
    }
    if (instance_index >= 32768u) {
        return splash_vertex(vertex_index, instance_index - 32768u);
    }
    if (ocean.surface.z < 0.5 || instance_index >= total_particles) { return hidden_vertex(); }

    let surface_index = instance_index % surface_count;
    let particle_index = instance_index / surface_count;
    let per_surface = (total_particles + surface_count - 1u) / surface_count;
    let grid_width = max(uint(ceil(sqrt(float(per_surface)))), 2u);

    
    
    let grid = float2(float(particle_index / grid_width), float(particle_index % grid_width));
    let denom = max(float(grid_width - 1u), 1.0);
    let coords_m = (grid / denom - float2(0.5)) * 150.0;
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let start_xz = camera.camera_pos_time.xz + coords_m * units_per_meter;

    let bounds = ocean.spray_bounds[surface_index];
    if (start_xz.x < bounds.x || start_xz.y < bounds.y || start_xz.x > bounds.z || start_xz.y > bounds.w) {
        return hidden_vertex();
    }

    let promoted = ocean.authored_plane.w > 0.5;
    let activity = select(promoted, ocean.spray_planes[surface_index].y, 1.0);
    let foam_gain = select(promoted, ocean.spray_planes[surface_index].w, 1.0);
    if (promoted && !ocean_mask_contains(int(ocean.spray_planes[surface_index].z), start_xz)) {
        return hidden_vertex();
    }
    let time = max(camera.camera_pos_time.w, 0.0);
    let lifetime = max(ocean.spray_info.z, 0.001);
    let lifetime_randomness = clamp(ocean.spray_info.w, 0.0, 1.0);
    
    
    
    
    let emitter_lifetime = 6.0;
    let cycle = uint(floor(time / emitter_lifetime));
    let cycle_time = time - float(cycle) * emitter_lifetime;
    let base_rand = hash32(uint2(instance_index, cycle + 1u));
    let particle_lifetime = lifetime * (1.0 - lifetime_randomness * base_rand.y);
    let start_time = base_rand.z * max(emitter_lifetime - particle_lifetime, 0.0);
    if (cycle_time < start_time || cycle_time > start_time + particle_lifetime) {
        return hidden_vertex();
    }
    let local_time = cycle_time - start_time;
    let t = clamp(local_time / max(particle_lifetime, 0.001), 0.0, 1.0);

    let start_m = start_xz / units_per_meter;
    var gradient = float3(0.0);
    for (var i = 0u; i < 3u; i += 1u) {
        let wp_sample_value = wp_sample_level(ocean_normal, ocean_sampler, start_m * float2(1.0,-1.0) * ocean.map_scales[i].xy, int(i), 0.0);
        gradient += float3(wp_sample_value.x * ocean.map_scales[i].w,
            wp_sample_value.y * ocean.map_scales[i].w, wp_sample_value.w * activity * foam_gain);
    }
    let phase = dot(start_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    gradient = float3(gradient.xy + ocean.swell.xy * ocean.swell.w * ocean.swell.z * cos(phase), gradient.z);
    let water_normal = normalize(float3(-gradient.x, 1.0, -gradient.y));
    let foam = gradient.z;
    
    let normal_factor = lerp(0.25, 1.0, min((water_normal.y - 0.92) / (0.99 - 0.92), 1.0));
    let foam_factor = lerp(0.25, 1.0, min((foam - 0.9) / (1.0 - 0.9), 1.0));
    if (normal_factor < 0.0 || normal_factor > 1.0 || foam <= 0.9) {
        return hidden_vertex();
    }
    let wind_strength = clamp(length(ocean.wind_motion.xy) / 20.0, 0.0, 2.0);
    let scale_factor = normal_factor * foam_factor * ocean.wind_motion.z * (0.15 + wind_strength) * activity;

    var displacement_m = float3(0.0);
    for (var i = 0u; i < 3u; i += 1u) {
        let scales = ocean.map_scales[i].xyz;
        displacement_m += wp_sample_level(ocean_displacement, ocean_sampler, start_m * float2(1.0,-1.0) * scales.xy, int(i), 0.0).xyz * float3(1.0,1.0,-1.0) * scales.z;
    }
    displacement_m *= float3(ocean.swell_motion.z, 1.0, ocean.swell_motion.z);
    var crest_scale = 1.0;
    if (ocean.swell.w > 0.0 && ocean.map_scales[0].z > 0.0) {
        let crest_tag = wp_load(ocean_displacement, int2(0), 0, 0).w;
        if (crest_tag < 0.0) { crest_scale = -crest_tag; }
    }
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += float3(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    displacement_m += float3(ocean.wind_motion.x,0.0,ocean.wind_motion.y) * t * 0.15;
    displacement_m += float3(0.0, (-5.0 * pow(2.5 * t - 0.45, 2.0) * scale_factor + 0.5) * activity, 0.0);

    let centre = float3(start_xz.x, ocean.spray_planes[surface_index].x, start_xz.y)
        + displacement_m * units_per_meter;

    
    
    let life_size = particle_lifetime / lifetime;
    var scale_modifier = float3(life_size * life_size);
    scale_modifier.y *= exp_impulse(t, 3.0);
    scale_modifier.x *= log(1.0 + t);
    scale_modifier.z *= log(1.0 + t);
    let particle_scale_m = float3(20.0, 8.5, 20.0)
        * float3(foam_factor, foam_factor * normal_factor, foam_factor)
        * scale_modifier;
    let particle_scale = particle_scale_m * units_per_meter * ocean.wind_motion.z * (0.15 + wind_strength) * activity;

    let billboard = spray_billboard_vertex(centre, particle_scale, vertex_index);
    var wp_out: VertexOut = (VertexOut)0;
    wp_out.clip_position = billboard.clip_position;
    wp_out.uv = billboard.uv;
    wp_out.dissolve_factor = base_rand.x;
    wp_out.alpha_fade = exp_impulse(t, 10.0);
    wp_out.distance_m = distance(centre.xz, camera.camera_pos_time.xz) / units_per_meter;
    wp_out.active_flag = 1.0;
    wp_out.effect_alpha = 1.0;
    return wp_out;
}

float noise12(float2 p) {
    return frac(sin(dot(p, float2(12.9898, 78.233))) * 43758.5453);
}

float smooth_noise(float2 p) {
    let i = floor(p);
    let f = frac(p);
    let u = f * f * (float2(3.0) - 2.0 * f);
    return lerp(lerp(noise12(i), noise12(i + float2(1.0, 0.0)), u.x), lerp(noise12(i + float2(0.0, 1.0)), noise12(i + float2(1.0, 1.0)), u.x), u.y);
}

[shader("fragment")]
[[vk::location(0)]] float4 fs_main(VertexOut wp_input) : SV_Target0 {
    if (wp_input.active_flag < 0.5) {
        discard;
    }
    
    
    
    let albedo_tex = wp_sample(ocean_spray_albedo, ocean_sampler, wp_input.uv);

    
    
    
    let distance_fade = 1.0 - exp(-wp_input.distance_m * 0.04);
    let dissolve_noise = smooth_noise(wp_input.uv * 7.0 + float2(camera.camera_pos_time.w * 0.35));
    let dissolve = max((wp_input.alpha_fade + wp_input.dissolve_factor) * 0.5 - dissolve_noise, 0.0);
    let alpha = clamp(albedo_tex.a * 0.666 * distance_fade * dissolve * wp_input.effect_alpha, 0.0, 1.0);
    if (alpha < 0.002) {
        discard;
    }
    
    let color = albedo_tex.rgb * ocean.foam_color.rgb * float3(1.65, 1.75, 1.65);
    return float4(color, alpha);
}

func wp_array_0b58d1317d(a0: float2, a1: float2, a2: float2, a3: float2, a4: float2, a5: float2) -> float2[6] { var a: float2[6] = {a0, a1, a2, a3, a4, a5}; return a; }
