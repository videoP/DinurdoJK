// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section StaticLightGridSettings
struct StaticLightGridSettings {
    origin_enabled: vec4<f32>,
    inv_size: vec4<f32>,
    bounds: vec4<f32>,
};
// @djk-endsection

// @djk-section StaticPbrLighting
struct StaticPbrLighting {
    diffuse_factor: vec3<f32>,
    specular: vec3<f32>,
    ibl_radiance: vec3<f32>,
};
// @djk-endsection

// @djk-section VertexLightgridSample
struct VertexLightgridSample {
    direction: vec4<f32>,
    lighting: vec4<f32>,
};

// Match JKSunny's R_SetupEntityLightingGrid: lightmapped surfaces outside
// the grid still use its boundary samples instead of losing all PBR response.
fn pbr_lightgrid_uvw(position: vec3<f32>, origin: vec3<f32>, inverse_size: vec3<f32>, bounds: vec3<f32>) -> vec3<f32> {
    let grid = clamp((position - origin) * inverse_size, vec3<f32>(0.0), max(bounds - vec3<f32>(1.0), vec3<f32>(0.0)));
    return (grid + vec3<f32>(0.5)) / max(bounds, vec3<f32>(1.0));
}

// R_LightDirForPoint falls back to the surface normal for a lightgrid
// direction behind the face. This is the baked-light approximation, not
// an extra light or a change to authored deluxemaps.
fn pbr_lightgrid_direction(encoded: vec3<f32>, geometric_normal: vec3<f32>) -> vec3<f32> {
    let direction = encoded * 2.0 - vec3<f32>(1.0);
    if (dot(direction, direction) > 1e-5) {
        let normalized = normalize(direction);
        if (dot(normalized, geometric_normal) > 0.2) { return normalized; }
    }
    return geometric_normal;
}

fn sample_vertex_static_lightgrid(world_position: vec3<f32>, geometric_normal: vec3<f32>) -> VertexLightgridSample {
    var result: VertexLightgridSample;
    result.direction = vec4<f32>(0.0);
    result.lighting = vec4<f32>(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if (!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map) {
        return result;
    }
    let jka_position = vec3<f32>(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = textureSampleLevel(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
    if (sampled.a > 0.0) {
        // Rend2 R_LightDirForPoint uses the geometric-normal fallback at each
        // BSP vertex, NOT independently for every fragment. Interpolate those
        // resolved vectors across the surface before the normal-map BRDF.
        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = vec4<f32>(direction, 1.0);
    }
    return result;
}

fn q3map_effective_distance(light: PointLight, distance_to_light: f32) -> f32 {
    let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}

fn q3map_surface_angle(light: PointLight, ndotl: f32) -> f32 {
    if (light.shadow.y <= 0.5) {
        return ndotl;
    }
    // Source-map q3map point metadata is packed into negative emitter.w:
    // -1 = no angle attenuation, -2 = ordinary Lambert, <-2 = _anglescale.
    if (light.emitter.w > -1.5) {
        return 1.0;
    }
    var angle = ndotl;
    if (light.emitter.w < -2.0001) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}
// @djk-endsection

// @djk-section q3map_light_scalar
fn q3map_light_scalar(light: PointLight, distance_to_light: f32, surface_angle: f32) -> f32 {
    // color_intensity.a stores q3map photons / 255, so this returns exactly the
    // normalized lightmap-space scalar before authored light color is applied.
    let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if (light.shadow.y > 1.5) {
        // Quake3/JKA default: photons / distance^2 * angle. The radius is only
        // the q3map envelope used by clustering/culling and never softens falloff.
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if (light.shadow.y > 0.5) {
        // q3map2 linear: max(0, angle*photons*linearScale - distance*fade).
        // scene.rs stores radius = photons*linearScale/fade, so fade can be
        // eliminated algebraically. Unlike a normal edge fade, the distance term
        // is NOT multiplied by angle; this also keeps _anglescale behavior exact.
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}

fn q3map_fast_contribution_visible(light_scalar: f32) -> bool {
    // The reference compile uses -fast. q3map2 rejects scalar contributions <=
    // falloffTolerance (default 1) before light color is applied. The scalar here
    // is normalized from q3map's 0..255 lightmap accumulation domain.
    return light_scalar > (1.0 / 255.0);
}
// @djk-endsection

// @djk-section baked_additive_vertex_gain
fn baked_additive_vertex_gain(color: vec4<f32>, packed_rgb: f32) -> vec4<f32> {
    let packed = u32(round(packed_rgb));
    let authored = vec3<f32>(f32((packed >> 16u) & 255u),
        f32((packed >> 8u) & 255u), f32(packed & 255u)) / 255.0;
    // Baked sky gain can exceed 1.0 (up to 4x). Amplifying each additive
    // layer overexposes multi-stage effects such as this waterfall to white.
    // Additive overlays may lose sky light, but must never become brighter
    // than their original authored stage color. Preserve authored RGB/alpha.
    let gain = color.rgb / max(authored, vec3<f32>(1.0 / 255.0));
    return vec4<f32>(clamp(gain, vec3<f32>(0.0), vec3<f32>(1.0)), color.a);
}
// @djk-endsection

// @djk-section baked_local_moving_maybe
fn baked_local_moving_maybe(light: PointLight, position: vec3<f32>) -> bool {
    if !ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5 { return false; }
    if light.shape.x < 0.0 {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=select(1u,0u,d.x>=0.0);
        if a.y>a.x && a.y>=a.z { face=select(3u,2u,d.y>=0.0); }
        if a.z>a.x && a.z>a.y { face=select(5u,4u,d.z>=0.0); }
        let packed = u32(-light.shape.x - 1.0);
        if (packed & (1u << face)) == 0u { return false; }
        // AABB-conservative moving-caster octants, generated only by A/B
        // variant B. A ray cannot be occluded by geometry in another octant.
        // Mask zero is the legacy unfiltered path, so old saves/variants match.
        let octants = (packed >> 6u) & 255u;
        if octants != 0u {
            let octant = select(0u, 1u, d.x >= 0.0)
                | select(0u, 2u, d.y >= 0.0)
                | select(0u, 4u, d.z >= 0.0);
            if (octants & (1u << octant)) == 0u { return false; }
        }
    }
    return true;
}
fn baked_local_moving_visibility(light: PointLight, position: vec3<f32>, normal: vec3<f32>) -> f32 {
    if !baked_local_moving_maybe(light,position) { return 1.0; }
    var moving=light;
    let cubes=textureNumLayers(local_shadow_texture);
    if cubes < 16u { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}
// @djk-endsection

// @djk-section rend2_baked_color
fn rend2_baked_color(albedo: vec3<f32>, illumination: vec3<f32>, diffuse_factor: vec3<f32>, specular: vec3<f32>, legacy: bool) -> vec3<f32> {
    if (legacy) {
        return legacy_rgb_decode(legacy_rgb_encode(albedo) * legacy_rgb_encode(illumination) * diffuse_factor + specular);
    }
    return albedo * illumination * diffuse_factor + specular;
}

fn rend2_baked_light_factors(geometric_ndotl: f32, mapped_ndotl: f32) -> vec3<f32> {
    let direct_scale = 1.0 / max(geometric_ndotl, 0.25);
    let ambient_share = max(1.0 - geometric_ndotl * direct_scale, 0.0);
    return vec3<f32>(direct_scale, ambient_share, mapped_ndotl * direct_scale + ambient_share);
}

// Match Rend2 D_GGX + V_SmithJointApprox for authored RMO roughness. Its
// roughness is alpha, not the perceptual roughness used by our runtime lights.
// Include the PI radiance conversion and N.L from lightall here.
fn rend2_baked_specular_lobe(roughness: f32, nh: f32, nv: f32, nl: f32) -> f32 {
    let a2 = roughness * roughness;
    let d = (nh * a2 - nh) * nh + 1.0;
    let visibility = 0.5 / max(
        nl * (nv * (1.0 - roughness) + roughness)
        + nv * (nl * (1.0 - roughness) + roughness), 1e-6);
    return a2 * visibility * nl / max(d * d, 1e-8);
}

fn static_baked_pbr(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    lightmap_color: vec3<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> StaticPbrLighting {
    var result: StaticPbrLighting;
    result.diffuse_factor = vec3<f32>(1.0);
    result.specular = vec3<f32>(0.0);
    result.ibl_radiance = lightmap_color;
    if (!ENABLE_PBR || !ENABLE_DELUXE) {
        return result;
    }

    // Prefer a compiled deluxemap. Otherwise use the lightgrid direction,
    // with Rend2 R_LightDirForPoint's normal fallback for missing/invalid cells.
    let geometric_n = normalize(input.world_normal);
    var l = geometric_n;
    let deluxe_sample = textureSample(deluxemap_texture, lightmap_sampler, input.lightmap_uv);
    let jka_direction = deluxe_sample.rgb * 2.0 - vec3<f32>(1.0);
    let renderer_direction = vec3<f32>(jka_direction.x, jka_direction.z, -jka_direction.y);
    let compiled_deluxe = pbr_settings.deluxe.x > 0.5 && deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5;
    if (compiled_deluxe) {
        l = normalize(renderer_direction);
    } else if (static_lightgrid.origin_enabled.w > 0.5) {
        if (PBR_VERTEX_LIGHTGRID) {
            // The vertex shader already resolved Rend2's normal fallback.
            // Interpolating the direction avoids a hard per-pixel 0.2 cutoff.
            let interpolated_direction = input.pbr_lightgrid_direction.rgb;
            if (input.pbr_lightgrid_direction.a > 0.0
                && dot(interpolated_direction, interpolated_direction) > 1e-5) {
                l = normalize(interpolated_direction);
            }
        } else {
            // Kept for A/B builds with PBR_PROFILE_VERTEX_LIGHTGRID=false.
            let jka_position = vec3<f32>(input.world_position.x, -input.world_position.z, input.world_position.y);
            let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
                static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
            let encoded_direction = textureSample(static_lightgrid_direction, static_lightgrid_sampler, uvw);
            if (encoded_direction.a > 0.0) {
                l = pbr_lightgrid_direction(encoded_direction.rgb, geometric_n);
            }
        }
    }

    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    return evaluate_baked_pbr_value(result, surface, l, lightmap_color,
        clamp(pbr_settings.deluxe.y, 0.0, 1.0), ENABLE_DELUXE_SPECULAR,
        pbr_settings.values.w != 0u);
}

// Resource-free feature boundary. All inputs are values, not descriptors.
fn evaluate_baked_pbr_value(
    initial: StaticPbrLighting,
    surface: PbrSurface,
    l: vec3<f32>,
    lightmap_color: vec3<f32>,
    deluxe_specular_scale: f32,
    enable_specular: bool,
    legacy: bool,
) -> StaticPbrLighting {
    var result = initial;
    let factors = rend2_baked_light_factors(max(dot(surface.geometric_n, l), 0.0), max(dot(surface.n, l), 0.0));
    result.diffuse_factor = vec3<f32>(factors.z * (1.0 - surface.metallic) * mix(1.0, surface.ao, factors.y));
    result.ibl_radiance = lightmap_color * (factors.x * 3.14159265359 + factors.y * surface.ao);

    if (enable_specular && deluxe_specular_scale > 0.0) {
        let n = surface.specular_n;
        let v = surface.v;
        let ndotl = max(dot(n, l), 0.0);
        let ndotv = abs(dot(n, v)) + 1e-5;
        let half_vector = v + l;
        if (ndotl > 0.0 && dot(half_vector, half_vector) > 1e-8) {
            let h = normalize(half_vector);
            let lobe = rend2_baked_specular_lobe(surface.roughness, max(dot(n, h), 0.0), ndotv, ndotl);
            let f = fresnel_schlick(max(dot(h, v), 0.0), select(surface.f0, surface.baked_f0, legacy));
            let radiance = select(lightmap_color, legacy_rgb_encode(lightmap_color), legacy);
            result.specular = f * radiance * factors.x * lobe * deluxe_specular_scale;
        }
    }
    return result;
}
// @djk-endsection

// @djk-section baked_luminance
fn baked_luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn old_sun_texel_visible(pixel: vec2<i32>, receiver_depth: f32, sky_receiver_depth: f32, depth_bias: f32) -> f32 {
    let sky = textureLoad(sky_admission_texture, pixel, 4i, 0);
    let caster = textureLoad(shadow_texture, pixel, 4i, 0);
    let sky_ok = sky > 0.000001 && sky >= sky_receiver_depth - 0.0005;
    let caster_ok = receiver_depth + depth_bias >= caster;
    return select(0.0, 1.0, sky_ok && caster_ok);
}

fn original_sun_visibility(input: VertexOut, normal: vec3<f32>) -> f32 {
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    // Offset receiver *toward* the light in WORLD units to prevent large-map
    // reverse-Z precision and parallel-floor self-shadow stippling.
    let receiver = input.world_position + toward_old * 1.5;
    let clip = lighting_settings.original_sun_shadow_view_proj * vec4<f32>(receiver, 1.0);
    if (clip.w <= 0.0) { return 0.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) >= vec2<f32>(0.995)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 0.0; }
    let dims = vec2<i32>(textureDimensions(shadow_texture));
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let texel_center = uv * vec2<f32>(dims);
    let old_layer = 4i;
    let encoded_receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let slope = 1.0 - max(dot(normalize(normal), toward_old), 0.0);
    let depth_bias = 0.00035 + 0.001 * slope;
    // Fast path: five visibility taps detect uniform sun/shadow regions.
    // The 4x4 filter runs only in the penumbra, not over whole floors.
    let radius = lighting_settings.baked_indirect_adjust.z;
    let center_pixel = clamp(vec2<i32>(floor(texel_center)), vec2<i32>(0), dims - vec2<i32>(1));
    var sum = old_sun_texel_visible(center_pixel, ndc.z, encoded_receiver_depth, depth_bias);
    for (var k = 0i; k < 4i; k += 1i) {
        let corner = vec2<f32>(select(-1.0, 1.0, (k & 1) != 0),
            select(-1.0, 1.0, (k & 2) != 0));
        let loc = clamp(vec2<i32>(floor(texel_center + corner * radius)),
            vec2<i32>(0), dims - vec2<i32>(1));
        sum += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
    }
    if (sum <= 0.0 || sum >= 5.0 || radius <= 0.001) {
        return sum * 0.2;
    }
    // Deterministic screen-resolution-independent 4x4 PCF, including SKY.
    var visible = 0.0;
    for (var y = 0i; y < 4i; y += 1i) {
        for (var x = 0i; x < 4i; x += 1i) {
            let step_xy = (vec2<f32>(f32(x), f32(y)) - vec2<f32>(1.5)) / 1.5;
            let loc = clamp(vec2<i32>(floor(texel_center + step_xy * radius)),
                vec2<i32>(0), dims - vec2<i32>(1));
            visible += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
        }
    }
    return visible * 0.0625;
}
// @djk-endsection

// @djk-section baked_sky_overlay_gain
fn baked_sky_overlay_gain(uv: vec2<f32>) -> vec3<f32> {
    let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0).gba;
    return packed / max(vec3<f32>(1.0) - packed, vec3<f32>(0.001));
}

// Absolute sky irradiance for Realtime only; never sample authored RGB.
fn realtime_bsp_sky(uv: vec2<f32>) -> vec3<f32> {
    if (lighting_settings.baked_sun_debug_mode.w & (1u << 6u)) == 0u { return vec3(0.0); }
    if uv.x < 0.0 || uv.y < 0.0 { return vec3(0.0); }
    if (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) != 0u { return vec3(0.0); }
    let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0);
    if abs(packed.r - 0.5) > 0.01 { return vec3(0.0); }
    return packed.gba / max(vec3(1.0) - packed.gba, vec3(0.001));
}

// Post-lightmap environmental layers are surface colour, not emitted light.
// Sample the same bound composed lightmap as the base. In Fully Realtime
// the authored lightmap is intentionally ignored, just as for the base.
fn relit_environment_overlay_gain(uv: vec2<f32>, position: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    if (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) == 0u {
        return max(textureSampleLevel(lightmap_texture, lightmap_sampler, uv, 0.0).rgb, vec3<f32>(0.0));
    }
    var gain = max(lighting_settings.map_ambient.rgb, vec3<f32>(0.0)) + realtime_bsp_sky(uv);
    if lighting_settings.runtime_sun_radiance.w < 0.5 { return gain; }
    let facing = max(dot(normalize(normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if facing <= 0.0 { return gain; }
    if all(lighting_settings.runtime_sun_radiance.rgb <= vec3<f32>(0.0)) { return gain; }
    var receiver: VertexOut;
    receiver.world_position = position;
    receiver.world_normal = normal;
    receiver.lightmap_uv = uv;
    return gain + lighting_settings.runtime_sun_radiance.rgb * facing * sun_shadow_transmission(receiver, normal);
}

fn baked_indirect_tone(rgb: vec3<f32>) -> vec3<f32> {
    let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if (power > 1.0001) {
        // Lightmap textures are sampled in linear light. Power curves must be
        // applied to luminance as a common RGB gain, not to channels separately.
        // This is highlight-preserving tone shaping, not true light separation.
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = mix(low_light_gain, 1.0, highlight_weight);
    }
    let gray = vec3<f32>(luminance);
    return max(mix(gray, rgb, saturation) * (intensity * curve_gain), vec3<f32>(0.0));
}

// Q3Map2 applies gamma, then a hue-preserving exponential exposure, then
// overbright compensation. Undo that transform BEFORE subtracting photon units.
fn baked_file_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb / 12.92, pow((rgb + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), rgb > vec3<f32>(0.04045));
}
fn baked_linear_to_file(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb * 12.92, 1.055 * pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055, rgb > vec3<f32>(0.0031308));
}
fn subtract_authored_baked_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    let fit = input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if (strength > 0.0 && flux > 0.0) {
        var encoded = lightmap;
        if (fit.w > 0.0) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        // Default compiler output has zero exposure and stores photon values
        // directly until saturation. Positive exposure uses the exponential curve.
        var raw_gamma = compensated * 255.0;
        if (fit.x > 0.0) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, vec3<f32>(0.0)), vec3<f32>(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, vec3<f32>(0.0));
        let gamma_residual = pow(residual / 255.0, vec3<f32>(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if (fit.x > 0.0) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if (fit.w > 0.0) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, vec3<f32>(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if (debug_mode == 1u) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return vec3<f32>(fraction, fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return mix(vec3<f32>(1.0, 0.03, 0.02), vec3<f32>(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}

// Filtering exposed samples before inverse lighting loses energy at edges:
// inverse(mean(exposure(L))) != mean(L). Subtract at each original luxel first.
fn sample_authored_baked_sun(lightmap: vec3<f32>, input: VertexOut) -> vec3<f32> {
    if (lighting_settings.baked_sun_direction_strength.w <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u) {
        return baked_indirect_tone(lightmap);
    }
    let dimensions = vec2<i32>(textureDimensions(lightmap_texture));
    let position = input.lightmap_uv * vec2<f32>(dimensions) - vec2<f32>(0.5);
    let origin = vec2<i32>(floor(position));
    let fraction = fract(position);
    let offsets = array<vec2<i32>, 4>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    let weights = vec4<f32>((1.0 - fraction.x) * (1.0 - fraction.y), fraction.x * (1.0 - fraction.y),
        (1.0 - fraction.x) * fraction.y, fraction.x * fraction.y);
    var result = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let coordinate = clamp(origin + offsets[i], vec2<i32>(0), dimensions - vec2<i32>(1));
        let texel = textureLoad(lightmap_texture, coordinate, 0);
        result += subtract_authored_baked_sun(texel.rgb, texel.a, input) * weights[i];
    }
    if (lighting_settings.baked_sun_debug_mode.x == 0u) { return baked_indirect_tone(result); }
    return result;
}
// @djk-endsection

// @djk-section light_bsp_surface
fn light_bsp_surface(coarse_lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    // ONE shade_baked_local call site: under hardware RT its lamp loop inlines
    // ray queries, and the driver compiles every call site into each world PSO.
    // Fully Realtime: the authored lightmap/vertex light is discarded. A flat
    // ambient (shared relighting ambient control) supplies independent fill;
    // the live sun/moon below supplies direct light with CSM shadows.
    let fully_realtime = (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u;
    let static_receiver = !fully_realtime && static_sun_lightmap_receiver(input);
    var lightmap=coarse_lightmap;
    if !fully_realtime && (lighting_settings.baked_sun_debug_mode.w & (1u<<15u))!=0u && baked_local_receiver(input) {
        lightmap=max(lightmap+adaptive_local_delta(input.lightmap_uv),vec3(0.0));
    }
    // Composed RGB is the answer when there is no receiver correction.
    // Do not enter the vertex/fallback paths or calculate cascade depth.
    if static_receiver
        && (lighting_settings.baked_sun_debug_mode.w & ((1u << 10u) | (1u << 11u) | 1u)) == 0u
        && (lighting_settings.baked_sun_debug_mode.z & 8u) == 0u
        && (flux <= 0.0 || !ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5) {
        if flux > 0.0 && lighting_settings.runtime_sun_radiance.w > 0.5 {
            return max(lightmap, vec3(0.0));
        }
        return lightmap;
    }
    let cached_vertex = (lighting_settings.baked_sun_debug_mode.w & (1u << 12u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
    // Live: the composed page holds the traced map lamps and nothing else.
    let realtime_lamps = fully_realtime && !cached_vertex && baked_local_receiver(input);
    var unshadowed: vec3<f32>;
    if fully_realtime {
        // Shared linear RGB ambient, independent of live GI coverage.
        unshadowed = lighting_settings.map_ambient.rgb;
        if cached_vertex { unshadowed += lightmap; }
        else if lightmapped_shadow_receiver(input) { unshadowed += realtime_bsp_sky(input.lightmap_uv); }
        if realtime_lamps { unshadowed += max(lightmap, vec3(0.0)); }
    } else if cached_vertex {
        unshadowed = lightmap;
    } else if static_receiver {
        unshadowed = shade_composed_sun(lightmap, flux, input);
    } else {
        // WGSL select evaluates both operands. Do not reconstruct authored
        // sunlight when the compositor has already supplied this receiver.
        unshadowed = lightmap;
        if !composed_lightmap_receiver(input) {
            unshadowed = remove_baked_sun(lightmap, flux, input);
        }
    }
    if static_receiver && (lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u {return unshadowed;}
    var remaining = unshadowed;
    if (!fully_realtime || realtime_lamps) && !cached_vertex
        && (lighting_settings.baked_sun_debug_mode.w & 1u) != 0u {
        remaining = shade_baked_local(unshadowed, input);
    }
    // Live: the map's _minlight is a floor under all its light, as Baked composes it.
    let lowest = select(remaining, max(remaining, lighting_settings.map_minlight.rgb), fully_realtime);
    if (static_receiver || (cached_vertex && (lighting_settings.baked_sun_debug_mode.w & (1u << 13u)) != 0u) || lighting_settings.baked_sun_debug_mode.x != 0u
        || lighting_settings.runtime_sun_radiance.w < 0.5) {
        return lowest;
    }
    let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if (facing <= 0.0 || all(lighting_settings.runtime_sun_radiance.rgb <= vec3<f32>(0.0))) { return lowest; }
    let visibility = sun_shadow_transmission(input, input.world_normal);
    return max(remaining + lighting_settings.runtime_sun_radiance.rgb * facing * visibility, lowest);
}
// @djk-endsection

// @djk-section IrradianceVolumeSettings
struct IrradianceVolumeSettings {
    // Bevy LightProbe model: world -> unit 1x1x1 probe cube centered at origin.
    light_from_world: mat4x4<f32>,
    // xyz: per-axis falloff ratio, w: irradiance-volume intensity.
    falloff_intensity: vec4<f32>,
    // x: volume present/enabled. Remaining components are padding.
    volume_enabled_pad: vec4<f32>,
};
// @djk-endsection

// @djk-section bevy_irradiance_volume_light
// Bevy's non-bindless/single-texture LightProbe query and irradiance-volume
// sampler. The map adapter supplies one volume, but the runtime behavior matches
// Bevy's bounded unit-cube probe model, per-axis falloff weighting, intensity,
// clamp-to-texel-center atlas sampling and Valve ambient-cube N² basis.
struct BevyIrradianceVolumeSample {
    irradiance: vec3<f32>,
    weight: f32,
};

fn bevy_irradiance_volume_light(world_position: vec3<f32>, N: vec3<f32>) -> BevyIrradianceVolumeSample {
    var result: BevyIrradianceVolumeSample;
    result.irradiance = vec3<f32>(0.0);
    result.weight = 0.0;
    if (!ENABLE_IRRADIANCE_VOLUME || irradiance_volume_info.volume_enabled_pad.x < 0.5) {
        return result;
    }

    // Direct port of Bevy light_probe_iterator_next()'s probe-space containment
    // and falloff weight calculation. Probe space is a 1x1x1 cube at ±0.5.
    let probe_space_pos = (irradiance_volume_info.light_from_world * vec4<f32>(world_position, 1.0)).xyz;
    let falloff = max(irradiance_volume_info.falloff_intensity.xyz, vec3<f32>(0.0001));
    let axis_weights = clamp(
        (vec3<f32>(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        vec3<f32>(0.0),
        vec3<f32>(1.0)
    );
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if (weight == 0.0) {
        return result;
    }

    // Match Bevy: derive the logical probe resolution from the packed 3D
    // texture itself instead of duplicating dimensions in probe metadata.
    let atlas_resolution = vec3<f32>(textureDimensions(irradiance_volume));
    let resolution = atlas_resolution / vec3<f32>(1.0, 2.0, 3.0);
    // Direct port of Bevy irradiance_volume_light(): clamp to voxel centers to
    // keep hardware trilinear filtering from bleeding across packed cube faces.
    let stp = clamp(
        (probe_space_pos + vec3<f32>(0.5)) * resolution,
        vec3<f32>(0.5),
        resolution - vec3<f32>(0.5)
    );
    let uvw = stp / atlas_resolution;
    let normal = normalize(N);
    let neg_offset = select(vec3<f32>(0.0), vec3<f32>(0.5), normal < vec3<f32>(0.0));
    let uvw_x = uvw + vec3<f32>(0.0, neg_offset.x, 0.0);
    let uvw_y = uvw + vec3<f32>(0.0, neg_offset.y, 1.0 / 3.0);
    let uvw_z = uvw + vec3<f32>(0.0, neg_offset.z, 2.0 / 3.0);
    let rgb_x = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_x, 0.0).rgb;
    let rgb_y = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_y, 0.0).rgb;
    let rgb_z = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_z, 0.0).rgb;
    let NN = normal * normal;

    // Bevy accumulates weighted probes then divides by total weight. With this
    // map's one source volume that normalization cancels the non-zero weight,
    // but retaining the exact weighted form keeps the probe-management semantics
    // faithful and makes the boundary/containment behavior identical.
    let weighted = (rgb_x * NN.x + rgb_y * NN.y + rgb_z * NN.z)
        * irradiance_volume_info.falloff_intensity.w * weight;
    result.irradiance = weighted / weight;
    result.weight = weight;
    return result;
}
// @djk-endsection
