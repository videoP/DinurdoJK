// Experimental Coast offshore wave reconstruction. No displacement or optics changes.
// The original FFT fields still drive geometry, captures and the Coast simulation.
// d = slope.xy, horizontal strain.xx/zz; e = cross strain, foam, slope second
// moment, mesh-resolved share. Interpolate raw attributes, not unit normals.
struct NinjaOptBand {
    d: vec4<f32>,
    e: vec4<f32>,
}

fn ninja_opt_flags() -> u32 { return u32(ninja_host.shore.z + 0.5); }

fn ninja_opt_vertex_band(xz: vec2<f32>, spacing: f32, i: i32) -> NinjaOptBand {
    let empty = NinjaOptBand(vec4<f32>(0.0), vec4<f32>(0.0));
    if (ninja_opt_flags() & (1u << u32(i))) == 0u || ninja_host.config.x < 0.5 {
        return empty;
    }
    if ninja_host.detail.y * f32(CASCADES) <= f32(i) { return empty; }
    // Use a mesh-cell footprint for the explicit mip. The fragment also applies
    // its own projected footprint. Unresolved energy returns as roughness.
    let level = max(log2(max(spacing * waves.texels[i], 1e-6)), 0.0);
    let resolved = 1.0 - smoothstep(waves.info.x - 1.0, waves.info.x, level);
    if resolved <= 0.0 { return empty; }
    let copies = scatter(xz, i);
    let dr = copies_level(field_derivatives, copies, i, level);
    let er = copies_level(field_extras, copies, i, level);
    let d = mix_zero(dr, copies);
    let e = mix_mean(er, copies);
    return NinjaOptBand(d, vec4<f32>(mix_zero(er, copies).x, e.y, e.z, resolved));
}

// Preserve the existing medium-cascade persistent streak field, but move its
// read to the same vertex stage when medium interpolation is selected.
fn ninja_opt_vertex_old(xz: vec2<f32>, spacing: f32) -> f32 {
    if (ninja_opt_flags() & 2u) == 0u || ninja_host.config.x < 0.5 { return 0.0; }
    let level = max(log2(max(spacing * waves.texels.y, 1e-6)), 0.0);
    return textureSampleLevel(field_displacement, field_sampler, field_uv(xz, 1), 1, level).w;
}

fn ninja_opt_old(input: VertexOut, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    if (ninja_opt_flags() & 2u) != 0u { return input.medium_old; }
    return textureSampleGrad(field_displacement, field_sampler, field_uv(input.grid, 1), 1,
        dx / waves.tile.y, dy / waves.tile.y).w;
}

fn ninja_opt_pixel_band(xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, i: i32) -> NinjaOptBand {
    let copies = scatter(xz, i);
    let dr = copies_grad(field_derivatives, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
    let er = copies_grad(field_extras, copies, i, dx / waves.tile[i], dy / waves.tile[i]);
    let e = mix_mean(er, copies);
    return NinjaOptBand(mix_zero(dr, copies), vec4<f32>(mix_zero(er, copies).x, e.y, e.z, 1.0));
}

fn ninja_opt_wave(input: VertexOut, calm: f32, dx: vec2<f32>, dy: vec2<f32>, fft_detail: f32) -> JkaFastWave {
    let xz = input.grid;
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = shore_at(xz);
    let flags = ninja_opt_flags();
    let fine = (flags >> 2u) & 3u;
    var slope = vec2<f32>(0.0);
    var strain = vec3<f32>(0.0);
    var foam = 0.0;
    var variance = waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * waves.texels[i], 1e-6));
        var detail = (1.0 - smoothstep(waves.info.x - 1.0, waves.info.x, level))
            * clamp(fft_detail * f32(CASCADES) - f32(i), 0.0, 1.0);
        let kept = coast.scales[i];
        if detail <= 0.0 {
            variance += waves.slopes[i] * kept * kept;
            continue;
        }
        if i == 2 && fine != 0u {
            // The existing repeating Coast noise asset is sampled in world
            // space, with two decorrelated offsets, no finest FFT texture reads.
            // Match slope amplitude to the spectrum; fade before subpixel aliasing.
            var shown = 0.0;
            if fine == 1u && ninja_host.config.x > 0.5 && ninja_host.shore.w > 0.0 {
                let period = max(waves.slope_lengths[i] * 8.0, 0.2);
                let wind = waves.wind.xy;
                let span = max(length(dx), length(dy));
                shown = detail * (1.0 - smoothstep(period / 64.0, period / 16.0, span));
                if shown > 0.0 {
                    let uv = (xz - wind * waves.wind.z * 0.4) / period;
                    let a = textureSampleGrad(ninja_wet_noise, ninja_repeat, uv, dx / period, dy / period).r;
                    let b = textureSampleGrad(ninja_wet_noise, ninja_repeat, uv.yx + vec2<f32>(0.37, 0.61), dx.yx / period, dy.yx / period).r;
                    let noise = (vec2<f32>(a, b) - 0.5) * 2.0;
                    let gain = ninja_host.shore.w * sqrt(max(waves.slopes[i], 0.0));
                    slope += noise * gain * kept * shown * (1.0 - calm * waves.slick_shares[i]);
                }
            }
            // Keep the unresolved fine-wave energy instead of deleting the lobe.
            variance += waves.slopes[i] * kept * kept * (1.0 - shown * shown * 0.5 * min(ninja_host.shore.w * ninja_host.shore.w, 1.0));
            continue;
        }
        var band: NinjaOptBand;
        if i == 0 && (flags & 1u) != 0u {
            band = NinjaOptBand(input.heavy_d, input.heavy_e);
        } else if i == 1 && (flags & 2u) != 0u {
            band = NinjaOptBand(input.medium_d, input.medium_e);
        } else {
            band = ninja_opt_pixel_band(xz, dx, dy, i);
        }
        detail *= band.e.w;
        let d = band.d * kept;
        slope += d.xy * detail * (1.0 - calm * waves.slick_shares[i]);
        strain += vec3<f32>(d.zw, band.e.x * kept) * detail;
        foam = max(foam, band.e.y * kept * kept * detail);
        variance += mix(waves.slopes[i], max(band.e.z - dot(d.xy, d.xy), 0.0), detail) * kept * kept;
    }
    slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
    strain = raw_strain * jka_hybrid_crest_scale();
    let xx = 1.0 + strain.x;
    let zz = 1.0 + strain.y;
    let determinant = xx * zz - strain.z * strain.z;
    let normal = normalize(vec3<f32>(-(zz * slope.x - strain.z * slope.y),
        determinant, -(xx * slope.y - strain.z * slope.x)) + vec3<f32>(0.0, 1e-6, 0.0));
    // Open-sea composer intentionally disables spilling-crest cues; retain its
    // determinant correction and all later foam/wake/windrow processing.
    return JkaFastWave(normal, foam / clamp(determinant, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX), variance, determinant, 1.0);
}
