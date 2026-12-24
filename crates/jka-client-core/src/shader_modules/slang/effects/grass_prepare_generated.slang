// Ported from WGSL; edit this file.
// Loaded by renderer/screen_slang.rs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint djk_pack2x16float(float2 v) { return packHalf2x16(v); }
#include "djk_shared/simulation__GrassGlobals_bab9237b97aa.slang"

struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
};

struct PrepareJob {
    uint low_visible_offset;
    uint low_count;
    uint low_output_offset;
    uint mid_visible_offset;
    uint mid_count;
    uint mid_output_offset;
    uint high_visible_offset;
    uint high_count;
    uint high_output_offset;
    uint _pad0;
    uint _pad1;
    uint _pad2;
    float4 camera_pos_time;
    float4 player_position_enabled;
};

struct LoadedGrassInstance {
    float3 position;
    float height;
    uint baked_light;
    uint ground_tint;
    float3 clump_values;
    uint fog_slot;
};

[[vk::binding(1, 0)]] Texture2D<float4> wind_noise : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState noise_sampler : register(s2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<GrassGlobals> grass : register(b3, space0);

[[vk::binding(4, 2)]] Texture2D<float4> weather_occlusion_height : register(t4, space2);

[[vk::binding(5, 2)]] ConstantBuffer<WeatherSurfaceSettings> weather_surface : register(b5, space2);

[[vk::binding(0, 1)]] StructuredBuffer<uint> grass_instances : register(t0, space1);

uint djk_length_grass_instances() { uint n, stride; grass_instances.GetDimensions(n,stride); return n; }

[[vk::binding(1, 1)]] StructuredBuffer<uint> visible_indices : register(t1, space1);

uint djk_length_visible_indices() { uint n, stride; visible_indices.GetDimensions(n,stride); return n; }

[[vk::binding(2, 1)]] RWStructuredBuffer<uint> prepared_instances : register(u2, space1);

uint djk_length_prepared_instances() { uint n, stride; prepared_instances.GetDimensions(n,stride); return n; }

[[vk::binding(3, 1)]] ConstantBuffer<PrepareJob> job : register(b3, space1);

groupshared float2 shared_base_wind_dir;

groupshared float shared_prevailing_world_angle;

groupshared float shared_wind_speed;

groupshared float2 shared_wind_advection_offset;

static const float PI = 3.14159265358979323846;

static const float TAU = 6.28318530717958647692;

static const uint PREPARED_WORDS = 11u;

static const float4 grassImpulseControl = float4(1.0, 0.6, 32.0, 4.0);

static const float2 grassImpulseAfterWindParams = float2(1.5, 6.0);

float hash12(float2 x);

float ease_in_quartic(float x);
#include "djk_shared/simulation__grassAfterImpulseWind_723b2bfac0cf.slang"

float3 grass_contact(float3 root, float random);

float2 tuft_wind(float3 root, float random, float time, float world_angle, float weather_speed);

LoadedGrassInstance load_grass_instance(uint index);

void store_prepared(uint output_index, float3 root_world, float authored_height_scale, uint fog_slot, float camera_distance_m, float crushed_factor, float height_offset, float width_scale, float sin_turn, float cos_turn, float bend_base_coeff, float turbulence_base, float turbulence_tip, float blade_random, uint baked_light, uint ground_tint);

float weather_exposure_from_cover(float cover_y, float surface_y);

float blade_root_wetness(float3 root_world, float camera_distance_m, float world_scale);
#include "djk_shared/helpers__hash12_219aacdfc2ec.slang"


float ease_in_quartic(float x) {
let a = x * x;
    return a * a;
}
#include "djk_shared/simulation__grassAfterImpulseWind_4169f66247e4.slang"


LoadedGrassInstance load_grass_instance(uint index) {
let base = index * 6u;
    LoadedGrassInstance result = (LoadedGrassInstance)0;
    result.position = asfloat(uint3(
        grass_instances[base + 0u],
        grass_instances[base + 1u],
        grass_instances[base + 2u]));
    let height_fog_word = grass_instances[base + 3u];
    result.height = asfloat(height_fog_word & 0xffffff00u);
    result.fog_slot = height_fog_word & 0xffu;
    result.baked_light = grass_instances[base + 4u];
    result.ground_tint = grass_instances[base + 5u];
    let packed_clump = ((result.baked_light >> 24u) & 0xffu)
        | (((result.ground_tint >> 24u) & 0xffu) << 8u);
    result.clump_values = float3(
        float(packed_clump & 31u) / 31.0,
        float((packed_clump >> 5u) & 31u) / 31.0,
        float((packed_clump >> 10u) & 31u) / 31.0);
    return result;
}


void store_prepared(uint output_index, float3 root_world, float authored_height_scale, uint fog_slot, float camera_distance_m, float crushed_factor, float height_offset, float width_scale, float sin_turn, float cos_turn, float bend_base_coeff, float turbulence_base, float turbulence_tip, float blade_random, uint baked_light, uint ground_tint) {
let base = output_index * PREPARED_WORDS;
    prepared_instances[base + 0u] = asuint(root_world.x);
    prepared_instances[base + 1u] = asuint(root_world.y);
    prepared_instances[base + 2u] = asuint(root_world.z);
    prepared_instances[base + 3u] =
        (asuint(authored_height_scale) & 0xffffff00u) | (fog_slot & 0xffu);
    
    
    prepared_instances[base + 4u] = djk_pack2x16float(float2(camera_distance_m, crushed_factor));
    prepared_instances[base + 5u] = djk_pack2x16float(float2(height_offset, width_scale));
    prepared_instances[base + 6u] = djk_pack2x16float(float2(sin_turn, cos_turn));
    prepared_instances[base + 7u] = djk_pack2x16float(float2(bend_base_coeff, turbulence_base));
    prepared_instances[base + 8u] = djk_pack2x16float(float2(turbulence_tip, blade_random));
    prepared_instances[base + 9u] = baked_light;
    prepared_instances[base + 10u] = ground_tint;
}


float weather_exposure_from_cover(float cover_y, float surface_y) {
if ((cover_y <= -1.0e19)) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}


float blade_root_wetness(float3 root_world, float camera_distance_m, float world_scale) {
let wetness_amount = weather_surface.amount_distance.x * weather_surface.amount_distance.w;
    if ((wetness_amount <= 0.001)) {
        return 0.0;
    }

    
    
    
    let camera_distance_world = camera_distance_m / max(world_scale, 0.000001);
    let fade_end = max(weather_surface.amount_distance.z, 1.0);
    let distance_weight = 1.0 - smoothstep(
        weather_surface.amount_distance.y,
        fade_end,
        camera_distance_world);
    if ((distance_weight <= 0.001)) {
        return 0.0;
    }

    var exposure = 1.0;
    if ((weather_surface.occlusion_size.z != 0u)) {
        let uv = (root_world.xz - weather_surface.occlusion_uv.xy) * weather_surface.occlusion_uv.zw;
        if ((all(uv > float2(0.0)) && all(uv < float2(1.0)))) {
            let dims = weather_surface.occlusion_size.xy;
            let texel = min(
                uint2(uv * float2(float(dims.x), float(dims.y))),
                dims - uint2(1u));
            
            
            
            let cover_y = textureLoad(weather_occlusion_height, int2(texel), 0).r;
            exposure = weather_exposure_from_cover(cover_y, root_world.y);
        }
    }
    return clamp(wetness_amount * distance_weight * exposure, 0.0, 1.0);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void cs_main(uint3 global_id : SV_DispatchThreadID, uint workgroup_lane : SV_GroupIndex) {
let time = job.camera_pos_time.w;
    if ((workgroup_lane == 0u)) {
        let gust_wave = sin(time * 0.83) * 0.65 + sin(time * 1.71 + 1.9) * 0.35;
        let shift_wave = sin(time * 0.13) * 0.7 + sin(time * 0.047 + 2.4) * 0.3;
        let base_world_angle = grass.params.z;
        shared_base_wind_dir = float2(cos(base_world_angle), sin(base_world_angle));
        shared_prevailing_world_angle = base_world_angle + grass.weather_wind.z * shift_wave;
        let gust_scale = max(0.0, 1.0 + grass.weather_wind.y * gust_wave);
        shared_wind_speed = max(grass.weather_wind.w, 0.0) * gust_scale;
        shared_wind_advection_offset = shared_base_wind_dir * max(grass.weather_wind.x, 0.0) * time;
    }
    GroupMemoryBarrierWithGroupSync();

    let local_index = global_id.x;
    let total_count = job.low_count + job.mid_count + job.high_count;
    if ((local_index >= total_count)) {
        return;
    }

    uint visible_offset = (uint)0;
    uint output_index = (uint)0;
    if ((local_index < job.low_count)) {
        visible_offset = job.low_visible_offset + local_index;
        output_index = job.low_output_offset + local_index;
    } else if ((local_index < job.low_count + job.mid_count)) {
        let mid_index = local_index - job.low_count;
        visible_offset = job.mid_visible_offset + mid_index;
        output_index = job.mid_output_offset + mid_index;
    } else {
        let high_index = local_index - job.low_count - job.mid_count;
        visible_offset = job.high_visible_offset + high_index;
        output_index = job.high_output_offset + high_index;
    }

    let source_index = visible_indices[visible_offset];
    let instance = load_grass_instance(source_index);
    let world_scale = grass.params.x;
    let clumping_factor = grass.params.y;
    let base_wind_dir = shared_base_wind_dir;
    let prevailing_world_angle = shared_prevailing_world_angle;
    let wind_speed = shared_wind_speed;
    let wind_advection_offset = shared_wind_advection_offset;
    let reference_sprite_height = max(grass.params.w, 0.0001);

    let root_world = instance.position;
    let root_m3 = root_world * world_scale;
    let camera_m = job.camera_pos_time.xyz * world_scale;

    let hash0 = hash12(root_m3.xz);
    let hash1 = hash12(-root_m3.zx);
    let clump0 = instance.clump_values.x;
    let clump1 = instance.clump_values.y;
    let clump2 = instance.clump_values.z;

    let camera_distance_m = length(root_m3 - camera_m);
    let contact = grass_contact(root_world, hash1);
    let crushed_factor = contact.z;
    let wetness = blade_root_wetness(root_world, camera_distance_m, world_scale);
    if ((grass.interaction_info.x > 0.5)) {
        
        
        let wind = tuft_wind(root_world, hash1, time, prevailing_world_angle, wind_speed);
        store_prepared(output_index, root_world,
            
            1.0, instance.fog_slot,
            camera_distance_m, crushed_factor, 1.0, 1.0,
            contact.x, contact.y, wind.x, wind.y, hash0, hash1,
            (instance.baked_light & 0x00ffffffu) | (uint(clamp(wetness, 0.0, 1.0) * 255.0 + 0.5) << 24u),
            (instance.ground_tint & 0x00ffffffu) | djk_select(0u, 0xff000000u, ((instance.ground_tint >> 31u) & 1u) != 0u));
        return;
    }
    let height_offset = lerp(0.4, 2.0, lerp(hash0, clump0, 0.8));
    let authored_height_scale = max(instance.height / reference_sprite_height, 0.05);
    let width_scale = 0.80
        * lerp(0.6, 1.0, hash1)
        * (1.0 + min(ease_in_quartic(0.033 * camera_distance_m), 75.0));

    let turn_angle_base = (lerp(-0.15, 0.15, hash0) + clump2 * clumping_factor) * TAU;
    let advected_root = root_m3.xz - wind_advection_offset;
    let direction_noise = textureSampleLevel(
        wind_noise,
        noise_sampler,
        advected_root.yx * 0.005,
        0.0).x;
    let local_world_angle = prevailing_world_angle + (direction_noise * 2.0 - 1.0) * (PI / 6.0);
    let wind_direction = 0.5 * PI - local_world_angle;
    var wind_strength = lerp(
        0.25,
        1.0,
        textureSampleLevel(
            wind_noise,
            noise_sampler,
            advected_root * 0.025,
            0.0).x) * crushed_factor;
    wind_strength *= wind_strength;
    wind_strength = min(wind_strength * lerp(0.6, 0.7, hash1) * wind_speed, 1.0);
    var turn_angle = lerp(turn_angle_base, wind_direction, wind_strength);
    if ((crushed_factor < 0.999 && dot(contact.xy, contact.xy) > 0.0001)) {
        turn_angle = atan2(contact.x, contact.y);
    }

    let bend_base_coeff = lerp(0.12, 0.25, hash1 + height_offset * 0.1) * PI;
    let turbulence_scale = lerp(0.16, 0.25 * hash0, clump1) * PI * min(wind_speed, 1.0);

    var turbulence0 = lerp(
        0.25,
        1.0,
        textureSampleLevel(
            wind_noise,
            noise_sampler,
            advected_root * 0.025,
            0.0).x);
    turbulence0 *= turbulence0;
    turbulence0 *= turbulence_scale;

    
    
    let tip_root = root_m3.xz
        - base_wind_dir * max(grass.weather_wind.x, 0.0) * (time + 0.25);
    var turbulence1 = lerp(
        0.25,
        1.0,
        textureSampleLevel(
            wind_noise,
            noise_sampler,
            tip_root * 0.025,
            0.0).x);
    turbulence1 *= turbulence1;
    turbulence1 *= turbulence_scale;

    store_prepared(
        output_index,
        root_world,
        authored_height_scale,
        instance.fog_slot,
        camera_distance_m,
        crushed_factor,
        height_offset,
        width_scale,
        sin(turn_angle),
        cos(turn_angle),
        bend_base_coeff,
        turbulence0,
        turbulence1,
        hash1,
        
        
        
        (instance.baked_light & 0x00ffffffu)
            | (uint(clamp(wetness, 0.0, 1.0) * 255.0 + 0.5) << 24u),
        (instance.ground_tint & 0x00ffffffu)
            | djk_select(0u, 0xff000000u, ((instance.ground_tint >> 31u) & 1u) != 0u));
}
