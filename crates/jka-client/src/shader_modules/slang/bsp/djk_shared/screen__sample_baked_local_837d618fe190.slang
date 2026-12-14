
// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float sample_baked_local(float2 uv, int layer) {
    let dims = int2(djkDims(baked_local_texture));
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = baked_local_texture.Load(int4(clamp(p,int2(0),dims-1), layer, 0)).r;
    let b = baked_local_texture.Load(int4(clamp(p+int2(1,0),int2(0),dims-1), layer, 0)).r;
    let c = baked_local_texture.Load(int4(clamp(p+int2(0,1),int2(0),dims-1), layer, 0)).r;
    let d = baked_local_texture.Load(int4(clamp(p+int2(1,1),int2(0),dims-1), layer, 0)).r;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),0.0);
}

bool composed_lightmap_receiver(VertexOut input) {
    return (lighting_settings.baked_sun_debug_mode.z & 35u) != 0u && lightmapped_shadow_receiver(input);
}
bool lightmapped_shadow_receiver(VertexOut input) {
    return (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u
        && ((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material_tc_gen() == 1u);
}
bool baked_local_receiver(VertexOut input) {
    return (lighting_settings.baked_sun_debug_mode.z & 2u) != 0u && composed_lightmap_receiver(input);
}
bool local_light_already_baked(PointLight light, VertexOut input) {
    let cached_vertex_lamps = (lighting_settings.baked_sun_debug_mode.w & (1u << 14u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
    return light.shape.w > 0.5 && (baked_local_receiver(input) || cached_vertex_lamps) && !dynamic_light_debug_enabled();
}

float inferred_lamp_weight(PointLight light, float3 position, float3 normal) {
    let delta=light.position_radius.xyz-position;
    let d2=dot(delta,delta); let radius=max(light.position_radius.w,1.0);
    if (d2>=radius*radius || d2<0.0001) {return 0.0;}
    let toward=delta*rsqrt(d2);
    let receive=max(dot(normalize(normal),toward),0.0);
    var emission=1.0;
    if (light.emitter.w>=0.5 && light.emitter.w<2.5) {
        let cosine=dot(normalize(light.emitter.xyz),-toward);
        emission=select(light.emitter.w>1.5, abs(cosine), max(cosine,0.0));
    }
    let window=max(1.0-d2/(radius*radius),0.0);
    return max(light.shape.y,0.0)*receive*emission*window*window/(d2+256.0);
}

float inferred_lamp_block(PointLight light, VertexOut input) {

    if (lamp_raster_receiver_culling_safe() && !baked_local_moving_maybe(light,input.world_position)) {return 0.0;}
    let weight=inferred_lamp_weight(light,input.world_position,input.world_normal);
    if (weight<=0.0 || light.shadow.x<0.5) {return 0.0;}
    let moving=baked_local_moving_visibility(light,input.world_position,input.world_normal);
    if (moving>=0.9999) {return 0.0;}
    
    let stationary=sample_local_shadow_visibility(light,input.world_position,input.world_normal);
    return weight*stationary*(1.0-moving);
}

float3 remove_inferred_blocked(float3 color, float blocked) {
    if (blocked<=0.0) {return color;}
    let baseline=max(dot(max(color,float3(0.0)),float3(0.2126,0.7152,0.0722)),1e-6);
    let fraction=min(0.52,0.65*blocked/baseline);
    return color*(1.0-fraction);
}
float3 shade_original_lamp_shadows(float3 lightmap, VertexOut input) {
    let vertex_lit = input.shell_kind == 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX);
    if (!lightmapped_shadow_receiver(input) && !vertex_lit) {return lightmap;}
    let ids=uint2(lighting_settings.baked_indirect_curve.zw);

    if ((lighting_settings.baked_sun_debug_mode.w & 4u) != 0u && lamp_raster_receiver_culling_safe()) {
        var shadow_possible = false;
        for (uint j = 0u; j<4u; j+=1u) {
            let encoded=(ids[j/2u]>>((j%2u)*8u))&255u;
            if (encoded == 0u) { continue; }
            let lamp=dynamic_lights[encoded-1u];
            
            let delta=input.world_position-lamp.position_radius.xyz;
            if (dot(delta,delta) > lamp.position_radius.w*lamp.position_radius.w) {continue;}
            if (baked_local_moving_maybe(lamp,input.world_position)) { shadow_possible = true; break; }
        }
        if (!shadow_possible) {return lightmap;}
    }
    var blocked=0.0;
    for (uint i = 0u;i<4u;i+=1u) {
        let encoded=(ids[i/2u]>>((i%2u)*8u))&255u;
        if (encoded==0u) {continue;}
        blocked+=inferred_lamp_block(dynamic_lights[encoded-1u],input);
    }
    return remove_inferred_blocked(lightmap,blocked);
}
float3 shade_baked_local(float3 lightmap, VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.z & 4u) != 0u) {
        if ((lighting_settings.baked_sun_debug_mode.w & 1u)==0u) {return lightmap;}
        return shade_original_lamp_shadows(lightmap,input);
    }
    if (!baked_local_receiver(input) || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return lightmap; }
    var blocked = float3(0.0);
    var inferred = 0.0;
    let ids=uint2(lighting_settings.baked_indirect_curve.zw);
    for (uint i = 0u;i<4u;i+=1u) {
        let encoded=(ids[i/2u] >> ((i%2u)*8u)) & 255u;
        if (encoded==0u) {continue;}
        let light=dynamic_lights[encoded-1u];
        if (light.shadow.x < 0.5) { continue; }

        if (light.shape.w < -0.5) { inferred += inferred_lamp_block(light,input); continue; }
        if (light.shape.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - input.world_position;
        if (dot(delta,delta) >= light.position_radius.w*light.position_radius.w) { continue; }
        let visibility = baked_local_moving_visibility(light,input.world_position,input.world_normal);
        if (visibility >= 0.9999) { continue; }
        blocked += light.color_intensity.rgb * sample_baked_local(input.lightmap_uv,int(light.shape.w-1.0)) * (1.0-visibility);
    }
    return remove_inferred_blocked(max(lightmap-blocked,float3(0.0)),inferred);
}

float3 baked_local_total(VertexOut input) {
    if (!baked_local_receiver(input)) { return float3(0.0); }
    
    let first = int(djkLayers(baked_local_texture)) - 3;
    if (first < 0) { return float3(0.0); }
    return float3(sample_baked_local(input.lightmap_uv,first),
        sample_baked_local(input.lightmap_uv,first+1),
        sample_baked_local(input.lightmap_uv,first+2));
}

// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
bool shadow_coverage_contains(uint4 mask, float2 ndc) {
    let tile = uint2(clamp(floor((ndc * 0.5 + float2(0.5)) * float2(16.0, 8.0)), float2(0.0), float2(15.0, 7.0)));
    let bit = tile.y * 16u + tile.x;
    return (mask[bit >> 5u] & (1u << (bit & 31u))) != 0u;
}
