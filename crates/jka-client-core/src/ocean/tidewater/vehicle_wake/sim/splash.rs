//! The splashes: `EmitSplash`, `EmitHullSlam`, `EmitHullShed`, `Impacts` (the jet), `Rings`, `Upwelling`, `LayLateFoam`.
use super::*;

impl Sim {
    pub(super) fn splash(&mut self, sp: &Splash, id: u16, flow: &Flow, cuts: &[Cut], dt: f32) {
        if sp.domed && !sp.out_of { return; }
        let wt = &sp.wt;
        let v = sp.speed.min(SPLASH_MAX_SPEED);
        let rate = SPLASH_RATE * (v - SPLASH_MIN_SPEED) * 2.0 * (sp.l + sp.b) * self.amount;
        let entering = sp.entry && !sp.out_of;
        let (spread_top, spread_now) = if wt.lying { (wt.spread_across, wt.skirt_across) } else { (wt.spread_max, wt.skirt_spread) };
        let crown = if entering { 1.0 - 0.8 * ((spread_top / sp.eu.max(0.1) - 1.0) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
        let n = self.rng.count(dt * rate * if sp.entry { 1.4 } else { 1.0 } * crown).min(if sp.entry { 400 } else { 200 });
        let big = big_of((sp.l * sp.b).sqrt());
        for _ in 0..n {
            let r = &mut self.rng;
            let th = r.unit() * TAU;
            let rr = if sp.out_of { r.unit().sqrt() } else { r.range(0.75, 1.05) };
            let outward = flow.dir(th);
            let (px, py) = (sp.fc + 0.5 * sp.l * rr * th.cos(), sp.sc + 0.5 * sp.b * rr * th.sin());
            if hidden(cuts, px, py, sp.own) { continue; }
            let mut pos = flow.at(px, py, 0.05);
            if entering { pos += outward * r.range(0.0, 0.6) * (sp.l * sp.b).sqrt() * (sp.since / 0.3).clamp(0.0, 1.0); }
            let mut tip = false;
            let mut pv = if sp.out_of {
                let vb = v.min(12.0);
                Vec3::Y * vb * r.range(0.5, 1.5) + outward * vb * r.range(0.15, 0.5)
            } else {
                let (v0, angle) = if sp.entry {
                    // The crown thrown up and well out, as high as ~1.8 D; at first fast drops off its rim.
                    tip = sp.since < 0.35 && r.unit() < 0.5 * (1.0 - sp.since / 0.35);
                    if tip { (sp.eu * (0.45 + 0.95 * sp.keep) * r.range(0.3, 0.95), r.range(15.0, 78.0).to_radians()) } else {
                        let hc = 1.8 * sp.ed * (sp.eu / 12.0).clamp(0.0, 1.0);
                        let (angle, u) = (r.range(25.0, 55.0f32).to_radians(), r.unit());
                        ((2.0 * G * hc * (0.05 + 0.95 * u * u)).sqrt() / angle.cos(), angle)
                    }
                } else {
                    let ejecta = r.unit() < 0.2;
                    let k = SPLASH_SHEET_SPEED * r.range(0.45, 1.6) * if ejecta { 1.3 } else { 1.0 };
                    (v * k, if ejecta { r.range(45.0, 70.0) } else { r.range(10.0, 40.0) }.to_radians())
                };
                Vec3::Y * v0 * angle.cos() + outward * v0 * angle.sin()
            };
            pv += sp.vel * r.range(0.3, 0.8) + r.in_sphere() * 0.5;
            let fall = 2.0 * pv.y.max(0.0) / G + 0.25;
            if tip {
                let (size, life) = (r.range(0.12, 0.26) * big, fall * r.range(0.9, 1.05));
                self.emit(Kind::Drops, pos, pv, size, life, 0.7);
            } else if r.unit() < if sp.entry { 0.75 } else { 0.7 } {
                let (size, life) = (r.range(0.1, 0.25) * big, fall * r.range(0.85, 1.05));
                self.emit(Kind::Drops, pos, pv, size, life, if sp.entry { 0.6 } else { 0.75 });
            } else {
                let (size, life) = (r.range(0.25, 0.55) * big, 0.9 * fall * r.range(0.85, 1.05));
                self.emit(Kind::Sheet, pos, pv * 0.9, size, life, SHEET_ALPHA * if sp.entry { 0.8 } else { 0.9 });
            }
        }
        if entering && wt.skirt_area > 0.0 { self.skirt(sp, id, flow, cuts, big, spread_top, spread_now); }
        match sp.hull {
            Some(hull) if !sp.out_of => self.hull_slam(sp, hull, flow, cuts, dt),
            Some(hull) => self.hull_shed(sp, hull, flow, cuts, dt),
            None => {}
        }
        for _ in 0..self.rng.count(dt * rate * if sp.entry { 0.012 } else { 0.04 }).min(25) {
            let r = &mut self.rng;
            let th = r.unit() * TAU;
            let (px, py) = (sp.fc + 0.5 * sp.l * th.cos(), sp.sc + 0.5 * sp.b * th.sin());
            if hidden(cuts, px, py, sp.own) { continue; }
            let ground = flow.at(px, py, 0.0);
            let pv = Vec3::Y * v * r.range(0.1, 0.4) + flow.dir(th) * v * 0.15 + sp.vel * 0.5;
            let (lift, size, life) = (r.range(0.0, 0.5), r.range(1.2, 2.4) * (sp.b + 0.3).sqrt(), MIST_LIFE * r.range(0.8, 1.4));
            self.mist(ground + Vec3::Y * lift, pv, size, life, ground.y);
        }
    }

    /// The spray skirt: the sheet a spreading wetted area throws off along the body's surface (Wagner's jet), its drop
    /// clouds, mist and haze, and the foam where it lands.
    #[allow(clippy::too_many_arguments)]
    fn skirt(&mut self, sp: &Splash, id: u16, flow: &Flow, cuts: &[Cut], big: f32, spread_top: f32, spread_now: f32) {
        let wt = &sp.wt;
        let (eu, ed) = (sp.eu, sp.ed);
        let flat_s = wt.flat * (1.0 - (wt.tilt.length() / 0.3).clamp(0.0, 1.0));
        let flat_k = flat_s.max(1.0 - ((eu / (2.0 * spread_top).max(0.1) - 0.09) / 0.08).clamp(0.0, 1.0));
        let (least, most) = (lerp(1.0, 0.75, flat_k) * eu, lerp(6.0, 0.75, flat_k) * eu);
        let mut vs = (2.4 * spread_now).max(least).min(most).min(60.0);
        let slope = eu.atan2(spread_top.max(spread_now).max(0.2 * eu)).to_degrees() * (1.0 - 0.85 * flat_s);
        let mut low = -wt.sweep;
        // A part in after another of its craft, in the same splash, throws less and the way that one's went.
        let (clock, enter_t) = (self.clock, self.clock - sp.since);
        let mut later = 1.0;
        let first = self.holes.iter().position(|h| h.id == id && clock - h.t0 < 1.0);
        let mut near_first: Option<usize> = None;
        if let Some(h) = first.map(|i| &self.holes[i]).filter(|h| enter_t > h.t0 + 0.01) {
            let near = (0..8).filter(|k| {
                let a = *k as f32 * PI / 4.0;
                let d = flow.at(sp.fc + 0.45 * sp.l * a.cos(), sp.sc + 0.45 * sp.b * a.sin(), 0.0) - h.site;
                Vec2::new(d.x, d.z).length_squared() < 4.0 * h.r * h.r
            }).count();
            near_first = Some(near);
            let way = h.shift / h.r.max(0.05);
            let theirs = Vec2::new(way.dot(flow.f), way.dot(flow.s));
            if near > 0 && theirs.length_squared() > low.length_squared() {
                if near >= 4 {
                    low = -theirs.clamp_length_max(1.0);
                    vs = vs.min(3.0 * eu);
                }
                later = lerp(1.0, 0.3, near as f32 / 8.0);
            }
        }
        let lean = low.length();
        let own_top = cuts.iter().find(|c| c.part == sp.own).map_or(f32::MIN, |c| c.top);
        let covered = (0..8).filter(|k| {
            let a = *k as f32 * PI / 4.0;
            let (x, y) = (sp.fc + 0.45 * sp.l * a.cos(), sp.sc + 0.45 * sp.b * a.sin());
            cuts.iter().any(|c| c.part != sp.own && c.enter_t >= 0.0
                && (c.enter_t < enter_t - 0.01 || c.enter_t < enter_t + 0.01 && c.top < own_top) && c.roof.under(x, y, -0.15))
        }).count();
        let fresh = 1.0 - covered as f32 / 8.0;
        let opacity = lerp(0.3, 1.0, (eu - 5.0) / 4.0);
        let ns = self.rng.count(wt.skirt_blunt * 150.0 * (1.0 + lean) * fresh * fresh * later * skirt_energy(eu) * self.amount).min(1800);
        if ns == 0 { return; }
        if !self.holes.iter().any(|h| h.id == id && clock - h.t0 < 3.0) {
            self.holes.push(Hole { id, r: 0.65 * ed, t0: clock, shift: (flow.f * wt.sweep.x + flow.s * wt.sweep.y) * 0.65 * ed, site: flow.at(sp.fc, sp.sc, 0.0) });
            self.upwellings.push(Upwelling { id, d: ed, t0: clock });
        } else if near_first != Some(0) {
            if let Some(h) = first.map(|i| &mut self.holes[i]) {
                h.r = h.r.max(0.65 * ed);
                let shift = -(flow.f * low.x + flow.s * low.y) * h.r;
                if near_first.is_none_or(|near| near >= 4) && shift.length_squared() > h.shift.length_squared() { h.shift = shift; }
            }
            if let Some(u) = self.upwellings.iter_mut().find(|u| u.id == id && clock - u.t0 < 1.0 && u.d < ed) { u.d = ed; }
        }
        let haze_share = (0.25 * PI * ed / ns as f32).min(0.2);
        let frac = |x: f32| x - x.floor();
        for _ in 0..ns {
            let r = &mut self.rng;
            // A starburst: half of it in ~14 rays fixed for the entry.
            let mut th = r.unit() * TAU;
            if r.unit() < 0.5 {
                let (seed, ray) = ((eu * 977.0 + ed * 613.0).round(), (r.unit() * 14.0).floor());
                th = (ray + frac((seed * 12.9898 + ray * 78.233).sin() * 43758.55) * 0.8) * (TAU / 14.0) + r.range(-0.06, 0.06);
            }
            let mut downhill = low.x * th.cos() + low.y * th.sin();
            if downhill > 0.0 && r.unit() < 0.8 * lean * (downhill / lean).powf(0.7) { th += PI; downhill = -downhill; }
            let outward = flow.dir(th);
            let lump_seed = eu * 0.731 + ed * 1.913;
            let lump = 1.0 + 0.18 * (2.0 * th + lump_seed * 5.1).sin() + 0.14 * (3.0 * th + lump_seed * 8.7).sin() + 0.08 * (5.0 * th + lump_seed * 3.3).sin();
            let (px, py) = (sp.fc + 0.5 * sp.l * r.range(0.9, 1.05) * th.cos(), sp.sc + 0.5 * sp.b * r.range(0.9, 1.05) * th.sin());
            if cuts.iter().any(|c| c.part != sp.own && c.enter_t <= enter_t + 0.01 && c.roof.under(px, py, 0.1)) { continue; }
            let ground = flow.at(px, py, 0.0);
            let pos = ground + Vec3::Y * 0.05;
            let (uphill, down) = ((-downhill).max(0.0), downhill.max(0.0));
            let u = r.unit();
            let ang = (0.65 * slope * (1.0 - 0.55 * down) * (1.0 + 0.9 * uphill) * r.range(0.75, 1.25) + 14.0 * u * u * (0.35 + uphill)).clamp(2.0, 60.0).to_radians();
            let thick = r.unit() < 0.4;
            let v0 = vs * if thick { r.range(0.15, 0.55) } else { r.range(0.55, 1.0) } * (1.0 + 0.45 * uphill) * (1.0 - 0.7 * down)
                * (1.0 - 0.15 * (lean - downhill.abs())) * lump * (1.0 + 0.6 * outward.dot(sp.vel) / eu.max(1.0)).clamp(0.5, 1.6);
            let pv = outward * v0 * ang.cos() + Vec3::Y * v0 * ang.sin() + sp.vel * 0.5;
            let size = if thick { r.range(0.35, 0.8) } else { r.range(0.3, 0.65) } * (1.0 + 0.2 * uphill) * big;
            let life = if thick { r.range(1.0, 1.8) } else { r.range(0.6, 1.2) } * (1.0 + 0.3 * uphill);
            self.emit(Kind::Skirt, pos, pv, size, life, (SHEET_ALPHA * 2.9).min(1.0) * opacity);
            // The drops flying on ahead of its edge.
            let r = &mut self.rng;
            if r.unit() < 0.5 {
                let (dr, da, dv) = (r.unit(), ang + r.range(0.0, 0.45) * (0.4 + uphill), v0 * r.range(0.7, 1.3));
                let dpv = outward * dv * da.cos() + Vec3::Y * dv * da.sin() + sp.vel * 0.5 + r.in_sphere() * 1.5;
                let life = (2.0 * dv * da.sin() / G + 0.3).min(2.5) * r.range(0.8, 1.0);
                self.emit(Kind::Drops, pos, dpv, (0.1 + 0.5 * dr * dr * dr) * big, life, 0.85);
            }
            // The clouds of drops the sheet turns to; a flat hit's nearly all of it.
            for _ in 0..if self.rng.unit() < flat_k { 2 } else { 1 } {
                let r = &mut self.rng;
                if r.unit() >= 0.8 * (1.0 + 0.25 * uphill) { continue; }
                let ca = ang + r.range(0.0, 0.3) * (0.35 + uphill);
                let cv = v0 * r.range(0.45, 1.0) * lerp(1.0, 2.4, flat_k);
                let vel = outward * cv * ca.cos() + Vec3::Y * (cv * ca.sin() + r.range(0.0, 2.5) * (0.35 + uphill)) + sp.vel * 0.5;
                let (size, life) = (r.range(0.7, 1.9) * (1.0 + 0.9 * uphill) * big, r.range(1.3, 3.2) * lerp(0.6, 1.0, opacity));
                self.emit(Kind::Cloud, pos, vel, size, life, (SHEET_ALPHA * 1.9).min(1.0) * opacity);
            }
            let r = &mut self.rng;
            if r.unit() < 0.17 * (1.0 + flat_k) {
                let vel = outward * v0 * ang.cos() * r.range(0.25, 0.9) * lerp(1.0, 2.0, flat_k) + Vec3::Y * r.range(0.3, 2.2) * (0.4 + 2.0 * uphill);
                let (size, life) = (r.range(1.5, 3.0) * big, r.range(3.0, 6.0));
                self.emit(Kind::SplashMist, pos + Vec3::Y * 0.8, vel, size, life, SPLASH_MIST_ALPHA * lerp(0.5, 1.0, opacity));
            }
            let r = &mut self.rng;
            if r.unit() < 0.12 {
                let vel = outward * v0 * ang.cos() * r.range(0.25, 0.5) + Vec3::Y * r.range(0.2, 0.9);
                let (size, life) = (r.range(1.2, 2.2) * big, r.range(1.4, 2.4));
                self.mist(pos + Vec3::Y * 0.7, vel, size, life, ground.y);
            }
            let r = &mut self.rng;
            if r.unit() < haze_share {
                let (size, life) = (r.range(3.0, 6.0) * big, r.range(1.2, 2.2));
                self.emit(Kind::Haze, pos + outward * 0.5, pv * 0.6, size, life, HAZE_ALPHA);
            }
            // The white disc it leaves, each patch laid when the sheet gets there.
            let r = &mut self.rng;
            if r.unit() < 0.2 && self.late.len() < LATE_FOAM_MAX {
                let vh = (v0 * ang.cos()).max(1.0);
                let inner = (1.1 + 0.7 * uphill) * ed;
                let reach = lerp(inner, inner.max(((1.0 + 0.08 * vh * 1.2).ln() / 0.08).min(2.6 * ed)), r.unit().sqrt());
                let far = inverse_lerp(1.1 * ed, 2.1 * ed, reach);
                self.late.push(LateFoam {
                    at: clock + ((0.08 * reach).exp() - 1.0) / (0.08 * vh), pos: ground + outward * reach,
                    vel: outward * lerp(0.8, 0.2, inverse_lerp(0.9 * ed, 2.6 * ed, reach)) * r.range(0.8, 1.2),
                    size: r.range(2.6, 4.4) * big * lerp(0.45, 1.0, far), life: FOAM_LIFE * lerp(0.25, 1.1, r.unit().powf(0.8)),
                    alpha: (FOAM_ALPHA * r.range(0.45, 0.95) * lerp(1.0, 0.6, far)).min(1.0), aspect: r.range(1.2, 2.0),
                    angle: angle_of(outward) + r.range(-25.0, 25.0).to_radians(),
                });
            }
        }
    }

    /// A hull slamming down by its own motion: sheets off both sides and a plume driven out ahead of its contact line.
    fn hull_slam(&mut self, sp: &Splash, hull: HullSlam, flow: &Flow, cuts: &[Cut], dt: f32) {
        let u = hull.v.min(SPLASH_MAX_SPEED);
        let grow = sp.wt.grow;
        let spread = grow.x.max(0.5 * grow.y).max(u / hull.tan.max(0.2)).max(0.0);
        let vs = (2.0 * spread).clamp(u, 5.0 * u).min(40.0);
        let wetted = spread * sp.b + grow.y.max(0.0) * sp.l + 0.2 * u * sp.l;
        let strong = ((u - HULL_SLAM_SPEED) / 4.0 + 0.25).clamp(0.0, 1.0);
        let ns = self.rng.count(dt * wetted * 7.0 * strong * self.amount).min(280);
        let big = (sp.b.sqrt() * 0.5).clamp(0.8, 2.5);
        let fs = if hull.fwd != 0.0 { hull.fwd } else { 1.0 };
        let fwd = flow.f * fs;
        let contact = sp.fc + 0.5 * sp.l * fs - fs * 0.2 * sp.b;
        for _ in 0..ns {
            let r = &mut self.rng;
            let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
            let jet = r.unit() < 0.45;
            let along = if jet { 0.0 } else { r.unit() * r.unit() };
            let px = if jet { contact + fs * r.range(-0.15, 0.2) * sp.b } else { contact - fs * along * 1.2 * sp.b };
            let py = sp.sc + side * 0.5 * sp.b * if jet { r.range(0.0, 0.35) } else { r.range(0.8, 1.05) };
            if hidden(cuts, px, py, sp.own) { continue; }
            let ahead = if jet { 1.0 } else { lerp(0.4, 0.05, along) * r.range(0.6, 1.2) };
            let outward = (flow.s * side * if jet { r.range(0.0, 0.4) } else { 1.0 } + fwd * ahead).normalize_or(fwd);
            let ground = flow.at(px, py, 0.0);
            let k = r.unit();
            let v0 = if jet { vs * r.range(0.45, 1.0) } else { vs * (0.2 + 0.8 * k * k * k) * r.range(0.85, 1.1) };
            let ang = if jet { r.range(35.0, 70.0) } else { r.range(12.0, 45.0f32) }.to_radians();
            let pv = Vec3::Y * v0 * ang.cos() + outward * v0 * ang.sin() + sp.vel * 0.15 + r.in_sphere() * 0.6;
            let flight = 2.0 * pv.y.max(0.0) / G;
            let size = if jet { r.range(1.2, 2.6) } else { r.range(0.8, 1.8) } * big * (1.0 + 0.04 * v0);
            self.emit(Kind::Slam, ground + Vec3::Y * 0.05, pv, size, (flight * 0.85 + 0.4).clamp(0.8, 5.0), (SHEET_ALPHA * 1.9).min(1.0));
            let r = &mut self.rng;
            if r.unit() < 0.4 {
                let (pv, size) = (pv * r.range(0.8, 1.15), r.range(0.15, 0.35) * big);
                self.emit(Kind::Drops, ground + Vec3::Y * 0.05, pv, size, flight + 0.3, 0.85);
            }
            let r = &mut self.rng;
            if r.unit() < 0.25 && self.late.len() < LATE_FOAM_MAX {
                let vh = pv.dot(outward).max(0.5);
                let reach = ((1.0 + 0.08 * vh * flight.max(0.3) * 1.2).ln() / 0.08).min(3.0 * sp.b);
                self.late.push(LateFoam {
                    at: self.clock + flight.max(0.2) * 0.7, pos: ground + outward * reach, vel: outward * r.range(0.3, 0.9),
                    size: r.range(3.0, 5.5) * big, life: FOAM_LIFE * lerp(0.4, 1.2, r.unit()), alpha: FOAM_ALPHA * r.range(0.6, 1.0),
                    aspect: r.range(1.2, 2.2), angle: angle_of(outward) + r.range(-20.0, 20.0).to_radians(),
                });
            }
        }
        for _ in 0..self.rng.count(dt * 2.0 * sp.l * 0.12 * strong * self.amount).min(6) {
            let r = &mut self.rng;
            let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
            let outward = flow.s * side;
            let pos = flow.at(sp.fc + sp.l * (r.unit() - 0.5), sp.sc + side * 0.5 * sp.b, r.range(0.5, 3.0)) + outward * r.range(0.5, 2.0);
            let vel = Vec3::Y * vs * r.range(0.15, 0.45) + outward * vs * r.range(0.1, 0.3) + sp.vel * 0.15;
            let (size, life) = (r.range(4.0, 8.0) * big, r.range(2.0, 3.5));
            self.emit(Kind::Haze, pos, vel, size, life, HAZE_ALPHA);
        }
    }

    /// A hull rising fast out of the water: what it lifts pours off both flanks.
    fn hull_shed(&mut self, sp: &Splash, hull: HullSlam, flow: &Flow, cuts: &[Cut], dt: f32) {
        let u = hull.v.min(20.0);
        let strong = ((u - HULL_SLAM_SPEED) / 4.0 + 0.25).clamp(0.0, 1.0);
        let big = (sp.b.sqrt() * 0.5).clamp(0.8, 2.5);
        for _ in 0..self.rng.count(dt * u * sp.l * 2.2 * strong * self.amount).min(200) {
            let r = &mut self.rng;
            let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
            let (px, py) = (sp.fc + sp.l * (r.unit() - 0.5), sp.sc + side * 0.5 * sp.b * r.range(0.6, 1.0));
            if hidden(cuts, px, py, sp.own) { continue; }
            let outward = (flow.s * side + flow.f * r.range(-0.2, 0.2)).normalize_or(flow.s);
            let pos = flow.at(px, py, r.range(0.1, 0.25) * sp.b);
            let pv = Vec3::Y * u * r.range(0.45, 1.05) + outward * r.range(1.0, 4.0) + sp.vel * 0.8 + r.in_sphere() * 0.5;
            let flight = 2.0 * pv.y.max(0.0) / G + 0.3;
            let size = r.range(0.8, 1.8) * big;
            self.emit(Kind::Slam, pos, pv, size, flight.clamp(0.6, 4.0), (SHEET_ALPHA * 1.9).min(1.0));
            let r = &mut self.rng;
            if r.unit() < 0.3 {
                let (pv, size) = (pv * r.range(0.9, 1.1), r.range(0.12, 0.3) * big);
                self.emit(Kind::Drops, pos, pv, size, flight, 0.8);
            }
        }
    }

    /// Each hit's jet: the column that rises where its cavity closes, if the body has sunk deep enough by then.
    pub(super) fn impacts(&mut self, dt: f32) {
        let mut impacts = std::mem::take(&mut self.impacts);
        impacts.retain_mut(|im| {
            im.t += dt;
            if im.t > im.jet_at + 6.0 { return false; }
            let part = self.craft.get(&im.id).and_then(|c| Some((*c.part_height.get(im.part)?, *c.part_sink.get(im.part)?)));
            match part {
                Some((height, _)) if height < f32::MAX => im.travel = im.travel.max(im.alt0 - height),
                Some(_) => {}
                None => im.travel = im.travel.max(3.0 * im.d),
            }
            if im.jet.is_none() && im.t >= im.jet_at {
                let sink = part.map_or(0.0, |p| p.1) / im.u.max(0.1);
                let slow = G * im.d / (im.u * im.u);
                let strength = ((im.travel / im.d - 1.8) / 0.5).clamp(0.0, 1.0);
                let h = 0.47 * im.u * im.u / (2.0 * G) * (1.0 + 1.6 * (slow - 0.06).max(0.0)) * (1.0 + 6.0 * (sink - 0.2).max(0.0)).clamp(1.0, 1.9)
                    * (0.5 + 0.5 * strength);
                let ring = |delay, amp| Ring { site: im.site, d: im.d, u: im.u, t: 0.0, delay, dur: 2.0 * (im.d / 2.5).sqrt(), amp, band: 0.0 };
                if strength <= 0.0 || h < 0.3 {
                    if im.travel > 0.8 * im.d { self.rings.push(ring(1.0, 0.5 * ((im.travel / im.d - 0.8) / 0.6).clamp(0.0, 1.0))); }
                    return false;
                }
                let speed = (2.0 * G * h).sqrt();
                let dur = 0.8 * (im.d / 2.5).sqrt().sqrt();
                self.rings.push(ring(0.5 * dur + 1.2 * speed / G, 0.8 * strength * (h / (0.5 * im.d + 4.0)).min(1.0)));
                im.jet = Some(Jet { speed, left: dur, dur, strength });
            }
            let Some(jet) = im.jet.as_mut().filter(|jet| jet.left > 0.0) else { return true };
            jet.left -= dt;
            let done = 1.0 - (jet.left / jet.dur).clamp(0.0, 1.0);
            let (big, radius) = (big_of(im.d), 0.55 * im.d);
            for _ in 0..self.rng.count(dt * 1800.0 * im.d * jet.strength * self.amount).min(250) {
                let r = &mut self.rng;
                let (th, q) = (r.unit() * TAU, r.unit().sqrt());
                let radial = Vec3::new(th.cos(), 0.0, th.sin());
                let vz = jet.speed * (1.0 - 0.65 * q.powf(1.5)) * (1.0 - 0.5 * done) * r.range(0.85, 1.0);
                let tip = done < 0.5 && q < 0.6 && r.unit() < 0.6;
                let out = if tip { vz * r.range(0.03, 0.12) } else { vz * r.range(0.02, 0.06) + jet.speed * q * q * r.range(0.08, 0.25) };
                let (pos, pv, fall) = (im.site + radial * q * radius + Vec3::Y * 0.1, Vec3::Y * vz + radial * out, 2.0 * vz / G + 0.2);
                if !tip && r.unit() < 0.65 {
                    let (size, life) = (r.range(0.25, 0.55) * big, fall * r.range(0.85, 1.0));
                    self.emit(Kind::Sheet, pos, pv, size, life, SHEET_ALPHA * 1.4);
                } else {
                    let (size, life) = (r.range(0.1, 0.22) * big, fall * r.range(0.9, 1.05));
                    self.emit(Kind::Drops, pos, pv, size, life, 0.8);
                }
            }
            true
        });
        self.impacts = impacts;
    }

    /// The rings running out over the water: whitewater on their crests, spray off them while they break. The reference
    /// draws their ripples into the sea; here they push the shared wake simulation (`pushes`).
    pub(super) fn rings(&mut self, dt: f32) {
        let mut rings = std::mem::take(&mut self.rings);
        let mut pushed = 0;
        rings.retain_mut(|rg| {
            rg.t += dt;
            let tt = rg.t - rg.delay;
            if tt > RING_LIFE * rg.dur || rg.amp <= 0.0 { return false; }
            if tt < 0.0 { return true; }
            let t = (rg.d / G).sqrt();
            let k = 1.15 * (rg.u / 20.0).clamp(0.25, 2.0).sqrt();
            let (r0, drdt) = (rg.d * (0.5 + k * (tt / t).sqrt()), rg.d * k * 0.5 / (tt.max(0.03) * t).sqrt());
            let (fade, rfade) = ((1.0 - tt / rg.dur).max(0.0), 1.0 - tt / (RING_LIFE * rg.dur));
            let amp = 0.2 * rg.d * rg.amp * rfade * rfade * (rg.d / r0.max(rg.d)).sqrt();
            let length = 0.6 * rg.d + 0.15 * r0;
            let whitecap = ((drdt - RING_WHITECAP_SPEED) / 3.0).clamp(0.0, 1.0) * (amp * TAU / length / 0.15).clamp(0.0, 1.0) * fade;
            let big = big_of(rg.d);
            if pushed < PUSH_RINGS && fade > 0.0 && r0 < 20.0 {
                for i in 0..PUSH_RING_POINTS {
                    let dir = Vec2::from_angle(i as f32 * TAU / PUSH_RING_POINTS as f32);
                    self.pushes.push(Push { slot: PUSH_CRAFT * PUSH_PARTS + pushed * PUSH_RING_POINTS + i, at: Vec2::new(rg.site.x, rg.site.z) + dir * r0,
                        vel: dir * drdt, radius: (0.25 * length * rg.amp * fade).clamp(0.2, 1.5),
                        continuity: (rg.site.x.to_bits() ^ rg.d.to_bits()) as i32 });
                }
                pushed += 1;
            }
            if rg.band > 0.05 && fade > 0.0 {
                for _ in 0..self.rng.count(dt * TAU * r0 * 5.0 * rg.band * fade * rg.amp.min(1.0) * self.amount).min(60) {
                    let r = &mut self.rng;
                    let th = r.unit() * TAU;
                    let radial = Vec3::new(th.cos(), 0.0, th.sin());
                    let pos = rg.site + radial * (r0 + r.range(-0.3, 0.15) * rg.d);
                    let (size, life) = (r.range(1.3, 2.4) * big, r.range(1.8, 3.6));
                    let angle = angle_of(radial) + PI * 0.5 + r.range(-20.0, 20.0).to_radians();
                    if self.hole_factor(pos, 1.3, 1.9, 0.0, false, None) < 0.5 { continue; }
                    self.emit_turned(Kind::SplashFoam, pos, radial * drdt * 0.7, size, life, (FOAM_ALPHA * 1.3).min(1.0), 1.8, angle);
                }
            }
            if whitecap <= 0.01 { return true; }
            let n = self.rng.count(dt * 80.0 * TAU * r0 * rg.amp * fade * (rg.u / 10.0).clamp(0.0, 1.0) * self.amount * whitecap).min(300);
            for _ in 0..n {
                let r = &mut self.rng;
                let th = r.unit() * TAU;
                let radial = Vec3::new(th.cos(), 0.0, th.sin());
                let pos = rg.site + radial * (r0 + r.range(-0.1, 0.1) * rg.d) + Vec3::Y * 0.05;
                let vz = (2.0 * G * 0.3 * rg.d * rg.amp.min(1.3) * fade * r.range(0.15, 1.0)).sqrt();
                let pv = Vec3::Y * vz + radial * drdt * r.range(0.6, 1.0);
                let (size, foam, foam_size, foam_life) = (r.range(0.3, 0.6) * big, r.unit() < 0.25, r.range(0.5, 1.0) * big, FOAM_LIFE * r.range(0.2, 0.35));
                let clear = self.hole_factor(rg.site + radial * r0, 1.3, 2.4, 0.0, false, None);
                if clear <= 0.02 { continue; }
                self.emit(Kind::Sheet, pos, pv, size, 2.0 * vz / G + 0.15, SHEET_ALPHA * 1.3 * clear);
                if foam { self.foam(rg.site + radial * r0, radial * drdt * 0.4, foam_size, foam_life, FOAM_ALPHA * fade, 1.0, th); }
            }
            true
        });
        rings.append(&mut self.rings);
        self.rings = rings;
    }

    /// A hard hit's bubbles welling up round its body for a few seconds.
    pub(super) fn upwelling(&mut self, dt: f32) {
        let clock = self.clock;
        self.upwellings.retain(|u| clock - u.t0 <= 5.5);
        for i in 0..self.upwellings.len() {
            let Upwelling { id, d, t0 } = self.upwellings[i];
            let Some(centre) = self.craft.get(&id).map(|c| c.centre) else { continue };
            if !(0.7..=4.5).contains(&(clock - t0)) { continue; }
            let big = big_of(d);
            for _ in 0..self.rng.count(dt * 85.0 * self.amount) {
                let r = &mut self.rng;
                let th = r.unit() * TAU;
                let radial = Vec3::new(th.cos(), 0.0, th.sin());
                let reach = lerp(0.5 * d, 3.0 * d, r.unit().sqrt());
                let (vel, size, life) = (radial * r.range(0.05, 0.25), r.range(1.8, 3.2) * big, r.range(10.0, 13.0));
                let (aspect, angle) = (r.range(1.0, 1.5), r.unit() * TAU);
                self.emit_turned(Kind::Upwell, centre + radial * reach, vel, size, life, (FOAM_ALPHA * 1.2).min(1.0), aspect, angle);
            }
        }
    }

    pub(super) fn lay_late_foam(&mut self) {
        let clock = self.clock;
        let mut late = std::mem::take(&mut self.late);
        late.retain_mut(|lf| {
            if clock < lf.at { return true; }
            // Inside a clear zone it waits for the zone to close.
            if self.hole_factor(lf.pos, 1.3, 1.9, 0.35 * lf.size, true, None) < 0.98 { lf.at = clock + self.rng.range(0.1, 0.3); return true; }
            if clock - lf.at < 0.5 { self.emit_turned(Kind::SplashFoam, lf.pos, lf.vel, lf.size, lf.life, lf.alpha, lf.aspect, lf.angle); }
            false
        });
        self.late = late;
    }
}
