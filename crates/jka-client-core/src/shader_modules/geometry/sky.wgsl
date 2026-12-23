// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section sky_vertex
fn sky_vertex(input: VertexIn, instance_index: u32, legacy_dlight_surface_id: u32) -> VertexOut {
    var output = world_vertex(input, instance_index, legacy_dlight_surface_id);
    output.clip_position.z = 0.0;
    return output;
}
// @djk-endsection

// @djk-section sky_uv
fn sky_uv(s: f32, t: f32) -> vec2<f32> {
    // Quake 3 MakeSkyVec maps [-1,1] to [0,1] and flips T. Keep a tiny
    // inset to avoid bilinear/trilinear sampling across a face edge.
    return clamp(vec2<f32>((s + 1.0) * 0.5, (1.0 - t) * 0.5), vec2<f32>(0.001), vec2<f32>(0.999));
}

// Cloud layer of a sky shader (R_InitSkyTexCoords). The view direction `d`
// (JKA axes, z up) is projected onto a spherical shell `height` above a
// 4096-unit-radius ground sphere, and the direction from the sphere's centre to
// that point gives the base coordinates as two angles in radians. The stage's
// tcMods are then applied on top, exactly like any other stage.
fn sky_cloud_uv(d: vec3<f32>, height: f32) -> vec2<f32> {
    let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return vec2<f32>(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}
// @djk-endsection

// @djk-section sky_cloud_stage_color
fn sky_cloud_stage_color(vertex_color: vec4<f32>) -> vec4<f32> {
    var stage_color = material.color;
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * (vec3<f32>(1.0) - vertex_color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}

// Preserve the map's original art in daylight. At night, gently suppress
// chroma (rod-dominated viewing) and diminish red > green > blue in linear RGB.
// Preserve alpha: authored sky cloud blends/alpha-tests must remain unchanged.
fn vanilla_sky_night_tone(color: vec4<f32>) -> vec4<f32> {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let muted = mix(color.rgb, vec3<f32>(luminance), night * 0.35);
    let night_gain = mix(vec3<f32>(1.0), vec3<f32>(0.0125, 0.01875, 0.03), vec3<f32>(night));
    return vec4<f32>(muted * night_gain, color.a);
}

fn sky_cloud_color(input: VertexOut, d: vec3<f32>) -> vec4<f32> {
    // The engine never draws clouds on the bottom face of the sky box.
    let a = abs(d);
    if (d.z < 0.0 && a.z >= a.x && a.z >= a.y) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), vec3<f32>(0.0));
    let base = textureSample(base_texture, base_sampler, uv) * sky_cloud_stage_color(input.color);
    if ((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}
// @djk-endsection

// @djk-section outer_sky_identity_light
fn outer_sky_identity_light(color: vec4<f32>) -> vec4<f32> {
    let sky_flags = camera.render_flags.y;
    var compensated = color;
    if ((sky_flags & 131072u) != 0u) {
        compensated = vec4<f32>(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if ((sky_flags & 262144u) != 0u) {
        compensated = vec4<f32>(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}
// @djk-endsection

// @djk-section sample_outer_sky
fn sample_outer_sky(d: vec3<f32>) -> vec4<f32> {
    return outer_sky_identity_light(sample_outer_sky_raw(d));
}
fn sample_outer_sky_raw(d: vec3<f32>) -> vec4<f32> {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if (d.x >= 0.0) {
            return textureSample(sky_rt, sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return textureSample(sky_lf, sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if (a.y >= a.x && a.y >= a.z) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if (d.y >= 0.0) {
            return textureSample(sky_bk, sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return textureSample(sky_ft, sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if (d.z >= 0.0) {
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return textureSample(sky_dn, sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}

// Fast native PSO for the normal TaystJK outerbox stage only. Its material
// identity guarantees six sky faces, so it never tests cloud/no-outerbox modes
// and never uses discard; this permits early depth rejection of covered sky.
// The optional fractal override still behaves exactly as before.
// Sky cost sweep. Diagnostic modes affect only outer skybox texture shading.
// They deliberately retain sky BSP geometry, its pipeline, and framebuffer writes.
// Mode 1: raster/fill/color write, no texture. Mode 2: one texel repeatedly.
// Mode 3: one face with varying projective UV. Mode 0: original six-face selection.
fn sample_sky_cost_probe(d: vec3<f32>, probe: u32) -> vec4<f32> {
    if (probe == 1u) {
        return vec4<f32>(0.2, 0.4, 0.6, 1.0);
    }
    if (probe == 2u) {
        return textureSample(sky_rt, sky_sampler, vec2<f32>(0.5, 0.5));
    }
    if (probe == 3u) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}
// @djk-endsection

// @djk-section sky_box_direction
fn sky_box_direction(face: u32, p: f32, q: f32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(1.0, -p, q); }   // rt: +X, sky_uv(-d.y, d.z)
        case 1u: { return vec3<f32>(p, 1.0, q); }    // bk: +Y, sky_uv(d.x, d.z)
        case 2u: { return vec3<f32>(-1.0, p, q); }   // lf: -X, sky_uv(d.y, d.z)
        case 3u: { return vec3<f32>(-p, -1.0, q); }  // ft: -Y, sky_uv(-d.x, d.z)
        case 4u: { return vec3<f32>(-q, -p, 1.0); }  // up: +Z, sky_uv(-d.y, -d.x)
        default: { return vec3<f32>(q, -p, -1.0); }  // dn: -Z, sky_uv(-d.y, d.x)
    }
}

// Renderer space is JKA [x, z, -y]. Any box size works: depth is forced to the
// far value exactly as sky_vertex does for the BSP sky polygons.
fn sky_box_clip(d: vec3<f32>) -> vec4<f32> {
    let position = camera.camera_pos_time.xyz + vec3<f32>(d.x, d.z, -d.y) * 1024.0;
    var clip = camera.view_proj * vec4<f32>(position, 1.0);
    clip.z = 0.0;
    return clip;
}
// @djk-endsection

// @djk-section sky_box_uv
fn sky_box_uv(uv: vec2<f32>) -> vec2<f32> {
    return clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
}
// @djk-endsection
