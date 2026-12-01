//! EAL data adapter for the EchoField renderer. EAL hints are not collision geometry.
use crate::eal::EalMap;
use jka_echofield::{geometry::to_upstream, profile::{self, Hit}, propagation::GuidePoint};

/// Select authored points first, then listener probe surfaces. All distances
/// are converted once from JKA units; EAP is already in metres.
pub(crate) fn guides(map: &EalMap, source: [f32; 3], listener: [f32; 3], hits: &[Hit]) -> Vec<GuidePoint> {
    let s = to_upstream(source.map(f64::from));
    let l = to_upstream(listener.map(f64::from));
    let a = map.environment_at_jka(source);
    let b = map.environment_at_jka(listener);
    let mut authored = Vec::new();
    let mut push = |p: [f32; 3], relevant: bool| {
        let point = to_upstream(p.map(f64::from));
        let distance = profile::length(profile::sub(point, s)) + profile::length(profile::sub(point, l));
        if distance.is_finite() && distance <= 512. {
            authored.push((!relevant, distance, GuidePoint { point, waypoint: true }));
            if authored.len() > 16 {
                authored.sort_by(|a,b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
                authored.truncate(8);
            }
        }
    };
    for sample in map.guide_points() {
        let relevant = a.is_some_and(|env| sample.belongs_to(env))
            || b.is_some_and(|env| sample.belongs_to(env));
        push(sample.position, relevant);
    }
    authored.sort_by(|a,b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut out = Vec::with_capacity(16);
    for (_, _, g) in authored.into_iter().take(8) { out.push(g); }
    // Only fresh, current-geometry first hits supplied by the shared EAP
    // profiler are eligible. Do not steer using stale room-profile taps.
    let mut taps: Vec<_> = hits.iter().map(|t| {
        let d = profile::length(profile::sub(t.position, s)) + profile::length(profile::sub(t.position, l));
        (d / f64::from(t.material.reflectivity.max(0.05)), t)
    }).filter(|(d, _)| d.is_finite()).collect();
    taps.sort_by(|a,b| a.0.total_cmp(&b.0));
    // Interleave authored and probe guidance so the small ray budget can use both.
    for (i, (_, t)) in taps.into_iter().take(8).enumerate() {
        let at = (2*i+1).min(out.len());
        out.insert(at, GuidePoint { point: t.position, waypoint: false });
    }
    out
}
