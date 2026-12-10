override ENABLE_CSM_COVERAGE: bool = false;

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
    if ENABLE_CSM_COVERAGE && all(coverage == vec4<u32>(0u)) { return 1.0; }
    let texel = shadow_settings.cascade_texel_sizes[u32(cascade)];
    let offset = normal * (shadow_settings.bevy_params.y * texel)
        - normalize(shadow_settings.light_direction_enabled.xyz) * shadow_settings.bevy_params.x;
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4(world_position + offset, 1.0);
    let ndc = clip.xyz / clip.w;
    if ENABLE_CSM_COVERAGE {
        if !shadow_coverage_contains(coverage, ndc.xy) { return 1.0; }
    } else {
        let region = bitcast<vec4<f32>>(coverage);
        if any(ndc.xy < region.xy) || any(ndc.xy > region.zw) { return 1.0; }
    }
    if ndc.z < 0.0 || ndc.z > 1.0 {
        return 1.0;
    }
    let uv = ndc.xy * vec2(0.5,-0.5) + vec2(0.5);
    return sample_shadow_map_bevy_castano(uv, ndc.z, cascade + 5i);
}

fn lightmap_moving_sun_visibility(input: VertexOut) -> f32 {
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
// Separate compact byte-addressed directory and 8x8 fine flux residuals.
// The old shadow/sky-gain auxiliary remains independent. Missing tiles have zero
// residual, including at tile boundaries: fine bilinear interpolation blends
// to the existing coarse bilinear signal, without crossing a chart guard.
fn adaptive_sun_word(offset:u32, width:u32) -> u32 {
    let bytes=vec4<u32>(round(textureLoad(static_sun_detail,vec2<i32>(i32(offset%width),i32(offset/width)),0)*255.0));
    return bytes.x | (bytes.y<<8u) | (bytes.z<<16u) | (bytes.w<<24u);
}
fn adaptive_sun_cell(cell:vec2<u32>, blocks_x:u32, width:u32) -> u32 {
    let block=cell/vec2<u32>(8u);
    let table=adaptive_sun_word(4u+block.y*blocks_x+block.x,width);
    if table==0u {return 0u;}
    let local=cell%vec2<u32>(8u);
    return adaptive_sun_word(table+local.y*8u+local.x,width);
}
fn adaptive_sun_value(tile:u32, p:vec2<u32>, width:u32)->f32 {
    if tile==0u {return 0.0;}
    let local=p%vec2<u32>(8u);
    let i=local.y*8u+local.x;
    let byte=(adaptive_sun_word(tile+i/4u,width)>>((i%4u)*8u))&255u;
    return (f32(byte)-128.0)/127.0;
}
// Exact coarse basis at a fine-grid coordinate, using the retained cell's
// 3x3 stencil. Only used at coarse texel centers where the two bilinear
// grids are not equivalent. Else the original residual fast path is exact.
fn adaptive_sun_coarse(tile:u32, cell:vec2<u32>, at:vec2<f32>, width:u32)->f32 {
    let q=clamp((at-vec2<f32>(cell*8u)+0.5)*0.125+0.5,vec2(0.0),vec2(2.0));
    let lo=min(vec2<u32>(floor(q)),vec2(1u));
    let f=q-vec2<f32>(lo);
    let i=tile+16u+lo.y*3u+lo.x;
    let a=bitcast<f32>(adaptive_sun_word(i,width));
    let b=bitcast<f32>(adaptive_sun_word(i+1u,width));
    let c=bitcast<f32>(adaptive_sun_word(i+3u,width));
    let d=bitcast<f32>(adaptive_sun_word(i+4u,width));
    return mix(mix(a,b,f.x),mix(c,d,f.x),f.y);
}
fn adaptive_sun_lookup(uv:vec2<f32>)->vec2<f32> {
    let extent=textureDimensions(static_sun_detail,0);
    let width=extent.x;
    if extent.x*extent.y<4u || adaptive_sun_word(0u,width)!=0x34414e53u {return vec2(0.0);}
    let dims=vec2<u32>(adaptive_sun_word(1u,width),adaptive_sun_word(2u,width));
    if any(dims==vec2<u32>(0u)) {return vec2(0.0);}
    let blocks_x=(dims.x+7u)/8u;
    let at=clamp(uv,vec2(0.0),vec2(1.0))*vec2<f32>(dims*8u)-0.5;
    let p=vec2<i32>(floor(at)); let f=fract(at);
    let hi=vec2<i32>(dims*8u)-1;
    let a=vec2<u32>(clamp(p,vec2(0i),hi));
    let b=vec2<u32>(clamp(p+vec2(1i,0i),vec2(0i),hi));
    let c=vec2<u32>(clamp(p+vec2(0i,1i),vec2(0i),hi));
    let d=vec2<u32>(clamp(p+vec2(1i,1i),vec2(0i),hi));
    let tile=adaptive_sun_cell(a/vec2<u32>(8u),blocks_x,width);
    var tb=tile; var tc=tile; var td=tile;
    if any(b/vec2<u32>(8u)!=a/vec2<u32>(8u)) {tb=adaptive_sun_cell(b/vec2<u32>(8u),blocks_x,width);}
    if any(c/vec2<u32>(8u)!=a/vec2<u32>(8u)) {tc=adaptive_sun_cell(c/vec2<u32>(8u),blocks_x,width);}
    if all(d/vec2<u32>(8u)==b/vec2<u32>(8u)) {td=tb;}
    else if all(d/vec2<u32>(8u)==c/vec2<u32>(8u)) {td=tc;}
    else if any(d/vec2<u32>(8u)!=a/vec2<u32>(8u)) {td=adaptive_sun_cell(d/vec2<u32>(8u),blocks_x,width);}
    if (tile|tb|tc|td)==0u {return vec2(0.0);}
    var delta=mix(mix(adaptive_sun_value(tile,a,width),adaptive_sun_value(tb,b,width),f.x),
        mix(adaptive_sun_value(tc,c,width),adaptive_sun_value(td,d,width),f.x),f.y);
    let coverage=mix(mix(select(0.0,1.0,tile!=0u),select(0.0,1.0,tb!=0u),f.x),mix(select(0.0,1.0,tc!=0u),select(0.0,1.0,td!=0u),f.x),f.y);
    if (a.x%8u==3u && b.x==a.x+1u) || (a.y%8u==3u && c.y==a.y+1u) {
        // Restore the coarse interpolation term subtracted on the fine grid.
        // At full coverage: C(q)+I(F-C)+I(C)-C(q) == I(F).
        // Weight the correction by support at the outer guard boundary.
        var anchor=tile; var cell=a/8u;
        if anchor==0u {anchor=tb; cell=b/8u;}
        if anchor==0u {anchor=tc; cell=c/8u;}
        if anchor==0u {anchor=td; cell=d/8u;}
        let ca=adaptive_sun_coarse(anchor,cell,vec2<f32>(a),width);
        let cb=adaptive_sun_coarse(anchor,cell,vec2<f32>(b),width);
        let cc=adaptive_sun_coarse(anchor,cell,vec2<f32>(c),width);
        let cd=adaptive_sun_coarse(anchor,cell,vec2<f32>(d),width);
        let query_at=mix(mix(vec2<f32>(a),vec2<f32>(b),f.x),mix(vec2<f32>(c),vec2<f32>(d),f.x),f.y);
        let actual=adaptive_sun_coarse(anchor,cell,query_at,width);
        delta+=coverage*(mix(mix(ca,cb,f.x),mix(cc,cd,f.x),f.y)-actual);
    }
    return vec2(delta,coverage);
}
fn adaptive_sun_delta(uv:vec2<f32>)->f32 {return adaptive_sun_lookup(uv).x;}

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
