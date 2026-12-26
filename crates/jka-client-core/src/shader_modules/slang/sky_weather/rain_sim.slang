// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: crates/jka-client-core/src/rain_sim.wgsl
struct RainParticle {
    float4 position_state; // xyz world position, w: 0 uninitialized, 1 falling, 2 splash
    float4 velocity_age;   // xyz velocity while falling, then impact normal; w: splash age seconds
    float4 misc;           // x: respawn generation, y: basin score, z: flat-area score of the impact surface

};

struct RainSimUniform {
    float4 camera_dt;      // camera xyz, dt seconds
    float4 spawn;          // horizontal radius, below camera, above camera, base fall speed
    float4 wind_time;      // instantaneous weather wind X/Z JKA/s, absolute time, splash duration
    float4 weather;        // base weather wind X/Z JKA/s, horizontal camera delta X/Z
    float4 collision_uv;   // min render X/Z, inverse map width/depth
    float4 contact_grid;  // local water and inline model grid: origin XZ, step, side
    float4 impact;        // Lake ripple lifetime, visible splash toggle
    uint4 counts;         // active particles, heightfield width/height, splash subset
    float4 water_info;     // x: water volume count, y: use water field, z: fast bounds, w: squared splash cutoff
    float4 water_min[32]; // water volume minimum corners (render space)
    float4 water_max[32]; // water volume maximum corners; y is the surface

};

[[vk::binding(0, 0)]] RWStructuredBuffer<RainParticle> particles;
[[vk::binding(1, 0)]] ConstantBuffer<RainSimUniform> sim;
[[vk::binding(2, 0)]] Texture2D<float4> collision_height;
[[vk::binding(3, 0)]] Texture2D<float4> wind_noise;
[[vk::binding(4, 0)]] SamplerState wind_noise_sampler;

// Real outlines of the promoted water surfaces (OceanMasks). A water volume's
// box is only the bounding rectangle of its water, so a ring around a dry
// island must not catch rain over the hollow. `water_min[i].w` is the volume's
// slot + 1, 0 meaning "the whole box is water".
struct WaterMasks {
    float4 ranges[32];      // first triangle, triangle count
    float4 bounds[32];      // min xz, max xz for tile lookup
    uint4 tiles[32];       // 2-bit 8x8 exact accelerator
    float4 triangles[1024];  // per triangle: a.xy b.xy / c.xy

};
[[vk::binding(5, 0)]] ConstantBuffer<WaterMasks> water_masks;
[[vk::binding(6, 0)]] Texture2D<float4> water_height_field;
[[vk::binding(7, 0)]] Texture2D<float4> rain_contacts;

float4 local_contact(float2 xz) {
    let none = float4(-1.0e20, 0.0, 1.0, 0.0);
    if (sim.contact_grid.w <= 0.0) return none;
    let p = (xz - sim.contact_grid.xy) / sim.contact_grid.z;
    if (any(p < 0.0) || any(p >= sim.contact_grid.w)) return none;
    var hit = rain_contacts.Load(int3(int2(p), 0));
    if (hit.x < -1.0e19) return none;
    let offset = (frac(p) - 0.5) * sim.contact_grid.z;
    hit.x -= dot(hit.yw, offset) / max(abs(hit.z), 0.001);
    return hit;
}

// One broad GodotGrass wind sample is shared by an entire 128-drop workgroup.
// This deliberately keeps rain wind low-frequency and extremely cheap instead
// of doing one or more noise-texture reads per particle.
groupshared float2 shared_wind_velocity;

static const float TAU = 6.28318530717958647692;
static const float GOLDEN_ANGLE = 2.39996322972865332;
static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;
static const uint RAIN_GROUP_SIZE = 128u;
static const float RAIN_WEATHER_WIND_INHERITANCE = 1.00;
// Radius exponent for the spawn disc. 1.0 is uniform per unit ground area, which
// leaves almost nothing near the camera (volume grows with r^3); 1.25 gives about
// 2.4x average density at the centre falling to 0.83x at the rim.
static const float RAIN_RADIAL_BIAS = 1.25;
#include "djk_shared/helpers__hash_u32_0124b01ad4ef.slang"


uint rain_group_count() {
    return max((sim.counts.x + RAIN_GROUP_SIZE - 1u) / RAIN_GROUP_SIZE, 1u);
}

// Each 128-drop workgroup owns one cell of an equal-area polar partition of the
// camera-local rain disc, so the whole disc is covered at an exactly uniform
// density and a workgroup's single wind sample still describes a small patch.
//
// (The previous layout took the cell centre radius from frac(g * phi^-1) and its
// angle from g * GOLDEN_ANGLE. Since GOLDEN_ANGLE / TAU = 1 - phi^-1, angle was a
// function of radius: every centre sat on ONE spiral arm, leaving ~70% of the
// disc without rain, with the empty part fixed in world axes and dragged along
// with the camera.)
//
// Ring k holds cells first(k) .. first(k+1)-1 with first(k) = round(G * k^2 / M^2),
// so ring areas are proportional to their cell counts and every cell has the
// area pi R^2 / G. M = floor(sqrt(G / pi)) keeps cells roughly square.
struct RainCell {
    float2 area;  // inner/outer radius^2 as a fraction of the disc, equal-area space
    float2 angle; // start/end angle, radians

};

uint rain_ring_count(uint groups) {
    return max(uint(sqrt(float(groups) / 3.14159265)), 1u);
}

uint rain_ring_first_cell(uint ring, uint groups, uint rings) {
    return (2u * groups * ring * ring + rings * rings) / (2u * rings * rings);
}

RainCell rain_cell(uint group_index) {
    let groups = rain_group_count();
    let rings = rain_ring_count(groups);
    let cell_index = min(group_index, groups - 1u);

    var ring = 0u;
    var first = 0u;
    var next = rain_ring_first_cell(1u, groups, rings);
    for (var i = 1u; i < rings; i = i + 1u) {
        if (cell_index < next) {
            break;
        }
        ring = i;
        first = next;
        next = rain_ring_first_cell(i + 1u, groups, rings);
    }

    let ring_cells = float(max(next - first, 1u));
    let sector = float(cell_index - first);
    // Rotate each ring so the sector seams of neighbouring rings do not line up.
    let ring_offset = float(ring) * GOLDEN_ANGLE;
    RainCell cell;
    cell.area = float2(float(first), float(next)) / float(groups);
    cell.angle = ring_offset + TAU * float2(sector, sector + 1.0) / ring_cells;
    return cell;
}

// World XZ of a point in the cell; u.x picks the radius, u.y the angle (both 0..1).
// Uniform in area, then pulled toward the camera by RAIN_RADIAL_BIAS.
float2 rain_cell_point(RainCell cell, float2 u) {
    let angle = lerp(cell.angle.x, cell.angle.y, u.y);
    let radius = pow(sqrt(lerp(cell.area.x, cell.area.y, u.x)), RAIN_RADIAL_BIAS) * sim.spawn.x;
    return sim.camera_dt.xz + float2(cos(angle), sin(angle)) * radius;
}

float2 rain_group_center(uint group_index) {
    return rain_cell_point(rain_cell(group_index), float2(0.5));
}

float2 weather_wind_offset_jka(float time) {
    return sim.weather.xy * time;
}


float2 godot_grass_wind(float2 world_xz) {
    // Shared Weather wind is the prevailing atmospheric flow. The GodotGrass
    // field adds broad local variance and follows the stable base transport path;
    // instantaneous gust/veer still drive the mean rain slant through wind_time.xy.
    let weather_wind_jka = sim.wind_time.xy;
    let weather_speed_jka = length(weather_wind_jka);
    let prevailing_dir = weather_wind_jka / max(weather_speed_jka, 0.0001);
    let root_m = world_xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(sim.wind_time.z) * JKA_TO_GODOT_METERS;

    let direction_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root.yx * 0.005, 0.0).x;
    let strength_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.025, 0.0).x;
    let direction_offset = (direction_noise * 2.0 - 1.0) * (TAU / 12.0);
    let offset_sin = sin(direction_offset);
    let offset_cos = cos(direction_offset);
    let local_dir = float2(
        prevailing_dir.x * offset_cos - prevailing_dir.y * offset_sin,
        prevailing_dir.x * offset_sin + prevailing_dir.y * offset_cos
    );
    var strength = lerp(0.25, 1.0, strength_noise);
    strength = strength * strength;

    // Shared Weather wind supplies the mean slant. Perlin only adds broad +/-30 degrees
    // direction variance and a subtle gust-strength variation around that mean.
    let inherited_speed = weather_speed_jka * RAIN_WEATHER_WIND_INHERITANCE;
    let lateral_speed = inherited_speed * lerp(0.75, 1.25, strength);
    return local_dir * lateral_speed;
}

RainParticle respawn(uint index, float generation, float2 wind_velocity) {
    let initial_spawn = generation < 0.5;
    let gen = uint(max(generation, 0.0)) + 1u;
    let seed = hash_u32((index + 1u) ^ (gen * 0x9e3779b9u));

    // Particles are spatially grouped by compute workgroup: each group spawns
    // inside its own cell of the equal-area partition, so the single shared wind
    // sample corresponds to a real patch of rain and the groups tile the disc.
    let spawn_xz = rain_cell_point(
        rain_cell(index / RAIN_GROUP_SIZE),
        float2(hash01(seed ^ 0xb7e15162u), hash01(seed ^ 0x243f6a88u))
    );

    let height_jitter = hash01(seed ^ 0x3c6ef372u);
    let speed_jitter = lerp(0.82, 1.18, hash01(seed ^ 0xa4093822u));
    let spawn_y = select(initial_spawn, sim.camera_dt.y + lerp(-sim.spawn.y, sim.spawn.z, height_jitter), sim.camera_dt.y + sim.spawn.z * lerp(0.50, 1.0, height_jitter));

    RainParticle particle;
    particle.position_state = float4(spawn_xz.x, spawn_y, spawn_xz.y, 1.0);
    particle.velocity_age = float4(
        wind_velocity.x,
        -sim.spawn.w * speed_jitter,
        wind_velocity.y,
        0.0
    );
    particle.misc = float4(float(gen), 0.0, 0.0, 0.0);
    return particle;
}

// The weather field texel under a position: x rain-blocking height, y top surface
// height, z flat-area score, w basin score. x is -1e20 where nothing is mapped.
#include "djk_shared/weather_column.slang"
float4 collision_field(float3 position, out float scale) {
    scale = 1.0;
    let width = sim.counts.y;
    let height = sim.counts.z;
    let unmapped = float4(-1.0e20, -1.0e20, 0.0, 0.0);
    if (width == 0u || height == 0u) {
        return unmapped;
    }

    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return unmapped;
    }

    let pixel_u = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    let t = collision_height.Load(int3(int2(pixel_u), 0));
    let column = weather_column(collision_height, t, uv * float2(width, height), width);
    scale = column.y;
    return float4(column.x, t.y, weather_scores(t));
}

// Fit the contact plane once at impact. Use one-sided slopes at roof edges
// rather than fitting a plane through a wall and the ground below it.
float impact_slope(float3 center, float3 offset, float scale) {
    float left_scale, right_scale;
    let left = collision_field(center - offset, left_scale).x;
    let right = collision_field(center + offset, right_scale).x;
    let span = length(offset);
    let a = (center.y - left) / span;
    let b = (right - center.y) / span;
    let use_a = left_scale == scale && abs(a) <= 4.0;
    let use_b = right_scale == scale && abs(b) <= 4.0;
    if (use_a && use_b) {
        if (abs(a - b) < 0.35) return (a + b) * 0.5;
        return abs(a) < abs(b) ? a : b;
    }
    return use_a ? a : (use_b ? b : 0.0);
}

float3 impact_normal(inout float3 hit, float scale) {
    let step_xz = scale / (float2(sim.counts.yz) * sim.collision_uv.zw);
    let local = (hit.xz - sim.collision_uv.xy) / step_xz;
    let delta = (frac(local) - 0.5) * step_xz;
    let center = hit - float3(delta.x, 0.0, delta.y);
    let sx = impact_slope(center, float3(step_xz.x, 0.0, 0.0), scale);
    let sz = impact_slope(center, float3(0.0, 0.0, step_xz.y), scale);
    hit.y += dot(delta, float2(sx, sz));
    return normalize(float3(-sx, 1.0, -sz));
}

// Whether the xz point lies on the slot's outline; same test and 0.75 unit
// growth as ocean_mask_contains in bsp.wgsl. Slots below zero are unmasked.
bool water_mask_contains(int slot, float2 p) {
    if (slot < 0 || slot >= 32) {
        return true;
    }
    let range = water_masks.ranges[slot];
    let triangle_count = uint(range.y);
    if (triangle_count == 0u) {
        return true;
    }
    let bounds = water_masks.bounds[slot];
    if (any(p < bounds.xy) || any(p > bounds.zw)) {
        return false;
    }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (water_masks.tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let first = uint(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < triangle_count; i = i + 1u) {
        let t0 = water_masks.triangles[(first + i) * 2u];
        let t1 = water_masks.triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;
        let lo = min(a, min(b, c)) - float2(tolerance);
        let hi = max(a, max(b, c)) + float2(tolerance);
        if (any(p < lo) || any(p > hi)) {
            continue;
        }
        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}

// O(1) A/B path. The field stores [bottom_y, top_y, 0, 0] in the same XZ
// grid as collision_height. It is rebuilt on the CPU only when promoted water
// changes, never per frame.
float water_surface_from_field(float3 position) {
    let width = sim.counts.y;
    let height = sim.counts.z;
    if (width == 0u || height == 0u) {
        return -1.0e20;
    }
    let uv = (position.xz - sim.collision_uv.xy) * sim.collision_uv.zw;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return -1.0e20;
    }
    let pixel_u = min(
        uint2(uv * float2(float(width), float(height))),
        uint2(width - 1u, height - 1u)
    );
    let water = water_height_field.Load(int3(int2(int(pixel_u.x), int(pixel_u.y)), 0));
    if (water.y > -1.0e19 && position.y >= water.x && position.y <= water.y) {
        return water.y;
    }
    return -1.0e20;
}

// Legacy A path: top of the water volume this position is inside, or -1e20.
float water_surface_containing(float3 position) {
    let count = min(uint(sim.water_info.x), 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let lo = sim.water_min[i].xyz;
        let hi = sim.water_max[i].xyz;
        if (position.x >= lo.x && position.x <= hi.x
            && position.z >= lo.z && position.z <= hi.z
            && position.y >= lo.y && position.y <= hi.y
            && water_mask_contains(int(round(sim.water_min[i].w)) - 1, position.xz)) {
            return hi.y;
        }
    }
    return -1.0e20;
}

[shader("compute")]
[numthreads(128, 1, 1)]
void cs_main(uint3 global_id : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 workgroup_id : SV_GroupID) {
    // Exactly two source-noise reads per 128-drop workgroup, regardless of rain
    // intensity. Every invocation must reach the barrier, including tail lanes.
    if (local_index == 0u) {
        shared_wind_velocity = godot_grass_wind(rain_group_center(workgroup_id.x));
    }
    GroupMemoryBarrierWithGroupSync();

    let index = global_id.x;
    if (index >= sim.counts.x) {
        return;
    }

    var particle = particles[index];
    let carry_with_camera = particle.position_state.w >= 0.5 && particle.position_state.w < 1.5;
    if (particle.position_state.w < 0.5) {
        // Seed the initial frame throughout the whole camera-local volume so
        // rain reaches full density immediately instead of filling from the top.
        particle = respawn(index, particle.misc.x, shared_wind_velocity);
    }

    let dt = clamp(sim.camera_dt.w, 0.0, 0.05);
    if (particle.position_state.w < 1.5) {
        // Hybrid local/world simulation: the falling field follows ordinary
        // camera translation so walking cannot outrun the camera-centred emitter,
        // but splash particles stay attached to the world surface they hit.
        // Newly seeded particles already use the current camera centre.
        if (carry_with_camera) {
            particle.position_state.x += sim.weather.z;
            particle.position_state.z += sim.weather.w;
        }
        // Existing drops ease toward the broad workgroup wind, so gust changes
        // travel smoothly instead of snapping only when a particle respawns.
        let wind_follow = clamp(dt * 2.5, 0.0, 0.125);
        particle.velocity_age.x = lerp(particle.velocity_age.x, shared_wind_velocity.x, wind_follow);
        particle.velocity_age.z = lerp(particle.velocity_age.z, shared_wind_velocity.y, wind_follow);

        let old_y = particle.position_state.y;
        let delta = particle.velocity_age.xyz * dt;
        particle.position_state.x += delta.x;
        particle.position_state.y += delta.y;
        particle.position_state.z += delta.z;

        let relative = particle.position_state.xyz - sim.camera_dt.xyz;
        var horizontal_outside = false;
        if (sim.water_info.z > 0.5) {
            horizontal_outside = dot(relative.xz, relative.xz) > sim.spawn.x * sim.spawn.x;
        } else {
            horizontal_outside = length(relative.xz) > sim.spawn.x;
        }
        let outside = horizontal_outside
            || relative.y < -max(sim.spawn.y, sqrt(sim.water_info.w))
            || relative.y > sim.spawn.z * 1.35;
        if (outside) {
            particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
            return;
        }

        // Choose the highest receiver before resolving a crossing. A single
        // simulation step can pass a patch, a water volume and the shore below.
        float cell_scale;
        let field = collision_field(particle.position_state.xyz, cell_scale);
        let water_top = sim.water_info.y > 0.5
            ? water_surface_from_field(particle.position_state.xyz)
            : water_surface_containing(particle.position_state.xyz);
        let in_range = dot(relative.xz, relative.xz) < sim.water_info.w;
        var contact = float4(-1.0e20, 0.0, 1.0, 0.0);
        if (in_range) contact = local_contact(particle.position_state.xz);
        let surface_y = max(field.x, max(contact.x, water_top));
        let on_contact = contact.x == surface_y;
        let on_water = water_top == surface_y && !on_contact;
        let height_delta = surface_y - sim.camera_dt.y;
        let lake_hit = on_water || (on_contact && contact.z < 0.0);
        let can_splash = (sim.impact.y > 0.5 || (lake_hit && sim.impact.x > 0.0)) && index < sim.counts.w &&
            dot(relative.xz, relative.xz) + height_delta * height_delta < sim.water_info.w;
        if (on_water && old_y <= water_top) {
            particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
            return;
        }
        if (surface_y > -1.0e19) {
            // If the camera moves under a roof while a drop is already below
            // that roof, do not let the stale drop rain inside. Put it above
            // the top-down cover so ordinary camera depth keeps it invisible.
            if (old_y < surface_y - 2.0) {
                let parked = surface_y + max(sim.spawn.z * 0.20, 24.0);
                if (parked - sim.camera_dt.y > sim.spawn.z) {
                    // Cover far above the rain column: parking the drop there puts
                    // it result_out in the void, where it draws for one frame before the
                    // bounds test recycles it. Recycle it now instead.
                    particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
                    return;
                }
                particle.position_state.y = parked;
            } else if (particle.position_state.y <= surface_y + 2.0) {
                if (can_splash) {
                    // Only a representative subset needs visible splash state.
                    // The rest recycle immediately, keeping splash vertex cost
                    // small while impacts still read as dense in heavy rain.
                    var hit = particle.position_state.xyz;
                    hit.y = surface_y;
                    var normal = float3(0.0, 1.0, 0.0);
                    if (on_contact) normal = float3(contact.y, abs(contact.z), contact.w);
                    else if (!on_water) normal = impact_normal(hit, cell_scale);
                    // 0 static, 1 inline, 2 authored water, 3 promoted volume.
                    particle.misc.w = on_water ? 3.0 : (lake_hit ? 2.0 : (on_contact ? 1.0 : 0.0));
                    particle.position_state.xyz = hit;
                    particle.position_state.w = 2.0;
                    // Puddle scores only describe the surface the drop landed on
                    // when that surface is the rain-blocking top (not a roof brush
                    // over a lower floor).
                    let on_top_surface = !on_contact && !on_water && abs(field.y - field.x) < 8.0;
                    particle.misc.y = select(on_top_surface, field.w, 0.0);
                    particle.misc.z = select(on_top_surface, field.z, 0.0);
                    particle.velocity_age = float4(normal, 0.0);
                } else {
                    particle = respawn(index, particle.misc.x, shared_wind_velocity);
                }
            }
        }
    } else {
        // Do not leave suspended splashes when a platform moves away.
        if (particle.misc.w > 0.5 && particle.misc.w < 2.5) {
            let contact = local_contact(particle.position_state.xz);
            if ((contact.z < 0.0) != (particle.misc.w == 2.0) || abs(contact.x - particle.position_state.y) > 4.0) {
                particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
                return;
            }
            particle.position_state.y = contact.x;
            particle.velocity_age.xyz = float3(contact.y, abs(contact.z), contact.w);
        }
        particle.velocity_age.w += dt;
        let lifetime = particle.misc.w >= 2.0 ? max(sim.wind_time.w, sim.impact.x) : sim.wind_time.w;
        if (particle.velocity_age.w >= lifetime) {
            particles[index] = respawn(index, particle.misc.x, shared_wind_velocity);
            return;
        }
    }

    particles[index] = particle;
}
