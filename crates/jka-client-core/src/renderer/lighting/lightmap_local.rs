//! Static local-light inputs and bounded lightmap-space irradiance.
//! The sunlight worker owns geometry, cancellation and the shared compositor.
use crate::renderer::{scene, Vec3};

pub const AUTHORED: u32 = crate::materials::ADDED_MAP_LIGHT_AUTHORED;
pub const FX: u32 = 1 << 4;
pub const FLARES: u32 = scene::WORLD_FLARE_SHADOW_SOURCE;
pub const ALL: u32 = crate::materials::SHADER_LIGHT_ALL | AUTHORED | FX | FLARES;
pub const DEFAULT_SOURCES: u32 =
    crate::materials::SHADER_LIGHT_GLOW | crate::materials::SHADER_LIGHT_EMISSIVE_COMPANION;
// Reserve three array layers for the RGB sum used by moving sun shadows.
/// Per-light layers of the moving-shadow correction (2D array limit 256, less
/// the RGB sum). Lamps past it still light the map through the sum; their
/// moving shadows use the inferred path.
pub(super) const MAX_LAYERS: usize = 253;

/// Original lightmap/illumination selection. World flares never generate
/// irradiance, even when their independent lamp-shadow toggle is enabled.
/// One q3map2 piece of a merged area fixture: its share of the photons
/// (value * piece area * areaScale), its own envelope, and the disc spread of
/// its own area rather than the whole fixture's.
pub(in crate::renderer) fn piece_light(light: &scene::DynamicLight, piece: &[f32; 4]) -> scene::DynamicLight {
    let fraction = piece[3].clamp(0.0, 1.0);
    let photons = light.intensity * 255.0 * fraction;
    let mut out = *light;
    out.position = [piece[0], piece[1], piece[2]];
    out.intensity = light.intensity * fraction;
    out.radius = photons.max(0.0).sqrt().clamp(64.0, 16384.0);
    out.extra_distance = light.extra_distance * fraction.sqrt();
    out
}

// Authored lamps suppress overlapping shader promotions, but never flares.
// A merged GPU light can have several sources with different permissions.
fn source_bits(light: &scene::DynamicLight, authored_enabled: bool) -> u32 {
    if !light.surface_lighting { return 0; }
    let reason = light.shader_promotion_mask;
    if authored_enabled && reason & crate::materials::SHADER_LIGHT_AUTHORED_OVERLAP != 0 {
        return 0;
    }
    if reason == 0 && light.emitter_normal.iter().any(|v| v.abs() > 1e-6) {
        return AUTHORED;
    }
    reason & (ALL & !FLARES)
}

pub(in crate::renderer) fn source_enabled(light: &scene::DynamicLight, mask: u32) -> bool {
    source_bits(light, mask & AUTHORED != 0) & mask != 0
}

/// Gain is applied to linear emitted RGB and lamp-shadow power, not radius
/// or geometry. A source with overlapping promotion reasons uses the maximum
/// enabled gain, not their sum; authored precedence remains unchanged.
/// Keep non-illuminating (shadow-only) entries and ordinary point lights
/// unchanged. Called on copies so toggling gain never compounds.
/// `estimate` is the r_glowLightEstimate per-fixture gain; it only applies to
/// shader-promoted sources (authored q3map lamps already carry their value).
pub(in crate::renderer) fn scaled_source(mut light: scene::DynamicLight, mask: u32, strengths: [u8; 4], estimate: f32) -> scene::DynamicLight {
    if let Some(gain) = source_gain(&light, mask, strengths, estimate) {
        if gain != 1.0 {
            light.color = light.color.map(|c| c * gain);
            // Lamp-shadow receiver strength (GPU shape.y) follows the lamp.
            light.shadow_power *= shadow_gain(gain);
        }
    }
    light
}

/// Bake-side gain: scales photons rather than RGB, so a q3map2 area lamp's
/// envelope (sqrt(photons), as `piece_light` and q3map2 derive it) grows with
/// it. Scaling only RGB would cut a 50x lamp off at its 1x envelope.
/// The runtime keeps `scaled_source`: its smooth conversion maps photons to
/// a quarter-envelope peak that does not change with photons.
pub(in crate::renderer) fn scaled_bake_source(mut light: scene::DynamicLight, mask: u32, strengths: [u8; 4], estimate: f32) -> scene::DynamicLight {
    let Some(gain) = source_gain(&light, mask, strengths, estimate) else { return light; };
    if gain == 1.0 { return light; }
    light.intensity *= gain;
    light.shadow_power *= shadow_gain(gain);
    if light.falloff == scene::DynamicLightFalloff::InverseSquare
        && light.emitter_normal.iter().any(|v| v.abs() > 1e-6) {
        light.radius = (light.intensity * 255.0).max(0.0).sqrt().clamp(64.0, 16384.0);
    }
    light
}

/// The same lamp at the highest strength step and without the faint-light
/// cutoff. Its visibility is traced once and serves every strength below it.
pub(super) fn trace_source(light: &scene::DynamicLight, mask: u32, estimate: f32) -> scene::DynamicLight {
    let mut out = scaled_bake_source(*light, mask, [crate::ui::MAP_LIGHT_GAIN_MAX; 4], estimate);
    out.shader_promotion_mask = 0;
    out.shadow_power = 0.0;
    out.color = [1.0; 3];
    out
}

/// Unshadowed light of a lamp at its own strength and as its `trace_source`.
pub(super) fn strength_pair(light: &scene::DynamicLight, source: &scene::DynamicLight, shape: Option<&scene::LampShape>, p: Vec3, n: Vec3) -> (f32, f32) {
    let traced = fixture_unoccluded(source, shape, p, n);
    if traced <= 0.0 { return (0.0, 0.0); }
    let shown = match bake_quad(light, shape) {
        // The polygon integral is identical; only the envelopes differ.
        Some(q) => traced * quad_scale(light, q, p) / quad_scale(source, q, p),
        None => fixture_unoccluded(light, shape, p, n),
    };
    (shown, traced)
}

/// Zero power would switch `local_shadow_importance` to its point-light
/// fallback; a lamp fitted to zero light keeps a negligible positive power.
pub(in crate::renderer) fn shadow_gain(gain: f32) -> f32 { gain.max(1.0e-4) }

/// Strength step times estimate; None when the source adds no light (its
/// shadow-only uses then keep their authored power).
pub(in crate::renderer) fn source_gain(light: &scene::DynamicLight, mask: u32, strengths: [u8; 4], estimate: f32) -> Option<f32> {
    if !source_enabled(light, mask) { return None; }
    let reasons = if light.shader_promotion_mask == 0 { AUTHORED }
        else { light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ALL };
    let mut step = 0u8;
    for (i, value) in strengths.into_iter().enumerate() {
        if reasons & mask & (1 << i) != 0 { step = step.max(value); }
    }
    let gains = crate::ui::MAP_LIGHT_GAINS;
    let strength = gains[usize::from(step).min(gains.len() - 1)];
    let estimate = if light.shader_promotion_mask != 0 && estimate.is_finite() { estimate.max(0.0) } else { 1.0 };
    Some(strength * estimate)
}

fn shadow_bits(light: &scene::DynamicLight, authored_enabled: bool) -> u32 {
    let flare = if light.surface_lighting { light.shader_promotion_mask & FLARES } else { 0 };
    source_bits(light, authored_enabled) | flare
}

pub(in crate::renderer) fn shadow_source_enabled(light: &scene::DynamicLight, mask: u32) -> bool {
    shadow_bits(light, mask & AUTHORED != 0) & mask != 0
}

// Keep both cases so changing lamp settings never invalidates the index.
// Only the immutable provenance is shared. Selection, PVS and the user's
// enable mask remain live.
pub(in crate::renderer) fn shadow_source_masks(
    count: usize, sources: &[(usize, scene::DynamicLight)],
) -> Vec<[u32; 2]> {
    if sources.is_empty() { return Vec::new(); }
    let mut masks = vec![[0; 2]; count];
    for (index, light) in sources {
        masks[*index][0] |= shadow_bits(light, false);
        masks[*index][1] |= shadow_bits(light, true);
    }
    masks
}

impl crate::renderer::WorldGpu {
    pub(in crate::renderer) fn shadow_source_active(&self, index: usize, mask: u32) -> bool {
        self.shadow_source_masks.get(index)
            .is_some_and(|bits| bits[usize::from(mask & AUTHORED != 0)] & mask != 0)
    }
}

/// Per-light R32F irradiance stays within 64 MiB, independently of the sun.
/// Lower-resolution local pages preserve the original UV charts and page count.
pub(super) fn output_sizes(base: &[[u32; 2]], lights: usize, limit: u32) -> Vec<[u32; 2]> {
    if lights == 0 {
        return Vec::new();
    }
    budget_sizes(base, lights.min(MAX_LAYERS) + 3, limit)
}

/// The compositor's RGB lamp sum: three R32F layers under the same 64 MiB cap,
/// so it stays at the original luxel resolution for ordinary BSP atlases.
/// Charts thinner than a reduced per-light texel then keep their own light.
pub(super) fn total_sizes(base: &[[u32; 2]], lights: usize, limit: u32) -> Vec<[u32; 2]> {
    if lights == 0 {
        return Vec::new();
    }
    budget_sizes(base, 3, limit)
}

fn budget_sizes(base: &[[u32; 2]], layers: usize, limit: u32) -> Vec<[u32; 2]> {
    if base.is_empty() {
        return Vec::new();
    }
    let mut divisor = 1u32;
    loop {
        let sizes: Vec<_> = base
            .iter()
            .map(|s| [s[0].div_ceil(divisor).max(1), s[1].div_ceil(divisor).max(1)])
            .collect();
        let bytes: u64 = sizes
            .iter()
            .map(|s| u64::from(s[0]) * u64::from(s[1]) * layers as u64 * 4)
            .sum();
        if bytes <= 64 * 1024 * 1024 && sizes.iter().all(|s| s[0] <= limit && s[1] <= limit) {
            return sizes;
        }
        if divisor >= 16384 {
            return Vec::new();
        }
        divisor *= 2;
    }
}

/// Fixed fixture geometry shared by direct and GI baking. Match the runtime
/// rectangle's half extents, surface centre and cutoff (state.rs).
pub(super) fn bake_quad(light: &scene::DynamicLight, shape: Option<&scene::LampShape>) -> Option<scene::LampQuad> {
    if light.falloff != scene::DynamicLightFalloff::InverseSquare { return None; }
    let q = shape?.quad?;
    let n = Vec3::from_array(light.emitter_normal).normalize_or_zero();
    (n.length_squared() > 0.5 && Vec3::from_array(q.axis_x).length_squared() > 0.0 && q.half_y > 0.0).then_some(q)
}

pub(super) fn quad_radius(light: &scene::DynamicLight, q: scene::LampQuad) -> f32 {
    (light.radius * 0.5).max(32.0) + Vec3::from_array(q.axis_x).length().hypot(q.half_y)
}

/// Exact conservative influence envelope of the existing fixture evaluator.
/// Geometry, not promotion provenance, determines the footprint. A strip or
/// a disconnected set of pieces must not be culled using only its centroid.
pub(super) fn fixture_bounds(light: &scene::DynamicLight, shape: Option<&scene::LampShape>) -> (Vec3, Vec3) {
    if let Some(q) = bake_quad(light, shape) {
        let center = Vec3::from_array(q.center) + Vec3::from_array(light.emitter_normal).normalize_or_zero() * 8.0;
        let radius = Vec3::splat(quad_radius(light, q));
        return (center - radius, center + radius);
    }
    let pieces = shape.filter(|_| light.falloff == scene::DynamicLightFalloff::InverseSquare)
        .map_or(&[][..], |s| s.pieces.as_slice());
    if pieces.is_empty() {
        let center = Vec3::from_array(light.position);
        let radius = Vec3::splat(light.radius.max(0.0));
        return (center - radius, center + radius);
    }
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for piece in pieces {
        let l = piece_light(light, piece);
        let center = Vec3::from_array(l.position);
        let radius = Vec3::splat(l.radius);
        lo = lo.min(center - radius);
        hi = hi.max(center + radius);
    }
    (lo, hi)
}

/// GPU local mode: ignore sub-display-quantization tails of promoted lights.
/// The envelope is conservative for the maximum RGB channel, including all
/// pieces of a fixture. The actual per-receiver integral is tested separately.
pub(super) const GPU_LOCAL_CUTOFF:f32=1.0/1024.0;
pub(super) fn gpu_promoted(light:&scene::DynamicLight)->bool {
    light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ALL != 0
}
pub(super) fn gpu_fixture_bounds(light:&scene::DynamicLight,shape:Option<&scene::LampShape>)->(Vec3,Vec3) {
    let original=fixture_bounds(light,shape);
    if !gpu_promoted(light) {return original;}
    let strength=light.intensity.max(0.0)*light.color.into_iter().fold(0.0f32,f32::max);
    if strength<=0.0 {return (Vec3::splat(f32::INFINITY),Vec3::splat(f32::NEG_INFINITY));}
    let (lo,hi)=if let Some(q)=bake_quad(light,shape) {
        // Conservative solid-angle upper bound; distance to any point of
        // the rectangle, not its centroid (long strips retain their ends).
        let center=Vec3::from_array(q.center);
        let r=Vec3::splat(Vec3::from_array(q.axis_x).length().hypot(q.half_y)+(6.0*strength/GPU_LOCAL_CUTOFF).sqrt());
        (center-r,center+r)
    } else if light.falloff==scene::DynamicLightFalloff::InverseSquare {
        let r=Vec3::splat((strength/GPU_LOCAL_CUTOFF).sqrt());
        let pieces=shape.map_or(&[][..],|s|s.pieces.as_slice());
        if pieces.is_empty() {let p=Vec3::from_array(light.position);(p-r,p+r)} else {
            let mut lo=Vec3::splat(f32::INFINITY);let mut hi=Vec3::splat(f32::NEG_INFINITY);
            for p in pieces {let p=Vec3::new(p[0],p[1],p[2]);lo=lo.min(p-r);hi=hi.max(p+r);}
            (lo,hi)
        }
    } else {
        let r=Vec3::splat(light.radius*(1.0-(GPU_LOCAL_CUTOFF/(0.35*strength)).sqrt()).clamp(0.0,1.0));
        let p=Vec3::from_array(light.position);(p-r,p+r)
    };
    (original.0.max(lo),original.1.min(hi))
}
pub(super) fn gpu_cutoff_weight(light:&scene::DynamicLight,incident:f32)->f32 {
    if !gpu_promoted(light) {return 1.0;}
    let e=incident*light.color.into_iter().fold(0.0f32,f32::max);
    ((e-GPU_LOCAL_CUTOFF)/GPU_LOCAL_CUTOFF).clamp(0.0,1.0)
}

/// Same normalized Lambert polygon integral as light_interface.wgsl (LTC
/// identity transform). Clip to the receiver horizon before integrating.
fn quad_form_factor(center: Vec3, ex: Vec3, ey: Vec3, p: Vec3, n: Vec3) -> f32 {
    let d = center - p;
    let corners = [d-ex-ey, d+ex-ey, d+ex+ey, d-ex+ey];
    let mut clipped = [Vec3::ZERO; 8];
    let mut len = 0;
    for i in 0..4 {
        let a = corners[i]; let b = corners[(i+1)%4];
        let da = a.dot(n); let db = b.dot(n);
        if da > 0.0 { clipped[len] = a; len += 1; }
        if (da > 0.0) != (db > 0.0) {
            clipped[len] = a + (b-a)*(da/(da-db)); len += 1;
        }
    }
    if len < 3 { return 0.0; }
    let mut sum = Vec3::ZERO;
    for i in 0..len {
        let a = clipped[i].normalize_or_zero(); let b = clipped[(i+1)%len].normalize_or_zero();
        let x = a.dot(b).clamp(-1.0,1.0); let y = x.abs();
        let v = (0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
        let k = if x > 0.0 { v } else { 0.5/(1.0-x*x).max(1e-7).sqrt()-v };
        sum += a.cross(b)*k;
    }
    sum.dot(n).abs()
}

/// Sixteen equal-area cells, elongated along the major axis of strip lights.
/// Direct baking starts at each cell centre and refines mixed visibility.
/// Cached GI samples one cell per path hit with the reciprocal PDF.
fn quad_grid(x: f32, y: f32) -> (u32,u32) {
    if x >= 8.0*y { (16,1) } else if x >= 2.0*y { (8,2) }
    else if y >= 8.0*x { (1,16) } else if y >= 2.0*x { (2,8) } else { (4,4) }
}

/// Small physical emitters do not need a 16-cell pilot. Retain at least two
/// samples along every axis that the original aspect-ratio grid subdivides;
/// long thin strips retain their long-axis samples. The grid is fixed per
/// fixture, not per receiver, avoiding distance-dependent sampling seams.
pub(super) fn quad_bake_grid(x: f32, y: f32) -> (u32, u32) {
    let (nx, ny) = quad_grid(x, y);
    let axis = |half: f32, cap: u32| ((2.0 * half / 8.0).ceil() as u32).max(2).min(cap);
    (axis(x, nx), axis(y, ny))
}

/// Strength and envelope of a rectangle lamp: all of its irradiance except the
/// polygon integral.
fn quad_scale(light: &scene::DynamicLight, q: scene::LampQuad, p: Vec3) -> f32 {
    let ln=Vec3::from_array(light.emitter_normal).normalize_or_zero();
    let distance=(Vec3::from_array(q.center)+ln*8.0-p).length();
    let radius=quad_radius(light,q);
    if distance>=radius {return 0.0;}
    3.0*light.intensity/(4.0*Vec3::from_array(q.axis_x).length().max(1.0)*q.half_y.max(1.0))
        *(1.0-(distance/radius).powi(8)).clamp(0.0,1.0)
}

/// Analytic unoccluded reference for the source-photon density estimator.
/// Same rectangle normalization, cutoff and piece weights as receiver tracing.
pub(super) fn fixture_unoccluded(light: &scene::DynamicLight, shape: Option<&scene::LampShape>, p: Vec3, n: Vec3) -> f32 {
    if let Some(q) = bake_quad(light, shape) {
        let ln=Vec3::from_array(light.emitter_normal).normalize_or_zero();
        let center=Vec3::from_array(q.center);
        if !light.emitter_two_sided && (p-center).dot(ln)<=0.0 {return 0.0;}
        let scale=quad_scale(light,q,p);
        if scale<=0.0 {return 0.0;}
        let ex=Vec3::from_array(q.axis_x);
        let ey=ln.cross(ex.normalize_or_zero())*q.half_y;
        return quad_form_factor(center,ex,ey,p,n)*scale;
    }
    let pieces=shape.filter(|_| light.falloff==scene::DynamicLightFalloff::InverseSquare).map_or(&[][..],|s|s.pieces.as_slice());
    if pieces.is_empty() {irradiance(light,p,n)} else {pieces.iter().map(|piece|irradiance(&piece_light(light,piece),p,n)).sum()}
}

fn quad_cell(center: Vec3, [sx, sy]: [Vec3; 2], [nx, ny]: [u32; 2], ix: u32, iy: u32) -> Vec3 {
    center + sx*(2.0*ix as f32+1.0-nx as f32) + sy*(2.0*iy as f32+1.0-ny as f32)
}

/// Every point of a lamp that `fixture_irradiance` can look for from `p` at
/// aa 0, in a fixed order. Strength and colour change neither.
pub(super) fn fixture_targets(light: &scene::DynamicLight, shape: Option<&scene::LampShape>, p: Vec3, out: &mut Vec<Vec3>) {
    out.clear();
    if let Some(q) = bake_quad(light, shape) {
        let ln = Vec3::from_array(light.emitter_normal).normalize_or_zero();
        let center = Vec3::from_array(q.center);
        let ex = Vec3::from_array(q.axis_x);
        let ey = ln.cross(ex.normalize_or_zero()) * q.half_y;
        let (nx,ny) = quad_bake_grid(ex.length(),q.half_y);
        let cell = [ex/nx as f32, ey/ny as f32];
        let offset = ln * if (p-center).dot(ln) >= 0.0 { 0.1 } else { -0.1 };
        for iy in 0..ny { for ix in 0..nx { out.push(quad_cell(center, cell, [nx, ny], ix, iy)+offset); } }
        return;
    }
    let pieces = shape.filter(|_| light.falloff == scene::DynamicLightFalloff::InverseSquare)
        .map_or(&[][..], |s| s.pieces.as_slice());
    if pieces.is_empty() { out.push(Vec3::from_array(light.position)); }
    else { out.extend(pieces.iter().map(|piece| Vec3::new(piece[0], piece[1], piece[2]))); }
}

/// Returns unoccluded and visible irradiance in engine lightmap units. The
/// per-fixture layer stays a single layer even when it has many pieces.
pub(super) fn fixture_irradiance(light: &scene::DynamicLight, shape: Option<&scene::LampShape>,
    p: Vec3, n: Vec3, aa: u8, visibility: impl Fn(Vec3) -> f32) -> (f32,f32) {
    if let Some(q) = bake_quad(light, shape) {
        let ln = Vec3::from_array(light.emitter_normal).normalize_or_zero();
        let center = Vec3::from_array(q.center);
        let ex = Vec3::from_array(q.axis_x);
        let ey = ln.cross(ex.normalize_or_zero()) * q.half_y;
        let side = (p-center).dot(ln);
        if !light.emitter_two_sided && side <= 0.0 { return (0.0,0.0); }
        let distance = (center + ln*8.0-p).length();
        let radius = quad_radius(light,q);
        if distance >= radius { return (0.0,0.0); }
        let scale = 3.0*light.intensity/(4.0*ex.length().max(1.0)*q.half_y.max(1.0))
            * (1.0-(distance/radius).powi(8)).clamp(0.0,1.0);
        let (nx,ny) = quad_bake_grid(ex.length(),q.half_y);
        let sx = ex/nx as f32; let sy = ey/ny as f32;
        // Integrate analytic solid angle per cell, not equally weighted rays.
        // Refine emitter-space visibility independently of receiver-space AA.
        // The original 16-cell pilot remains the cheap fully-lit/blocked path.
        let offset = ln * if side >= 0.0 { 0.1 } else { -0.1 };
        let cell_center = |ix: u32, iy: u32| quad_cell(center, [sx, sy], [nx, ny], ix, iy);
        let mut pilot = [(0.0f32, 0.0f32); 16];
        let mut total = 0.0; let mut visible = 0.0;
        let full = quad_form_factor(center,ex,ey,p,n)*scale;
        if full <= 0.0 { return (0.0,0.0); }
        for iy in 0..ny { for ix in 0..nx {
            let c = cell_center(ix, iy);
            let weight = quad_form_factor(c,sx,sy,p,n)*scale;
            if weight > 0.0 {
                let v = visibility(c+offset).clamp(0.0,1.0);
                pilot[(iy*nx+ix) as usize] = (weight,v);
                total += weight;
            }
        }}
        for iy in 0..ny { for ix in 0..nx {
            let (weight,v) = pilot[(iy*nx+ix) as usize];
            if weight <= 0.0 { continue; }
            let mixed = aa >= 2 && ((v > 0.001 && v < 0.999) ||
                (iy.saturating_sub(1)..=(iy+1).min(ny-1)).any(|y|
                    (ix.saturating_sub(1)..=(ix+1).min(nx-1)).any(|x| {
                        let (other,w) = pilot[(y*nx+x) as usize];
                        other > 0.0 && (w-v).abs() > 0.0625
                    })));
            if !mixed { visible += weight*v; continue; }
            let c = cell_center(ix,iy);
            let mut sub_total=0.0; let mut sub_visible=0.0;
            let dx=sx*0.5; let dy=sy*0.5;
            for y in [-1.0,1.0] { for x in [-1.0,1.0] {
                let child=c+dx*x+dy*y;
                let w=quad_form_factor(child,dx,dy,p,n)*scale;
                if w > 0.0 {
                    sub_total+=w;
                    sub_visible+=w*visibility(child+offset).clamp(0.0,1.0);
                }
            }}
            // Normalize the partition to its original analytic cell integral;
            // refinement changes visibility, not fixture energy or falloff.
            visible += weight * if sub_total > 0.0 { sub_visible/sub_total } else { v };
        }}
        // Preserve the analytic whole-emitter irradiance even when the
        // visibility quadrature uses fewer cells. Only visibility changes.
        return (full, if total > 0.0 { full*(visible/total).clamp(0.0,1.0) } else { 0.0 });
    }
    let mut total = 0.0; let mut visible = 0.0;
    let pieces = shape.filter(|_| light.falloff == scene::DynamicLightFalloff::InverseSquare)
        .map_or(&[][..], |s| s.pieces.as_slice());
    let mut accumulate = |l: &scene::DynamicLight| {
        let weight = irradiance(l,p,n);
        if weight > 0.0 { total += weight; visible += weight*visibility(Vec3::from_array(l.position)); }
    };
    if pieces.is_empty() { accumulate(light); }
    else { for piece in pieces { accumulate(&piece_light(light,piece)); } }
    (total,visible)
}

/// Matches the smooth local-light diffuse response used by the world shader.
/// Visibility is applied separately by the shared static-geometry tracer.
pub(super) fn irradiance(light: &scene::DynamicLight, position: Vec3, normal: Vec3) -> f32 {
    let delta = Vec3::from_array(light.position) - position;
    let distance = delta.length();
    if distance <= 0.0001 || distance >= light.radius {
        return 0.0;
    }
    let toward = delta / distance;
    let facing = normal.dot(toward).max(0.0);
    let emitter = Vec3::from_array(light.emitter_normal);
    let emission = if emitter.length_squared() > 1e-6 {
        let value = emitter.normalize().dot(-toward);
        if light.emitter_two_sided {
            value.abs()
        } else {
            value.max(0.0)
        }
    } else {
        1.0
    };
    if light.falloff == scene::DynamicLightFalloff::InverseSquare {
        // q3map2 LightContributionToSample, -fast area branch:
        // photons * cos(receiver) * cos(emitter) / max(16, d)^2, with
        // extraDist spreading. intensity = photons / 255 (lightmap units).
        let spread = (distance * distance + light.extra_distance * light.extra_distance)
            .sqrt()
            .max(16.0);
        return light.intensity * facing * emission / (spread * spread);
    }
    let falloff = (1.0 - distance / light.radius).max(0.0);
    light.intensity * facing * emission * falloff * falloff * 0.35
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_promoted_cutoff_scales_with_strength_and_preserves_authored() {
        let mut l=scene::DynamicLight {position:[0.0;3],color:[1.0;3],radius:512.0,intensity:0.1,shadow_power:1000.0,
            falloff:scene::DynamicLightFalloff::Smooth,surface_lighting:true,emitter_normal:[0.0;3],emitter_two_sided:false,
            angle_attenuation:true,angle_scale:0.0,extra_distance:0.0,shader_promotion_mask:crate::materials::SHADER_LIGHT_GLOW};
        let weak=gpu_fixture_bounds(&l,None).1.x;
        l.intensity=1.0;let strong=gpu_fixture_bounds(&l,None).1.x;
        assert!(weak<strong && strong<=l.radius);
        assert_eq!(gpu_cutoff_weight(&l,GPU_LOCAL_CUTOFF*0.5),0.0);
        assert_eq!(gpu_cutoff_weight(&l,GPU_LOCAL_CUTOFF*2.0),1.0);
        l.shader_promotion_mask=0;
        assert_eq!(gpu_fixture_bounds(&l,None),fixture_bounds(&l,None));
        assert_eq!(gpu_cutoff_weight(&l,0.0),1.0);
    }
    #[test]
    fn source_gain_preserves_geometry_and_does_not_stack() {
        let mut l = scene::DynamicLight {position:[0.0;3],color:[0.25,0.5,1.0],radius:512.0,intensity:0.1,shadow_power:1000.0,
            falloff:scene::DynamicLightFalloff::Smooth,surface_lighting:true,emitter_normal:[0.0,1.0,0.0],emitter_two_sided:false,
            angle_attenuation:true,angle_scale:0.0,extra_distance:0.0,shader_promotion_mask:crate::materials::SHADER_LIGHT_GLOW | crate::materials::SHADER_LIGHT_ADDITIVE};
        let mask = crate::materials::SHADER_LIGHT_GLOW | crate::materials::SHADER_LIGHT_ADDITIVE;
        assert_eq!(scaled_source(l,mask,[1,1,0,0],1.0), l);
        // Step 3 is 5x; the highest enabled reason wins, gains never add.
        let bright = scaled_source(l,mask,[2,3,0,0],1.0);
        assert_eq!(bright.color,[1.25,2.5,5.0]);
        assert_eq!((bright.radius,bright.intensity,bright.shadow_power),(l.radius,l.intensity,l.shadow_power*5.0));
        // The per-fixture estimate multiplies promoted sources only.
        assert_eq!(scaled_source(l,mask,[1,0,0,0],4.0).color,[1.0,2.0,4.0]);
        l.shader_promotion_mask = 0;
        assert_eq!(scaled_source(l,AUTHORED,[0,0,0,2],4.0).color,[0.5,1.0,2.0]);
        assert_eq!(scaled_source(l,0,[0;4],1.0), l);
    }
    #[test]
    fn bake_gain_scales_photons_and_area_envelope() {
        let l = scene::DynamicLight {position:[0.0;3],color:[1.0;3],radius:64.0,intensity:4.0,shadow_power:1.0,
            falloff:scene::DynamicLightFalloff::InverseSquare,surface_lighting:true,emitter_normal:[0.0,1.0,0.0],emitter_two_sided:false,
            angle_attenuation:true,angle_scale:0.0,extra_distance:4.0,shader_promotion_mask:crate::materials::SHADER_LIGHT_GLOW};
        let bright = scaled_bake_source(l,crate::materials::SHADER_LIGHT_GLOW,[5,0,0,0],1.0);
        assert_eq!((bright.color,bright.intensity),(l.color,100.0));
        assert!((bright.radius - (100.0_f32*255.0).sqrt()).abs() < 1e-3);
        // The traced lamp is the same at every strength and the pair recovers each one.
        let source = trace_source(&l,crate::materials::SHADER_LIGHT_GLOW,1.0);
        assert_eq!((source.intensity,source.radius),(bright.intensity,bright.radius));
        let (p,n) = (Vec3::new(3.0,20.0,0.0),-Vec3::Y);
        for (lamp,expected) in [(l,irradiance(&l,p,n)),(bright,irradiance(&bright,p,n))] {
            assert_eq!(strength_pair(&lamp,&source,None,p,n).0,expected);
        }
    }
    #[test]
    fn world_flare_provenance_does_not_enable_other_source_classes() {
        let mut light = scene::DynamicLight {
            position: [0.0; 3], color: [1.0; 3], radius: 256.0,
            intensity: 1.0, shadow_power: 1000.0,
            falloff: scene::DynamicLightFalloff::Smooth, surface_lighting: true,
            emitter_normal: [0.0; 3], emitter_two_sided: false,
            angle_attenuation: true, angle_scale: 0.0, extra_distance: 0.0,
            shader_promotion_mask: FLARES,
        };
        assert!(shadow_source_enabled(&light, FLARES));
        assert!(!source_enabled(&light, ALL));
        assert!(!shadow_source_enabled(&light, AUTHORED | FX | crate::materials::SHADER_LIGHT_ALL));
        light.emitter_normal = [0.0, 1.0, 0.0];
        assert!(!source_enabled(&light, AUTHORED));
        light.shader_promotion_mask = 0;
        assert!(source_enabled(&light, AUTHORED));
        light.shader_promotion_mask = crate::materials::SHADER_LIGHT_GLOW
            | crate::materials::SHADER_LIGHT_AUTHORED_OVERLAP | FLARES;
        assert!(!source_enabled(&light, AUTHORED | crate::materials::SHADER_LIGHT_GLOW));
        assert!(shadow_source_enabled(&light, AUTHORED | FLARES));
    }

    #[test]
    fn quad_cells_preserve_integral_and_strip_shape() {
        let ex = Vec3::X * 128.0;
        let ey = Vec3::Y * 4.0;
        let p = Vec3::new(0.0, 0.0, 12.0);
        let n = -Vec3::Z;
        let full = quad_form_factor(Vec3::ZERO, ex, ey, p, n);
        let (nx, ny) = quad_grid(ex.length(), ey.length());
        assert_eq!((nx, ny), (16, 1));
        let sx = ex / nx as f32;
        let sy = ey / ny as f32;
        let mut sum = 0.0;
        for y in 0..ny {
            for x in 0..nx {
                let c = sx * (2.0*x as f32+1.0-nx as f32)
                    + sy * (2.0*y as f32+1.0-ny as f32);
                sum += quad_form_factor(c, sx, sy, p, n);
            }
        }
        assert!(full > 0.0 && full <= 1.01);
        assert!((full-sum).abs() < 0.002);
        let along = quad_form_factor(Vec3::ZERO, ex, ey, p+Vec3::X*96.0, n);
        let across = quad_form_factor(Vec3::ZERO, ex, ey, p+Vec3::Y*96.0, n);
        assert!(along > across * 10.0);
        assert_eq!(quad_form_factor(Vec3::ZERO, ex, ey, p, -n), 0.0);
    }

    #[test]
    fn compact_emitters_and_strips_use_geometry_not_provenance() {
        assert_eq!(quad_bake_grid(2.0, 2.0), (2, 2));
        assert_eq!(quad_bake_grid(128.0, 4.0), (16, 1));
        assert_eq!(quad_bake_grid(4.0, 128.0), (1, 16));
        assert_eq!(quad_bake_grid(64.0, 64.0), (4, 4));
    }

    #[test]
    fn local_light_budget_scales_all_pages_together() {
        let sizes = output_sizes(&[[2048, 2048], [1024, 1024]], 64, 8192);
        assert_eq!(sizes, [[256, 256], [128, 128]]);
        assert!(output_sizes(&[[32, 32]], 0, 8192).is_empty());
    }
}

/// An inferred static lamp is never an independent shadow mode. The source
/// toggles are the only user-facing on/off controls, while Realistic is the
/// renderer permission gate (including during live mode switches).
pub(super) fn inferred_lamp_shadows_allowed(
    sources: u32,
    mode: crate::renderer::DynamicShadowsMode,
) -> bool {
    sources & ALL != 0
        && mode == crate::renderer::DynamicShadowsMode::Realistic
}

#[cfg(test)]
mod lamp_shadow_gate_tests {
    use super::*;
    use crate::renderer::DynamicShadowsMode;
    #[test]
    fn lamp_shadows_require_a_source_and_csm() {
        for mode in DynamicShadowsMode::ALL {
            assert!(!inferred_lamp_shadows_allowed(0, mode));
            assert_eq!(inferred_lamp_shadows_allowed(AUTHORED, mode), mode.is_csm());
        }
        assert!(inferred_lamp_shadows_allowed(FX | AUTHORED, DynamicShadowsMode::Realistic));
        assert!(!inferred_lamp_shadows_allowed(FX | AUTHORED, DynamicShadowsMode::CascadedShadowMaps));
        assert!(inferred_lamp_shadows_allowed(FLARES, DynamicShadowsMode::Realistic));
    }
}

impl crate::renderer::Renderer {
    /// The same source selection drives runtime map illumination and optional
    /// lightmap-space reconstruction. Lamp-shadow permissions are independent.
    pub(in crate::renderer) fn added_map_light_sources(&self) -> u32 {
        self.added_map_light_sources_mask
    }

    /// Lamps the Added map lights toggles enable, as surfel RC bounce sources.
    /// Falloff and strength are the lamp lightmap's in every mode, so Live and
    /// Baked bounce the same light. With a camera (surfels): fixtures as point
    /// pieces, nearest first under the light cap. Without: every fixture, fitted
    /// rectangles kept. `flickering` adds the lamps that no bake holds.
    pub(in crate::renderer) fn rc_lamps(&self, camera: Option<[f32; 3]>, flickering: bool) -> Vec<crate::renderer::lighting::surfel_gi::live::RcLamp> {
        use crate::renderer::scene::DynamicLightFalloff;
        const LIMIT: usize = 512;
        let include_flickering = flickering;
        let mask = self.added_map_light_sources();
        let Some(world) = self.world.as_ref().filter(|_| mask != 0) else {
            return Vec::new();
        };
        let camera = camera.map(glam::Vec3::from_array);
        // Every fixture the toggles select (uncapped per-fixture bake list),
        // whether its direct light comes from the lamp lightmap or forward+.
        // Flickering shader parts have no fixture lamp; they stay in the
        // runtime prefix as samples.
        let flickering = world.dynamic_lights.iter().take(world.runtime_light_count)
            .filter(|light| light.shader_promotion_mask & crate::materials::SHADER_LIGHT_ALL != 0
                && light.emitter_normal.iter().any(|v| v.abs() > 1e-6));
        // Merged fixtures enter as their q3map2-style pieces, so a strip or
        // panel bounces light along its length rather than from its centroid.
        let pieced = world.static_bake_sources.iter().flat_map(|(index, light)| {
            let shape = world.lamp_pieces.get(index);
            // Same scaled lamp as the lamp lightmap: strength also moves its cutoff.
            let light = scaled_bake_source(*light, mask, self.added_map_light_strengths, self.glow_estimate_gain(world, *index, light));
            let fitted = bake_quad(&light,shape);
            // Pieces of a fitted rectangle stop where the baked rectangle does.
            let range = fitted.map_or(f32::INFINITY, |q| quad_radius(&light,q));
            let quad = fitted.filter(|_| camera.is_none());
            let pieces = if quad.is_some() || (camera.is_none() && light.falloff != DynamicLightFalloff::InverseSquare) {
                &[][..]
            } else { shape.map_or(&[][..], |p| p.pieces.as_slice()) };
            let whole = pieces.is_empty().then_some((light,quad));
            whole.into_iter().chain(pieces.iter().map(move |piece| {
                let mut piece = piece_light(&light,piece);
                piece.radius = piece.radius.min(range);
                (piece,None)
            }))
        });
        let flickering = flickering.copied().filter(|_| include_flickering)
            .map(|light| (scaled_source(light, mask, self.added_map_light_strengths, 1.0),None));
        let mut lamps: Vec<_> = pieced
            .chain(flickering)
            .filter(|(light,_)| light.surface_lighting && source_enabled(light, mask))
            .filter_map(|(light,quad)| {
                let area = light.emitter_normal.iter().any(|v| v.abs() > 1e-6);
                match light.falloff {
                    DynamicLightFalloff::Smooth => {}
                    DynamicLightFalloff::InverseSquare if area || camera.is_none() => {}
                    // Source-map q3map falloffs are not added map lights.
                    _ => return None,
                }
                let gap = camera.map_or(0.0, |p| glam::Vec3::from_array(light.position).distance(p) - light.radius);
                let sided = if !area { 0.0 } else if light.emitter_two_sided { 2.0 } else { 1.0 };
                let n = if camera.is_none() { glam::Vec3::from_array(light.emitter_normal).normalize_or_zero().to_array() } else { light.emitter_normal };
                let inverse = light.falloff == DynamicLightFalloff::InverseSquare;
                let scale = quad.map_or(if inverse {1.0} else {0.35}, |q|
                    3.0/(4.0*Vec3::from_array(q.axis_x).length().max(1.0)*q.half_y.max(1.0)));
                let bake_rgb = light.color.map(|c| c.max(0.0) * light.intensity * scale);
                if !(light.radius.is_finite() && light.radius > 0.0)
                    || !bake_rgb.iter().all(|c| c.is_finite())
                    || bake_rgb.iter().all(|&c| c == 0.0)
                {
                    return None;
                }
                let bake_spread = if inverse {light.extra_distance.max(0.0)} else {-1.0};
                let (position,radius) = quad.map_or((light.position,light.radius), |q| {
                    ((Vec3::from_array(q.center)+Vec3::from_array(n)*8.0).to_array(),quad_radius(&light,q))
                });
                Some((gap, crate::renderer::lighting::surfel_gi::live::RcLamp {
                    position,
                    radius,
                    bake_quad: quad,
                    bake_rgb, bake_spread,
                    emitter: [n[0], n[1], n[2], sided],
                }))
            })
            .collect();
        if camera.is_some() && lamps.len() > LIMIT {
            lamps.select_nth_unstable_by(LIMIT, |a, b| a.0.total_cmp(&b.0));
            lamps.truncate(LIMIT);
        }
        lamps.into_iter().map(|(_, lamp)| lamp).collect()
    }

    pub(in crate::renderer) fn set_lamp_shadow_sources(&mut self, sources: u32) {
        let sources = sources & ALL;
        let moving_shadows = inferred_lamp_shadows_allowed(sources, self.cascaded_shadow_mode);
        let caster_policy_changed = self.baked_local_shadows != moving_shadows;
        if self.baked_local_sources == sources && !caster_policy_changed {
            return;
        }
        self.baked_local_sources = sources;
        self.baked_local_shadows = moving_shadows;
        if let Some(world) = self.world.as_mut() {
            world.local_shadows.selection_position = None;
            if caster_policy_changed {
                for (slot, entry) in world.local_shadows.cache_entries.iter().enumerate() {
                    if entry.light_index.is_some()
                        && !world.local_shadows.pending_slots.contains(&slot)
                    {
                        world.local_shadows.pending_slots.push(slot);
                    }
                }
            }
        }
        self.upload_light_buffer();
        self.update_lighting_settings();
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
        self.history_valid = false;
    }
    /// Fully Realtime ignores authored lighting. Independent cached sky
    /// visibility/diffuse augments ambient; directional and local lights stay live.
    pub(in crate::renderer) fn fully_realtime_world(&self) -> bool {
        self.sun_override && self.relighting_mode == 2
    }
    /// The settings route map lamps through the lamp lightmap (the same
    /// `bake_local` condition the static-sun worker uses), whether or not
    /// it is composed yet. Shader variants follow this, not bake readiness:
    /// a pending bake must not select another world program family for the
    /// second or so it takes (the map-load variant used to compile per-material
    /// Enhanced programs for runtime area lights, then drop them on install).
    pub(in crate::renderer) fn baked_local_lightmap_expected(&self) -> bool {
        self.added_map_light_sources() != 0
            && self.baked_sun_debug_mode == 0
            && self.world.as_ref().is_none_or(|w| !w.static_sun.bake_failed())
    }
    pub(in crate::renderer) fn baked_local_lightmap_active(&self) -> bool {
        self.added_map_light_sources() != 0
            && self.world.as_ref().is_some_and(|w| {
                w.static_sun.local_ready() && w.baked_sun_cache.as_ref().is_some_and(|c| c.active && c.has_composition())
            })
    }
}

impl crate::renderer::Renderer {
    pub(in crate::renderer) fn inferred_shadow_source_enabled(
        &self,
        world: &crate::renderer::WorldGpu,
        index: usize,
    ) -> bool {
        self.baked_local_shadows
            && world.shadow_source_active(index, self.baked_local_sources)
    }

    pub(in crate::renderer) fn static_runtime_light_enabled(
        &self,
        world: &crate::renderer::WorldGpu,
        index: usize,
        light: &scene::DynamicLight,
    ) -> bool {
        if !light.surface_lighting {
            return false;
        }
        if light.emitter_normal.iter().all(|v| v.abs() <= 1e-6) {
            return index < world.runtime_light_count && self.static_point_lighting_enabled();
        }
        // Once the lamp lightmap is composed, map area emitters are already
        // baked: drawing them per pixel too double-counted them. Otherwise
        // (Fully realtime, or before the composition is ready) every fixture
        // the Added map lights toggles select lights directly: one merged lamp
        // per fixture from the uncapped bake list (appended after the runtime
        // prefix), not the map-wide top-16 per-triangle samples.
        // Shader-promoted samples in the runtime prefix are flickering parts
        // only (scene::lighting), which have no fixture lamp.
        let fixture = index >= world.runtime_light_count;
        let flickering = !fixture && light.shader_promotion_mask != 0;
        (fixture || flickering)
            && self.static_area_light_enabled(light)
            && !self.baked_local_lightmap_active()
    }

    /// A merged area fixture lit per pixel is shaded as its q3map2-style
    /// pieces (`WorldGpu::lamp_pieces`), not one point at its centroid.
    /// Baked, shadow-only and point lamps keep their single entry.
    pub(in crate::renderer) fn runtime_lamp_pieces<'w>(
        &self,
        world: &'w crate::renderer::WorldGpu,
        index: usize,
        light: &scene::DynamicLight,
    ) -> Option<&'w [[f32; 4]]> {
        let shape = world.lamp_pieces.get(&index)?;
        // A fitted rectangle replaces the pieces for direct light.
        (shape.quad.is_none() && !shape.pieces.is_empty()
            && light.falloff == scene::DynamicLightFalloff::InverseSquare
            && self.static_runtime_light_enabled(world, index, light))
            .then_some(shape.pieces.as_slice())
    }

    /// Fitted emitter rectangle of a runtime-lit q3map2 fixture.
    pub(in crate::renderer) fn runtime_lamp_quad(
        &self,
        world: &crate::renderer::WorldGpu,
        index: usize,
        light: &scene::DynamicLight,
    ) -> Option<scene::LampQuad> {
        let quad = world.lamp_pieces.get(&index)?.quad?;
        (light.falloff == scene::DynamicLightFalloff::InverseSquare
            && self.static_runtime_light_enabled(world, index, light))
            .then_some(quad)
    }

    // After composition the appended fixtures can only supply selected
    // shadow metadata. Keep the original light-buffer order, including any
    // selected point light already in the runtime prefix. All consumers
    // (counts, uploads and packed receiver IDs) must use this same order.
    pub(super) fn static_gpu_lights<'a>(
        &'a self,
        world: &'a crate::renderer::WorldGpu,
    ) -> impl Iterator<Item = (usize, &'a scene::DynamicLight)> + 'a {
        let active = &world.local_shadows.active_light_indices;
        let mut tail = [usize::MAX; crate::renderer::MAX_LOCAL_SHADOW_LIGHTS];
        let len = world.dynamic_lights.len();
        let compact = (!self.any_area_lights_enabled() || self.baked_local_lightmap_active())
            && active.len() <= tail.len();
        let prefix = if compact { world.runtime_light_count.min(len) } else { len };
        if compact && self.baked_local_shadows {
            tail[..active.len()].copy_from_slice(active);
            tail.sort_unstable();
        }
        let mut next = prefix;
        let selected = tail.into_iter().filter(move |&index| {
            if index < next || index >= len { return false; }
            next = index + 1;
            true
        });
        (0..prefix).chain(selected).filter_map(move |index| {
            let light = &world.dynamic_lights[index];
            self.static_gpu_light_enabled(world, index, light).then_some((index, light))
        })
    }

    pub(in crate::renderer) fn static_gpu_light_enabled(
        &self,
        world: &crate::renderer::WorldGpu,
        index: usize,
        light: &scene::DynamicLight,
    ) -> bool {
        // Baking is never permission to turn a source into a runtime light.
        // Only the bounded, selected moving-shadow sources need GPU metadata.
        self.static_runtime_light_enabled(world, index, light)
            || (world.local_shadows.active_light_indices.contains(&index)
                && self.inferred_shadow_source_enabled(world, index))
    }
    /// Four selected moving-shadow sources are addressed directly, avoiding a
    /// cluster walk or per-light texture read on every static receiver.
    pub(in crate::renderer) fn baked_local_shader_inputs(&self) -> ([f32; 2], bool) {
        if !self.baked_local_lightmap_active() && !self.baked_local_shadows {
            return ([0.0; 2], false);
        }
        let Some(world) = self.world.as_ref() else {
            return ([0.0; 2], false);
        };
        let mut ids = [0u32; 4];
        let mut count = 0;
        let mut all_baked = self.active_transient_light_count() == 0;
        let static_budget = self.active_static_light_count();
        for (gpu_index, (index, _)) in self.static_gpu_lights(world).take(static_budget).enumerate() {
            let baked = world
                .static_sun
                .local_lights
                .iter()
                .any(|(i, _)| *i == index);
            all_baked &= baked;
            // Compact only the moving-shadow correction IDs, not the GPU
            // light buffer or the baked illumination. Empty lamps must not
            // enter a per-fragment correction loop at all.
            if count < ids.len() && gpu_index < 255
                && world.local_shadows.active_light_indices.contains(&index)
                && world.local_shadows.moving_faces_for_light(index) != 0
                && self.inferred_shadow_source_enabled(world, index)
            {
                ids[count] = (gpu_index + 1) as u32;
                count += 1;
            }
        }
        (
            [(ids[0] | ids[1] << 8) as f32, (ids[2] | ids[3] << 8) as f32],
            all_baked,
        )
    }
}
