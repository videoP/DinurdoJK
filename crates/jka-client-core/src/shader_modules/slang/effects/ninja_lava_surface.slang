// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/ninja_lava_relief.slang"
struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
};
struct LavaActivity {
    float4 centre_radius;
    float4 phase_strength;
};
struct LavaParams {
    float4 time_origin;
    float4 window;
    LavaActivity activity[8];
    float4 lod_times;
    float4 acid_color;
    float4 light_grid; // x: the map has a light grid, y: its values are encoded, z: r_lavaRedLight
    float4 open_light; // relit light where the grid has none
    float4 sky[8];     // the relit sky as models take it (lighting/model_sky_light.slang); [6].w 0 = not relit
};
struct LavaLightVolume {
    float4 from_world[4]; // columns
    float4 falloff_intensity;
    float4 enabled;
};
struct LavaVertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world_cm : TEXCOORD0;
    [[vk::location(1)]] float3 ambient : TEXCOORD1;
    [[vk::location(2)]] float3 directed : TEXCOORD2;
    [[vk::location(3)]] float3 light_dir : TEXCOORD3;
    [[vk::location(4)]] float2 slope : TEXCOORD4;
    [[vk::location(5)]] float2 flow_shift : TEXCOORD5;
    [[vk::location(6)]] float base_z : TEXCOORD6;
    [[vk::location(7)]] float3 tint : TEXCOORD7;
};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] ConstantBuffer<LavaParams> lava : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> lava_tile : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState lava_tile_sampler : register(s2, space1);
[[vk::binding(3, 1)]] Texture2D<float4> lava_flow : register(t3, space1);
[[vk::binding(4, 1)]] SamplerState lava_flow_sampler : register(s4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> lava_sim : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState lava_sim_sampler : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> lava_lod_medium : register(t7, space1);
[[vk::binding(8, 1)]] Texture2D<float4> lava_lod_far : register(t8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> lava_pool_flow : register(t9, space1);
[[vk::binding(10, 1)]] Texture3D<float4> light_volume : register(t10, space1);
[[vk::binding(11, 1)]] Texture3D<float4> light_cells : register(t11, space1);
[[vk::binding(12, 1)]] SamplerState light_sampler : register(s12, space1);
[[vk::binding(13, 1)]] ConstantBuffer<LavaLightVolume> light_volume_info : register(b13, space1);
// The renderer adds sky_weather/djk_shared/relit_light_volume.slang.
#define RELIT_SKY lava.sky
static const float LAVA_CM_PER_UNIT = 2.54;
static const float LAVA_PI = 3.14159265;
float3 lava_ue_cm(float3 render);
float2 lava_sim_uv(float2 world_xy_cm);
float3 lava_activity(float3 world);
float lava_hash(int2 c);
float lava_value_noise(float2 p);
float2 lava_activity_heat(float3 world, float crust);
float lava_displacement_density(float3 position, float2 xy, float time);
NinjaLavaSurface lava_shade_at(float3 world_cm, float2 flow_shift, float2 slope, bool front);
NinjaLavaSurface lava_shade(LavaVertexOut in, bool front);
float lava_d_ggx(float a2, float noh);
float lava_vis_smith_joint_approx(float a2, float nov, float nol);
float3 lava_f_schlick(float3 f0, float voh);
float3 lava_env_brdf_approx(float3 f0, float roughness, float nov);
float3 lava_lit(LavaVertexOut in, NinjaLavaSurface s);
NinjaLavaSurface acid_shade(LavaVertexOut in, bool front);
NinjaLavaSurface acid_shade_with_sim(float2 world_xy, float4 sim, float3 trail_n, float2 event_slope, float3 tint, float2 flow_velocity, bool front);
// On a relit map: the light at a point of the sheet from the light volume rain and ground debris read, in place of
// the map's own light in the vertices.
void lava_relight(float3 render, inout float3 ambient, inout float3 directed, inout float3 light_dir) {
    if (!relit_sky_on()) { return; }
    let up = float3(0.0, 1.0, 0.0);
    let facing = max(RELIT_SKY[7].y, 0.0);
    var light = lava.open_light.rgb * relit_gain(relit_side(up), facing, 1.0);
    var share = 1.0;
    if (lava.light_grid.x > 0.5) {
        // Above the sheet, as `lava_vertex_light` takes it.
        let at = render + up * 16.0;
        let p = at.x * light_volume_info.from_world[0].xyz + at.y * light_volume_info.from_world[1].xyz
            + at.z * light_volume_info.from_world[2].xyz + light_volume_info.from_world[3].xyz;
        if (all(abs(p) <= 0.5)) {
            uint width, height, depth;
            light_cells.GetDimensions(width, height, depth);
            let cells = float3(width, height, depth);
            let uvw = clamp((p + 0.5) * cells, 0.5, cells - 0.5) / cells;
            // Probes in a wall hold their neighbours' light; far inside one there is none.
            let lit = smoothstep(0.02, 0.2, light_cells.SampleLevel(light_sampler, uvw, 0.0).a);
            let atlas = uvw / float3(1.0, 2.0, 3.0);
            var map_sun = 0.0;
            var here = grid_faces(atlas, up, map_sun) * light_volume_info.falloff_intensity.w;
            if (lava.light_grid.y > 0.5) { here *= here; }
            let here_share = relit_share(atlas, map_sun);
            light = lerp(light, here * relit_gain(relit_side(up), facing, here_share), lit);
            share = lerp(1.0, here_share, lit);
        }
    }
    ambient = light;
    directed = RELIT_SKY[6].rgb * share;
    light_dir = float3(RELIT_SKY[7].x, -RELIT_SKY[7].z, RELIT_SKY[7].y);
}
// The demo's red point lights, (255, 47, 0) at places of their own 20 to 30 m wide. No map has them, so patches of
// that size over the lava take it.
static const float3 MELT_LIGHT = float3(1.0, 0.0284, 0.0) * 2.0;
float3 lava_melt_light(float2 world_xy_cm) {
    if (FLUID_ACID || lava.light_grid.z <= 0.0) { return float3(0.0); }
    let patches = smoothstep(0.25, 0.8, lava_value_noise(world_xy_cm / 1800.0));
    return MELT_LIGHT * (lava.light_grid.z * lerp(0.3, 1.0, patches));
}
// r_lavaMaterial 1: the demo's lava pools instead of its lava sea.
bool lava_pool_material() { return lava.time_origin.y > 0.5; }
NinjaLavaSurface lava_material(float4 sim, float3 sim_normal, NinjaLavaInputs i) {
    if (lava_pool_material()) {
        return ninja_lava_pool_surface_with_sim(lava_pool_flow, lava_flow_sampler, lava_tile, lava_tile_sampler, sim, sim_normal, i);
    }
    return ninja_lava_surface_with_sim(lava_flow, lava_flow_sampler, lava_tile, lava_tile_sampler, sim, sim_normal, i);
}
float lava_emissive_mult() {
    if (lava_pool_material()) { return NINJA_LAVA_POOL_EMISSIVE_MULT; }
    return NINJA_LAVA_EMISSIVE_MULT;
}
float3 lava_ue_cm(float3 render) {
return float3(render.x, -render.z, render.y) * LAVA_CM_PER_UNIT;
}
float2 lava_sim_uv(float2 world_xy_cm) {
return (world_xy_cm - lava.time_origin.zw) / lava.window.x + float2(0.5);
}
float3 lava_activity(float3 world) {
var result = float3(0.0);
    if ((lava.window.z == 0.0)) { return result; }
    for (var k = 0u; k < djk_select(4u, 8u, FLUID_ACID); k++) {
        let e = lava.activity[k];
        if ((e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 40.0)) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if ((q >= 1.0)) { continue; }
        let t = e.phase_strength.x;
        var amplitude = 0.0;
        if ((e.phase_strength.z > 0.5)) {
            amplitude = 42.0 * sin(3.14159265 * clamp(t, 0.0, 1.0));
        } else {
            
            let grow = smoothstep(0.0, 0.55, t);
            let collapse = 1.0 - smoothstep(0.55, 0.68, t);
            let settling = smoothstep(0.55, 0.68, t) * (1.0 - smoothstep(0.68, 1.0, t));
            amplitude = (55.0 * grow * collapse - 12.0 * settling) * e.phase_strength.w;
        }
        let falloff = 1.0 - q;
        if (FLUID_ACID) { amplitude *= djk_select(0.56, 0.32, e.phase_strength.z > 0.5); }
        let gradient = -4.0 * amplitude * falloff * d / (radius * radius);
        result += e.phase_strength.y * float3(amplitude * falloff * falloff, gradient);
        if (FLUID_ACID && e.phase_strength.z < 0.5 && t > 0.55) {
            
            let age = clamp((t - 0.55) / 0.45, 0.0, 1.0);
            let rr = sqrt(q);
            let u = (rr - lerp(0.23, 0.84, age)) / 0.16;
            let rim = max(1.0 - u*u, 0.0);
            let a = 8.0 * sin(3.14159265 * age) * e.phase_strength.w * falloff;
            let dhdr = -4.0 * a * rim * u / 0.16 - 2.0 * rr * 8.0 * sin(3.14159265 * age) * e.phase_strength.w * rim * rim;
            let grad = dhdr * d / max(rr * radius * radius, 1e-4);
            result += e.phase_strength.y * float3(a * rim * rim, grad);
        }
    }
    
    if ((abs(result.x) > 100.0)) {
        result = float3(clamp(result.x, -100.0, 100.0), 0.0, 0.0);
    }
    return result;
}
float lava_hash(int2 c) {
var h = (asuint(c.x) * 0x8da6b343u) ^ (asuint(c.y) * 0xd8163841u);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return float(h >> 8u) / 16777216.0;
}
float lava_value_noise(float2 p) {
let i = int2(floor(p));
    let f = frac(p);
    let u = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(lava_hash(i), lava_hash(i + int2(1, 0)), u.x),
        lerp(lava_hash(i + int2(0, 1)), lava_hash(i + int2(1, 1)), u.x), u.y);
}
float2 lava_activity_heat(float3 world, float crust) {
var heat = 0.0;
    var temperature = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let e = lava.activity[k];
        
        if ((e.phase_strength.y <= 0.0 || abs(world.z - e.centre_radius.z) > 200.0)) { continue; }
        let d = world.xy - e.centre_radius.xy;
        let radius = max(e.centre_radius.w, 1.0);
        let q = dot(d, d) / (radius * radius);
        if ((q >= 1.0)) { continue; }
        let t = e.phase_strength.x;
        var open = 0.0;
        var close = 0.0;
        var peak = 0.0;
        if ((e.phase_strength.z > 0.5)) {
            open = smoothstep(0.0, 0.4, t);
            close = smoothstep(0.45, 1.0, t);
            peak = 0.65;
        } else {
            open = smoothstep(0.3, 0.58, t);
            close = smoothstep(0.62, 1.0, t);
            peak = 0.9;
        }
        let seed = frac(e.centre_radius.xy * 0.0137) * 97.0;
        let noise = 0.62 * lava_value_noise(d / 38.0 + seed) + 0.38 * lava_value_noise(d / 13.0 + seed.yx * 1.7);
        let hot = (1.0 - sqrt(q)) * 0.75 + noise * 0.45 - crust * 0.35;
        
        let threshold = lerp(lerp(1.3, 0.05, open), 1.3, close);
        let cover = smoothstep(threshold, threshold + 0.12, hot);
        let local = e.phase_strength.y * peak * cover * (1.0 - 0.35 * close);
        if ((local > heat)) {
            heat = local;
            temperature = smoothstep(threshold, threshold + 0.45, hot);
        }
    }
    return float2(saturate(heat), temperature);
}
float lava_displacement_density(float3 position, float2 xy, float time) {
if ((lava.lod_times.x == 0.0)) {
        return textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    let d = distance(position, camera.camera_pos_time.xyz);
    if ((d <= 4096.0)) {
        return textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
    }
    if ((d >= 8704.0)) {
        return textureSampleLevel(lava_lod_far, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    }
    let medium = textureSampleLevel(lava_lod_medium, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.y), 0.0).b;
    if ((d < 4608.0)) {
        let live = textureSampleLevel(lava_tile, lava_tile_sampler, ninja_lava_tile1_uv(xy, time), 0.0).b;
        return lerp(live, medium, smoothstep(4096.0, 4608.0, d));
    }
    if ((d <= 8192.0)) { return medium; }
    let far = textureSampleLevel(lava_lod_far, lava_tile_sampler, ninja_lava_tile1_uv(xy, lava.lod_times.z), 0.0).b;
    return lerp(medium, far, smoothstep(8192.0, 8704.0, d));
}
// A point of the still sheet, displaced.
LavaVertexOut lava_place(float3 position, float3 normal, float3 ambient, float3 directed, float3 light_dir, float3 tint) {
let world_cm = lava_ue_cm(position);
    let normal_ws = normalize(float3(normal.x, -normal.z, normal.y));
    let time = lava.time_origin.x;
    let activity_sample = lava_activity(world_cm);
    
    
    let flow_shift = activity_sample.yz * djk_select(40.0, 12.0, FLUID_ACID);
    let tile_density = lava_displacement_density(position, world_cm.xy + flow_shift, time);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, lava_sim_uv(world_cm.xy));
    var wpo = float3(0.0);
    if (FLUID_ACID) {
        wpo = normal_ws * (clamp(tile_density, 0.0, 1.0) - 0.5) * 24.0;
        
        
        wpo += normal_ws * (clamp(sim.b, 0.0, 1.0) - 1.0) * 28.0;
    } else {
        wpo = lava_relief_cm(lava_pool_material(), sim.b, tile_density, normal_ws, 1.0);
    }
    let displaced = world_cm + wpo + float3(0.0, 0.0, activity_sample.x);
    let render = float3(displaced.x, displaced.z, -displaced.y) / LAVA_CM_PER_UNIT;
    LavaVertexOut djk_out = (LavaVertexOut)0;
    djk_out.clip = mul(float4(render, 1.0), camera.view_proj);
    djk_out.world_cm = displaced;
    djk_out.ambient = ambient;
    djk_out.directed = directed;
    djk_out.light_dir = light_dir;
    lava_relight(position, djk_out.ambient, djk_out.directed, djk_out.light_dir);
    djk_out.ambient += lava_melt_light(world_cm.xy);
    djk_out.slope = activity_sample.yz;
    djk_out.flow_shift = flow_shift;
    djk_out.base_z = world_cm.z;
    djk_out.tint = tint;
    return djk_out;
}
[shader("vertex")]
LavaVertexOut lava_vertex([[vk::location(0)]] float3 position : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float3 ambient : TEXCOORD2, [[vk::location(3)]] float3 directed : TEXCOORD3, [[vk::location(4)]] float3 light_dir : TEXCOORD4, [[vk::location(5)]] float3 tint : TEXCOORD5) {
    return lava_place(position, normal, ambient, directed, light_dir, tint);
}
NinjaLavaSurface lava_shade_at(float3 world_cm, float2 flow_shift, float2 slope, bool front) {
let sim_uv = lava_sim_uv(world_cm.xy);
    var s = lava_material(ninja_lava_sim(lava_sim, lava_sim_sampler, sim_uv),
        ninja_river_height_normal_level(lava_sim, lava_sim_sampler, sim_uv, 0.004, -2.0, float4(0.0, 0.0, 1.0, 0.0)),
        djk_make_NinjaLavaInputs(world_cm.xy + flow_shift, lava.time_origin.x, sim_uv,
            djk_select(-1.0, 1.0, front), lava.window.y));
    if ((lava.window.z > 0.0)) {
        
        let crust = 1.0 - saturate(s.base_color.r / NINJA_LAVA_COLOR2.r);
        let activity = lava_activity_heat(world_cm, crust);
        
        
        let molten = NINJA_LAVA_COLOR2 * lerp(0.2, 0.65, activity.y) * activity.x;
        s.base_color = max(s.base_color, molten);
        s.emissive = max(s.emissive, molten * lava_emissive_mult());
        s.normal_ts -= float3(slope, 0.0) * djk_select(-1.0, 1.0, front);
    }
    return s;
}
NinjaLavaSurface lava_shade(LavaVertexOut in, bool front) {
if (FLUID_ACID) { return acid_shade(in, front); }
    return lava_shade_at(in.world_cm, in.flow_shift, in.slope, front);
}
float lava_d_ggx(float a2, float noh) {
let d = (noh * a2 - noh) * noh + 1.0;
    return a2 / (LAVA_PI * d * d);
}
float lava_vis_smith_joint_approx(float a2, float nov, float nol) {
let a = sqrt(a2);
    let v = nol * (nov * (1.0 - a) + a);
    let l = nov * (nol * (1.0 - a) + a);
    return 0.5 / max(v + l, 1e-5);
}
float3 lava_f_schlick(float3 f0, float voh) {
let fc = pow(1.0 - voh, 5.0);
    return saturate(50.0 * f0.g) * fc + (1.0 - fc) * f0;
}
float3 lava_env_brdf_approx(float3 f0, float roughness, float nov) {
let c0 = float4(-1.0, -0.0275, -0.572, 0.022);
    let c1 = float4(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nov)) * r.x + r.y;
    let ab = float2(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + saturate(50.0 * f0.g) * ab.y;
}
float3 lava_lit(LavaVertexOut in, NinjaLavaSurface s) {
let base = saturate(s.base_color);
    let n = normalize(s.normal_ts);
    let eye_cm = lava_ue_cm(camera.camera_pos_time.xyz);
    let v = normalize(eye_cm - in.world_cm);
    let l = normalize(in.light_dir + float3(0.0, 0.0, 1e-4));
    let roughness = clamp(s.roughness, 0.02, 1.0);
    let a2 = pow(roughness, 4.0);
    let f0 = float3(0.08 * s.specular);
    let nol = saturate(dot(n, l));
    let nov = saturate(abs(dot(n, v)) + 1e-5);
    let h = normalize(v + l);
    let noh = saturate(dot(n, h));
    let voh = saturate(dot(v, h));
    let specular = lava_d_ggx(a2, noh) * lava_vis_smith_joint_approx(a2, nov, nol) * lava_f_schlick(f0, voh);
    let direct = (base + LAVA_PI * specular) * in.directed * nol;
    let ambient = (base + lava_env_brdf_approx(f0, roughness, nov)) * in.ambient;
    return direct + ambient;
}
[shader("fragment")]
float4 lava_fragment(LavaVertexOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let s = lava_shade(in, front);
    return float4(lava_lit(in, s) + s.emissive, 1.0);
}
[shader("fragment")]
float4 lava_glow_fragment(LavaVertexOut in, bool front : SV_IsFrontFace) : SV_Target0 {
let s = lava_shade(in, front);
    return float4(s.emissive, 1.0);
}
[shader("fragment")]
float4 lava_wire_fragment() : SV_Target0 {
return djk_select(float4(1.0, 0.45, 0.0, 1.0), float4(0.35, 1.0, 0.1, 1.0), FLUID_ACID);
}
NinjaLavaSurface acid_shade(LavaVertexOut in, bool front) {
let sim_uv = lava_sim_uv(in.world_cm.xy);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, sim_uv);
    let trail_n = ninja_river_height_normal_level(lava_sim, lava_sim_sampler, sim_uv, 0.004, -2.0,
        float4(0.0, 0.0, 1.0, 0.0));
    
    let event = lava_activity(float3(in.world_cm.xy, in.base_z));
    return acid_shade_with_sim(in.world_cm.xy + in.flow_shift, sim, trail_n, event.yz, in.tint,
        float2(0.0), front);
}
NinjaLavaSurface acid_shade_with_sim(float2 world_xy, float4 sim, float3 trail_n, float2 event_slope, float3 tint, float2 flow_velocity, bool front) {
let furrow = 1.0 - clamp(sim.b, 0.0, 1.0);
    let stir = saturate(smoothstep(0.02, 0.25, furrow) + smoothstep(0.6, 2.0, length(sim.rg)) * 0.5);
    let xy = world_xy - clamp(sim.rg, float2(-1.0), float2(1.0)) * 10.0 * stir;
    let time = lava.time_origin.x;
    let uv = ninja_lava_tile1_uv(xy, time);
    let tile = textureSampleLevel(lava_tile, lava_tile_sampler, uv, 0.0);
    var p = ninja_lava_flow_params();
    p.strength = 0.15;
    p.speed = 0.65;
    p.uv_tile = 28.0;
    let r = ninja_lava_flow_resolved();
    let phase = ninja_river_flow_phases(ninja_river_flow_base_uv(xy, time, p, r), time,
        tile.rg + flow_velocity, clamp(tile.b, 0.0, 1.0), p, r);
    let detail = ninja_river_flow_raw(lava_flow, lava_flow_sampler, phase);
    
    let mixing = saturate(smoothstep(0.12, 0.88, clamp(tile.b, 0.0, 1.0) * 0.8 + detail.b * 0.2) + stir * 0.35);
    
    
    
    
    var bright = lava.acid_color.rgb;
    if ((lava.acid_color.w > 0.5 && max(tint.r, max(tint.g, tint.b)) > 0.0)) {
        bright = tint * max(bright.r, max(bright.g, bright.b));
    }
    let dark = bright * bright * 0.28 + bright * 0.02;
    let base = lerp(dark, bright, mixing);
    let tile_n = ninja_river_height_normal_level(lava_tile, lava_tile_sampler, uv, 0.002,
        9.6, float4(0.0, 0.0, 1.0, 0.0));
    let detail_n = (detail.rg * 2.0 - float2(1.0)) * 0.20;
    let normal = normalize(float3(tile_n.xy + detail_n + trail_n.xy - event_slope, 1.0)) * djk_select(-1.0, 1.0, front);
    let roughness = lerp(0.23, 0.34, mixing) + stir * 0.12;
    let emission = base * lava.window.w;
    return djk_make_NinjaLavaSurface(base, emission, normal, roughness, 0.5);
}
