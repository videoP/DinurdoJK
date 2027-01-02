// BSP surface family. Route selectors are resolved by build-time composition,
// not by Slang or GPU execution. Keep the existing arithmetic and ordering.
// Private-only code is injected from the Ninja repository, never stored here.
#include "weather_light.slang"
#include "weather_glass.slang"
#include "seabed.slang"
#include "deep_snow.slang"

static const uint MATERIAL_FLAG_RAIN_GLASS = 0x00004000u;
[[vk::binding(38, 3)]] Texture2D<float4> wall_rain_tile : register(t38, space3);
[[vk::binding(41, 3)]] Texture2D<float4> rain_surface_map : register(t41, space3);

// Match finalize_puddle_film's saturation and grazing falloff on the actual
// receiver. Keep the post version for SSR, which uses its mask for blending.
float3 weather_finish_film(float3 color, float3 world, float puddle) {
    let water = smoothstep(0.04, 0.78, puddle);
    let luma = dot(color, float3(0.2126, 0.7152, 0.0722));
    let wet = max(lerp(float3(luma), color, 1.045), float3(0.0)) * 0.80;
    let view_y = abs(normalize(camera.camera_pos_time.xyz - world).y);
    return lerp(color, wet, water * lerp(0.60, 0.96, view_y));
}

// RG stays fixed on the wall. BA slides down the projected gravity axis.
// Use the existing wet film for shelter, distance fade and intensity.
float2 tiled_wall_rain(float3 world, float3 normal, float wetness) {
    let dx = ddx(world);
    let dy = ddy(world);
    let footprint = max(dot(dx, dx), dot(dy, dy));
    if (wetness <= 0.001 || footprint >= 8.0) return float2(0.0);
    let n = normal / max(length(normal), 0.0001);
    if (n.y <= -0.45 || n.y >= 0.9 || dot(n.xz, n.xz) < 0.001) return float2(0.0);
    let across = normalize(float3(n.z, 0.0, -n.x));
    let down = cross(across, n);
    let uv = float2(dot(world, across), dot(world, down)) / 32.0;
    // 256 texels across 32 world units. Explicit LOD keeps the early outs safe.
    let lod = 0.5 * log2(max(1.0, footprint * 64.0));
    let scroll = float2(0.0, weather_surface.puddle.y * (10.0 / 32.0));
    let beads = wall_rain_tile.SampleLevel(detail_sampler, uv, lod).rg;
    let flow = wall_rain_tile.SampleLevel(detail_sampler, uv - scroll, lod).ba;
    let flat = float2(128.0 / 255.0);
    let slopes = (beads - flat) + (flow - flat) * smoothstep(0.0, 0.65, weather_surface.puddle.z);
    return slopes * (2.5 * wetness * (1.0 - smoothstep(0.55, 0.9, n.y)));
}

// Weather light on world surfaces: for the light no bake holds yet (weather_light.slang).
// weather_surface.wind.z: 0 off, else 1 + the sky contribution + 2 * flags (surface_weather_light_flags).
// occlusion_size.w: sky color RGB8, then the part of the sun the weather takes in 1/64 (0 with
// relighting on, whose sun arrives dimmed). Inputs are the active sun and sky color resolvers.
bool surface_weather_light_active() {
    return weather_surface.wind.z > 0.5;
}

// 1: lightmaps with a share page hold the weather light already. 2: relit vertex colors do.
uint surface_weather_light_flags() {
    return uint(max(weather_surface.wind.z - 0.5, 0.0) * 0.5);
}

bool surface_weather_light_in_lightmap(VertexOut input) {
    if ((surface_weather_light_flags() & 1u) == 0u || input.lightmap_uv.x < 0.0) { return false; }
    uint width, height;
    weather_light_sky_share.GetDimensions(width, height);
    return width > 1u;
}

// The receivers of vertex_sky, as light_bsp_surface's cached_vertex picks them.
bool surface_weather_light_in_vertex(VertexOut input) {
    return (surface_weather_light_flags() & 2u) != 0u
        && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)
        && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u
        && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
}

// Luminance-normalized hue; neutral for black or missing colors.
float3 snow_light_sky_hue() {
    let packed = weather_surface.occlusion_size.w;
    let sky = float3(float(packed & 255u), float((packed >> 8u) & 255u), float((packed >> 16u) & 255u)) / 255.0;
    let y = weather_light_luminance(sky);
    return djk_select(float3(1.0), sky / max(y, 1e-4), y > 1e-4);
}

// Part of the surface's light that goes with its sun.
float snow_light_sun_loss(VertexOut input, float3 normal) {
    let cut = float(weather_surface.occlusion_size.w >> 24u) / 64.0;
    if (cut <= 0.0) { return 0.0; }
    let travel = weather_surface.sun_direction.xyz;
    if (travel.y >= 0.0 || weather_surface.sun_direction.w <= 0.0
        || dot(travel, travel) < 1e-6) { return 0.0; }
    let facing = max(dot(normalize(normal), -normalize(travel)), 0.0);
    var visibility = 1.0;
    if ((ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5)) {
        visibility = weather_light_luminance(sun_shadow_transmission(input, normal));
    }
    return cut * facing * visibility;
}

// Share of the surface's own light that comes from the sky: the traced lightmap
// page (weather_light_sky.rs), or, for light without one (vertex-lit, moving brushes,
// a page still tracing), whether the weather column over it is open.
float surface_weather_light_share(VertexOut input) {
    let contribution = clamp(weather_surface.wind.z - 1.0 - 2.0 * float(surface_weather_light_flags()), 0.0, 1.0);
    if (contribution <= 0.0) { return 1.0; }
    var share = 1.0;
    uint width, height;
    weather_light_sky_share.GetDimensions(width, height);
    if (width > 1u && input.lightmap_uv.x >= 0.0) {
        share = weather_light_sky_share.SampleLevel(lightmap_sampler, input.lightmap_uv, 0.0).r;
    } else if (weather_surface.occlusion_size.z != 0u) {
        // A wall stands on the edge of its own cover: ask for the column it faces.
        let n = normalize(input.world_normal);
        share = weather_sample_field(weather_occlusion_height,
            input.world_position + float3(n.x, 0.0, n.z) * 24.0,
            weather_surface.occlusion_uv.xy, weather_surface.occlusion_uv.zw, 1.0).exposure;
    }
    return lerp(1.0, clamp(share, 0.0, 1.0), contribution);
}

// Light the sky does not reach (rooms) stays as the map has it.
float3 surface_weather_light(VertexOut input, float3 normal, float3 light) {
    let share = surface_weather_light_share(input);
    if (share <= 0.0) { return light; }
    return weather_light_tint(light, snow_light_sky_hue(), share, snow_light_sun_loss(input, normal));
}

// Weather snow ground (r_snowGround). MI_Snow_Composite is DefaultLit; UE
// blends its attributes with the second layer (BlendMaterialAttributes) and
// shades once. Here the map material is that layer: albedo, normal and
// roughness arrive blended by cover, and the result is shaded with the
// renderer's rend2 baked-light model (deluxe, else BSP light-grid direction;
// rend2 diffuse factor and GGX lobe), independent of r_pbr. UE dielectric
// F0 = 0.08 * Specular, weighted by the snow layer; Emissive is unlit.
// `lit` is the lightmapped diffuse; cover 0 leaves it unchanged.
float3 ninja_snow_ground_light(VertexOut input, float3 geometric_normal, NinjaSnowShading snow,
    float3 lit_diffuse, float3 lightmap_color, WeatherSurfaceResponse weather) {
    let geometric_n = normalize(geometric_normal);
    var l = geometric_n;
    var deluxe_sample = float4(0.0);
    if ((input.lightmap_uv.x >= 0.0 && pbr_settings.deluxe.x > 0.5)) {
        deluxe_sample = textureSampleLevel(deluxemap_texture, lightmap_sampler, input.lightmap_uv, 0.0);
    }
    let jka_direction = deluxe_sample.rgb * 2.0 - float3(1.0);
    let renderer_direction = float3(jka_direction.x, jka_direction.z, -jka_direction.y);
    if ((pbr_settings.deluxe.x > 0.5 && deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5)) {
        l = normalize(renderer_direction);
    } else if ((static_lightgrid.origin_enabled.w > 0.5)) {
        let jka_position = float3(input.world_position.x, -input.world_position.z, input.world_position.y);
        let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
            static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
        let encoded_direction = textureSampleLevel(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
        if ((encoded_direction.a > 0.0)) {
            // Not pbr_lightgrid_direction: it drops a light under N.L 0.2, where the rend2
            // factor is at its highest, and a round top shows the cut. Raise a low light to
            // N.L 0.5 along its own heading, and fade the heading out behind the surface.
            let grid = encoded_direction.rgb * 2.0 - float3(1.0);
            if ((dot(grid, grid) > 1e-5)) {
                let grid_l = normalize(grid);
                let facing = dot(grid_l, geometric_n);
                let heading = grid_l - geometric_n * facing;
                let raised = max(facing, 0.5);
                l = normalize(geometric_n * raised + heading * (sqrt(max(1.0 - raised * raised, 0.0))
                    * smoothstep(-0.6, 0.0, facing) / max(length(heading), 1e-4)));
            }
        }
    }
    PbrSurface surface = (PbrSurface)0;
    surface.geometric_n = geometric_n;
    surface.n = normalize(snow.normal);
    surface.specular_n = weather_reflection_normal(surface.n, weather);
    surface.v = normalize(camera.camera_pos_time.xyz - input.world_position);
    surface.roughness = weather_wet_roughness(snow.roughness, weather);
    surface.metallic = 0.0;
    surface.ao = 1.0;
    surface.f0 = float3(0.08 * snow.specular * snow.cover);
    surface.baked_f0 = surface.f0;
    StaticPbrLighting initial = (StaticPbrLighting)0;
    initial.diffuse_factor = float3(1.0);
    initial.ibl_radiance = lightmap_color;
    let lit = evaluate_baked_pbr_value(initial, surface, l, lightmap_color, 1.0, true, false);
    return lit_diffuse * lit.diffuse_factor + lit.specular + snow.emissive * snow.cover;
}

// Meltwater on the snow ground (r_snowMelt 2), shaded as the rain puddles. `melt.x` is
// MeltTheSnow's added smoothness (weather_snow_melt), so the water is its glossy band;
// `melt.yz` is the slope of that band's raised edge.
WeatherSurfaceResponse snow_melt_water(float3 world, float3 normal, float3 melt, WeatherSurfaceResponse weather) {
    let coverage = smoothstep(0.10, 0.45, melt.x) * smoothstep(0.75, 0.95, normalize(normal).y);
    var result = weather;
    if (coverage > max(weather.puddle, 0.001)) {
        let detail = weather_surface.look.z
            * (1.0 - smoothstep(1200.0, 2800.0, distance(world, camera.camera_pos_time.xyz)));
        let gradient = weather_water_gradient(world.xz, camera.camera_pos_time.w, 0.0, weather_surface.wind.xy, detail)
            * (0.35 * melt.x);
        result.water_normal = normalize(weather_water_normal(gradient, lerp(0.07, 0.11, detail)) + float3(melt.y, 0.0, melt.z));
        result.puddle = coverage;
        result.depth = melt.x;
    }
    result.wetness = max(result.wetness, max(0.8 * melt.x, 0.96 * coverage));
    return result;
}

// @djk-if enhanced
float4 shade_surface(VertexOut vertex, bool front) {
// @djk-else
float4 shade_surface(VertexOut vertex) {
// @djk-endif
    var input = vertex;
    twPrepare(input.world_position);
// @djk-if lean
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
// @djk-endif
    let deep_snow_ground = ENABLE_DEEP_SNOW && deep_snow_material(material_flags_w());
    DeepSnowShading deep_snow = (DeepSnowShading)0;
    NinjaSnowShading ready_snow = (NinjaSnowShading)0;
    var drift = float2(0.0);
    if (ENABLE_DEEP_SNOW) {
        let on_grid = deep_snow_flagged(material_flags_w()) && vertex.shell_kind != 0u;
        var gone = false;
        var top = vertex.world_position.y;
        var bare = float3(0.0);
        if (on_grid) { gone = !deep_snow_surface(vertex, top, bare); } else {
            gone = deep_snow_hidden(vertex.world_position, material_flags_w(), !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u);
        }
        let across = ddx(vertex.world_position) / deep_snow_params.window.w;
        let down = ddy(vertex.world_position) / deep_snow_params.window.w;
        if (gone) { discard; }
        input = vertex;
        // r_deepSnowMaterial 1: Fluid Ninja's drifts lie in the snow's own light instead of being lit once more.
        if (ENABLE_SNOW_BAKED && deep_snow_ground) {
            let mesh = normalize(vertex.world_normal);
            ready_snow = ninja_snow_material(vertex.world_position, mesh, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
            drift = snow_slope(ready_snow.normal) - snow_slope(mesh);
        }
        deep_snow = deep_snow_shading(vertex.world_position, across, down, vertex.world_normal, bare, drift, deep_snow_ground);
        // Its light already knows the tracks' slopes, so the snow's own relief is weighed against them.
        if (deep_snow_ground) { input.world_normal = deep_snow.normal; vertex.world_normal = deep_snow.normal; }
        // Shadow maps and traced shadows know the map's mesh, which lies over every track. What a track shades itself is
        // in its own light.
        if (on_grid) { input.world_position.y = max(input.world_position.y, top + 2.0); }
    }
    // Classic render flags and snow material preparation.
    let classic_flags = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    // r_lightmap shows the lighting this frame uses (relit lightmap, GI and
    // lamps) on white: relighting ignores the lightmap-only bit, while
    // fullbright and vertex light still bypass it.
    let relight_flags = classic_flags & ~CLASSIC_LIGHTMAP_ONLY;
    let weather_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags())
        // Only the deep snow asked for Fluid Ninja's: walls of snow or ice keep the map's picture, not its rock.
        && (deep_snow_ground || surface_deformation.snowflow_params2.w < 0.5 || vertex.world_normal.y > 0.5);
    // Only the generated wall-snow mesh carries a negative AO value.
    // Restore neutral baked AO and attenuate just its snow layer once.
    let wall_snow = ENABLE_SURFACE_DEFORMATION && input.sky_dir_ao.w < -0.5;
    if (wall_snow) { input.sky_dir_ao.w = 1.0; }
    var snow = djk_make_NinjaSnowShading(float3(1.0), input.world_normal, 1.0);
    var melt_tint = float3(1.0);
    if ((weather_snow)) {
        if (ENABLE_SNOW_BAKED && deep_snow_ground) {
            snow = ready_snow;
            snow.normal = input.world_normal;
        } else {
            snow = ninja_snow_material(vertex.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        }
        if (wall_snow && classic_flags == 0u) {
            snow.color *= clamp(2.0 + vertex.sky_dir_ao.w, 0.8, 1.0);
        }
        input.world_normal = snow.normal;
    }
    // Where a blade has melted deep snow down to the ground that shows, as under flat snow.
    if (ENABLE_DEEP_SNOW && deep_snow_ground && deep_snow.melt.x > 0.0 && classic_flags == 0u) {
        let melt = deep_snow.melt;
        let water = deep_snow_params.map.w;
        snow.cover *= 1.0 - melt.x;
        snow.layer *= 1.0 - melt.x;
        // MeltTheSnow's blue, as in ninja_snow_material.
        melt_tint = lerp(float3(1.0), float3(0.607, 0.787, 1.0), melt.y * water);
        snow.color *= melt_tint;
        snow.melt_water = float3(melt.z * water, 0.0, 0.0);
    }
    // Snow weather's flat snow catches the sun like deep snow does. Its $lightmap stage may be a separate one.
    var flat_snow = 0.0;
    if (ENABLE_SURFACE_DEFORMATION) {
        let dx = ddx(vertex.world_position);
        let dy = ddy(vertex.world_position);
        if (weather_surface.snow_look.w > 0.0 && !deep_snow_ground && classic_flags == 0u) {
            if (is_authored_snow(material_flags_w())) {
                flat_snow = weather_snow || (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u ? 1.0 : 0.0;
            } else if (weather_snow) { flat_snow = snow.cover; }
            if (flat_snow > 0.0) {
                deep_snow = flat_snow_shading(vertex.world_position, vertex.world_normal,
                    ENABLE_SNOW_CRUST ? input.world_normal : vertex.world_normal, dx, dy, flat_snow);
                if (ENABLE_SNOW_CRUST) {
                    input.world_normal = normalize(lerp(input.world_normal, deep_snow.normal, flat_snow));
                    snow.normal = input.world_normal;
                }
            }
        }
    }
    let sunlit_snow = deep_snow_ground || flat_snow > 0.0;
    // The promoted ocean's seabed is a ground layer like the weather snow, and is lit the same way.
    let seabed = ENABLE_SEABED && !classic_lightmap_only &&
        seabed_receiver_active(material_flags_w(), material_tc_gen(), material_flags());
    if ((seabed)) {
        if ((!weather_snow)) { snow.layer = 0.0; }
        // The last mip: the map texture's average color.
        let ground = base_texel_linear(textureSampleLevel(base_texture, base_sampler, vertex.uv, 16.0)).rgb;
        snow = seabed_over(snow, seabed_surface(vertex.world_position, vertex.world_normal, ground));
        input.world_normal = snow.normal;
    }
    let ninja_snow = weather_snow || seabed;
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
// @djk-if enhanced
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
// @djk-endif
    // Authored stage color, RGB/alpha generators and baked sky overlay.
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    // r_snowWeatherLight: opaque vertex-lit stages take the weather light too.
    let vertex_weather_light = (material_flags() & (MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)
        && classic_flags == 0u && surface_weather_light_active() && !surface_weather_light_in_vertex(input);
    if ((vertex_weather_light)) {
        stage_color = float4(surface_weather_light(input, input.world_normal, stage_color.rgb), stage_color.a);
    }
    if (sunlit_snow && classic_flags == 0u
        && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) {
        snow_take_light(deep_snow, input.color.rgb);
        stage_color.rgb = deep_snow_baked(deep_snow, stage_color.rgb);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
// @djk-if enhanced
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
// @djk-endif
// @djk-if lean
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
// @djk-endif
    // Planar reflection admission and debug visualization.
    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;
    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if ((ENABLE_PLANAR_DEBUG)) {
        planar_debug_mode = uint(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if ((ENABLE_PLANAR_REFLECTIONS)) {
        planar_slot = planar_slot_for_surface(input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;
    if ((planar_debug_mode == 1u && planar_debug_surface)) {
        let candidate_color = djk_select(
            float3(1.0, 0.45, 0.05),
            float3(0.05, 0.85, 1.0),
            authored_planar
        );
        return float4(candidate_color, 1.0);
    }
    if ((planar_debug_mode == 2u && planar_debug_surface)) {
        let selection_color = djk_select(
            float3(0.95, 0.05, 0.08),
            float3(0.05, 1.0, 0.18),
            selected_plane
        );
        return float4(selection_color, 1.0);
    }
    // Determine which PBR consumers need the material and tangent frame.
    let has_pbr_maps = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    let has_pbr_brdf_map = ninja_snow || has_pbr_maps;
    // Baked light: the map's own PBR material, or authored snow (cover 0, layer 1).
    // Weather snow/sand is lit by ninja_snow_ground_light, the same with r_pbr on or off.
    let has_baked_pbr = has_pbr_maps || (ninja_snow && snow.cover <= 0.0 && snow.layer > 0.0);
    let static_pbr_path = ENABLE_DELUXE
        && has_baked_pbr
        && classic_flags == 0u
        && (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) || vertex_baked_pbr);
    let reflection_pbr_path = (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u;
    let gi_pbr_path = (ENABLE_VOXEL_GI || ENABLE_CACHED_WORLD_GI) && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
    let irradiance_pbr_path = ENABLE_IRRADIANCE_VOLUME
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || irradiance_pbr_path || dynamic_pbr_path);
    // Material texture evaluation, wake distortion and detail texture.
    let wake_slope = vanilla_wake_slope(input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    input.world_normal = vanilla_wake_normal(input.world_normal, wake_slope);
    var shared_frame = float3x3(
        float3(1.0, 0.0, 0.0),
        float3(0.0, 1.0, 0.0),
        float3(0.0, 0.0, 1.0)
    );
    let needs_shared_frame = (ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u)
        || (needs_pbr_surface && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u);
    if ((PBR_SHARED_TANGENT_FRAME && needs_shared_frame)) {
        shared_frame = cotangent_frame(input);
    }
// @djk-if enhanced
    let surface_uv = vanilla_wake_uv(parallax_uv(input, shared_frame), wake_slope);
// @djk-else
    var surface_uv = input.uv;
    if ((ENABLE_POM)) {
        surface_uv = parallax_uv(input, shared_frame);
    }
    surface_uv = vanilla_wake_uv(surface_uv, wake_slope);
// @djk-endif
    var source_sample = textureSample(base_texture, base_sampler, surface_uv);
    if ((ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u)) {
        var detail_weight = 1.0;
        if ((pbr_settings.deluxe.z > 0.5)) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = input.world_position - camera.camera_pos_time.xyz;
            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }
        if ((detail_weight > 0.0)) {
            let detail_linear = textureSample(
                detail_texture,
                detail_sampler,
                surface_uv * 8.0
            ).rgb;
            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, float3(0.0)), float3(1.0 / 2.4)) - 0.055;
            let detail_encoded = djk_select(lo, hi, detail_linear > float3(0.0031308));
            let detail_factor = detail_encoded * 2.0;
            let faded_detail_factor = lerp(float3(1.0), detail_factor, detail_weight);
            source_sample = float4(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }
    var authored_portal_sample = float4(0.0);
    var authored_portal_sampled = false;
    if ((planar_candidate && selected_plane)) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if ((debug_raw)) {
            return float4(reflected.rgb, 1.0);
        }
        if ((promoted_environment)) {
            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = djk_select(
                float3(1.0),
                source_sample.rgb,
                blended_environment
            );
            source_sample = float4(reflected.rgb * response, source_sample.a);
        } else if ((authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u)) {
            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if (((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface)) {
        return float4(0.95, 0.05, 0.75, 1.0);
    }
    let explicit_lightmap_flux = source_sample.a;
    if ((explicit_lightmap_stage)) { source_sample.a = 1.0; }
    if ((explicit_lightmap_stage)) {
        if ((classic_fullbright || (classic_vertex_light && classic_lightmap_only))) {
            source_sample = float4(1.0);
        } else if ((classic_vertex_light)) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }
    if ((classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        if ((opaque_stage)) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }
    let relight_explicit = ENABLE_BAKED_SUN_RELIGHT && relight_flags == 0u
        && explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
    // This shader also runs without relighting, for lamp shadows alone. Vertex-lit
    // stages then keep their authored (display-space) product and only take the shadow.
    let relighting_on = ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u;
    let relight_vertex_overlay = relighting_on && relight_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_VERTEX_OVERLAY) != 0u && !explicit_lightmap_stage;
    let relight_vertex_lit = (ENABLE_BAKED_SUN_RELIGHT && relight_flags == 0u
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u
        && !explicit_lightmap_stage) || relight_vertex_overlay;
    // Vertex lighting as r_lightmap shows it: relit when relighting ran.
    var vertex_lighting_view = input.color.rgb;
    if ((relight_explicit || relight_vertex_lit)) {
        let baked = light_bsp_surface(djk_select(input.color.rgb, source_sample.rgb, relight_explicit),
            djk_select(0.0, explicit_lightmap_flux, relight_explicit), input);
        if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
            return float4(baked, djk_select(stage_color.a, source_sample.a, relight_explicit));
        }
        if ((relight_explicit)) {
            source_sample = float4(baked, djk_select(source_sample.a, 1.0, input.baked_sun_fit.z == 4.0 || composed_lightmap_receiver(input)));
        } else {
            stage_color = float4(djk_select(stage_color.rgb * (baked / max(input.color.rgb, float3(1e-4))),
                material.color.rgb * baked, relighting_on), stage_color.a);
            vertex_lighting_view = baked;
        }
    }
    // Water: authored light only; explicit/vertex relight is handled in light_bsp_surface.
    if (ENABLE_WATER_DIRECT && relight_flags == 0u && !relight_explicit && !relight_vertex_lit) {
        if (explicit_lightmap_stage && input.lightmap_uv.x >= 0.0) {
            source_sample.rgb *= twDirect(input.world_position, input.world_normal);
        } else if (!explicit_lightmap_stage && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)
            && (material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) == 0u && !vertex_baked_pbr) {
            let direct = twDirect(input.world_position, input.world_normal);
            stage_color.rgb *= direct;
            vertex_lighting_view *= direct;
        }
    }
    // The dive lamps add to the same light, whatever r_dynamicLights is.
    if (ENABLE_TIDEWATER_LIGHTING && relight_flags == 0u) {
        if (explicit_lightmap_stage && input.lightmap_uv.x >= 0.0) {
            source_sample.rgb += twLamp(input.world_position, input.world_normal);
        } else if (!explicit_lightmap_stage && !vertex_baked_pbr && (material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) == 0u
            && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) {
            let lamp = twLamp(input.world_position, input.world_normal);
            stage_color.rgb += lamp;
            vertex_lighting_view += lamp;
        }
    }
    // Sunlight reflected by the water below (water_caustics.slang) adds to the
    // same light: the explicit $lightmap stage or the vertex lighting.
    if (ENABLE_WATER_CAUSTICS && relight_flags == 0u) {
        let caustic_explicit = explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
        let caustic_vertex = !explicit_lightmap_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u
            && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
        if (caustic_explicit || caustic_vertex) {
            let caustic = water_caustic_light(input.world_position, input.world_normal);
            if (caustic_explicit) {
                source_sample = float4(source_sample.rgb + caustic, source_sample.a);
            } else {
                stage_color = float4(stage_color.rgb + caustic, stage_color.a);
                vertex_lighting_view += caustic;
            }
        }
    }
    if (sunlit_snow && explicit_lightmap_stage && classic_flags == 0u) { snow_take_light(deep_snow, source_sample.rgb); }
    // Weather light on a separate $lightmap stage; the implicit path takes it below.
    // Without a weather-lit lightmap copy (live world shadows) only this dims it.
    if (explicit_lightmap_stage && input.lightmap_uv.x >= 0.0 && classic_flags == 0u && !vertex_weather_light
        && surface_weather_light_active() && !surface_weather_light_in_lightmap(input)) {
        source_sample = float4(surface_weather_light(input, vertex.world_normal, source_sample.rgb), source_sample.a);
    }
    if (sunlit_snow && explicit_lightmap_stage && classic_flags == 0u) {
        source_sample.rgb = relight_explicit && relighting_on ? deep_snow_relight(deep_snow, source_sample.rgb, relit_sun_light)
            : deep_snow_baked(deep_snow, source_sample.rgb);
    }
    float4 base = (float4)0;
    if ((encoded_modulation_stage() && !(relight_vertex_lit && relighting_on))) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color;
    }
    if (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && input.lightmap_uv.x >= 0.0 && !relight_vertex_lit) {
        base = float4(base.rgb * relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal), base.a);
    }
    var snow_stage = stage_color.rgb;
    if ((ninja_snow)) {
        // Vertex-lit receivers (rgbGen vertex) carry their light in the stage
        // color; the snow layer takes it too instead of replacing it unlit.
        var lit_snow = snow;
        if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
            if ((surface_weather_light_active() && classic_flags == 0u && !vertex_weather_light && !surface_weather_light_in_vertex(input))) {
                snow_stage = surface_weather_light(input, input.world_normal, snow_stage);
            }
            lit_snow.color = snow.color * snow_stage;
        }
        base = ninja_snow_apply_albedo(base, lit_snow);
    }
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha))) {
        discard;
    }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        if ((!opaque_stage)) {
            discard;
        }
        var debug_light = float3(0.0);
        if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
            debug_light = runtime_dynamic_light_debug(input);
        }
        return float4(float3(0.035) + debug_light, base.a);
    }
// @djk-if enhanced
    var weather = weather_surface_response(input);
// @djk-else
    WeatherSurfaceResponse weather = (WeatherSurfaceResponse)0;
    if ((ENABLE_WEATHER_SURFACE)) {
        weather = weather_surface_response(input);
    }
// @djk-endif
    let rain_puddle = weather.puddle;
    if (((ENABLE_SURFACE_DEFORMATION && ninja_snow) || deep_snow_ground) && snow.melt_water.x > 0.001 && classic_flags == 0u) {
        weather = snow_melt_water(input.world_position, vertex.world_normal, snow.melt_water, weather);
    }
    let wetness = weather.wetness;
    let puddle = weather.puddle;
    var weather_debug_mode = 0u;
    if ((ENABLE_WEATHER_SURFACE)) {
        weather_debug_mode = uint(max(weather_surface.puddle.w, 0.0) + 0.5);
    }
    if ((ENABLE_WEATHER_SURFACE && !ENABLE_COMPACT_RAIN && weather_debug_mode != 0u)) {
        return float4(weather_surface_debug(input, weather, weather_debug_mode), 1.0);
    }
    // Water, slime and lava carry MATERIAL_FLAG_NO_WEATHER_GROUND in header.w.
    let rain_glass = (material_flags_w() & MATERIAL_FLAG_RAIN_GLASS) != 0u;
    // MATERIAL_FLAG_UNDER_LIGHTMAP: a separate $lightmap stage multiplies this one later.
    let under_lightmap = (material_flags_w() & 0x40000000u) != 0u;
    let rain_wall = !rain_glass && ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u || under_lightmap)
        && (material.header.w & 0x00000010u) == 0u;
    if (ENABLE_WEATHER_SURFACE && !ENABLE_COMPACT_RAIN && rain_wall && (weather_surface.occlusion_size.z & 16u) != 0u) {
        let slope = tiled_wall_rain(vertex.world_position, vertex.world_normal, wetness);
        weather.runoff_tilt += slope.x * 0.24;
        weather.runoff = max(weather.runoff, saturate(dot(slope, slope) * 1.6));
        let glint = max(-slope.y, 0.0);
        base.rgb += float3(0.74 * glint * glint);
    }
    if (((ENABLE_WEATHER_SURFACE || ENABLE_SURFACE_DEFORMATION || ENABLE_DEEP_SNOW) && wetness > 0.001)) {
        base = float4(weather_wet_albedo(base.rgb, weather) * weather_ripple_relief(weather) * weather_water_depth_tint(weather), base.a);
    }
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let raw_albedo = djk_select(albedo_texel, ninja_snow_apply_albedo(float4(albedo_texel, 1.0), snow).rgb, ninja_snow && (seabed || ninja_snow_composite_mode()));
    // r_lightmap: every added light term (GI, lamps, dlights) lands on white.
    let albedo = djk_select(djk_select(base.rgb, raw_albedo * material.color.rgb, vertex_baked_pbr),
        float3(1.0), classic_lightmap_only);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        base = float4(albedo * lighting_settings.map_ambient.rgb * twAmbient(input.world_position, input.world_normal), base.a);
    }
    // Prepare PBR state for the selected lighting paths.
    var reflection_lighting = djk_select(stage_color.rgb, stage_color.rgb * material.color.rgb, encoded_tint);
// @djk-if enhanced
    var shared_pbr = default_pbr_surface(input, albedo, weather);
// @djk-else
    PbrSurface shared_pbr = (PbrSurface)0;
    if ((ENABLE_PBR)) {
        shared_pbr = default_pbr_surface(input, albedo, weather);
    }
// @djk-endif
    if ((PBR_SHARED_MATERIAL_EVAL && needs_pbr_surface)) {
        shared_pbr = evaluate_pbr_surface(input, albedo, surface_uv, weather, shared_frame);
    }
    if ((ninja_snow && ENABLE_PBR)) {
        // input.world_normal already contains snow detail. Comparing that
        // normal to itself in rend2_baked_light_factors erases the relief.
        shared_pbr.geometric_n = normalize(vertex.world_normal);
        // Weather ground hides the material under it: a snowed-over metal is no metal.
        shared_pbr.metallic *= 1.0 - snow.cover;
        shared_pbr.ao = lerp(shared_pbr.ao, 1.0, snow.cover);
        shared_pbr.f0 = lerp(shared_pbr.f0, float3(0.08 * snow.specular), snow.cover);
        shared_pbr.baked_f0 = lerp(shared_pbr.baked_f0, float3(0.08 * snow.specular), snow.cover);
        // layer is 1 on authored snow; weather ground blends over the material.
        shared_pbr.n = normalize(lerp(shared_pbr.n, snow.normal, snow.layer));
        shared_pbr.specular_n = weather_reflection_normal(shared_pbr.n, weather);
        shared_pbr.roughness = weather_wet_roughness(lerp(shared_pbr.roughness, snow.roughness, snow.layer), weather);
    }
    if ((irradiance_pbr_path)) {
        var indirect_normal = normalize(input.world_normal);
        var diffuse_color = albedo;
        var diffuse_occlusion = 1.0;
        if ((ENABLE_PBR)) {
            let surface = pbr_surface_for_path(
                input,
                albedo,
                surface_uv,
                weather,
                shared_frame,
                shared_pbr
            );
            indirect_normal = surface.n;
            diffuse_color = diffuse_color * (1.0 - surface.metallic);
            diffuse_occlusion = surface.ao;
        }
        let probe = bevy_irradiance_volume_light(input.world_position, indirect_normal);
        base = float4(probe.irradiance * diffuse_color * diffuse_occlusion * twAmbient(input.world_position, indirect_normal), base.a);
    }
    // Authored lightmap and baked sunlight.
    // Weather ground under a separate $lightmap stage (the host flags both): shade the
    // snow here and divide by what that stage still multiplies, lerp(lightmap, 1, cover).
    let snow_before_lightmap = (ENABLE_SURFACE_DEFORMATION || ENABLE_SEABED) && ninja_snow && snow.cover > 0.0 && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_WEATHER_GROUND_OVERLAY) != 0u && input.lightmap_uv.x >= 0.0;
    if (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) || snow_before_lightmap) {
        let lightmap_sample = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if (sunlit_snow) { snow_take_light(deep_snow, lightmap_color); }
        if ((classic_fullbright)) {
            lightmap_color = float3(1.0);
        } else if ((classic_vertex_light)) {
            lightmap_color = djk_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if ((ENABLE_BAKED_SUN_RELIGHT && relight_flags == 0u
            && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u)) {
            lightmap_color = light_bsp_surface(lightmap_color, lightmap_sample.a, input);
            if (ENABLE_PBR && relighting_on) { set_relit_sun_share(lightmap_color); }
            if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
                return float4(lightmap_color, base.a);
            }
        }
        else if (ENABLE_WATER_DIRECT && relight_flags == 0u) {
            lightmap_color *= twDirect(input.world_position, input.world_normal);
        }
        if (ENABLE_TIDEWATER_LIGHTING && relight_flags == 0u) {
            lightmap_color += twLamp(input.world_position, input.world_normal);
        }
        if (ENABLE_WATER_CAUSTICS && relight_flags == 0u) {
            lightmap_color += water_caustic_light(input.world_position, input.world_normal);
        }
        let weather_light = surface_weather_light_active() && !surface_weather_light_in_lightmap(input);
        if ((weather_light && classic_flags == 0u && !snow_before_lightmap)) {
            lightmap_color = surface_weather_light(input, input.world_normal, lightmap_color);
        }
        let relit_snow = relighting_on && relight_flags == 0u && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u;
        // Flat snow before a $lightmap stage waits: that stage multiplies by the light without this.
        if (sunlit_snow && classic_flags == 0u && !(flat_snow > 0.0 && snow_before_lightmap)) {
            lightmap_color = relit_snow
                ? deep_snow_relight(deep_snow, lightmap_color, relit_sun_light) : deep_snow_baked(deep_snow, lightmap_color);
        }
        let unlit_albedo = base.rgb;
        if ((classic_lightmap_only)) {
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
        reflection_lighting = lightmap_color;
        let lit_diffuse = base.rgb;
        let baked_pbr = ENABLE_PBR && ENABLE_DELUXE && has_baked_pbr && classic_flags == 0u && !snow_before_lightmap;
        if (baked_pbr) {
            let pbr_lightmap = djk_select(lightmap_color, legacy_rgb_decode(lightmap_color), (pbr_settings.values.w & 2u) != 0u);
            let baked = static_baked_pbr(input, albedo, surface_uv, pbr_lightmap, weather, shared_frame, shared_pbr);
            base = float4(rend2_baked_color(albedo, pbr_lightmap, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
            reflection_lighting = baked.ibl_radiance;
        }
        // Lies over the PBR material above by its cover.
        if ((ninja_snow && snow.cover > 0.0 && classic_flags == 0u)) {
            var snow_light = lightmap_color;
            var snow_lit = lit_diffuse;
            var stage_light = lightmap_color;
            if (snow_before_lightmap && (weather_light || flat_snow > 0.0)) {
                if (weather_light) { stage_light = surface_weather_light(input, vertex.world_normal, lightmap_color); }
                snow_light = stage_light;
                if (flat_snow > 0.0) {
                    snow_light = relit_snow ? deep_snow_relight(deep_snow, stage_light, relit_sun_light) : deep_snow_baked(deep_snow, stage_light);
                }
                snow_lit = lerp(lit_diffuse, implicit_lightmap_rgb(unlit_albedo, snow_light), snow.cover);
            }
            // wobble-fx's snow has the crust in its light already.
            var layer = snow;
            if (ENABLE_SNOW_CRUST) { layer.normal = vertex.world_normal; }
            var shaded = snow_lit * snow_drift_light(drift) + snow.emissive * snow.cover;
            if (!ENABLE_SNOW_BAKED || !deep_snow_ground) { shaded = ninja_snow_ground_light(input, vertex.world_normal, layer, snow_lit, snow_light, weather); }
            if (snow_before_lightmap) {
                // The $lightmap stage that follows takes the weather light too.
                shaded /= max(lerp(stage_light, float3(1.0), snow.cover), float3(1e-3));
            }
            base = float4(lerp(base.rgb, shaded, djk_select(1.0, snow.cover, baked_pbr)), base.a);
        }
    }
    let vertex_lit_diffuse = base.rgb;
    let vertex_pbr = ENABLE_PBR && ENABLE_DELUXE && has_baked_pbr && classic_flags == 0u
        && vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u;
    if (vertex_pbr) {
        // The light of stage_color above, which this branch replaces. Relit light is
        // linear and already went through the water; the authored bytes are neither.
        let relit = relight_vertex_lit && relighting_on;
        var vertex_light = djk_select(input.color.rgb, vertex_lighting_view, relit);
        if (relit) { set_relit_sun_share(vertex_light); }
        if (vertex_weather_light) { vertex_light = surface_weather_light(input, input.world_normal, vertex_light); }
        var vertex_lighting = vertex_light;
        if (!relit) {
            vertex_lighting = djk_select(vertex_light, legacy_rgb_decode(vertex_light), pbr_settings.values.w != 0u)
                * twDirect(input.world_position, input.world_normal);
        }
        vertex_lighting += twLamp(input.world_position, input.world_normal);
        let baked = static_baked_pbr(input, albedo, surface_uv, vertex_lighting, weather, shared_frame, shared_pbr);
        base = float4(rend2_baked_color(albedo, vertex_lighting, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
        reflection_lighting = baked.ibl_radiance;
    }
    if ((vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u
        && ninja_snow && snow.cover > 0.0 && classic_flags == 0u)) {
        // BSP-baked models carry irradiance in vertex colors. The diffuse
        // already includes that light. Apply the same snow relief as floors.
        var shaded = vertex_lit_diffuse * snow_drift_light(drift) + snow.emissive * snow.cover;
        if (!ENABLE_SNOW_BAKED || !deep_snow_ground) { shaded = ninja_snow_ground_light(input, vertex.world_normal, snow, vertex_lit_diffuse, snow_stage, weather); }
        base = float4(lerp(base.rgb, shaded, djk_select(1.0, snow.cover, vertex_pbr)), base.a);
    }
    if (((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u)) {
        if ((ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u)) {
            return float4(0.0, 0.0, 0.0, base.a);
        }
        return base;
    }
    if ((classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap)) {
        base = float4(djk_select(vertex_lighting_view, float3(1.0), classic_vertex_light), base.a);
    }
    // Ambient occlusion, sun shadow, reflection and dynamic receivers.
    if ((ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u || snow_before_lightmap))) {
// @djk-if enhanced
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.ocean_uv_m);
// @djk-else
// @djk-if generated
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
// @djk-else
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.static_ao_uv);
// @djk-endif
// @djk-endif
        // The $lightmap stage applies the rest.
        base = float4(base.rgb * djk_select(static_ao, lerp(1.0, static_ao, snow.cover), snow_before_lightmap), base.a);
    }
// @djk-if enhanced
    if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
// @djk-else
    if ((ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
// @djk-endif
        base = float4(base.rgb + reflection_probe_specular(input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
// @djk-if enhanced
    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-if private
// @djk-private-before-sun
// @djk-endif
// @djk-else
    if ((ENABLE_CASCADED_SHADOWS && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-endif
        if (((!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5) && !static_sun_lightmap_receiver(input))) {
        VertexOut tw_shadow_input = input;
        tw_shadow_input.world_position = twShadow(input.world_position, input.world_normal, input.clip_position.xy);
        let shadow_rgb = sun_shadow_transmission(tw_shadow_input, input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = float4(base.rgb * (float3(1.0) - shadow_strength * (float3(1.0) - shadow_rgb)), base.a);
        }
// @djk-if enhanced
        if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 1.5)) {
            base = float4(base.rgb + voxel_probe_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
// @djk-else
    }
    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-endif
        if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) {
            if (cached_world_debug_mode() == 3u) return float4(cached_world_debug_coverage(input), base.a);
            return float4(cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_CACHED_WORLD_GI && cached_world_grid().x != 0u) {
            base = float4(base.rgb + cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if ((ENABLE_VERTEX_DLIGHTS)) {
            base = float4(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if ((ENABLE_LEGACY_DLIGHTS)) {
            let projected_lighting = legacy_dynamic_light(input);
            base = float4(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
// @djk-if enhanced
        if (((material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
// @djk-else
// @djk-if explicit_lightmap
        if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
            // Match Enhanced: add clustered lighting in the explicit lightmap stage.
// @djk-endif
// @djk-endif
// @djk-if explicit_lightmap
            // Except on snow, where that stage fades out.
            if (snow_before_lightmap) {
                let snow_dlight = clustered_dynamic_light_legacy(input, weather);
                base = float4(base.rgb + albedo * snow_dlight.diffuse_factor * snow.cover, base.a);
            }
        } else if ((ENABLE_PBR && has_pbr_brdf_map)) {
// @djk-else
        if ((ENABLE_PBR && has_pbr_brdf_map)) {
// @djk-endif
            base = float4(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
// @djk-if enhanced
        } else {
// @djk-else
        } else if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS)) {
// @djk-endif
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = float4(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
// @djk-if explicit_lightmap
// @djk-if enhanced
    } else if ((explicit_lightmap_stage && relight_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
// @djk-else
    } else if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && explicit_lightmap_stage && relight_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
// @djk-endif
// @djk-endif
// @djk-if explicit_lightmap
        let stage_light = clustered_dynamic_light_legacy(input, weather);
        base = float4(base.rgb + stage_light.diffuse_factor, base.a);
// @djk-endif
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        base = float4(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if ((source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION)) {
        base = float4(max(base.rgb, albedo), base.a);
    }
    if (((ENABLE_WEATHER_SURFACE || ENABLE_SURFACE_DEFORMATION || ENABLE_DEEP_SNOW) && (wetness > 0.001 || puddle > 0.001))) {
        var shine = weather_surface_coat(input, weather) + weather_sun_glint(input, weather);
        // The water shines on top of the lit ground: take out the light the $lightmap stage
        // still multiplies, so ground with and without that stage looks the same.
        if (ENABLE_WEATHER_SURFACE && under_lightmap && classic_flags == 0u && input.lightmap_uv.x >= 0.0
            && any(shine > float3(0.0))) {
            let light_sample = lightmap_texture.SampleLevel(lightmap_sampler, input.lightmap_uv, 0.0);
            var later_light = light_sample.rgb;
            if (ENABLE_BAKED_SUN_RELIGHT) {
                later_light = light_bsp_surface(later_light, light_sample.a, input);
            }
            if (surface_weather_light_active() && !surface_weather_light_in_lightmap(input)) {
                later_light = surface_weather_light(input, vertex.world_normal, later_light);
            }
            if (snow_before_lightmap) { later_light = lerp(later_light, float3(1.0), snow.cover); }
            shine /= max(later_light, float3(0.02));
        }
        base = float4(base.rgb + shine, base.a);
    }
    if (ENABLE_WEATHER_SURFACE && (rain_glass || (!ENABLE_COMPACT_RAIN && rain_wall && (weather_surface.occlusion_size.z & 8u) != 0u))) {
        let water = pane_rain(vertex.world_position, vertex.world_normal, rain_glass);
        base.rgb = pane_highlight(base.rgb, water);
    }
    if ((ENABLE_PBR && !classic_lightmap_only && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u)) {
        base = float4(base.rgb + textureSample(emissive_texture, base_sampler, surface_uv).rgb, base.a);
    }
    if ((authored_portal_sampled)) {
        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if (((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u)) {
            base = float4(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {
            base = float4(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    if (ENABLE_WEATHER_SURFACE && rain_puddle > 0.04 && (weather_surface.occlusion_size.z & 32u) != 0u) {
        base.rgb = weather_finish_film(base.rgb, input.world_position, rain_puddle);
    }
    if ((!ENABLE_SURFACE_DEFORMATION && !ENABLE_SEABED)) {
        return base;
    }
    // An alpha stage over snowy ground fades where the snow lies.
    // Its opaque stage already lit the snow, so a $lightmap stage fades to white there.
    if (!ninja_snow && (!explicit_lightmap_stage || classic_flags == 0u)) {
        var snow_over = 0.0;
        if (ENABLE_SURFACE_DEFORMATION) {
            snow_over = ninja_snow_overlay_cover(material_flags_w(), input.world_position, input.world_normal);
        }
        if (ENABLE_SEABED) {
            snow_over = 1.0 - (1.0 - snow_over) * (1.0 - seabed_overlay_cover(material_flags_w(), vertex.world_position, vertex.world_normal));
        }
        if (explicit_lightmap_stage) {
            base = float4(lerp(base.rgb, float3(1.0), snow_over), base.a);
        } else {
            base.a *= 1.0 - snow_over;
        }
    }
    if ((!ENABLE_SURFACE_DEFORMATION)) {
        return base;
    }
    return shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material_flags_w(),
        material_tc_gen(),
        input.shell_kind,
        input.shell_coverage,
        base
    );
}
