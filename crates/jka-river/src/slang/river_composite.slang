// Port: UE 5.8.1 SingleLayerWaterComposite.usf, legacy GBuffer path, above
// water, no separated main light, no reflection captures. Copyright Epic Games,
// Inc. All Rights Reserved. Rerasterizing the identical material replaces UE's
// GBuffer read. Active map/Blue Water sky replaces Unreal's skylight resource.
// SSR is SSRTReflections.usf quality 2 (one mirror ray, 16 steps) and
// SSRTRayCast.ush, with current scene color and fixed frame-0 jitter instead
// of previous-frame color/reprojection. No temporal history or denoiser.

[[vk::binding(0, 5)]] Texture2D<float4> river_sky_rt : register(t0, space5);

[[vk::binding(1, 5)]] Texture2D<float4> river_sky_bk : register(t1, space5);

[[vk::binding(2, 5)]] Texture2D<float4> river_sky_lf : register(t2, space5);

[[vk::binding(3, 5)]] Texture2D<float4> river_sky_ft : register(t3, space5);

[[vk::binding(4, 5)]] Texture2D<float4> river_sky_up : register(t4, space5);

[[vk::binding(5, 5)]] Texture2D<float4> river_sky_dn : register(t5, space5);

[[vk::binding(6, 5)]] SamplerState river_sky_sampler : register(s6, space5);

// JKA's existing sky-face orientation and mip adapter, in river Z-up axes.
float2 river_sky_uv(float x, float y) {
    return clamp(float2(0.5*x+0.5,0.5-0.5*y),float2(0.001),float2(0.999));
}

float3 river_map_radiance(float3 d, float roughness) {
    let a=abs(d);
    let lod=roughness*float(textureNumLevels(river_sky_rt)-1u);
    if (a.x>=a.y&&a.x>=a.z) {
        if (d.x>=0.0) {return textureSampleLevel(river_sky_rt,river_sky_sampler,river_sky_uv(-d.y/a.x,d.z/a.x),lod).rgb;}
        return textureSampleLevel(river_sky_lf,river_sky_sampler,river_sky_uv(d.y/a.x,d.z/a.x),lod).rgb;
    }
    if (a.y>=a.x&&a.y>=a.z) {
        if (d.y>=0.0) {return textureSampleLevel(river_sky_bk,river_sky_sampler,river_sky_uv(d.x/a.y,d.z/a.y),lod).rgb;}
        return textureSampleLevel(river_sky_ft,river_sky_sampler,river_sky_uv(-d.x/a.y,d.z/a.y),lod).rgb;
    }
    if (d.z>=0.0) {return textureSampleLevel(river_sky_up,river_sky_sampler,river_sky_uv(-d.y/a.z,-d.x/a.z),lod).rgb;}
    return textureSampleLevel(river_sky_dn,river_sky_sampler,river_sky_uv(-d.y/a.z,d.x/a.z),lod).rgb;
}

// SingleLayerWaterComposite.usf: SSR over environment, EnvBRDF and shoreline
// fade, Src=One/Dst=SrcAlpha. Above water TransmittanceToScene is exactly one.
[shader("fragment")]
float4 fs_composite(RiverOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    if (input.eye_water.z > 0.5) { discard; }
    let eye = river_view.eye.xyz;
    let pixel_depth = dot(input.world - eye, river_view.forward.xyz);

    let slope = max(abs(ddx_fine(pixel_depth)), abs(ddy_fine(pixel_depth)));



    let fluid = river_live_field(sim_grid, input.uv);
    let masks = river_surface_masks(river_edge_depth(sim_grid, input.uv, fluid.y), 1.0, input.uv, float2(textureDimensions(sim_grid, 0)), 1.0, pixel_depth, 3.0e38);



    let ninja_on = body.origin.w > 0.5;
    let foam = djk_make_RiverFoam(float3(0.0, 0.0, 1.0), 0.0, 0.0, 0.0, 0.0, float3(0.0));

    var graph_normal = river_window_graph_normal(input, foam, masks.simulation_mask);

    river_ninja = djk_make_RiverNinjaSurface(0.0, float3(0.0, 0.0, 1.0), float3(0.0), 0.0, 0.0, 0.0, 1.0);
    if (ninja_on) {
        river_ninja = ninja_river_shade(input.uv, input.world, eye, pixel_depth, river_view.right.w, djk_select(-1.0, 1.0, front));
        graph_normal = river_ninja_world_normal(graph_normal, river_ninja.normal);
    }
    if (masks.material_mask < 0.3333 || (ninja_on && river_view.ninja_debug.x == 5u)) {
        discard;
    }
    let reflection = river_composite_pass(input.clip, input.world, front, graph_normal, foam, pixel_depth, slope);
    if (reflection.a == 0.0) { discard; }
    return reflection;
}

// SingleLayerWaterComposite after the material graph, shared by the camera
// window (fs_composite) and the water-mesh quadtree tiles (fs_composite_far).
float4 river_composite_pass(float4 clip, float3 world, bool front, float3 graph_normal, RiverFoam foam, float pixel_depth, float slope) {
    let eye = river_view.eye.xyz;

    let two_sided_sign = djk_select(-1.0, 1.0, front);
    let n = graph_normal * two_sided_sign;
    let v = normalize(eye - world);
    let n_dot_v = dot(n, v);
    let p = river_slw_parameters();
    let surface = river_slw_surface(p, n_dot_v, two_sided_sign, pixel_depth);

    var attributes = river_foam_attributes(
    djk_make_RiverFoamAttributes(surface.base_color, surface.roughness, surface.specular, surface.opacity), foam, river_foam_settings());
    if (river_ninja.enabled > 0.5) {
        attributes = river_ninja_attributes(n_dot_v, p.fresnel.x);
    }





    let size=float2(textureDimensions(scene_depth));
    let uv=clamp(clip.xy/size,0.55/size,(size-0.55)/size);
    let behind=river_gather_behind(uv,size,pixel_depth,slope);
    let delta_depth=behind.scene_depth-pixel_depth;

    if (delta_depth<=0.0) {return float4(0.0);}
    let roughness=attributes.roughness;
    let mirror=reflect(-v,n);
    let a=roughness*roughness;
    let off_peak=lerp(n,mirror,(1.0-a)*(sqrt(1.0-a)+a));
    var environment=river_map_radiance(off_peak,roughness);
    if (river_view.sun_illuminance.w>0.5) {
        environment=env_radiance(env_map,env_sampler,env,river_slw_render_vector(off_peak),roughness);
    }
    let ssr=river_ssr(world,mirror,pixel_depth,roughness,clip.xy);
    let reflected=ssr.rgb+environment*(1.0-ssr.a);
    let gf=textureSampleLevel(preintegrated_gf,gf_sampler,float2(max(0.0,n_dot_v),roughness),0.0).rg;
    let brdf=river_slw_env_brdf(float3(0.08*attributes.specular),gf);
    return float4(reflected*brdf*clamp(delta_depth*0.02,0.0,1.0),1.0);
}
