// Live RC receiver for generated Hybrid BSP stages. Ported from bsp.wgsl.
struct VoxelProbeGiSettings {
    origin_enabled: vec4<f32>,
    inv_cell: vec4<f32>,
    bounds_strength: vec4<f32>,
};

@group(1) @binding(37) var gi_atlas_texture: texture_2d_array<f32>;
@group(2) @binding(10) var voxel_gi_point: texture_3d<f32>;
@group(2) @binding(11) var voxel_gi_area: texture_3d<f32>;
@group(2) @binding(12) var<uniform> voxel_gi: VoxelProbeGiSettings;

const LIVE_GI_RNM_BASIS = array<vec3<f32>, 3>(
    vec3<f32>(0.81649661064147949, 0.0, 0.57735025882720947),
    vec3<f32>(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    vec3<f32>(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947),
);
fn live_gi_rnm_frame(n: vec3<f32>) -> mat3x3<f32> {
    let reference = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return mat3x3<f32>(t, cross(n, t), n);
}

fn material_gi_vertex_coord(index:u32,instance:u32)->vec3<f32> {
    if (!ENABLE_VOXEL_GI || voxel_gi.origin_enabled.w <= 4.5 || instance != 0u) {return vec3<f32>(0.0);}
    let dim=textureDimensions(voxel_gi_area);
    if (index>=dim.x*dim.y*dim.z/2u) {return vec3<f32>(0.0);}
    let i=index*2u;
    let p=vec3<i32>(i32(i%dim.x),i32((i/dim.x)%dim.y),i32(i/(dim.x*dim.y)));
    let a=textureLoad(voxel_gi_area,p,0);
    let b=textureLoad(voxel_gi_area,p+vec3<i32>(1,0,0),0);
    return vec3<f32>(a.xy+b.xy,a.z);
}

fn rnm_layer(uv: vec2<f32>, layer: i32) -> vec3<f32> {
    var dims = vec2<i32>(textureDimensions(gi_atlas_texture));
    var origin = vec2<i32>(0);
    var slice = layer;
    let grid = vec4<u32>(voxel_gi.inv_cell);
    if (voxel_gi.origin_enabled.w > 2.5 && voxel_gi.origin_enabled.w < 3.5 && grid.x != 0u) {
        let page = material.wave_funcs.w;
        if (page == 0u || page > grid.w || all(dims == vec2<i32>(1))) { return vec3<f32>(0.0); }
        let slot = (page - 1u) * 4u + u32(layer);
        dims = vec2<i32>(grid.yz);
        let stride = (dims + 127) / 128 * 128;
        origin = vec2<i32>(i32(slot % grid.x), i32(slot / grid.x)) * stride;
        slice = 0;
    }
    let at = uv * vec2<f32>(dims) - 0.5;
    let p = vec2<i32>(floor(at)); let f = fract(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, vec2(0), dims - 1), slice, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1, 0), vec2(0), dims - 1), slice, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(0, 1), vec2(0), dims - 1), slice, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1, 1), vec2(0), dims - 1), slice, 0).rgb;
    return max(mix(mix(a, b, f.x), mix(c, d, f.x), f.y), vec3<f32>(0.0));
}

fn surfel_atlas_layer(uv: vec2<f32>) -> vec3<f32> {
    let atlas_grid = vec4<u32>(voxel_gi.inv_cell);
    if (atlas_grid.x == 0u) { return rnm_layer(uv, 0); }
    let page_plus_one = material.wave_funcs.w;
    if (page_plus_one == 0u || page_plus_one > atlas_grid.w) { return vec3<f32>(0.0); }
    let page = page_plus_one - 1u;
    let tile = vec2<i32>(atlas_grid.yz);
    let origin = vec2<i32>(i32(page % atlas_grid.x), i32(page / atlas_grid.x)) * tile;
    let at = uv * vec2<f32>(tile) - 0.5;
    let p = vec2<i32>(floor(at)); let f = fract(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, vec2(0), tile - 1), 0, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1,0), vec2(0), tile - 1), 0, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(0,1), vec2(0), tile - 1), 0, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1,1), vec2(0), tile - 1), 0, 0).rgb;
    return max(mix(mix(a,b,f.x),mix(c,d,f.x),f.y),vec3<f32>(0.0));
}

fn rc_probe_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if (voxel_gi.bounds_strength.y < 1.5) { return vec4<f32>(0.0); }
    let dims = vec3<f32>(textureDimensions(voxel_gi_point));
    let lanes = select(1.0, 2.0, voxel_gi.bounds_strength.z > 1.5);
    let res = vec3<f32>(dims.x / lanes, dims.y, dims.z / 6.0);
    // Lattice point i sits at origin + i * spacing, i.e. at texel centre i.
    let cell = (position + n * 8.0 - voxel_gi.origin_enabled.xyz) / voxel_gi.bounds_strength.x + 0.5;
    let stp = clamp(cell, vec3<f32>(0.5), res - vec3<f32>(0.5));
    let nn = n * n;
    let fx = select(0.0, 1.0, n.x < 0.0);
    let fy = select(2.0, 3.0, n.y < 0.0);
    let fz = select(4.0, 5.0, n.z < 0.0);
    let sx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fx * res.z) / dims, 0.0);
    let sy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fy * res.z) / dims, 0.0);
    let sz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fz * res.z) / dims, 0.0);
    let first = sx * nn.x + sy * nn.y + sz * nn.z;
    if lanes < 1.5 { return first; }
    let offset = vec3<f32>(0.5, 0.0, 0.0);
    let dx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fx * res.z) / dims + offset, 0.0);
    let dy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fy * res.z) / dims + offset, 0.0);
    let dz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fz * res.z) / dims + offset, 0.0);
    let second = dx * nn.x + dy * nn.y + dz * nn.z;
    let sum = select(vec3<f32>(0.0), first.rgb / max(first.a, 0.05), first.a > 0.05)
        + select(vec3<f32>(0.0), second.rgb / max(second.a, 0.05), second.a > 0.05);
    return vec4<f32>(sum, select(0.0, 1.0, max(first.a, second.a) > 0.05));
}

fn rc_probe_covers(input: VertexOut) -> bool {
    return rc_probe_irradiance(input.world_position, normalize(input.world_normal)).a > 0.05;
}

fn rc_receiver_covered(input: VertexOut) -> bool {
    if (!ENABLE_VOXEL_GI || camera.render_flags.x != 0u || voxel_gi.origin_enabled.w < 0.5) {
        return false;
    }
    if (voxel_gi.origin_enabled.w > 4.5) {
        let c = input.sky_dir_ao.xyz;
        let dims = vec3<f32>(textureDimensions(voxel_gi_point));
        let page = round(c.z);
        return !(page < 1.0 || page > dims.z || abs(c.z - page) > 0.001 || input.shell_kind != 0u
            || any(c.xy < vec2<f32>(0.0)) || any(c.xy > dims.xy));
    }
    if (voxel_gi.origin_enabled.w > 3.5) {
        if voxel_gi.bounds_strength.z < 0.0 { return false; } // dynamic-only GI does not replace world ambient
        let lm = input.lightmap_uv;
        let atlas = !(any(lm < vec2<f32>(0.0)) || any(lm > vec2<f32>(1.0))
            || all(textureDimensions(gi_atlas_texture) == vec2<u32>(1u))
            || !lightmapped_shadow_receiver(input));
        return atlas || (input.shell_kind == 0u && rc_probe_covers(input));
    }
    return voxel_gi.origin_enabled.w > 1.5;
}

fn live_gi_indirect(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> vec3<f32> {
    if (!ENABLE_VOXEL_GI
        || camera.render_flags.x != 0u
        || voxel_gi.origin_enabled.w < 1.5) {
        return vec3<f32>(0.0);
    }

    var n = normalize(input.world_normal);
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if (ENABLE_PBR) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        n = surface.n;
        if ((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u) {
            diffuse_weight = 1.0 - surface.metallic;
            ambient_occlusion = surface.ao;
        }
    }
    // Material texture-space resolve (mode 5). Chart addresses come from
    // unwrapped BASE material UVs, never from authored BSP lightmap UVs.
    // A 3D slice is sampled at its exact center: hardware bilinear XY, no
    // mixing across pages. Each chart has the bake rasterizer's own gutters.
    if (voxel_gi.origin_enabled.w > 4.5) {
        let c=input.sky_dir_ao.xyz;
        let dims=vec3<f32>(textureDimensions(voxel_gi_point));
        let page=round(c.z);
        if (page<1.0 || page>dims.z || abs(c.z-page)>0.001 || input.shell_kind!=0u
            || any(c.xy<vec2<f32>(0.0)) || any(c.xy>dims.xy)) {return vec3<f32>(0.0);}
        let coord=vec3<f32>(c.xy/dims.xy,(page-0.5)/dims.z);
        let incoming=max(textureSampleLevel(voxel_gi_point,static_lightgrid_sampler,coord,0.0).rgb,vec3<f32>(0.0));
        return incoming*albedo*diffuse_weight*ambient_occlusion*(voxel_gi.bounds_strength.w/3.141592653589793);
    }
    // Surfel surface-space resolve (mode 4). Slot 34 is a native BSP page
    // with physical diffuse irradiance. Missing/inline pages bind the 1x1
    // white fallback, which MUST NOT be interpreted as illumination.
    if (voxel_gi.origin_enabled.w > 3.5) {
        let lm = input.lightmap_uv;
        if (any(lm < vec2<f32>(0.0)) || any(lm > vec2<f32>(1.0))
            || all(textureDimensions(gi_atlas_texture)==vec2<u32>(1u))
            || !lightmapped_shadow_receiver(input)) {
            // No lightmap texel (vertex-lit props, misc_models): read the
            // same surfel cache through the world-space probe grid.
            if (input.shell_kind != 0u) { return vec3<f32>(0.0); }
            let probe = rc_probe_irradiance(input.world_position, n);
            if (probe.a <= 0.05) { return vec3<f32>(0.0); }
            return probe.rgb / probe.a * albedo * diffuse_weight * ambient_occlusion
                * (voxel_gi.bounds_strength.w / 3.141592653589793);
        }
        return surfel_atlas_layer(lm) * albedo * diffuse_weight * ambient_occlusion
            * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    // RC lightmap bake (mode 3, radiance_cascades/rnm_bake.wgsl): the page's
    // slot-34 layers hold flat irradiance and the three Source bump-basis
    // irradiances. Normal-mapped materials blend the basis layers exactly as
    // Source LightmappedGeneric (lightmappedgeneric_ps2_3_x.h: clamped dots
    // with the basis, squared, normalized by their sum); others use the flat
    // layer, as Source's unbumped lightmaps do.
    if (voxel_gi.origin_enabled.w > 2.5) {
        let lm = input.lightmap_uv;
        if (lm.x < 0.0 || all(textureDimensions(gi_atlas_texture) == vec2<u32>(1u))) { return vec3<f32>(0.0); }
        var incoming = rnm_layer(lm, 0);
        if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u) {
            let frame = live_gi_rnm_frame(normalize(input.world_normal));
            var dp = vec3<f32>(saturate(dot(n, frame * LIVE_GI_RNM_BASIS[0])),
                saturate(dot(n, frame * LIVE_GI_RNM_BASIS[1])), saturate(dot(n, frame * LIVE_GI_RNM_BASIS[2])));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if (sum > 1e-5) {
                incoming = (dp.x * rnm_layer(lm, 1) + dp.y * rnm_layer(lm, 2) + dp.z * rnm_layer(lm, 3)) / sum;
            }
        }
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    // RC uses the two optional GI slots as screen-space one-slice images
    // (not voxel probes). Check the reconstructed receiver against this
    // material fragment to reject different-depth, displaced and portal hits.
    if (voxel_gi.origin_enabled.w > 1.5) {
        let size = textureDimensions(voxel_gi_point);
        let pixel = vec2<u32>(input.clip_position.xy);
        if (any(pixel >= size.xy)) { return vec3<f32>(0.0); }
        let coord = vec3<i32>(vec2<i32>(pixel), 0);
        let relative = textureLoad(voxel_gi_area, coord, 0);
        let current = input.world_position - camera.camera_pos_time.xyz;
        // Two half-float ULPs at distance, plus a small raster tolerance.
        if (relative.w < 0.5 || distance(relative.xyz, current) > max(1.0, length(current) * 0.002)) {
            return vec3<f32>(0.0);
        }
        let incoming = max(textureLoad(voxel_gi_point, coord, 0).rgb, vec3<f32>(0.0));
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    return vec3<f32>(0.0);
}
