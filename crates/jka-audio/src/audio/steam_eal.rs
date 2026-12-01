//! Optional authored EAGLE input to Steam Audio. Geometry is still authoritative
//! for visibility. These adapters do not implement the EalMan renderer.
use crate::{
    eal::{
        authored::{millibels_to_amplitude, RoomPreset},
        EalMap,
    },
    steam_audio::{SteamMover, JKA_UNITS_PER_METER},
};
use jka_assets::bsp::AcousticMesh;
use jka_echofield::geometry::SurfaceBvh;
use std::{collections::HashMap, sync::Arc};

const MIN_LEG: f32 = 0.02;
const RAY_BIAS: f64 = 0.01;
const ROUTE_CANDIDATES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AuthoredRoom {
    pub rt60: [f32; 3],
    pub gain: f32,
    pub preset: i32,
}

pub(super) fn room(map: &EalMap, listener: [f32; 3]) -> Option<AuthoredRoom> {
    let env = map.authored_environment_at_jka(listener)?;
    let preset = RoomPreset::decode(env.preset)?;
    let decay = preset.decay_time;
    let lf = preset.decay_lf_ratio;
    let hf = preset.decay_hf_ratio;
    let gain = preset.combined_late_gain();
    if !(0.1..=20.).contains(&decay)
        || ![lf, hf].iter().all(|v| (0.1..=2.).contains(v))
        || !gain.is_finite()
    {
        return None;
    }
    Some(AuthoredRoom {
        rt60: [decay * lf, decay, decay * hf].map(|v| v.clamp(0.1, 20.)),
        gain: gain.clamp(0., 1.),
        preset: env.id,
    })
}

/// EAX obstruction is a millibel level and LF ratio, not three independently
/// measured transmission bands. Mid/high share the specified loss. The room
/// ratio is not a direct attenuation term. An absent entry never overrides BSP.
pub(super) fn obstruction(map: &EalMap, listener: [f32; 3], source: [f32; 3]) -> Option<[f32; 3]> {
    let o = map.authored_obstruction_at_jka(listener, source)?;
    if o.level_mb >= 0 || !o.lf_ratio.is_finite() {
        return None;
    }
    let loss = o.level_mb as f32;
    let low = millibels_to_amplitude(loss * o.lf_ratio.clamp(0.0, 1.0));
    let mid_high = millibels_to_amplitude(loss);
    Some([low, mid_high, mid_high])
}

/// Keep the stronger loss, not the product of two wall models. Re-express
/// the resulting band gains as Steam's open + (1-open)*transmission.
/// The caller retains unmodified geometric visibility for native path mixing.
pub(super) fn limit_direct(open: f32, transmission: [f32; 3], limit: [f32; 3]) -> (f32, [f32; 3]) {
    let open = open.clamp(0., 1.);
    let target = std::array::from_fn::<_, 3, _>(|i| {
        (open + (1. - open) * transmission[i].clamp(0., 1.)).min(limit[i])
    });
    let effective_open = target.into_iter().fold(open, f32::min);
    let bands = if effective_open >= 1. - 1e-6 {
        [1.; 3]
    } else {
        target.map(|g| ((g - effective_open) / (1. - effective_open)).clamp(0., 1.))
    };
    (effective_open, bands)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn len(v: [f32; 3]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}
fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    len(sub(a, b))
}

/// Reuse the existing acoustic BVH, with separate static and model ranges.
/// Keep never-placed models at rest, remove disappeared models, and transform
/// each active model exactly as SteamMovers does. Worker-only, never in DSP.
pub(super) struct Trace {
    world: SurfaceBvh,
    models: HashMap<u32, ModelTrace>,
}

struct ModelTrace {
    bvh: SurfaceBvh,
    placed: bool,
    current: Option<SteamMover>,
}

impl Trace {
    pub fn build(
        mesh: Arc<AcousticMesh>,
        was_placed: impl Fn(u32) -> bool,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Self, &'static str> {
        let world = SurfaceBvh::build_range_cancellable(
            Arc::clone(&mesh),
            0..mesh.world_triangles(),
            cancelled,
        )?;
        let mut models = HashMap::new();
        for m in &mesh.submodels {
            if m.count == 0 {
                continue;
            }
            let first = m.first as usize;
            let end = first
                .checked_add(m.count as usize)
                .ok_or("invalid model range")?;
            models.insert(
                m.model,
                ModelTrace {
                    bvh: SurfaceBvh::build_range_cancellable(
                        Arc::clone(&mesh),
                        first..end,
                        cancelled,
                    )?,
                    placed: was_placed(m.model),
                    current: None,
                },
            );
        }
        Ok(Self { world, models })
    }
    pub fn update(&mut self, movers: &[SteamMover]) {
        for model in self.models.values_mut() {
            model.current = None;
        }
        for mover in movers {
            if let Some(model) = self.models.get_mut(&mover.model) {
                model.placed = true;
                model.current = Some(*mover);
            }
        }
    }
    fn clear(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let distance = dist(a, b);
        if !distance.is_finite() || distance < MIN_LEG {
            return false;
        }
        let min = RAY_BIAS / f64::from(distance);
        let clear = |bvh: &SurfaceBvh, a: [f32; 3], b: [f32; 3]| {
            bvh.nearest(a.map(f64::from), b.map(f64::from), min)
                .is_none()
        };
        if !clear(&self.world, a, b) {
            return false;
        }
        self.models.values().all(|model| {
            if let Some(m) = model.current {
                let local = |p| {
                    let d = sub(p, m.origin);
                    std::array::from_fn(|i| (0..3).map(|j| m.axis[i][j] * d[j]).sum())
                };
                clear(&model.bvh, local(a), local(b))
            } else {
                model.placed || clear(&model.bvh, a, b)
            }
        })
    }
}

/// Both legs must be open in the current scene and the straight leg blocked.
pub(super) fn route(
    trace: &Trace,
    map: &EalMap,
    source: [f32; 3],
    listener: [f32; 3],
    max_distance: f32,
) -> Option<([f32; 3], f32)> {
    if !(MIN_LEG..=max_distance).contains(&dist(source, listener)) || trace.clear(source, listener)
    {
        return None;
    }
    let mut candidates = Vec::with_capacity(ROUTE_CANDIDATES);
    for sample in map.guide_points() {
        let p = sample.position;
        let source_leg = dist(source, p);
        let listener_leg = dist(p, listener);
        let distance = source_leg + listener_leg;
        if source_leg < MIN_LEG || listener_leg < MIN_LEG || distance > max_distance {
            continue;
        }
        let at = candidates.partition_point(|(old, _)| *old <= distance);
        if at < ROUTE_CANDIDATES && !candidates.iter().any(|(_, q)| *q == p) {
            if candidates.len() == ROUTE_CANDIDATES {
                candidates.pop();
            }
            candidates.insert(at, (distance, p));
        }
    }
    candidates
        .into_iter()
        .find_map(|(d, p)| (trace.clear(source, p) && trace.clear(p, listener)).then_some((p, d)))
}

/// Valve Steam Audio's default UTD deviation model, reduced for its fixed
/// n=2, incidence=0 and L=.05, and divided by its zero-angle reference.
/// Upstream: core/src/core/deviation.cpp and bands.cpp (Apache-2.0).
/// Both pairs of complex terms share phase; their magnitude ratio reduces to
/// F(x)/sqrt(pi*x). This avoids singular cotangents at zero deviation.
pub(super) fn bend_eq(source: [f32; 3], point: [f32; 3], listener: [f32; 3]) -> [f32; 3] {
    let a = sub(point, source);
    let b = sub(listener, point);
    let cosine =
        ((0..3).map(|i| a[i] * b[i]).sum::<f32>() / (len(a) * len(b)).max(1e-6)).clamp(-1., 1.);
    // sin(angle/2)^2 = (1-cos(angle))/2.
    [400., 4400., 15000.].map(|frequency| {
        let x = std::f32::consts::TAU * frequency / 343. * 0.05 * (1. - cosine);
        if x < 0.8 {
            let s = x.sqrt();
            1. - s / (0.7 * s + 1.2)
        } else {
            (1. - 0.8 / (x + 1.25).powi(2)) / (std::f32::consts::PI * x).sqrt()
        }
    })
}

/// First order, real ACN orthonormal spherical harmonics used by Steam's
/// evaluateSH. Steam's Cartesian-to-SH basis is (-z,-x,y). The game fade is
/// applied by the caller to the path length, not to the straight distance.
pub(super) fn sh(listener: [f32; 3], point: [f32; 3], gain: f32) -> [f32; 4] {
    let v = sub(point, listener);
    let d = len(v).max(1e-6);
    [
        0.2820948,
        0.4886025 * v[0] / d,
        0.4886025 * v[2] / d,
        -0.4886025 * v[1] / d,
    ]
    .map(|x| x * gain)
}

/// Additional bake points, bounded by the original probe cap. Require a
/// nearby visible floor probe; do not insert isolated probes inside walls.
pub(crate) fn bake_points(
    mesh: &Arc<AcousticMesh>,
    map: &EalMap,
    floor: &[[f32; 3]],
    spacing: f32,
    limit: usize,
    cancelled: &impl Fn() -> bool,
) -> Vec<[f32; 3]> {
    // Bake is static; use only world triangles (moving models are validated at runtime).
    if limit == 0 {
        return Vec::new();
    }
    let Ok(world) =
        SurfaceBvh::build_range_cancellable(Arc::clone(mesh), 0..mesh.world_triangles(), cancelled)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let max_distance = spacing * JKA_UNITS_PER_METER * 1.5;
    for sample in map.guide_points() {
        let p = sample.position;
        if cancelled() {
            break;
        }
        if out.len() >= limit {
            break;
        }
        if floor
            .iter()
            .chain(&out)
            .any(|q| dist(*q, p) < 0.35 * JKA_UNITS_PER_METER)
        {
            continue;
        }
        let mut nearest = [(f32::INFINITY, [0.0; 3]); 3];
        for &q in floor {
            let d = dist(q, p);
            let at = nearest.partition_point(|(old, _)| *old <= d);
            if at < nearest.len() && d <= max_distance {
                nearest[at..].rotate_right(1);
                nearest[at] = (d, q);
            }
        }
        if nearest
            .into_iter()
            .take_while(|(d, _)| d.is_finite())
            .any(|(d, q)| {
                d >= MIN_LEG
                    && world
                        .nearest(q.map(f64::from), p.map(f64::from), RAY_BIAS / f64::from(d))
                        .is_none()
            })
        {
            out.push(p);
        }
    }
    out
}
