// Ninja snow volume light scattering: added to froxel_fog_generated.slang by the renderer.
uint3 textureDimensions(RWTexture3D<float4> tex) { uint w, h, d; tex.GetDimensions(w, h, d); return uint3(w, h, d); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }
struct NinjaFogSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
struct NinjaSnowDustSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
struct NinjaSnowVolume {
    float4 component;
    float4 height_grid;
    float4 time_sky;
    float4 fog_first;
    float4 fog_second;
    float4 trail;
    float4 cloud_tint;
    float4 light_sun;
    float4 light_ambient;
    float4 wind_pan;
    float4 wind_trail;
};
struct NinjaVolumeParams {
    float4x4 unjittered_inv_view_proj;
    float4x4 prev_view_proj;
    float4x4 view_proj;
    float4 jitter[4];
    uint4 grid;
    float4 grid_z;
    float4 view;
    float4 misc;
    uint4 frame;
};
NinjaFogSample djk_make_NinjaFogSample(float v_extinction, float3 v_albedo, float3 v_emission) { NinjaFogSample r = (NinjaFogSample)0; r.extinction = v_extinction; r.albedo = v_albedo; r.emission = v_emission; return r; }
NinjaSnowDustSample djk_make_NinjaSnowDustSample(float v_extinction, float3 v_albedo, float3 v_emission) { NinjaSnowDustSample r = (NinjaSnowDustSample)0; r.extinction = v_extinction; r.albedo = v_albedo; r.emission = v_emission; return r; }
[[vk::binding(0, 1)]] ConstantBuffer<NinjaSnowVolume> ninja_snow : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> ninja_snow_density : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> ninja_snow_height : register(t2, space1);
[[vk::binding(3, 1)]] Texture3D<float4> ninja_snow_noise : register(t3, space1);
[[vk::binding(4, 1)]] SamplerState ninja_snow_wrap : register(s4, space1);
static const float NINJA_CM_PER_MAP_UNIT = 2.54;
static const float NINJA_SNOW_EXTENTS_UNITS = 20000.0 / 2.54;
[[vk::binding(0, 2)]] ConstantBuffer<NinjaVolumeParams> nv : register(b0, space2);
[[vk::binding(1, 2)]] Texture3D<float4> nv_history : register(t1, space2);
[[vk::binding(2, 2)]] SamplerState nv_history_sampler : register(s2, space2);
[[vk::binding(3, 2)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> nv_light_scattering : register(u3, space2);
float4 ninja_host_sun();
float3 ninja_host_ambient();
float3 ninja_snow_cloud_tint(float3 rgb);
float3 ninja_snow_ue_cm(float3 world);
float2 ninja_snow_ground(float3 world);
float4 ninja_volume_medium(float3 world);
NinjaFogSample ninja_fog_sample(float3 world, float3 eye, float3 sun_direction, float3 ddx, float3 ddy);
float3 nv_world_ray(float2 uv);
float3 nv_forward();
float nv_depth_from_zslice(float zslice);
float nv_normalized_zslice(float scene_depth);
float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset);
float3 nv_host_lighting(float3 world, uint3 grid_coordinate);
float4 ninja_host_sun() {
return ninja_snow.light_sun;
}
float3 ninja_host_ambient() {
return ninja_snow.light_ambient.rgb;
}
float3 ninja_snow_cloud_tint(float3 rgb) {
if ((SNOW_CLOUD_KEEPS_HUE)) { return rgb * ninja_snow.cloud_tint.rgb; }
    return dot(rgb, float3(0.2126, 0.7152, 0.0722)) * ninja_snow.cloud_tint.rgb;
}
float3 ninja_snow_ue_cm(float3 world) {
return float3(world.x, -world.z, world.y) * NINJA_CM_PER_MAP_UNIT;
}
float2 ninja_snow_ground(float3 world) {
let size = int2(textureDimensions(ninja_snow_height));
    let uv = (world.xz - ninja_snow.height_grid.xy) / ninja_snow.height_grid.z;
    let texel = uv * float2(size) - 0.5;
    let base = int2(floor(texel));
    let f = texel - floor(texel);
    var weighted_height = 0.0;
    var coverage = 0.0;
    for (var corner = 0; corner < 4; corner = corner + 1) {
        let offset = int2(corner & 1, corner >> 1);
        let tap = textureLoad(ninja_snow_height, clamp(base + offset, int2(0), size - 1), 0);
        let w = djk_select(1.0 - f.x, f.x, offset.x == 1) * djk_select(1.0 - f.y, f.y, offset.y == 1);
        coverage += w * tap.y;
        weighted_height += w * tap.y * tap.x;
    }
    if ((coverage < 0.5)) {
        return float2(0.0, 0.0);
    }
    return float2(weighted_height / coverage, 1.0);
}
float4 ninja_volume_medium(float3 world) {
if ((ninja_snow.fog_first.w < 0.5)) {
        return float4(0.0);
    }
    let exposure = weather_air_exposure(world);
    if ((exposure <= 0.0)) {
        return float4(0.0);
    }
    let first = ninja_snow.fog_first.x * exp2(-ninja_snow.fog_first.y * (world.y - ninja_snow.fog_first.z));
    let second = ninja_snow.fog_second.x * exp2(-ninja_snow.fog_second.y * (world.y - ninja_snow.fog_second.z));
    let extinction = max((first + second) * 0.5, 0.0) * exposure;
    return float4(SNOW_FOG_ALBEDO * extinction, extinction);
}
NinjaFogSample ninja_fog_sample(float3 world, float3 eye, float3 sun_direction, float3 ddx, float3 ddy) {
let none = djk_make_NinjaFogSample(0.0, float3(0.0), float3(0.0));
    if ((ninja_snow.component.w < 0.5)) {
        return none;
    }
    
    let local = world - ninja_snow.component.xyz;
    if ((any(abs(local) > float3(0.5 * NINJA_SNOW_EXTENTS_UNITS)))) {
        return none;
    }
    let ground = ninja_snow_ground(world);
    if ((ground.y < 0.5)) {
        return none;
    }
    let s = ninja_snow_dust_sample(
        ninja_snow_ue_cm(world),
        ninja_snow_ue_cm(ninja_snow.component.xyz),
        ground.x * NINJA_CM_PER_MAP_UNIT,
        ninja_snow_ue_cm(ddx),
        ninja_snow_ue_cm(ddy),
        ninja_snow.time_sky.x,
        ninja_snow.time_sky.yzw,
        ninja_snow.wind_pan
    );
    
    
    return djk_make_NinjaFogSample(
        clamp(s.extinction, 0.0, 65000.0),
        ninja_snow_cloud_tint(clamp(s.albedo, float3(0.0), float3(1.0))),
        ninja_snow_cloud_tint(clamp(s.emission, float3(0.0), float3(65000.0)))
    );
}
float3 nv_world_ray(float2 uv) {
let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(ndc, nv.unjittered_inv_view_proj);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}
float3 nv_forward() {
return nv_world_ray(float2(0.5, 0.5));
}
float nv_depth_from_zslice(float zslice) {
return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}
float nv_normalized_zslice(float scene_depth) {
return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}
float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset) {
let volume_uv = (grid_coordinate.xy + cell_offset.xy) / float2(nv.grid.xy);
    let scene_depth = nv_depth_from_zslice(max(grid_coordinate.z + cell_offset.z, 0.0));
    let ray = nv_world_ray(volume_uv);
    return nv.view.xyz + ray * (scene_depth / dot(ray, nv_forward()));
}
float3 nv_host_lighting(float3 world, uint3 grid_coordinate) {
let eye = nv.view.xyz;
    let to_point = world - eye;
    let radial = length(to_point);
    let ray = to_point / max(radial, 1.0e-4);
    let g = nv.misc.w;
    let ambient = ninja_host_ambient();
    var light = djk_select(ambient * 0.28, ambient, settings.fog_params.w > 0.001);
    if ((settings.sun_direction_enabled.w > 0.5)) {
        let sun_direction = normalize(settings.sun_direction_enabled.xyz);
        let host_sun = ninja_host_sun();
        let sun_intensity = clamp(host_sun.w / 250.0, 0.0, 2.0);
        let phase = phase_henyey_greenstein(dot(ray, -sun_direction), g);
        light += host_sun.rgb * phase
            * shadow_visibility(world, radial) * (0.42 * sun_intensity);
    }
    let froxel = uint3(
        min(grid_coordinate.x * FROXEL_X / nv.grid.x, FROXEL_X - 1u),
        min(grid_coordinate.y * FROXEL_Y / nv.grid.y, FROXEL_Y - 1u),
        0u
    );
    light += local_light_scattering(froxel, world, radial, ray, float3(1.0), g);
    return light;
}
[shader("compute")]
[numthreads(4, 4, 4)]
void ninja_light_scattering(uint3 gid : SV_DispatchThreadID) {
if ((any(gid >= nv.grid.xyz))) {
        return;
    }
    let cell = float3(gid);

    
    let centre = nv_cell_world(cell, float3(0.5));
    let prev_clip = mul(float4(centre, 1.0), nv.prev_view_proj);
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let history_uv = float3(
        prev_ndc * float2(0.5, -0.5) + 0.5,
        nv_normalized_zslice(prev_clip.w)
    );
    var history_alpha = nv.grid_z.w;
    if ((prev_clip.w <= 0.0 || any(history_uv < float3(0.0)) || any(history_uv >= float3(1.0)))) {
        history_alpha = 0.0;
    }
    
    let samples = djk_select(1u, nv.grid.w, history_alpha < 0.001);

    
    
    let voxel_offset = float3(0.5, 0.5, nv.jitter[0].z);
    let voxel = nv_cell_world(cell, voxel_offset);
    let ddx = nv_cell_world(cell + float3(1.0, 0.0, 0.0), voxel_offset) - voxel;
    let ddy = nv_cell_world(cell + float3(0.0, 1.0, 0.0), voxel_offset) - voxel;
    let eye = nv.view.xyz;
    let sun_direction = normalize(settings.sun_direction_enabled.xyz);
    let material = ninja_fog_sample(voxel, eye, sun_direction, ddx, ddy);
    
    let view_depth = dot(voxel - eye, nv_forward());
    let fade_start = 0.6;
    let slice_fade = 1.0 - clamp((view_depth / nv.view.w - fade_start) / (1.0 - fade_start), 0.0, 1.0);
    let scale = (NINJA_CM_PER_MAP_UNIT / 100.0) * slice_fade * slice_fade * slice_fade;
    
    
    let medium = ninja_volume_medium(centre);
    let material_extinction = material.extinction * scale;
    let extinction = material_extinction + medium.w;
    let scattering = material.albedo * material_extinction + medium.rgb;
    let emissive = material.emission * scale;

    
    
    var lighting = float3(0.0);
    if ((any(scattering != float3(0.0)))) {
        for (var sample_index = 0u; sample_index < samples; sample_index = sample_index + 1u) {
            let world = nv_cell_world(cell, nv.jitter[sample_index].xyz);
            lighting += nv_host_lighting(world, gid);
        }
        lighting /= float(samples);
    }
    var scattering_and_extinction = float4(lighting * scattering + emissive, extinction);
    if ((history_alpha > 0.0)) {
        let history = textureSampleLevel(nv_history, nv_history_sampler, history_uv, 0.0);
        scattering_and_extinction = lerp(scattering_and_extinction, history, history_alpha);
    }
    
    let finite = (scattering_and_extinction == scattering_and_extinction)
        & (abs(scattering_and_extinction) < float4(65000.0));
    textureStore(nv_light_scattering, gid, djk_select(float4(0.0), max(scattering_and_extinction, float4(0.0)), finite));
}
