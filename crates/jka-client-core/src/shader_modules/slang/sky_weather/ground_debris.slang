// Draws ground_debris_sim.slang: the snow flake's tumbling card (snow.slang) with a plain
// speck on it, in the color of the ground it left and the light where it is now.
#include "djk_shared/ground_debris.slang"

struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

struct GroundDebrisDraw {
    float4 open_light; // light where the grid has none; w viewport height
    float4 grid;       // grid present (2: relit whole), encoded light values, far fade start, far fade end
    float4 sky[8];     // the relit sky as models take it (lighting/model_sky_light.slang); [6].w 0 = not relit
};

// The map's light grid, as in rain.slang.
struct LightVolume {
    float4 from_world[4]; // columns
    float4 falloff_intensity;
    float4 enabled;
};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] StructuredBuffer<GroundDebrisParticle> particles;
[[vk::binding(1, 1)]] ConstantBuffer<GroundDebrisDraw> draw;
[[vk::binding(2, 1)]] Texture3D<float4> light_volume;
[[vk::binding(3, 1)]] Texture3D<float4> light_cells;
[[vk::binding(4, 1)]] SamplerState light_sampler;
[[vk::binding(5, 1)]] ConstantBuffer<LightVolume> light_volume_info;

#include "djk_shared/helpers__hash_u32_0124b01ad4ef.slang"

#define RELIT_SKY draw.sky
#include "djk_shared/relit_light_volume.slang"

float3 relit(float3 light, float3 to_camera, float share) {
    // A tumbling speck faces the sun by half over a turn.
    let facing = 0.5;
    let side = relit_side(float3(0.0, 1.0, 0.0)) * 0.6 + relit_side(to_camera) * 0.4;
    return light * relit_gain(side, facing, share) + relit_sun(facing, share);
}

float3 light_at(float3 world, float3 to_camera) {
    // Without a probe: open ground, whose light is mostly sky once the sun is taken out of it.
    let open = !relit_sky_on() ? draw.open_light.rgb
        : relit(draw.grid.x > 1.5 ? draw.open_light.rgb : float3(0.35), to_camera, 1.0);
    if (draw.grid.x < 0.5) { return open; }
    let p = world.x * light_volume_info.from_world[0].xyz + world.y * light_volume_info.from_world[1].xyz
        + world.z * light_volume_info.from_world[2].xyz + light_volume_info.from_world[3].xyz;
    if (any(abs(p) > 0.5)) { return open; }
    uint width, height, depth;
    light_cells.GetDimensions(width, height, depth);
    let cells = float3(width, height, depth);
    let uvw = clamp((p + 0.5) * cells, 0.5, cells - 0.5) / cells;
    // Probes in a wall hold their neighbours' light; far inside one there is none.
    let lit = light_cells.SampleLevel(light_sampler, uvw, 0.0).a;
    let atlas = uvw / float3(1.0, 2.0, 3.0);
    var map_sun = 0.0;
    var light = (grid_faces(atlas, float3(0.0, 1.0, 0.0), map_sun) * 0.6 + grid_faces(atlas, to_camera, map_sun) * 0.4)
        * light_volume_info.falloff_intensity.w;
    if (draw.grid.y > 0.5) { light *= light; }
    if (relit_sky_on()) { light = relit(light, to_camera, relit_share(atlas, map_sun)); }
    return lerp(open, light, smoothstep(0.02, 0.2, lit));
}

float3 ground_color(uint look) {
    let srgb = float3(look & 255u, (look >> 8u) & 255u, (look >> 16u) & 255u) / 255.0;
    return pow(srgb, float3(2.2));
}

struct DebrisOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
};

DebrisOut hidden() {
    DebrisOut o;
    o.position = float4(2.5, 2.5, 0.0, 1.0);
    o.local = float2(0.0);
    o.color = float4(0.0);
    return o;
}

[shader("vertex")]
DebrisOut vs_main(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    let particle = particles[instance_index];
    let age = particle.position_age.w;
    let life = particle.velocity_life.w;
    if (age >= life) { return hidden(); }
    let kind = particle.look.x >> 24u;
    let seed = particle.look.y;
    let own = hash01(seed ^ 0x63d83595u);

    float2 size_range = float2(0.45, 0.95);
    var opacity = 0.8;
    var shape = float2(1.0, 1.0);
    if (kind == DEBRIS_DIRT) { size_range = float2(0.5, 1.25); }
    if (kind == DEBRIS_GRAVEL) { size_range = float2(0.6, 1.5); opacity = 1.0; }
    let angle = hash01(seed ^ 0x85ebca6bu) * 6.2831853 + age * lerp(-5.0, 5.0, own);
    if (kind == DEBRIS_LEAF) {
        size_range = float2(1.5, 3.2);
        opacity = 1.0;
        shape = float2(1.0, 0.55 * max(abs(cos(angle * 1.7)), 0.2)); // turns over as it flies
    }

    float2 corners[4] = {
        float2(-1.0, -1.0), float2(-1.0, 1.0), float2(1.0, -1.0), float2(1.0, 1.0)};
    let local = corners[vertex_index];
    let position = particle.position_age.xyz;
    let to_camera_raw = camera.camera_pos_time.xyz - position;
    let distance = max(length(to_camera_raw), 0.001);
    let to_camera = to_camera_raw / distance;
    var right = cross(float3(0.0, 1.0, 0.0), to_camera);
    if (dot(right, right) < 1.0e-6) { right = float3(1.0, 0.0, 0.0); } else { right = normalize(right); }
    let up = normalize(cross(to_camera, right));
    let s = sin(angle);
    let c = cos(angle);
    let card = local * shape;
    let rotated = float2(card.x * c - card.y * s, card.x * s + card.y * c);

    // At least about a pixel wide; the opacity makes up for what that adds.
    let focal = max(camera.view_proj[1][1], 0.1);
    let pixel_world = 2.0 * distance / (focal * max(draw.open_light.w, 1.0));
    let authored_size = lerp(size_range.x, size_range.y, own * own);
    let size = min(max(authored_size, pixel_world * 0.9), authored_size * 2.5);

    DebrisOut o;
    o.position = mul(camera.view_proj, float4(position + (right * rotated.x + up * rotated.y) * size, 1.0));
    o.local = local;
    let fade = smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(life * 0.7, life, age))
        * smoothstep(14.0, 44.0, distance) * (1.0 - smoothstep(draw.grid.z, draw.grid.w, distance));
    let coverage = clamp(authored_size / size, 0.3, 1.0);
    let shade = lerp(0.75, 1.2, hash01(seed ^ 0x1b873593u));
    o.color = float4(ground_color(particle.look.x) * shade * light_at(position, to_camera), opacity * fade * coverage);
    return o;
}

[shader("fragment")]
float4 fs_main(DebrisOut input) : SV_Target0 {
    let radius = length(input.local);
    let alpha = input.color.a * (1.0 - smoothstep(0.55, 1.0, radius));
    if (alpha < 0.004) { discard; }
    return float4(input.color.rgb, alpha);
}
