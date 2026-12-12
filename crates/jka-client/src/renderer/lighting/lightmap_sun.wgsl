// Shared by both world shader families. Static receivers already contain the
// composed sunlight; only the moving-caster footprint needs a live comparison.
fn static_sun_lightmap_receiver(input: VertexOut) -> bool {
    return (lighting_settings.baked_sun_debug_mode.z & 1u) != 0u
        && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u
        && ((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material_tc_gen() == 1u);
}

fn sample_dynamic_cascade(world_position: vec3<f32>, normal: vec3<f32>, cascade: i32) -> f32 {
    if textureNumLayers(shadow_texture) < 9u { return 1.0; }
    let coverage = shadow_settings.dynamic_coverage[u32(cascade)];
    let region = bitcast<vec4<f32>>(coverage);
    if any(region.xy > region.zw) { return 1.0; }
    let texel = shadow_settings.cascade_texel_sizes[u32(cascade)];
    let offset = normal * (shadow_settings.bevy_params.y * texel)
        - normalize(shadow_settings.light_direction_enabled.xyz) * shadow_settings.bevy_params.x;
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4(world_position + offset, 1.0);
    let ndc = clip.xyz / clip.w;
    if any(ndc.xy < region.xy) || any(ndc.xy > region.zw) { return 1.0; }
    if ndc.z < 0.0 || ndc.z > 1.0 {
        return 1.0;
    }
    let uv = ndc.xy * vec2(0.5,-0.5) + vec2(0.5);
    return sample_shadow_map_bevy_castano(uv, ndc.z, cascade + 5i);
}

fn lightmap_moving_sun_visibility(input: VertexOut) -> f32 {
    if !ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5 { return 1.0; }
    // A non-CSM entity-map has no moving-cascade layers.
    if shadow_settings.params.w < 0.5 { return 1.0; }
    let depth = max(dot(input.world_position-camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)),0.0);
    var cascade = 0i;
    if depth > shadow_settings.split_depths.x { cascade = 1i; }
    if depth > shadow_settings.split_depths.y { cascade = 2i; }
    if depth > shadow_settings.split_depths.z { cascade = 3i; }
    if depth > shadow_settings.split_depths[u32(cascade)] { return 1.0; }
    var visibility = sample_dynamic_cascade(input.world_position,input.world_normal,cascade);
    if cascade < 3i {
        let far = shadow_settings.split_depths[u32(cascade)];
        let near = (1.0-shadow_settings.bevy_params.z)*far;
        if depth >= near {
            let next = sample_dynamic_cascade(input.world_position,input.world_normal,cascade+1i);
            visibility = mix(visibility,next,(depth-near)/(far-near));
        }
    }
    return visibility;
}

// r_staticWorldCsm with a composed static sun: inside cascade range the full
// static+moving cascades replace the bake's (softer) visibility. The composer
// stores the unshadowed-minus-baked sun amount in static_sun_aux.r * 4, so
// unshadowed = flux + that. Beyond range the baked lightmap stays as is.
// Returns w = 0 when not applicable.
// The independent virtual detail texture stores a flat page table followed by
// pre-resolved, padded correction tiles. The shadow/sky-gain auxiliary is unchanged.
fn adaptive_sun_word(offset:u32, width:u32) -> u32 {
    let bytes=vec4<u32>(round(textureLoad(static_sun_detail,vec2<i32>(i32(offset%width),i32(offset/width)),0)*255.0));
    return bytes.x | (bytes.y<<8u) | (bytes.z<<16u) | (bytes.w<<24u);
}
// One indirection fetch, then hardware bilinear filtering of the fully
// resolved correction. The composed lightmap is the fallback. CPU packing
// includes transition tiles and filter gutters, including the coarse knots.
fn adaptive_sun_lookup_impl(uv:vec2<f32>, debug_view:bool)->vec2<f32> {
    let extent=textureDimensions(static_sun_detail,0);
    if extent.x!=4096u || extent.y<2u {return vec2(0.0);}
    let dims=textureDimensions(lightmap_texture,0);
    let at=clamp(uv*vec2<f32>(dims*8u)-0.5,vec2(0.0),vec2<f32>(dims*8u-vec2<u32>(1u)));
    let cell=vec2<u32>(at)/8u;
    let entry=adaptive_sun_word(4u+cell.y*dims.x+cell.x,extent.x);
    if entry==0u {return vec2(0.0);}
    let local=at-vec2<f32>(cell*8u);
    if debug_view {
        let mask=(entry>>26u)&15u;
        let f=clamp(local-7.0,vec2(0.0),vec2(1.0));
        let a=f32(mask&1u); let b=f32((mask>>1u)&1u);
        let c=f32((mask>>2u)&1u); let d=f32((mask>>3u)&1u);
        return vec2(0.0,mix(mix(a,b,f.x),mix(c,d,f.x),f.y));
    }
    let origin=vec2<f32>(f32(entry&4095u),f32((entry>>12u)&4095u));
    let tile_uv=(origin+vec2(1.5)+local*(f32(1u<<(entry>>30u))*0.5))/vec2<f32>(extent);
    let channels=textureSampleLevel(static_sun_detail,lightmap_sampler,tile_uv,0.0);
    let delta=(channels[(entry>>24u)&3u]*255.0-128.0)/127.0;
    return vec2(delta,0.0);
}
fn adaptive_sun_lookup(uv:vec2<f32>)->vec2<f32> {return adaptive_sun_lookup_impl(uv,true);}
fn adaptive_sun_delta(uv:vec2<f32>)->f32 {return adaptive_sun_lookup_impl(uv,false).x;}

// RGB correction is stored after the celestial page, using the same virtual
// grid, nested density and hardware interpolation. No per-light shader loop.
fn adaptive_local_delta(uv:vec2<f32>)->vec3<f32> {
    let extent=textureDimensions(static_sun_detail,0);
    if extent.x!=4096u || extent.y<2u {return vec3(0.0);}
    let base=adaptive_sun_word(3u,extent.x);
    if base==0u {return vec3(0.0);}
    let dims=textureDimensions(lightmap_texture,0);
    let at=clamp(uv*vec2<f32>(dims*8u)-0.5,vec2(0.0),vec2<f32>(dims*8u-vec2<u32>(1u)));
    let cell=vec2<u32>(at)/8u;
    let entry=adaptive_sun_word(base+8u+cell.y*dims.x+cell.x,extent.x);
    if entry==0u {return vec3(0.0);}
    let local=at-vec2<f32>(cell*8u);
    let origin=vec2<f32>(f32(entry&4095u),f32(((entry>>12u)&4095u)+base/extent.x));
    let tile_uv=(origin+vec2(1.5)+local*(f32(1u<<(entry>>30u))*0.5))/vec2<f32>(extent);
    let scale=vec3(bitcast<f32>(adaptive_sun_word(base+4u,extent.x)),bitcast<f32>(adaptive_sun_word(base+5u,extent.x)),bitcast<f32>(adaptive_sun_word(base+6u,extent.x)));
    return (textureSampleLevel(static_sun_detail,lightmap_sampler,tile_uv,0.0).rgb*255.0-128.0)/127.0*scale;
}

fn refine_composed_sun(lightmap:vec3<f32>, flux:f32, input:VertexOut)->vec4<f32> {
    if (lighting_settings.baked_sun_debug_mode.w & (1u<<10u))==0u
        || lighting_settings.runtime_sun_radiance.w<0.5 {return vec4(lightmap,flux);}
    let delta=adaptive_sun_delta(input.lightmap_uv);
    if delta==0.0 {return vec4(lightmap,flux);}
    var gain=vec3(1.0);
    if (lighting_settings.baked_sun_debug_mode.w & (1u<<8u))!=0u {
        gain=baked_sky_overlay_gain(input.lightmap_uv);
    }
    let gain_y=max(baked_luminance(gain),1e-4);
    let corrected=max(flux+delta*gain_y,0.0);
    // Limit a negative correction to the actual composed direct component.
    // Never subtract ambient, lamps or GI due to 8-bit residual quantization.
    let applied=(corrected-flux)/gain_y;
    return vec4(max(lightmap+lighting_settings.runtime_sun_radiance.rgb*gain*applied,vec3(0.0)),corrected);
}

fn static_csm_composed_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut, refined: vec4<f32>) -> vec4<f32> {
    if (lighting_settings.baked_sun_debug_mode.z & 8u) == 0u || lighting_settings.runtime_sun_radiance.w < 0.5 {
        return vec4(0.0);
    }
    let depth = max(dot(input.world_position - camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let far = shadow_settings.split_depths[u32(clamp(i32(shadow_settings.bevy_params.w + 0.5), 1, 4) - 1)];
    let inside = 1.0 - smoothstep(far * 0.85, far, depth);
    if inside <= 0.0 { return vec4(0.0); }
    let aux = textureSampleLevel(static_sun_aux, lightmap_sampler, input.lightmap_uv, 0.0);
    if aux.g > 0.5 { return vec4(0.0); }
    let unshadowed = flux + aux.r * 4.0;
    let radiance = lighting_settings.runtime_sun_radiance.rgb;
    let csm = max(lightmap + radiance * (unshadowed * sun_shadow_transmission(input, input.world_normal) - flux), vec3(0.0));
    if inside >= 1.0 { return vec4(csm, 1.0); }
    var baked = refined.rgb;
    if refined.a > 0.0 {
        baked = max(refined.rgb - radiance * refined.a * (1.0 - lightmap_moving_sun_visibility(input)) * shadow_settings.params.z, vec3(0.0));
    }
    return vec4(mix(baked, csm, inside), 1.0);
}

fn shade_composed_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    if (lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u {
        let support=adaptive_sun_lookup(input.lightmap_uv).y;
        return mix(vec3(0.13,0.02,0.02),vec3(0.05,1.0,0.15),support);
    }
    let refined=refine_composed_sun(lightmap,flux,input);
    let static_csm = static_csm_composed_sun(lightmap, flux, input,refined);
    if static_csm.w > 0.5 { return static_csm.rgb; }
    if refined.a <= 0.0 { return refined.rgb; }
    let visibility = lightmap_moving_sun_visibility(input);
    if lighting_settings.runtime_sun_radiance.w > 0.5 {
        return max(refined.rgb-lighting_settings.runtime_sun_radiance.rgb*refined.a*(1.0-visibility)*shadow_settings.params.z,vec3(0.0));
    }
    if visibility >= 0.9999 { return lightmap; }
    // The compositor applies the user strength to legacy alpha. Facing and
    // static sun visibility remain geometric, independent of sun intensity.
    let moving_fraction = clamp(flux, 0.0, 1.0);
    return lightmap-max(lightmap-baked_local_total(input),vec3(0.0))*moving_fraction*(1.0-visibility);
}
