//! SPR SoundPhysics.java / ReflectedAudio.java, clean 4a595e7. All distances
//! in upstream metres; source category/block variation supplied by host.
use crate::{geometry::Vec3, profile::*, settings::Settings};
mod route_choice;
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub rays: usize,
    /// Surface hits allowed per source ray, including the first hit.
    pub bounces: usize,
    pub block_absorption: f32,
    pub variation: f64,
    pub max_occlusion: f64,
    pub max_occlusion_steps: usize,
    pub strict: bool,
    pub underwater_filter: f32,
    pub reverb_attenuation_distance: f32,
    pub reverb_distance: f32,
    pub max_processing_distance: f64,
    pub attenuation_factor: f64,
    pub direction_evaluation: bool,
    pub redirect_non_occluded_sounds: bool,
    /// Maximum separately played delayed early reflections; never changes redirection.
    pub early_reflection_paths: usize,
    /// Level of discrete early reflections.
    pub early_reflections: f32,
    pub early_reflection_window_ms: u32,
    /// Host adaptation (s_echoFieldWallLoss): dB the part heard through the
    /// walls loses per unit of occlusion, on top of upstream's muffling.
    pub wall_loss_db: f32,
    /// Host realism option (s_echoFieldSealedSends): reverb sends without
    /// shared airspace lose `wall_loss_db` per unit of occlusion too.
    pub sealed_sends: bool,
    /// Host adaptation (s_echoFieldBridge): rays also cast from the listener
    /// (0 off, upstream). A spot a sound's ray hit that cannot see the
    /// listener still counts when it can see a spot one of these hit: the
    /// way round then takes one or two more legs to the listener.
    pub bridge_rays: usize,
    pub bridge_bounces: usize,
    pub debug_paths: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            rays: 32,
            bounces: Settings::DEFAULT_SOURCE_BOUNCES as usize,
            block_absorption: 1.,
            variation: 0.35,
            max_occlusion: 64.,
            max_occlusion_steps: 16,
            strict: false,
            underwater_filter: 0.9,
            reverb_attenuation_distance: 0.,
            reverb_distance: 1.5,
            max_processing_distance: 512.,
            attenuation_factor: 1.,
            direction_evaluation: true,
            redirect_non_occluded_sounds: true,
            early_reflection_paths: 1,
            early_reflections: 0.,
            early_reflection_window_ms: Settings::DEFAULT_EARLY_REFLECTION_MS,
            wall_loss_db: 0.,
            sealed_sends: false,
            bridge_rays: 0,
            bridge_bounces: Settings::DEFAULT_LISTENER_BOUNCES as usize,
            debug_paths: false,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub position: Vec3,
    pub max_distance: f32,
    pub underwater: bool,
    pub block_sound: bool,
    pub voicechat: bool,
    pub aux_only: bool,
}
#[derive(Debug)]
pub struct Environment {
    pub direct_gain: f32,
    pub direct_cutoff: f32,
    pub send_gain: [f32; 4],
    pub send_cutoff: [f32; 4],
    pub redirected_position: Option<Vec3>,
    pub occlusion: f64,
    pub paths: Vec<Path>,
    pub source_rays: usize,
    /// Accepted reflected airspaces and early-only bridge routes, before the display cap.
    pub arrival_candidates: usize,
    pub guided_rays: usize,
    pub debug_rays: Vec<TraceRay>,
    pub direction_candidates: usize,
    pub reused_bridges: usize,
    pub direct_direction_contributes: bool,
    pub debug_contributions: Vec<DebugContribution>,
}
#[derive(Debug)]
pub struct TraceRay {
    pub points: Vec<Vec3>,
    pub guided: bool,
    pub escaped: bool,
}
#[derive(Debug)]
pub struct Path {
    pub direction: Vec3,
    pub gain: f32,
    pub cutoff: f32,
    /// Delay relative to the direct arrival, in seconds (early reflections only).
    pub delay: f32,
}
/// A single accepted shared-airspace path, never an audio playback voice.
#[derive(Debug)]
pub struct DebugContribution {
    pub weight: f64,
    pub is_direct: bool,
    pub contributes_direction: bool,
    pub selected_route: bool,
    /// Source, every bounce, and the listener at the time of evaluation.
    pub route: Box<[Vec3]>,
}
/// The sound origin and each possible hit on the source and listener legs.
const ROUTE_POINTS: usize = 1 + Settings::MAX_SOURCE_BOUNCES as usize + Settings::MAX_LISTENER_BOUNCES as usize;
/// Spots of a sound's rays (that cannot see the listener) tried against the
/// listener's spots, so the cost stays at most this times the listener's.
const BRIDGE_POINTS: usize = 64;
/// Keep the sampled bounces local to the listener position that found them.
const BRIDGE_REUSE_RANGE: f64 = 4.;
/// Display budget, independent of direction selection.
pub const MAX_DEBUG_CONTRIBUTIONS: usize = 1024;
type Chain = ([Vec3; ROUTE_POINTS], usize);
fn chain_push(chain: &mut Chain, point: Vec3) {
    if chain.1 < ROUTE_POINTS {
        chain.0[chain.1] = point;
        chain.1 += 1;
    }
}
/// Successful bridge paths for one stationary source in unchanged geometry.
/// The host clears these when the source, movers or propagation settings change.
#[derive(Default)]
pub struct RouteCache {
    bridges: Vec<RememberedBridge>,
    chosen: route_choice::Choices,
}

struct RememberedBridge {
    source_hit: Vec3,
    listener_at_discovery: Vec3,
    last_point: Vec3,
    distance_to_last_point: f64,
    route: Chain,
    material: ReflectionMaterial,
}

impl RouteCache {
    pub fn clear(&mut self) {
        self.bridges.clear();
        self.chosen = route_choice::Choices::default();
    }
}
/// Base angular grouping threshold for optional delayed reflections.
const PATH_GROUP_COS: f64 = 0.707_106_8;
impl Default for Environment {
    fn default() -> Self {
        Self {
            direct_gain: 1.,
            direct_cutoff: 1.,
            send_gain: [0.; 4],
            send_cutoff: [1.; 4],
            redirected_position: None,
            occlusion: 0.,
            paths: Vec::new(),
            source_rays: 0,
            arrival_candidates: 0,
            guided_rays: 0,
            debug_rays: Vec::new(),
            direction_candidates: 0,
            reused_bridges: 0,
            direct_direction_contributes: false,
            debug_contributions: Vec::new(),
        }
    }
}
#[derive(Clone, Copy)]
struct Arrival {
    direction: Vec3,
    weight: f64,
    delay: f64,
    cutoff: f32,
}
#[derive(Clone, Copy)]
struct ReflectionMaterial {
    energy: f64,
    cutoff: f32,
}
impl ReflectionMaterial {
    const AIR: Self = Self { energy: 1., cutoff: 1. };

    fn bounce(self, material: Material) -> Self {
        let [low, _, high] = material.spectral.absorption();
        Self {
            energy: self.energy * f64::from(material.reflectivity.clamp(0., 1.)),
            cutoff: self.cutoff * ((1. - high) / (1. - low).max(0.001)).clamp(0., 1.),
        }
    }
}
struct EarlyReflections {
    direct_distance: f64,
    max_delay: f64,
    arrivals: Vec<Arrival>,
}
impl EarlyReflections {
    fn offer(&mut self, direction: Vec3, distance: f64, material: ReflectionMaterial) {
        let delay = (distance - self.direct_distance) / 343.;
        if (0.001..=self.max_delay).contains(&delay) && material.energy > 0. {
            let spread = self.direct_distance.max(1.) / distance.max(1.);
            self.arrivals.push(Arrival {
                direction: normalize(direction),
                weight: spread * spread * material.energy,
                delay,
                cutoff: material.cutoff,
            });
        }
    }
}
/// The visible bounce directions (unit vectors and 1/length^2 weights) in up
/// to `k` groups, heaviest first. Use finer angular groups at higher limits.
fn group_paths(entries: &[Arrival], k: usize) -> Vec<Arrival> {
    let group_cos = 1. - (1. - PATH_GROUP_COS) * 3. / k.max(3) as f64;
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|a, b| entries[*b].weight.total_cmp(&entries[*a].weight));
    // Keep the weighted sum and the unit direction so each comparison only
    // needs a dot product even when there are hundreds of groups.
    let mut groups: Vec<(Vec3, Arrival)> = Vec::with_capacity(k.min(entries.len()));
    for i in order {
        let arrival = entries[i];
        let weighted = scale(arrival.direction, arrival.weight);
        let nearest = groups
            .iter()
            .enumerate()
            .map(|(j, g)| (j, dot(g.1.direction, arrival.direction)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match nearest {
            Some((j, d)) if d >= group_cos || groups.len() >= k => {
                let (sum, group) = &mut groups[j];
                *sum = add(*sum, weighted);
                group.direction = normalize(*sum);
                group.weight += arrival.weight;
            }
            // Keep timing and material from the strongest route.
            _ => groups.push((weighted, Arrival { direction: normalize(weighted), ..arrival })),
        }
    }
    if k > 3 {
        groups.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight));
    }
    groups.into_iter().map(|(_, arrival)| arrival).collect()
}
/// `wall_loss_db` per unit of occlusion as a gain, no lower than -60 dB.
fn wall_loss(db: f32, occlusion: f64) -> f32 {
    10_f32.powf(-(db.max(0.) * occlusion as f32) / 20.).max(0.001)
}
fn add_reverb_bounce(gains: &mut [f32; 4], distance: f32, reflectivity: f32, ray_weight: f32) {
    let delay = distance.max(0.) * 0.12 * reflectivity;
    let energy = 0.25 * (reflectivity * 0.75 + 0.25);
    for (j, gain) in gains.iter_mut().enumerate() {
        let cross = if j == 3 { (delay - 2.).clamp(0., 1.) } else { 1. - (delay - j as f32).abs().clamp(0., 1.) };
        *gain += cross * energy * if j == 0 { 6.4 * ray_weight } else { 12.8 * ray_weight };
    }
}
fn shared(world: &mut impl AcousticWorld, pos: Vec3, listener: Vec3) -> Option<Vec3> {
    if world.cast(pos, listener).is_none() {
        Some(sub(pos, listener))
    } else {
        None
    }
}
struct Reflected {
    sum: Vec3,
    count: usize,
    directions: usize,
    evaluate: bool,
    max_length: f64,
    early: Option<EarlyReflections>,
    /// Diagnostic capture only, including accepted paths when direction evaluation is off.
    debug_contributions: Option<Vec<DebugContribution>>,
    route_choices: Option<route_choice::Choices>,
    early_only_candidates: usize,
    /// `Config::bridge_rays > 0`: spots that cannot see the listener, kept
    /// (every `stride`-th, at most BRIDGE_POINTS) with their way so far.
    bridge: Option<(usize, usize, Vec<(Vec3, f64, Chain, ReflectionMaterial)>)>,
}
impl Reflected {
    /// A spot a sound's ray reached `total` along `chain` (which ends there).
    fn visit(&mut self, world: &mut impl AcousticWorld, point: Vec3, total: f64, listener: Vec3, chain: &Chain, material: ReflectionMaterial) {
        if let Some(v) = shared(world, point, listener) {
            if self.add(v, total, chain, listener) {
                if let Some(early) = &mut self.early {
                    early.offer(v, total + length(v), material);
                }
            }
        } else if let Some((stride, seen, spots)) = self.bridge.as_mut() {
            *seen += 1;
            if *seen % *stride == 0 && spots.len() < BRIDGE_POINTS {
                spots.push((point, total, *chain, material));
            }
        }
    }
    fn add(&mut self, vector: Vec3, distance: f64, chain: &Chain, listener: Vec3) -> bool {
        let len = distance + length(vector);
        if len <= 0. || len > self.max_length {
            return false;
        }
        self.count += 1;
        if !self.evaluate && self.debug_contributions.is_none() {
            return true;
        }
        let weight = 1. / (len * len);
        let contributes_direction = self.evaluate && self.route_choices.is_none();
        if let Some(choices) = &mut self.route_choices {
            choices.offer(route_choice::Route::new(*chain, len, listener));
        } else if contributes_direction {
            self.sum = add(self.sum, scale(normalize(vector), weight));
            self.directions += 1;
        }
        if let Some(paths) = &mut self.debug_contributions {
            let mut route = Vec::with_capacity(chain.1 + 1);
            route.extend_from_slice(&chain.0[..chain.1]);
            route.push(listener);
            paths.push(DebugContribution { weight, is_direct: false, contributes_direction, selected_route: false, route: route.into_boxed_slice() });
        }
        true
    }
}
/// Prepared listener-side bridge geometry. Owned by the geometry worker.
#[derive(Clone, Copy)]
pub struct BridgePoint(Vec3, f64, Vec3, Chain, ReflectionMaterial);

pub fn trace_bridge(world: &mut impl AcousticWorld, listener: Vec3, rays: usize, bounces: usize) -> Vec<BridgePoint> {
    let bridge_bounces = bounces.min(Settings::MAX_LISTENER_BOUNCES as usize);
    let mut near = Vec::with_capacity(rays * bridge_bounces);
    for k in 0..rays {
        let ray = golden_direction(k, rays, false);
        let mut start = listener;
        let mut previous_hit = listener;
        let mut direction = ray;
        let mut distance = 0.;
        let mut chain = ([[0.; 3]; ROUTE_POINTS], 0);
        let mut material = ReflectionMaterial::AIR;
        for _ in 0..bridge_bounces {
            let Some(hit) = world.cast(start, add(start, scale(direction, MAX_DISTANCE))) else { break };
            distance += length(sub(hit.position, previous_hit));
            start = add(hit.position, scale(hit.normal, 0.001));
            previous_hit = hit.position;
            direction = reflect(direction, hit.normal);
            chain_push(&mut chain, start);
            material = material.bounce(hit.material);
            near.push(BridgePoint(start, distance, ray, chain, material));
        }
    }
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near
}

/// Reuse actual EAP chains only for the same listener origin and scene revision
/// (the caller filters revisions). Otherwise the worker traces a shared fallback.
/// EAP has three bounces, so larger bridge depths use the fallback too.
pub fn bridge_from_probes<'a>(probes: impl Iterator<Item = &'a ProbeRay>, listener: Vec3, rays: usize, bounces: usize) -> Option<Vec<BridgePoint>> {
    if bounces > 3 || rays == 0 { return None; }
    let mut matching: Vec<_> = probes.filter(|p| length(sub(p.origin, listener)) < 1e-6).collect();
    // Avoid counting two cycles' same directions. Keep the newest sample.
    matching.reverse();
    let mut unique: Vec<&ProbeRay> = Vec::new();
    for probe in matching {
        if !unique.iter().any(|old| dot(old.direction, probe.direction) > 0.999999) { unique.push(probe); }
    }
    // A partial latitude band is not an adequate spherical bridge sample.
    // Default EAP has 128 rays versus the 32-ray bridge budget.
    if unique.len() < rays.saturating_mul(4) { return None; }
    let mut near = Vec::with_capacity(rays * bounces);
    for i in 0..rays {
        let probe = unique[i * unique.len() / rays];
        let mut chain = ([[0.; 3]; ROUTE_POINTS], 0);
        let mut material = ReflectionMaterial::AIR;
        let mut previous = probe.origin;
        let mut distance = 0.;
        for hit in probe.hits.iter().take(bounces).flatten() {
            distance += length(sub(hit.position, previous));
            previous = hit.position;
            let lifted = add(hit.position, scale(hit.normal, 0.001));
            chain_push(&mut chain, lifted);
            material = material.bounce(hit.material);
            near.push(BridgePoint(lifted, distance, probe.direction, chain, material));
        }
    }
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    Some(near)
}

/// Reserve at most one quarter of the fixed source ray budget for EAP targets.
/// Source rays always trace against current geometry; the targets are hints.
fn guided_directions(source: Vec3, targets: &[Vec3], limit: usize) -> Vec<Vec3> {
    if limit == 0 || targets.is_empty() { return Vec::new(); }
    let mut candidates: Vec<_> = targets.iter().filter_map(|&p| {
        let v = sub(p, source);
        let d = length(v);
        (d > 0.01 && d <= MAX_DISTANCE).then(|| (d, normalize(v)))
    }).collect();
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut selected = Vec::with_capacity(limit);
    for (_, dir) in candidates {
        if selected.len() == limit { break; }
        if !selected.iter().any(|&old| dot(old, dir) > 0.95) { selected.push(dir); }
    }
    selected
}

/// Authored free-space samples may also be tested as two-leg waypoints.
/// Listener probe hits only steer launches; they are never synthetic echoes.
#[derive(Clone, Copy, Debug)]
pub struct GuidePoint {
    pub point: Vec3,
    pub waypoint: bool,
}

/// Authored candidates retain adapter priority; unlike listener targets,
/// these are not distance-sorted and use a tighter angular deduplication.
fn authored_directions(source: Vec3, guides: &[GuidePoint], limit: usize) -> Vec<Vec3> {
    let mut selected = Vec::new();
    for g in guides {
        if selected.len() >= limit { break; }
        let v = sub(g.point, source);
        let d = length(v);
        if !(0.01..=MAX_DISTANCE).contains(&d) { continue; }
        let dir = normalize(v);
        if !selected.iter().any(|&old| dot(old, dir) > 0.995) { selected.push(dir); }
    }
    selected
}

pub fn evaluate(
    world: &mut impl AcousticWorld, s: Source, listener: Vec3,
    listener_underwater: bool, c: Config,
) -> Environment {
    evaluate_with_probes(world, s, listener, listener_underwater, c, &[], &[], None, None)
}

pub fn evaluate_with_probes(
    world: &mut impl AcousticWorld, s: Source, listener: Vec3,
    listener_underwater: bool, c: Config, guide_targets: &[Vec3],
    guides: &[GuidePoint],
    shared_bridge: Option<&mut Option<Vec<BridgePoint>>>,
    mut route_cache: Option<&mut RouteCache>,
) -> Environment {
    let mut result = Environment::default();
    if c.rays == 0
        || c.bounces == 0
        || s.max_distance <= 0.
        || length(sub(listener, s.position)) > c.max_processing_distance
    {
        if let Some(cache) = route_cache {
            cache.clear();
        }
        if s.aux_only {
            result.direct_gain = 0.;
        }
        return result;
    }
    let mut occ = world.occlusion(s.position, listener, c.max_occlusion, c.max_occlusion_steps);
    let variation = if s.block_sound {
        c.variation.max(0.49)
    } else {
        c.variation
    };
    if !c.strict && variation > 0. {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                for z in [-1., 1.] {
                    let offset = scale([x, y, z], variation);
                    occ = occ.min(world.occlusion(
                        add(s.position, offset),
                        add(listener, offset),
                        c.max_occlusion,
                        c.max_occlusion_steps,
                    ));
                }
            }
        }
    }
    occ = occ.min(c.max_occlusion);
    result.occlusion = occ;
    let absorption = c.block_absorption * 3.;
    let base = (-occ * f64::from(absorption)).exp() as f32;
    let underwater = listener_underwater || s.underwater;
    let mut direct = base;
    if underwater {
        direct *= 1. - c.underwater_filter;
    }
    let evaluate =
        c.direction_evaluation && (occ > 0. || !c.redirect_non_occluded_sounds) && !s.voicechat;
    let straight = shared(world, s.position, listener);
    let initial = straight.map(normalize).unwrap_or([0.; 3]);
    let direct_distance = length(sub(s.position, listener));
    let early_paths = c.early_reflection_paths.min(Settings::MAX_EARLY_REFLECTION_PATHS as usize);
    let early_level = c.early_reflections.clamp(0., 1.);
    let bounces = c.bounces.min(Settings::MAX_SOURCE_BOUNCES as usize);
    let followups = bounces - 1;
    let collect_early = (straight.is_some() || c.direction_evaluation) && !underwater && !s.aux_only
        && !s.voicechat && early_paths > 0 && early_level > 0.;
    let max_length = c.max_processing_distance / c.attenuation_factor;
    let route_choices = route_cache.as_ref()
        .filter(|_| evaluate && straight.is_none() && c.bridge_rays > 0)
        .map(|cache| cache.chosen.reconnected(world, listener, max_length));
    let mut reflected = Reflected {
        sum: initial,
        count: 0,
        directions: 0,
        evaluate,
        max_length,
        early: collect_early.then(|| EarlyReflections {
            direct_distance,
            max_delay: f64::from(c.early_reflection_window_ms.clamp(1, Settings::MAX_EARLY_REFLECTION_MS)) / 1000.,
            arrivals: Vec::new(),
        }),
        debug_contributions: c.debug_paths.then(Vec::new),
        route_choices,
        early_only_candidates: 0,
        bridge: ((evaluate || collect_early) && c.bridge_rays > 0)
            .then(|| (((c.rays * bounces) / BRIDGE_POINTS).max(1), 0, Vec::new())),
    };
    let mut ratio = [0_f32; Settings::MAX_SOURCE_BOUNCES as usize - 1];
    let ratio = &mut ratio[..followups];
    let mut gains = [0_f32; 4];
    // Authored candidates are already prioritized/interleaved by the adapter.
    // Both mechanisms share one fixed ray budget; do not count guided rays
    // in the uniform reverb estimator.
    let guided = if evaluate && !guides.is_empty() {
        authored_directions(s.position, guides, c.rays / 4)
    } else if evaluate || collect_early {
        guided_directions(s.position, guide_targets, c.rays / 4)
    } else { Vec::new() };
    let uniform_rays = c.rays - guided.len();
    result.guided_rays = guided.len();
    let rcp = 1. / (uniform_rays * followups.max(1)) as f32;
    result.source_rays = c.rays;
    for i in 0..c.rays {
        let is_guided = i >= uniform_rays;
        let ray = if is_guided { guided[i - uniform_rays] } else { golden_direction(i, uniform_rays, false) };
        let end = add(s.position, scale(ray, MAX_DISTANCE));
        let Some(mut hit) = world.cast(s.position, end) else {
            if c.debug_paths { result.debug_rays.push(TraceRay { points: vec![s.position, end], guided: is_guided, escaped: true }); }
            continue;
        };
        let mut escaped_to = None;
        let mut total = length(sub(hit.position, s.position)) as f32;
        let mut dir = ray;
        let mut chain: Chain = ([[0.; 3]; ROUTE_POINTS], 0);
        chain_push(&mut chain, s.position);
        let lifted = add(hit.position, scale(hit.normal, 0.001));
        chain_push(&mut chain, lifted);
        let mut material = ReflectionMaterial::AIR;
        if collect_early {
            material = material.bounce(hit.material);
        }
        reflected.visit(world, lifted, f64::from(total), listener, &chain, material);
        if !is_guided && followups == 0 && total >= c.reverb_attenuation_distance {
            add_reverb_bounce(&mut gains, total, hit.material.reflectivity, rcp);
        }
        for r in ratio.iter_mut() {
            let next_dir = reflect(dir, hit.normal);
            let next = world.cast(
                add(hit.position, scale(hit.normal, 0.001)),
                add(hit.position, scale(next_dir, MAX_DISTANCE)),
            );
            let reflectivity = hit.material.reflectivity;
            let miss = next.is_none();
            if let Some(new) = next {
                total = (f64::from(total) + length(sub(hit.position, new.position))) as f32;
                if !is_guided { *r += reflectivity; }
                hit = new;
                dir = next_dir;
                let lifted = add(hit.position, scale(hit.normal, 0.001));
                chain_push(&mut chain, lifted);
                if collect_early {
                    material = material.bounce(hit.material);
                }
                reflected.visit(world, lifted, f64::from(total), listener, &chain, material);
            } else {
                escaped_to = Some(add(hit.position, scale(next_dir, MAX_DISTANCE)));
                total = (f64::from(total) + length(sub(hit.position, listener))) as f32;
            }
            // Upstream checks attenuation before breaking a missed bounce.
            if total < c.reverb_attenuation_distance {
                continue;
            }
            if !is_guided { add_reverb_bounce(&mut gains, total, reflectivity, rcp); }
            if miss {
                break;
            }
        }
        if c.debug_paths {
            let mut points = chain.0[..chain.1].to_vec();
            if let Some(end) = escaped_to { points.push(end); }
            result.debug_rays.push(TraceRay { points, guided: is_guided, escaped: escaped_to.is_some() });
        }
    }
    for r in ratio.iter_mut() {
        *r /= uniform_rays as f32;
    }
    if let Some(cache) = route_cache.as_deref_mut() {
        if evaluate && straight.is_none() && c.bridge_rays > 0 {
            cache.bridges.retain(|bridge| {
                if length(sub(listener, bridge.listener_at_discovery)) > BRIDGE_REUSE_RANGE {
                    return false;
                }
                let arrival = sub(bridge.last_point, listener);
                let last_leg = length(arrival);
                if last_leg < 0.01
                    || bridge.distance_to_last_point + last_leg > reflected.max_length
                    || world.cast(bridge.last_point, listener).is_some()
                {
                    return false;
                }
                reflected.add(arrival, bridge.distance_to_last_point, &bridge.route, listener);
                if let Some(early) = &mut reflected.early {
                    early.offer(arrival, bridge.distance_to_last_point + last_leg, bridge.material);
                }
                true
            });
            result.reused_bridges = cache.bridges.len();
        } else {
            cache.clear();
            route_cache = None;
        }
    }
    // Connect source hits to listener-side hits. The listener ray provides
    // the arrival direction even when there were multiple listener bounces.
    let bridge_spots = reflected.bridge.take().map(|(_, _, mut spots)| {
        if let Some(cache) = route_cache.as_ref() {
            spots.retain(|(point, _, _, _)| {
                !cache.bridges.iter().any(|bridge| bridge.source_hit == *point)
            });
        }
        spots
    });
    if let Some(spots) = bridge_spots.filter(|spots| !spots.is_empty()) {
        let fallback;
        let near: &[BridgePoint] = match shared_bridge {
            Some(cache) => cache.get_or_insert_with(|| trace_bridge(world, listener, c.bridge_rays, c.bridge_bounces)).as_slice(),
            None => {
                fallback = trace_bridge(world, listener, c.bridge_rays, c.bridge_bounces);
                fallback.as_slice()
            }
        };
        // Early-reflection timing must not prune candidates for the main direction.
        let max_distance = if evaluate { reflected.max_length } else {
            reflected.early.as_ref().map_or(reflected.max_length, |early| {
                reflected.max_length.min(early.direct_distance + early.max_delay * 343.)
            })
        };
        for (point, total, chain, from_material) in &spots {
            for &BridgePoint(lifted, d, arrive, ref listener_chain, to_material) in near {
                if total + d > max_distance {
                    break;
                }
                let gap = length(sub(lifted, *point));
                let distance = total + gap + d;
                if distance > max_distance {
                    continue;
                }
                if world.cast(*point, lifted).is_some() {
                    continue;
                }
                let material = ReflectionMaterial {
                    energy: from_material.energy * to_material.energy,
                    cutoff: from_material.cutoff * to_material.cutoff,
                };
                if evaluate {
                    let mut route = *chain;
                    let cache = route_cache.as_deref_mut().filter(|cache| cache.bridges.len() < BRIDGE_POINTS);
                    if reflected.debug_contributions.is_some() || reflected.route_choices.is_some() || cache.is_some() {
                        for &point in listener_chain.0[..listener_chain.1].iter().rev() {
                            chain_push(&mut route, point);
                        }
                    }
                    reflected.add(scale(arrive, d + gap), *total, &route, listener);
                    if let Some(cache) = cache {
                        let last_point = listener_chain.0[0];
                        cache.bridges.push(RememberedBridge {
                            source_hit: *point,
                            listener_at_discovery: listener,
                            last_point,
                            distance_to_last_point: distance - length(sub(last_point, listener)),
                            route,
                            material,
                        });
                    }
                } else if reflected.early.as_ref().is_some_and(|early| {
                    (0.001..=early.max_delay).contains(&((distance - early.direct_distance) / 343.))
                        && from_material.energy * to_material.energy > 0.
                }) {
                    reflected.early_only_candidates += 1;
                    if let Some(paths) = &mut reflected.debug_contributions {
                        let mut route = chain.0[..chain.1].to_vec();
                        route.extend(listener_chain.0[..listener_chain.1].iter().rev().copied());
                        route.push(listener);
                        paths.push(DebugContribution { weight: 1. / (distance * distance), is_direct: false,
                            contributes_direction: false, selected_route: false, route: route.into_boxed_slice() });
                    }
                }
                if let Some(early) = &mut reflected.early {
                    early.offer(arrive, distance, material);
                }
                break;
            }
        }
    }
    // An aperture or diffraction-box sample is only a candidate. Require
    // both legs to be unobstructed; do not synthesize a specular echo here.
    // Preserve one authored contribution to shared airspace. The opt-in chooser
    // may also use other clear waypoints as candidates for different bearings.
    if evaluate && straight.is_none() {
        let mut accepted_waypoint = false;
        for g in guides.iter().filter(|g| g.waypoint).take(8) {
            let first = length(sub(g.point, s.position));
            let arrival = sub(g.point, listener);
            if first < 0.01 || length(arrival) < 0.01
                || first + length(arrival) > reflected.max_length { continue; }
            if world.cast(s.position, g.point).is_some() || world.cast(g.point, listener).is_some() { continue; }
            let mut chain = ([[0.; 3]; ROUTE_POINTS], 0);
            chain_push(&mut chain, s.position);
            chain_push(&mut chain, g.point);
            if accepted_waypoint {
                let Some(choices) = &mut reflected.route_choices else { break };
                choices.offer(route_choice::Route::new(chain, first + length(arrival), listener));
            } else if reflected.add(arrival, first, &chain, listener) {
                accepted_waypoint = true;
            }
            if reflected.route_choices.is_none() {
                break;
            }
        }
    }
    if let (Some(candidates), Some(cache)) = (reflected.route_choices.take(), route_cache) {
        cache.chosen = candidates.refine(world, listener);
        for path in cache.chosen.routes() {
            let weight = 1. / (path.distance * path.distance);
            reflected.sum = add(reflected.sum, scale(path.arrival, weight));
            reflected.directions += 1;
            if let Some(paths) = &mut reflected.debug_contributions {
                let mut route = path.points.0[..path.points.1].to_vec();
                route.push(listener);
                paths.push(DebugContribution {
                    weight, is_direct: false, contributes_direction: true,
                    selected_route: true, route: route.into_boxed_slice(),
                });
            }
        }
    }
    if reflected.evaluate && reflected.directions > 0 {
        let n = normalize(reflected.sum);
        if length(n) >= 0.5 {
            result.redirected_position =
                Some(add(listener, scale(n, length(sub(listener, s.position)))));
        }
    }
    result.arrival_candidates = reflected.count + reflected.early_only_candidates;
    result.direction_candidates = reflected.directions;
    result.direct_direction_contributes = result.redirected_position.is_some() && straight.is_some();
    if let Some(mut paths) = reflected.debug_contributions.take() {
        // Preserve the chosen paths in the overlay even with a dense raw scan.
        paths.sort_unstable_by(|a, b| b.selected_route.cmp(&a.selected_route)
            .then_with(|| b.weight.total_cmp(&a.weight)));
        paths.truncate(MAX_DEBUG_CONTRIBUTIONS);
        if result.direct_direction_contributes {
            // Upstream initializes the sum with the unit direct vector (weight 1).
            paths.push(DebugContribution { weight: 1., is_direct: true, contributes_direction: true, selected_route: false, route: vec![s.position, listener].into_boxed_slice() });
        }
        result.debug_contributions = paths;
    }
    let air_rcp = 1. / (c.rays * followups.max(1)) as f32;
    let air = reflected.count as f32 * 64. * air_rcp;
    let weights = [20., 15., 10., 10.].map(|d| (air / d).clamp(0., 1.));
    let mut cutoff = weights.map(|w| base * (1. - w) + w);
    // Upstream's direct cutoff is the larger of two terms: the occlusion of
    // the straight way (`direct`) and what the shared airspace lets round.
    let around = (weights.iter().sum::<f32>() * 0.25).sqrt() * 0.2;
    direct = direct.max(around);
    result.direct_cutoff = direct;
    result.direct_gain = if s.aux_only { 0. } else { direct.powf(0.1) };
    if occ > 0. && result.redirected_position.is_none() {
        result.direct_gain *= wall_loss(c.wall_loss_db, occ);
    }
    // Delayed reflections supplement the one main voice; they never replace
    // its direction or choose a different occlusion/filter model.
    if let Some(early) = reflected.early.filter(|early| !early.arrivals.is_empty()) {
        let peak = early.arrivals.iter().map(|arrival| arrival.weight).fold(0., f64::max);
        let groups = group_paths(&early.arrivals, early_paths);
        let total: f64 = groups.iter().map(|group| group.weight).sum();
        let gain = early_level * peak.sqrt().min(1.) as f32;
        let mix_scale = 1. / (result.direct_gain + gain).max(1.);
        result.paths = groups.into_iter().map(|group| Path {
            direction: group.direction,
            gain: gain * mix_scale * (group.weight / total) as f32,
            cutoff: group.cutoff,
            delay: group.delay as f32,
        }).collect();
        result.direct_gain *= mix_scale;
    }
    if let Some(&second) = ratio.get(1) {
        gains[1] *= second;
    }
    if ratio.len() > 2 {
        gains[2] *= ratio[2].powi(3);
    }
    if ratio.len() > 3 {
        gains[3] *= ratio[3].powi(4);
    }
    let distance = length(sub(
        listener,
        result.redirected_position.unwrap_or(s.position),
    )) as f32;
    let multiplier = 1. - (distance / (s.max_distance * c.reverb_distance)).min(1.);
    for j in 0..4 {
        gains[j] = if j >= 2 {
            (gains[j] * 1.05 - 0.05).clamp(0., 1.)
        } else {
            gains[j].clamp(0., 1.)
        };
        gains[j] *= cutoff[j].powf(0.1);
        if c.sealed_sends && occ > 0. {
            gains[j] *= weights[j] + (1. - weights[j]) * wall_loss(c.wall_loss_db, occ);
        }
        gains[j] *= multiplier;
        if underwater {
            cutoff[j] *= 0.4;
        }
    }
    result.send_gain = gains;
    result.send_cutoff = cutoff;
    result
}

/// Later, conflict-free SoundPhysics.java change on main; applied before EFX writes.
pub fn blend_profile(e: &mut Environment, p: &EnvironmentProfile) {
    let late = (p.rt60 / 2.).min(1.) * 0.3 * 0.5;
    e.send_gain[2] += late;
    e.send_gain[3] += late;
    let hf = 0.7 + 0.3 * (1. - p.spectral[2]);
    let enclosure = p.enclosure * 0.3 * 0.2;
    e.send_gain[0] += enclosure;
    e.send_gain[1] += enclosure;
    let scatter = p.scatter * 0.3 * 0.15;
    e.send_gain[1] += scatter;
    e.send_gain[2] += scatter;
    e.send_gain = e.send_gain.map(|g| g.min(1.));
    e.send_cutoff = e.send_cutoff.map(|c| (c * hf).clamp(0., 1.));
}
