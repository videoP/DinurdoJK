

float3 ocean_authored_blend_factor(uint id, float4 src, float4 dst) {
switch (id) {
        case 0u: { return float3(0.0); }
        case 1u: { return float3(1.0); }
        case 2u: { return src.rgb; }
        case 3u: { return float3(1.0)-src.rgb; }
        case 4u: { return float3(src.a); }
        case 5u: { return float3(1.0-src.a); }
        case 6u: { return dst.rgb; }
        case 7u: { return float3(1.0)-dst.rgb; }
        case 8u: { return float3(dst.a); }
        case 9u: { return float3(1.0-dst.a); }
        default: { return float3(min(src.a,1.0-dst.a)); }
    }
}


float3 ocean_authored_blend(float4 src, float4 dst, uint2 factors) {
return src.rgb * ocean_authored_blend_factor(factors.x,src,dst)
        + dst.rgb * ocean_authored_blend_factor(factors.y,src,dst);
}


float ocean_windrow_lod(uint index, uint live_offset, float middle, float far) {
if ((far >= 1.0)) {return ocean_windrow_far[index];}
    if ((middle >= 1.0 && far <= 0.0)) {return ocean_windrow_medium[index];}
    if ((middle <= 0.0)) {return ocean_windrow[live_offset+index];}
    if ((far > 0.0)) {return lerp(ocean_windrow_medium[index],ocean_windrow_far[index],far);}
    return lerp(ocean_windrow[live_offset+index],ocean_windrow_medium[index],middle);
}


float4 ocean_underwater_mirror(float3 world, float3 n, float3 view_dir) {
if ((ocean.hybrid_eye.z < 0.5)) { return float4(0.0); }
    let direction = reflect(-view_dir, n);
    
    if ((direction.y > -1e-3)) { return float4(0.0); }
    let eye = camera.camera_pos_time.xyz;
    let forward = camera.camera_forward.xyz;
    let dims = float2(textureDimensions(ocean_scene));
    let units = max(ocean.ocean_info.z, 1.0);
    let limit = 100.0 * units;
    var previous = 0.5;
    for (var i = 1u; i <= 24u; i += 1u) {
        let fraction = float(i) / 24.0;
        let along = max(fraction * fraction * limit, 1.0);
        let djk_point = world + direction * along;
        let clip = mul(float4(djk_point, 1.0), camera.view_proj);
        if ((clip.w <= 1e-4)) { break; }
        let uv = float2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        if ((any(uv < float2(0.002)) || any(uv > float2(0.998)))) { break; }
        let scene = textureLoad(ocean_scene_depth, int2(uv * dims), 0).r;
        if ((scene < 999999.0 && dot(djk_point - eye, forward) >= scene)) {
            var low = previous;
            var high = along;
            for (var s = 0u; s < 5u; s += 1u) {
                let middle = (low + high) * 0.5;
                let probe = world + direction * middle;
                let c = mul(float4(probe, 1.0), camera.view_proj);
                let u = float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
                let d = textureLoad(ocean_scene_depth, int2(clamp(u, float2(0.0), float2(0.999)) * dims), 0).r;
                if ((d < 999999.0 && dot(probe - eye, forward) >= d)) { high = middle; } else { low = middle; }
            }
            let hit = world + direction * high;
            let c = mul(float4(hit, 1.0), camera.view_proj);
            let hit_uv = clamp(float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5), float2(0.0), float2(0.999));
            let receiver = textureLoad(ocean_scene_depth, int2(hit_uv * dims), 0).r;
            
            if ((receiver >= 999999.0 || abs(dot(hit - eye, forward) - receiver) > max(0.15 * units, receiver * 0.005))) {
                return float4(0.0);
            }
            let edge = min(min(hit_uv.x, hit_uv.y), min(1.0 - hit_uv.x, 1.0 - hit_uv.y));
            return float4(textureSampleLevel(ocean_scene, ocean_scene_sampler, hit_uv, 0.0).rgb, smoothstep(0.02, 0.08, edge));
        }
        previous = along;
    }
    return float4(0.0);
}


float4 ocean_surface_sample(VertexOut input, bool below) {
let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let world_m = input.ocean_uv_m;
    
    let dist = distance(input.world_position, camera.camera_pos_time.xyz) / units_per_meter;
    let map_size = ocean.ocean_info.y;

    
    
    
    
    
    let metres_per_pixel = max(length(ddx(world_m)), length(ddy(world_m)));

    
    
    
    
    
    let visual_mode = ocean.appearance_c.x;
    let tuned_foam_detail = max(ocean.appearance_a.x, djk_select(0.0, 1.0, visual_mode > 0.5));
    
    
    let tuned_foam_activity = ocean.appearance_a.y;
    let tuned_foam_gain = max(ocean.appearance_a.z,
        djk_select(0.0, djk_select(1.35, 1.15, visual_mode < 1.5), visual_mode > 0.5));

    
    
    
    var gradient_foam = float3(0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let coords = float3(world_m * float2(1.0,-1.0) * scale.xy, float(i));
        let texels_per_metre = map_size * max(scale.x, scale.y);
        let texels_per_pixel = metres_per_pixel * texels_per_metre;
        let cascade_weight = 1.0 - smoothstep(0.75, 2.25, texels_per_pixel);
        let detail_mode = tuned_foam_detail;
        if (((cascade_weight > 0.001 || detail_mode > 0.5)
            && (abs(scale.w) > 0.0 || ocean.foam_color.a > 0.5))) {
            let bilinear_weight = min(1.0, map_size * min(scale.x, scale.y) * 0.1);
            var djk_sample = float4(0.0);
            if ((bilinear_weight >= 0.94 || (texels_per_pixel >= 0.70 && detail_mode < 1.5))) {
                djk_sample = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
            } else {
                let bicubic = ocean_texture_bicubic(coords);
                if ((bilinear_weight <= 0.01)) {
                    djk_sample = bicubic;
                } else {
                    let bilinear = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
                    djk_sample = lerp(bicubic, bilinear, bilinear_weight);
                }
            }
            
            
            let normal_weight = djk_select(cascade_weight, 1.0, detail_mode > 1.5);
            let foam_weight = djk_select(cascade_weight, 1.0, detail_mode > 0.5);
            gradient_foam += float3(djk_sample.x * scale.w * normal_weight,
                -djk_sample.y * scale.w * normal_weight, djk_sample.w * foam_weight);
        }
    }

    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    gradient_foam = float3(gradient_foam.xy + ocean.swell.xy * ocean.swell.w * ocean.swell.z * cos(phase), gradient_foam.z);
    let wave_activity = djk_select(1.0, ocean.spray_planes[0].y, ocean.authored_plane.w > 0.5);
    
    
    let foam_gain = djk_select(1.0, ocean.spray_planes[0].w, ocean.authored_plane.w > 0.5);
    let raw_foam = gradient_foam.z;
    let activity_mode = tuned_foam_activity;
    let activity_gate = djk_select(wave_activity, 1.0, activity_mode >= 1.5);
    let heuristic_gate = djk_select(foam_gain, 1.0, activity_mode == 1.0 || activity_mode >= 2.5);
    gradient_foam = float3(gradient_foam.xy, raw_foam * activity_gate * heuristic_gate);
    
    let breaker_foam = smoothstep(0.0, 1.0, gradient_foam.z * 0.75 * tuned_foam_gain);
    var windrow_foam = 0.0;
    if ((ocean.surface.w > 0.5 && dist < 180.0 && metres_per_pixel < 0.75)) {
        let windrow_uv = frac(world_m / max(ocean.ocean_info.w, 1.0));
        let windrow_layer = uint(clamp(ocean.clipmap.w, 0.0, 1.0) + 0.5);
        let windrow_size = 256u;
        let windrow_cells = windrow_size * windrow_size;
        let p = windrow_uv * float(windrow_size) - float2(0.5);
        let base = int2(floor(p));
        let f = frac(p);
        let n = int(windrow_size);
        let x0 = uint((base.x % n + n) % n);
        let y0 = uint((base.y % n + n) % n);
        let x1 = (x0 + 1u) % windrow_size;
        let y1 = (y0 + 1u) % windrow_size;
        let offset = windrow_layer * windrow_cells;
        var mid_lod = 0.0;
        var far_lod = 0.0;
        if ((ocean.appearance_c.y > 0.5)) {
            let half_cells=djk_select(128.0,max(ocean.authored_plane.y,1.0),ocean.authored_plane.w > 0.5);
            let spacing=ocean.appearance_c.z;
            let world_pos=world_m*units_per_meter;
            let radius=max(abs(world_pos.x-ocean.clipmap.x),abs(world_pos.y-ocean.clipmap.y));
            let near_seam=half_cells*spacing*2.0;
            let middle_seam=half_cells*spacing*4.0;
            mid_lod=smoothstep(near_seam,near_seam+spacing*16.0,radius);
            far_lod=smoothstep(middle_seam,middle_seam+spacing*32.0,radius);
        }
        let a = ocean_windrow_lod(y0*windrow_size + x0,offset,mid_lod,far_lod);
        let b = ocean_windrow_lod(y0*windrow_size + x1,offset,mid_lod,far_lod);
        let c = ocean_windrow_lod(y1*windrow_size + x0,offset,mid_lod,far_lod);
        let d = ocean_windrow_lod(y1*windrow_size + x1,offset,mid_lod,far_lod);
        let transported = lerp(lerp(a,b,f.x), lerp(c,d,f.x), f.y);
        
        
        windrow_foam = smoothstep(0.08, 0.72, transported) * exp(-dist*0.0022);
    }
    windrow_foam *= activity_gate * heuristic_gate;
    
    
    let foam_factor = (1.0 - (1.0-breaker_foam) * (1.0-windrow_foam)) * ocean.foam_color.a;
    
    
    if ((ocean.appearance_b.w > 0.5)) {
        let debug_foam = djk_select(raw_foam,
            djk_select(gradient_foam.z, foam_factor, ocean.appearance_b.w >= 2.5),
            ocean.appearance_b.w >= 1.5);
        return float4(float3(clamp(debug_foam, 0.0, 1.0)), 1.0);
    }
    
    
    
    let normal_floor = djk_select(0.015, 0.4 * ocean.surface.y, tuned_foam_detail > 1.5);
    let normal_fade = lerp(normal_floor, ocean.surface.y, exp(-dist*0.0175));
    let interaction_plane = djk_select(ocean.authored_plane.y, ocean.spray_planes[0].x, ocean.authored_plane.w > 0.5);
    let interaction = sample_ocean_interaction(float3(world_m.x*units_per_meter, interaction_plane, world_m.y*units_per_meter));
    if ((interaction.w > 0.5)) {
        return float4(0.08+max(-interaction.x,0.0)*0.4,
            0.08+length(interaction.yz)*2.0, 0.08+max(interaction.x,0.0)*0.4, 1.0);
    }
    
    let interaction_lod = 1.0-smoothstep(0.75,2.0,metres_per_pixel/(4.0/units_per_meter));
    var n = normalize(float3(-gradient_foam.x*normal_fade-interaction.y*interaction_lod,
        1.0, -gradient_foam.y*normal_fade-interaction.z*interaction_lod));
    let coastal=sample_coastal(float3(world_m.x*units_per_meter,interaction_plane,world_m.y*units_per_meter));
    n=normalize(lerp(n,normalize(float3(-coastal.slope.x-interaction.y*interaction_lod,
        1.0,-coastal.slope.y-interaction.z*interaction_lod)),coastal.field.w));
    let view_dir = normalize(camera.camera_pos_time.xyz - input.world_position);
    n = djk_select(n, -n, below);
    let dot_nv = max(dot(n, view_dir), 2e-5);
    let authored_water = material.ocean_color.a >= 0.0;
    let roughness = clamp(djk_select(ocean.surface.x, material.ocean_material.w,
        authored_water && material.ocean_material.w >= 0.0 && ocean.authored_plane.z < 0.5), 0.001, 1.0);
    
    var fresnel = water_fresnel(dot_nv, roughness);
    if ((authored_water && material.ocean_material.x >= 0.0)) {
        let f0 = clamp(dot(material.ocean_material.rgb, float3(1.0/3.0)), 0.0, 1.0);
        fresnel = f0 + (1.0-f0)*pow(1.0-dot_nv, 5.0);
    }
    
    if ((below && 1.333 * 1.333 * (1.0 - dot_nv * dot_nv) > 1.0)) { fresnel = 1.0; }

    
    
    
    let ibl_roughness = clamp((1.0 - fresnel) * foam_factor + 0.4, 0.0, 1.0);

    
    
    
    let light_dir = normalize(-ocean.sun_direction_intensity.xyz);
    let sun_radiance = ocean.sun_color.rgb * ocean.sun_direction_intensity.w * ocean.appearance_b.z;
    let halfway = normalize(light_dir + view_dir);
    let dot_nl = max(dot(n, light_dir), 2e-5);
    let light_mask = ocean_smith_masking_shadowing(roughness, dot_nv);
    let view_mask = ocean_smith_masking_shadowing(roughness, dot_nl);
    let microfacet_distribution = ocean_ggx_distribution(max(dot(n, halfway), 0.0), roughness);
    let geometric_attenuation = 1.0 / (1.0 + light_mask + view_mask);
    var attenuation = float3(1.0);
    if ((ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5)) {
        attenuation = sun_shadow_transmission(input, n);
    }
    let specular = sun_radiance * (fresnel * microfacet_distribution * geometric_attenuation /
        (4.0 * dot_nv + 0.1) * attenuation);

    let sss_modifier = float3(0.9, 1.15, 0.85);
    let sss_height = max(0.0, input.ocean_wave_height + 2.5)
        * pow(max(dot(light_dir, -view_dir), 0.0), 4.0)
        * pow(0.5 - 0.5 * dot(light_dir, n), 3.0);
    let sss_near = 0.5*pow(dot_nv, 2.0);
    let lambertian = 0.5*dot_nl;
    let water_diffuse = (sss_height + sss_near) * sss_modifier / (1.0 + light_mask) + float3(lambertian);
    
    
    
    
    
    
    let foam_color = ocean.foam_color.rgb * ocean.appearance_b.y;
    let foam_diffuse = djk_select(foam_color, float3(1.0), visual_mode > 0.5);
    let direct_diffuse = lerp(water_diffuse, foam_diffuse, foam_factor)
        * (1.0 - fresnel) * attenuation * sun_radiance;

    
    
    let default_water_color = float3(0.010022826, 0.01960665, 0.02721178);
    var body_color = djk_select(ocean.water_color.rgb,
        material.ocean_color.rgb * ocean.water_color.rgb / default_water_color,
        authored_water && ocean.authored_plane.w < 0.5);
    if ((ocean.appearance_b.x == 1.0 || ocean.appearance_b.x >= 2.5)) {
        body_color = ocean.water_color.rgb;
    }
    
    
    
    var body_opacity = djk_select(0.0, material.ocean_color.a, authored_water);
    
    
    
    
    
    
    if ((authored_water && (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        body_color *= clamp(wave_value(material.wave_funcs.x, material.wave_rgb, shader_stage_time()), 0.0, 1.0);
    }
    if ((authored_water && (material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        body_opacity *= clamp(wave_value(material.wave_funcs.y, material.wave_alpha, shader_stage_time()), 0.0, 1.0);
    }
    let albedo = lerp(body_color, foam_color, foam_factor);
    let environment = ocean_environment(input, n, view_dir, ibl_roughness);
    
    
    var below_environment = environment;
    if ((below)) {
        let mirror = ocean_underwater_mirror(input.world_position, n, view_dir);
        below_environment = lerp(environment, mirror.rgb, mirror.a);
    }
    let indirect = ocean_indirect_lighting(input, n, albedo);
    let local_lights = ocean_dynamic_lighting(input, n, view_dir, albedo, roughness);

    let dims = float2(textureDimensions(ocean_scene));
    let uv = input.clip_position.xy / dims;
    let water_depth = dot(input.world_position - camera.camera_pos_time.xyz, camera.camera_forward.xyz);
    let undistorted_depth = textureLoad(ocean_scene_depth, int2(input.clip_position.xy), 0).r;
    
    
    
    
    
    let sky_transmission_below = below && undistorted_depth >= 999999.0;
    let thickness = max(undistorted_depth - water_depth, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = n - float3(0.0, djk_select(1.0, -1.0, below), 0.0);
    let screen_normal = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
    let offset = clamp(screen_normal, float2(-1.0), float2(1.0)) * ocean_optics.params.y * edge * min(thickness / 64.0, 1.0);
    var refracted_uv = clamp(uv + offset, 0.5/dims, 1.0-0.5/dims);
    if ((dist < 180.0 && metres_per_pixel < 0.75)) {
        let sample_depth = textureLoad(ocean_scene_depth, int2(refracted_uv*dims), 0).r;
        if ((sample_depth <= water_depth + 1.0)) { refracted_uv = uv; }
    } else {
        
        
        refracted_uv = uv;
    }
    
    
    
    
    let transmission = textureSampleLevel(ocean_scene, ocean_scene_sampler, refracted_uv, 0.0).rgb;
    let surface_light = indirect + albedo * direct_diffuse + local_lights;
    
    
    
    
    let opaque_body_test = ocean.appearance_b.x >= 1.5;
    if ((opaque_body_test)) { body_opacity = max(body_opacity, 0.95); }
    
    
    
    if ((visual_mode > 0.5 && ocean.authored_plane.w > 0.5 && !below)) {
        body_opacity = max(body_opacity, djk_select(0.42, 0.72, visual_mode > 1.5));
    }
    
    
    if ((sky_transmission_below)) { body_opacity = 0.0; }
    var body_transmission = lerp(transmission, surface_light, clamp(body_opacity, 0.0, 1.0));
    
    
    let authored_blend = authored_water && material.ocean_waves.z > 0.0
        && !opaque_body_test && !sky_transmission_below;
    let factors = uint2(uint(max(material.ocean_waves.z-1.0,0.0)),uint(material.ocean_waves.w));
    var stage = float4(0.0);
    if ((authored_blend)) {
        
        
        let tint = body_color / max(material.ocean_color.rgb,float3(0.0001));
        stage = float4(material.ocean_blend_color.rgb*tint,body_opacity);
        body_transmission = ocean_authored_blend(stage,float4(transmission,1.0),factors);
    }
    
    let glossy = 1.0 - foam_factor;
    var color = body_transmission * (1.0-fresnel) * (1.0-foam_factor)
        + surface_light * foam_factor + (specular + environment * fresnel) * glossy;
    if ((below)) {
        
        let ratios = float3(38.0/7.5, 38.0/22.0, 1.0);
        let t = exp2(-4.321928 * ratios * length(input.world_position-camera.camera_pos_time.xyz) / max(ocean_optics.fog.w, 1.0));
        let depth = max(input.world_position.y-camera.camera_pos_time.y, 0.0);
        let ambient = ocean_optics.fog.rgb * exp2(-4.321928 * ratios * depth / max(ocean_optics.params.x, 1.0));
        var below_body = lerp(transmission, surface_light * t + ambient * (1.0-t), clamp(body_opacity, 0.0, 1.0));
        if ((authored_blend)) {
            below_body = ocean_authored_blend(float4(stage.rgb*t,stage.a),float4(transmission,1.0),factors);
        }
        color = below_body * (1.0-fresnel) * (1.0-foam_factor)
            + (surface_light * foam_factor + (specular + below_environment * fresnel) * glossy) * t
            + ambient * (1.0-t) * (fresnel + (1.0-fresnel)*foam_factor);
    }
    return float4(color, 1.0);
}
