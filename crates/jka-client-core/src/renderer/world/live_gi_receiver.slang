// Ported from the Enhanced live GI receiver; generated using the BSP WGSL-to-Slang translator.
struct VoxelProbeGiSettings {
    float4 origin_enabled;
    float4 inv_cell;
    float4 bounds_strength;
};

[[vk::binding(37, 1)]] Texture2DArray<float4> gi_atlas_texture : register(t37, space1);
[[vk::binding(10, 2)]] Texture3D<float4> voxel_gi_point : register(t10, space2);
[[vk::binding(11, 2)]] Texture3D<float4> voxel_gi_area : register(t11, space2);
[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);

static const float3 LIVE_GI_RNM_BASIS[3] = {
    float3(0.81649661064147949, 0.0, 0.57735025882720947),
    float3(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    float3(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947),
};
float3x3 live_gi_rnm_frame(float3 n) {
let reference = djk_select(float3(0.0, 0.0, 1.0), float3(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return float3x3(t, cross(n, t), n);
}

float3 material_gi_vertex_coord(uint index, uint instance) {
if ((!ENABLE_VOXEL_GI || voxel_gi.origin_enabled.w <= 4.5 || instance != 0u)) {return float3(0.0);}
    let dim=textureDimensions(voxel_gi_area);
    if ((index>=dim.x*dim.y*dim.z/2u)) {return float3(0.0);}
    let i=index*2u;
    let p=int3(int(i%dim.x),int((i/dim.x)%dim.y),int(i/(dim.x*dim.y)));
    let a=textureLoad(voxel_gi_area,p,0);
    let b=textureLoad(voxel_gi_area,p+int3(1,0,0),0);
    return float3(a.xy+b.xy,a.z);
}

float3 rnm_layer(float2 uv, int layer) {
var dims = int2(textureDimensions(gi_atlas_texture));
    var origin = int2(0);
    var slice = layer;
    let grid = uint4(voxel_gi.inv_cell);
    if ((voxel_gi.origin_enabled.w > 2.5 && voxel_gi.origin_enabled.w < 3.5 && grid.x != 0u)) {
        let page = material.wave_funcs.w;
        if ((page == 0u || page > grid.w || all(dims == int2(1)))) { return float3(0.0); }
        let slot = (page - 1u) * 4u + uint(layer);
        dims = int2(grid.yz);
        let stride = (dims + 127) / 128 * 128;
        origin = int2(int(slot % grid.x), int(slot / grid.x)) * stride;
        slice = 0;
    }
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, int2(0), dims - 1), slice, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 0), int2(0), dims - 1), slice, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + int2(0, 1), int2(0), dims - 1), slice, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 1), int2(0), dims - 1), slice, 0).rgb;
    return max(lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y), float3(0.0));
}

float3 surfel_atlas_layer(float2 uv) {
let atlas_grid = uint4(voxel_gi.inv_cell);
    if ((atlas_grid.x == 0u)) { return rnm_layer(uv, 0); }
    let page_plus_one = material.wave_funcs.w;
    if ((page_plus_one == 0u || page_plus_one > atlas_grid.w)) { return float3(0.0); }
    let page = page_plus_one - 1u;
    let tile = int2(atlas_grid.yz);
    let origin = int2(int(page % atlas_grid.x), int(page / atlas_grid.x)) * tile;
    let at = uv * float2(tile) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, int2(0), tile - 1), 0, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 0), int2(0), tile - 1), 0, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + int2(0, 1), int2(0), tile - 1), 0, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 1), int2(0), tile - 1), 0, 0).rgb;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),float3(0.0));
}

float4 rc_probe_irradiance(float3 position, float3 n) {
if ((voxel_gi.bounds_strength.y < 1.5)) { return float4(0.0); }
    let dims = float3(textureDimensions(voxel_gi_point));
    let lanes = djk_select(1.0, 2.0, voxel_gi.bounds_strength.z > 1.5);
    let res = float3(dims.x / lanes, dims.y, dims.z / 6.0);

    let cell = (position + n * 8.0 - voxel_gi.origin_enabled.xyz) / voxel_gi.bounds_strength.x + 0.5;
    let stp = clamp(cell, float3(0.5), res - float3(0.5));
    let nn = n * n;
    let fx = djk_select(0.0, 1.0, n.x < 0.0);
    let fy = djk_select(2.0, 3.0, n.y < 0.0);
    let fz = djk_select(4.0, 5.0, n.z < 0.0);
    let sx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fx * res.z) / dims, 0.0);
    let sy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fy * res.z) / dims, 0.0);
    let sz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fz * res.z) / dims, 0.0);
    let first = sx * nn.x + sy * nn.y + sz * nn.z;
    if (lanes < 1.5) { return first; }
    let offset = float3(0.5, 0.0, 0.0);
    let dx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fx * res.z) / dims + offset, 0.0);
    let dy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fy * res.z) / dims + offset, 0.0);
    let dz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fz * res.z) / dims + offset, 0.0);
    let second = dx * nn.x + dy * nn.y + dz * nn.z;
    let sum = djk_select(float3(0.0), first.rgb / max(first.a, 0.05), first.a > 0.05)
        + djk_select(float3(0.0), second.rgb / max(second.a, 0.05), second.a > 0.05);
    return float4(sum, djk_select(0.0, 1.0, max(first.a, second.a) > 0.05));
}

bool rc_probe_covers(VertexOut input) {
return rc_probe_irradiance(input.world_position, normalize(input.world_normal)).a > 0.05;
}

bool rc_receiver_covered(VertexOut input) {
if ((!ENABLE_VOXEL_GI || camera.render_flags.x != 0u || voxel_gi.origin_enabled.w < 0.5)) {
        return false;
    }
    if ((voxel_gi.origin_enabled.w > 4.5)) {
        let c = input.sky_dir_ao.xyz;
        let dims = float3(textureDimensions(voxel_gi_point));
        let page = round(c.z);
        return !(page < 1.0 || page > dims.z || abs(c.z - page) > 0.001 || input.shell_kind != 0u
            || any(c.xy < float2(0.0)) || any(c.xy > dims.xy));
    }
    if ((voxel_gi.origin_enabled.w > 3.5)) {
        if (voxel_gi.bounds_strength.z < 0.0) { return false; }
        let lm = input.lightmap_uv;
        let atlas = !(any(lm < float2(0.0)) || any(lm > float2(1.0))
            || all(textureDimensions(gi_atlas_texture) == uint2(1u))
            || !lightmapped_shadow_receiver(input));
        return atlas || (input.shell_kind == 0u && rc_probe_covers(input));
    }
    return voxel_gi.origin_enabled.w > 1.5;
}

float3 live_gi_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((!ENABLE_VOXEL_GI
        || camera.render_flags.x != 0u
        || voxel_gi.origin_enabled.w < 1.5)) {
        return float3(0.0);
    }

    var n = normalize(input.world_normal);
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if ((ENABLE_PBR)) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        n = surface.n;
        if (((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u)) {
            diffuse_weight = 1.0 - surface.metallic;
            ambient_occlusion = surface.ao;
        }
    }




    if ((voxel_gi.origin_enabled.w > 4.5)) {
        let c=input.sky_dir_ao.xyz;
        let dims=float3(textureDimensions(voxel_gi_point));
        let page=round(c.z);
        if ((page<1.0 || page>dims.z || abs(c.z-page)>0.001 || input.shell_kind!=0u
            || any(c.xy<float2(0.0)) || any(c.xy>dims.xy))) {return float3(0.0);}
        let coord=float3(c.xy/dims.xy,(page-0.5)/dims.z);
        let incoming=max(textureSampleLevel(voxel_gi_point,static_lightgrid_sampler,coord,0.0).rgb,float3(0.0));
        return incoming*albedo*diffuse_weight*ambient_occlusion*(voxel_gi.bounds_strength.w/3.141592653589793);
    }



    if ((voxel_gi.origin_enabled.w > 3.5)) {
        let lm = input.lightmap_uv;
        if ((any(lm < float2(0.0)) || any(lm > float2(1.0))
            || all(textureDimensions(gi_atlas_texture)==uint2(1u))
            || !lightmapped_shadow_receiver(input))) {


            if ((input.shell_kind != 0u)) { return float3(0.0); }
            let probe = rc_probe_irradiance(input.world_position, n);
            if ((probe.a <= 0.05)) { return float3(0.0); }
            return probe.rgb / probe.a * albedo * diffuse_weight * ambient_occlusion
                * (voxel_gi.bounds_strength.w / 3.141592653589793);
        }
        return surfel_atlas_layer(lm) * albedo * diffuse_weight * ambient_occlusion
            * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }






    if ((voxel_gi.origin_enabled.w > 2.5)) {
        let lm = input.lightmap_uv;
        if ((lm.x < 0.0 || all(textureDimensions(gi_atlas_texture) == uint2(1u)))) { return float3(0.0); }
        var incoming = rnm_layer(lm, 0);
        if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u)) {
            let frame = live_gi_rnm_frame(normalize(input.world_normal));
            var dp = float3(saturate(dot(n, mul(LIVE_GI_RNM_BASIS[0], frame))),
                saturate(dot(n, mul(LIVE_GI_RNM_BASIS[1], frame))), saturate(dot(n, mul(LIVE_GI_RNM_BASIS[2], frame))));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if ((sum > 1e-5)) {
                incoming = (dp.x * rnm_layer(lm, 1) + dp.y * rnm_layer(lm, 2) + dp.z * rnm_layer(lm, 3)) / sum;
            }
        }
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }



    if ((voxel_gi.origin_enabled.w > 1.5)) {
        let size = textureDimensions(voxel_gi_point);
        let pixel = uint2(input.clip_position.xy);
        if ((any(pixel >= size.xy))) { return float3(0.0); }
        let coord = int3(int2(pixel), 0);
        let relative = textureLoad(voxel_gi_area, coord, 0);
        let current = input.world_position - camera.camera_pos_time.xyz;

        if ((relative.w < 0.5 || distance(relative.xyz, current) > max(1.0, length(current) * 0.002))) {
            return float3(0.0);
        }
        let incoming = max(textureLoad(voxel_gi_point, coord, 0).rgb, float3(0.0));
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    return float3(0.0);
}
