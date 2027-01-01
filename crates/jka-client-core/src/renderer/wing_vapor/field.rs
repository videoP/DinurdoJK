//! The pressure deficit about a craft and the box round what of it condenses. Ported from aeronautic as
//! ksp-wingtip-vortex carries it (Source/Aeronautic/VaporField.cs; github.com/Romainlg29/aeronautic), MIT, (c) 2026
//! Romain Le Gall, release-licenses/aeronautic-MIT.txt. Left out, as that mod has them off or JKA has nothing for
//! them: the tip vortices, the transonic cone, canards. Nor the leading-edge cords, rolls and sideslips. Frame: x aft, y up, z out along a wing, metres.
use super::air::{beta, critical_pressure, karman_tsien, step, Air, FIELD_SPEED, GAMMA};
use super::cover::{self, profile, profile_top, Cover, EMPTY, MAX_RISE};
use super::planform::{Craft, STATIONS};
use std::f64::consts::PI;

const BOUND_FLOOR: f64 = 0.003;
const EVAPORATION_S: f64 = 0.003;
const LEAST_BETA: f64 = 0.4;
const FIELD_HEIGHT: f64 = 0.1;
const NOSE_RADIUS: f64 = 0.03;
const COVER_TRAIL: f64 = 1.2;
const FRONT_RISE: f64 = 0.1;
const FRONT_SHARE: f64 = 0.35;
const ROOT_BLEND: f64 = 0.6;
const STRAKE_QUIET: f64 = 0.3;
const STRAKE_SWEEP: f64 = 0.4;
const LERX_LEAST: f64 = 0.3;
const LERX_STEP: f64 = 0.45;
/// What the flight asks of the field: the angle standing for the load, and KspBaseline's reach.
pub struct Ask { pub alpha: f64, pub reach: f64 }

#[derive(Clone, Default)]
pub struct Field {
    pub saturation: f64,
    pub semispan: f64, pub root_span: f64, pub inner_span: f64, pub body_trail: f64,
    pub body_deficit: f64, pub body_reach: f64, pub body_bound: f64, pub body_floor_blend: f64,
    pub section_lift: f64, pub reach_chord: f64, pub separation: f64, pub cos2_sweep: f64, pub normal_mach: f64, pub reach_scale: f64,
    pub strake: [f64; 2], pub fore: Option<[f64; 3]>,
    pub wing_bound: f64, pub evaporation: f64,
}

pub struct Moment { pub field: Field, pub low: [f64; 3], pub high: [f64; 3] }

impl Field {
    /// How high the sheet stands for each metre of chord.
    fn height(&self) -> f64 { FIELD_HEIGHT * self.reach_scale / beta(self.normal_mach).max(LEAST_BETA) }
    fn root_inside(&self, span: f64) -> f64 { 1.0 - step(self.root_span - ROOT_BLEND, self.root_span + ROOT_BLEND, span.abs()) }
    fn strake_ramp(&self, x: f64, span: f64) -> f64 {
        let inside = self.root_inside(span);
        let [apex, end] = self.strake;
        if end <= apex || inside <= 0.0 { return 1.0; }
        let share = (span / self.root_span.max(1e-3)).clamp(0.0, 1.0);
        1.0 + (step(apex + (STRAKE_QUIET + STRAKE_SWEEP * share) * (end - apex), end, x) - 1.0) * inside
    }
    fn fore_weight(&self, x: f64, span: f64) -> f64 {
        self.fore.filter(|fore| fore[2] > fore[1]).map_or(0.0, |[_, start, end]| {
            (1.0 - step(start, end, x)) * (1.0 - step(self.root_span, self.root_span + 0.4, span.abs()))
        })
    }
    fn fore_mask(&self, x: f64, y: f64, span: f64) -> f64 {
        self.fore.map_or(1.0, |[top, ..]| 1.0 - self.fore_weight(x, span) * step(top - 0.2, top, y))
    }
    /// The section's pressure coefficient at a station of the chord, compressible, normal to the sweep.
    fn coefficient(&self, at: f64, section: f64, thickness: f64) -> f64 {
        let lift = ((1.0 - at) / (at + NOSE_RADIUS)).sqrt() * (1.0 - self.separation) + PI * (1.0 - at) * self.separation;
        karman_tsien((-(section / PI) * lift - 1.3 * thickness * (PI * at).sin()) / self.cos2_sweep, self.normal_mach)
    }
    fn deficit_of(&self, coefficient: f64) -> f64 {
        let deficit = -(GAMMA / 2.0) * self.normal_mach * self.normal_mach * coefficient;
        let cap = most_deficit(self.normal_mach);
        if deficit > 0.0 { cap * (1.0 - (-deficit / cap).exp()) } else { deficit }
    }
}

fn most_deficit(mach: f64) -> f64 {
    let half = (GAMMA - 1.0) / 2.0;
    1.0 - ((1.0 + half * mach * mach) / (1.0 + half * 1.4 * 1.4)).powf(GAMMA / (GAMMA - 1.0))
}

fn rounded_shoulder(cover: &Cover, root: f64, span: f64, along: f64) -> f64 {
    let radius = cover.body_radius;
    if radius <= 0.0 { return 0.0; }
    (1.0 - cover.flat) * step(radius * 0.35, radius * 0.75, span) * (1.0 - step(root + 0.3, root + 0.8, span)) * (1.0 - step(0.45, 0.75, along))
}

/// The deficit in the sheet over the wing.
pub fn wing_deficit(f: &Field, craft: &Craft, x: f64, y: f64, z: f64) -> f64 {
    let (shape, cover) = (&craft.shape, &craft.cover);
    let span = z.abs();
    if span >= f.semispan { return 0.0; }
    let s = shape.at(span);
    let chord = s.chord.max(0.05);
    let xi = (x - s.leading) / chord;
    let along = xi.clamp(0.0, 1.0);
    let surface = s.mid + 2.0 * s.thickness * chord * along * (1.0 - along);
    if y < surface { return 0.0; }
    let section = f.section_lift * s.loading / chord;
    let peak = f.coefficient(0.1, section, s.thickness);
    let inside = f.root_inside(span);
    let round = 1.0 - cover.flat;
    let mut scale = if f.strake[1] <= f.strake[0] || inside <= 0.0 { 1.0 } else { 1.0 - 0.45 * (1.0 - step(f.strake[0], f.strake[1], x)) * inside };
    scale *= 1.0 - 0.55 * round * (1.0 - step(f.root_span, f.root_span + 0.8, span)) * (1.0 - step(0.15, 0.55, along));
    let mut full = scale * f.height() * chord.min(f.reach_chord);
    let at_root = round * (1.0 - step(f.root_span - 0.15, f.root_span + 0.25, span));
    let front = (round * (1.0 - step(f.root_span, f.root_span + 0.8, span)) * (1.0 - step(0.3, 0.7, along))).max(at_root);
    full += (full.min(0.9 * (f.root_span - cover.body_radius).max(0.3)) - full) * front;

    let shoulder = rounded_shoulder(cover, f.root_span, span, along);
    let wing = cover.wing_at(x, span).max(shoulder);
    let mut floor = 1.0;
    if cover.flat > 0.5 && span < f.root_span {
        floor = body_floor(f, craft, x, y, span);
        if floor <= 0.0 { return 0.0; }
    }
    let sheet = full * profile_top(f.deficit_of(peak) / f.saturation.max(1e-9));
    let mut base = cover.base(surface, wing, sheet, x, span, MAX_RISE * scale);
    base = surface + (base - surface) * step(0.0, 0.12, along);
    let mantle = surface.max(cover.mantle_at(x, span).min(surface + MAX_RISE));
    base += (mantle - base) * shoulder;
    let top = cover.top_at(x, span);
    base += (base.min(surface.max(top) + 0.1) - base) * at_root;
    if y < base && (shoulder > 0.5 || top < -100.0) { return 0.0; }
    let height = (y - base).max(0.0);
    // Read upstream of itself with height: the sheet leans aft.
    let fore = f.fore_weight(x, span);
    let rise = FRONT_RISE + fore * (0.6 - FRONT_RISE);
    let lean = cover::FLOW_LEAN + fore * (1.6 - cover::FLOW_LEAN);
    let xi = (x - lean * height - s.leading) / chord;
    let along = xi.clamp(0.0, 1.0);

    let mut coefficient = f.coefficient(along, section, s.thickness);
    let sonic = critical_pressure(f.normal_mach);
    if peak < sonic {
        let shock = shock_station(f, section, sonic);
        let ahead = (1.0 - step(shock - 0.015, shock + 0.015, along)).max((-(along - shock).max(0.0) * chord / f.evaporation.max(1e-3)).exp());
        coefficient = coefficient.min(peak) * ahead + coefficient.max(sonic) * (1.0 - ahead);
    }
    let mut ramp = f.strake_ramp(x, span);
    ramp += (1.0 - ramp) * rounded_shoulder(cover, f.root_span, span, along);
    let nose = 0.3f64.min(0.6 / chord);
    let growth = 0.45f64.min(1.0 / chord);
    let reach = full * ((along + NOSE_RADIUS) / nose).min(1.0) * (FRONT_SHARE + (1.0 - FRONT_SHARE) * step(0.0, growth, along)) * ramp
        * (1.0 - 0.6 * (1.0 - step(f.root_span, f.root_span + 1.0, span)));
    let trail = COVER_TRAIL + (f.body_trail - COVER_TRAIL) * (1.0 - step(f.root_span, f.root_span + 0.5, span));
    let fade = (1.0 - step(0.9, 1.0, span / f.semispan)) * step(0.0, rise / chord, xi) * (1.0 - step(1.0, 1.0 + trail / chord, xi))
        * (1.0 - (1.0 - wing) * round * (1.0 - step(f.root_span - 0.3, f.root_span + 0.3, span)))
        * (1.0 - fore * (1.0 - step(0.0, 0.8, wing)));
    f.deficit_of(coefficient) * profile(height, reach) * fade * ramp * f.fore_mask(x, y, span) * floor
}

fn shock_station(f: &Field, section: f64, sonic: f64) -> f64 {
    let mach = f.normal_mach;
    if mach >= 1.0 || sonic >= 0.0 { return 1.0; }
    let b = beta(mach);
    let k = mach * mach / (2.0 * (1.0 + b));
    let q = -(sonic * b / (1.0 - k * sonic) * f.cos2_sweep) * PI / section.max(1e-6);
    let attached = (1.0 - q * q * NOSE_RADIUS) / (1.0 + q * q);
    let station = (attached + (1.0 - q / PI - attached) * f.separation).clamp(0.0, 1.0);
    station + (1.0 - station) * 0.85 * step(0.75, 1.0, mach)
}

fn body_floor(f: &Field, craft: &Craft, x: f64, y: f64, span: f64) -> f64 {
    let (top, base) = (craft.cover.top_at(x, span), craft.cover.body_base(x, span));
    if top <= EMPTY { return 0.0; }
    let blend = if top <= craft.shape.at(span).mid + cover::WRAP_NONE_M { f.body_floor_blend } else { 0.0 };
    if y < top || y < base - blend { return 0.0; }
    if blend > 1e-5 { step(base - blend, base, y) } else { 1.0 }
}

pub fn body_deficit(f: &Field, craft: &Craft, x: f64, y: f64, z: f64) -> f64 {
    let (cover, span) = (&craft.cover, z.abs());
    let mask = cover.body_at(x, span);
    if f.body_deficit <= 0.0 || mask <= 0.0 { return 0.0; }
    let floor = body_floor(f, craft, x, y, span);
    if floor <= 0.0 { return 0.0; }
    let height = (y - cover.body_base(x, span)).max(0.0);
    let mask = mask.min(cover.body_at(x + 3.0 * height, span));
    let ramp = f.strake_ramp(x, span);
    f.body_deficit * mask * profile(height, f.body_reach * cover.body_dome(span) * ramp * mask) * ramp * f.fore_mask(x, y, span) * floor
}

/// The field and its bounds for one moment; None where nothing condenses.
pub fn compute(craft: &Craft, ask: &Ask, air: &Air, saturation: f64) -> Option<Moment> {
    let (airframe, shape, cover) = (&craft.airframe, &craft.shape, &craft.cover);
    let flight = airframe.fly(FIELD_SPEED, ask.alpha, air);
    let (area, span) = (airframe.area(), 2.0 * shape.semispan);
    let effective = airframe.sweep_at(0.5).cos().sqrt();

    // A strake ahead of the wing, from its apex to the root.
    let root = shape.at(shape.root_span);
    let mut edge_root = shape.root_span;
    if shape.inner_span < shape.root_span {
        let shoulder = shape.root_span.min(shape.inner_span.max(cover.body_radius));
        let mut front = root.leading;
        for k in 0..STATIONS {
            let (at, s) = (shape.span_of(k), shape.stations[k]);
            if at < shape.inner_span || at > shape.root_span { continue; }
            if at < shoulder {
                let roof = cover.raw_roof_at(s.leading + 0.2, at);
                if at < 0.75 * shoulder || cover.flat < 0.5 || roof <= EMPTY || roof > s.mid + LERX_STEP { continue; }
            }
            if s.leading < front { (front, edge_root) = (s.leading, at); }
        }
        if root.leading - front < LERX_LEAST { edge_root = shape.root_span; }
    }
    let fore_apex = shape.at(edge_root).leading;
    let strake_end = if edge_root < shape.root_span { root.leading } else { fore_apex };
    let reach_chord = (area / span).max(0.05).min(cover::REACH_SPAN_SHARE * shape.semispan);

    let mut f = Field {
        saturation, semispan: shape.semispan, root_span: shape.root_span.max(cover.raised_root), inner_span: shape.inner_span.min(shape.root_span),
        separation: airframe.sharpness.clamp(0.0, 1.0) * step(3f64.to_radians(), 8f64.to_radians(), ask.alpha.abs()),
        section_lift: flight.potential.max(0.0) * (area / span),
        reach_chord, reach_scale: ask.reach * cover::REFERENCE_CHORD / reach_chord,
        cos2_sweep: effective.max(0.05), normal_mach: flight.mach * effective.sqrt(),
        strake: [fore_apex, strake_end],
        evaporation: FIELD_SPEED * EVAPORATION_S,
        body_trail: (airframe.nose + airframe.length - root.leading - root.chord).clamp(COVER_TRAIL, 8.0),
        ..Default::default()
    };
    if strake_end - fore_apex > LERX_LEAST {
        let start = fore_apex - (strake_end - fore_apex) * 0.5;
        let roof = (0..=24).map(|k| cover.raw_roof_at(start + (strake_end - start) * f64::from(k) / 24.0, 0.0)).fold(EMPTY, f64::max);
        if roof > root.mid + 0.3 { f.fore = Some([roof - 0.12, strake_end, strake_end + (root.chord * 0.35).max(0.5)]); }
    }
    if cover.body.is_some() {
        let growth = (2.0 * cover.cell).max(0.5);
        f.strake = [cover.body_x[0] - growth * STRAKE_QUIET / (1.0 - STRAKE_QUIET), cover.body_x[0] + growth];
    }
    let needed = saturation.max(BOUND_FLOOR);
    if needed >= 1.0 { return None; }
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut hold = |a: [f64; 3], b: [f64; 3]| for i in 0..3 { low[i] = low[i].min(a[i]); high[i] = high[i].max(b[i]); };
    let (mut front, mut back, mut bottom, mut top, mut deepest) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
    for (k, s) in shape.stations.iter().enumerate() {
        if shape.span_of(k + 1) < f.inner_span { continue; }
        let half = s.thickness * s.chord * 0.5;
        (front, back) = (front.min(s.leading), back.max(s.leading + s.chord));
        (bottom, top) = (bottom.min(s.mid - half), top.max(s.mid + half));
        deepest = deepest.max(s.chord);
    }
    let mut strongest = 0.0f64;
    for xi in [0.0, 0.02, 0.05, 0.1, 0.2, 0.35, 0.5, 0.7, 0.9] {
        for j in 0..=6 {
            let at = f.inner_span + (shape.semispan - f.inner_span) * f64::from(j) / 6.0;
            let s = shape.at(at);
            let y = s.mid + 2.0 * s.thickness * s.chord * xi * (1.0 - xi) + 1e-3;
            strongest = strongest.max(wing_deficit(&f, craft, s.leading + s.chord * xi, y, at.min(shape.semispan * 0.999)));
        }
    }
    if strongest > needed && front.is_finite() {
        f.wing_bound = f.height() * deepest.min(f.reach_chord) * profile_top(strongest / needed) * 1.1 + 0.05;
        let mut from = front - 0.05 * deepest - cover.front;
        if cover.body.is_some() { from = from.min(cover.body_x[0] - cover.cell * 3.0); }
        hold([from, bottom - 0.05, -shape.semispan],
            [back + 0.1 * shape.stations[STATIONS - 1].chord + f.body_trail + cover::FLOW_LEAN * (f.wing_bound + MAX_RISE), top + f.wing_bound + MAX_RISE, shape.semispan]);
    }

    // A flat body's own cloud, as strong at its surface as the wing's at the root's suction peak.
    f.body_floor_blend = if cover.flat > 0.5 { 0.3 } else { 0.0 };
    if cover.body.is_some() {
        let y = root.mid + 2.0 * root.thickness * root.chord * 0.09 + 1e-3;
        f.body_reach = cover::BODY_REACH * f.height() * root.chord.min(f.reach_chord);
        f.body_deficit = cover::BODY_STRENGTH * wing_deficit(&f, craft, root.leading + 0.1 * root.chord, y, shape.root_span) * cover.flat;
        if f.body_deficit > needed {
            f.body_bound = f.body_reach * profile_top(f.body_deficit / needed) * 1.1 + 0.05;
            let margin = cover.cell * 3.0;
            hold([cover.body_x[0] - margin, cover.body_top - MAX_RISE - 1.0, -cover.body_span - margin],
                [cover.body_x[1] + margin, cover.body_top + f.body_bound + MAX_RISE, cover.body_span + margin]);
        }
    }
    (low[0] < high[0]).then_some(Moment { field: f, low, high })
}
