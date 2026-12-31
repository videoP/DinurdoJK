//! The map's tornado: jaPRO's `misc_sailing_waterspout`. A server that runs it sends one `ET_WATERSPOUT`; elsewhere
//! the client's own copy of the map's entity is shown, along its path, without wind or damage. Resolves the foot of
//! the funnel for the renderer (cg_waterspout.c, CG_WaterspoutEntity) and feeds the server's wind to prediction.
use super::App;
use crate::cgame::sound_presenter::TornadoSound;
use crate::tornado::{TornadoFrame, TornadoGround, TornadoQuality, GROUND_SIDE};
use glam::Vec3;
use jka_movement::{CollisionWorld, SailingSpawn, SailingWaterspout, TraceQuery, TraceWorld, WaterspoutSpawn, ENTITY_NONE};
use std::sync::Arc;
use std::time::Instant;

/// `formTime` of the entity: a test tornado forms in it.
const FORM_SECONDS: f64 = 8.0;
/// Milliseconds between looks at the ground: a server frame.
const PROBE_MSEC: i32 = 50;
const GROUND_TRACE_RANGE: f32 = 16_384.0;
/// Water depths between which the last verdict on land or water stands, so that no swell changes it.
const LAND_ENTER_DEPTH: f32 = 32.0;
const LAND_EXIT_DEPTH: f32 = 128.0;
const OPEN_WATER_DEPTH: f32 = 256.0;
/// `cg_sailingWaterspoutStyleBlend`: seconds from the one to the other.
const STYLE_SECONDS: f32 = 5.0;

/// Of the ground around its foot, in the funnel's own metres: between two heights, and how far up and down it follows.
const GROUND_CELL: f32 = 16.0;
const GROUND_UP: f32 = 150.0;
const GROUND_DOWN: f32 = 200.0;

#[derive(Default)]
pub(super) struct Tornado {
    map: Option<WaterspoutSpawn>,
    /// From `spawntornado`, with the time it was placed.
    test: Option<(SailingWaterspout, f64)>,
    base: Option<Base>,
    /// Without a session, the time since the map loaded.
    clock: Option<Instant>,
    /// The prediction holds a wind.
    fed: bool,
    ground: Option<Arc<TornadoGround>>,
    survey: Option<Survey>,
    frame: Option<TornadoFrame>,
}

/// What it stands on.
struct Base { probed: i32, advanced: i32, ground: f32, target: f32, ramp: f32 }

impl Tornado {
    pub(in crate::app) fn for_map(spawns: &[SailingSpawn]) -> Self {
        Self { map: jka_movement::sailing_waterspout(spawns), ..Default::default() }
    }
    pub(in crate::app) fn frame(&self) -> Option<TornadoFrame> { self.frame.clone() }
}

/// The ground being looked over, a row a frame.
struct Survey { center: [f32; 2], cell: f32, base: f32, ceiling: f32, heights: Vec<Option<f32>> }

impl Survey {
    /// Around (x, y) of the map: on a grid that stays where it is as the tornado moves on.
    fn at([x, y]: [f32; 2], base: f32, units: f32, held: Option<&TornadoGround>) -> Self {
        let cell = GROUND_CELL * units;
        // The funnel's size breathes a little with its foot.
        let cell = held.map(|held| held.cell).filter(|held| (held / cell - 1.0).abs() < 0.1).unwrap_or(cell);
        Self { center: [x, -y].map(|v| (v / cell).round() * cell), cell, base, ceiling: base + GROUND_UP * units, heights: Vec::new() }
    }

    fn rows(&mut self, world: &mut CollisionWorld, units: f32, rows: usize) {
        let middle = (GROUND_SIDE / 2) as f32;
        let mut trace = |start, end| world.trace(TraceQuery { start, mins: [0.0; 3], maxs: [0.0; 3], end, pass_entity: ENTITY_NONE, mask: 0x1 | 0x1000 });
        if self.heights.is_empty() {
            // From below the map's sky, or a roof over its head.
            let [x, y] = [self.center[0], -self.center[1]];
            let up = trace([x, y, self.base + units], [x, y, self.ceiling]);
            if up.start_solid == 0 { self.ceiling = up.end[2] - 1.0; }
        }
        for _ in 0..rows * GROUND_SIDE {
            let index = self.heights.len();
            if index == GROUND_SIDE * GROUND_SIDE { break; }
            let x = self.center[0] + ((index % GROUND_SIDE) as f32 - middle) * self.cell;
            let y = -(self.center[1] + ((index / GROUND_SIDE) as f32 - middle) * self.cell);
            let hit = trace([x, y, self.ceiling], [x, y, self.base - GROUND_DOWN * units]);
            self.heights.push((hit.start_solid == 0 && hit.fraction < 1.0).then(|| hit.end[2] - self.base));
        }
    }

    fn finish(self) -> TornadoGround {
        let middle = GROUND_SIDE / 2;
        let mut heights: Vec<f32> = self.heights.iter().map(|height| height.unwrap_or(0.0)).collect();
        let toward = |i: usize| match i.cmp(&middle) {
            std::cmp::Ordering::Less => i + 1,
            std::cmp::Ordering::Equal => i,
            std::cmp::Ordering::Greater => i - 1,
        };
        // Outside the map or inside a hill, on from what lies nearer the foot.
        for ring in 1..=middle {
            for index in 0..heights.len() {
                let (i, j) = (index % GROUND_SIDE, index / GROUND_SIDE);
                if i.abs_diff(middle).max(j.abs_diff(middle)) == ring && self.heights[index].is_none() {
                    let edge = |v: usize| if v.abs_diff(middle) == ring { toward(v) } else { v };
                    heights[index] = heights[edge(j) * GROUND_SIDE + edge(i)];
                }
            }
        }
        // Its walls and steps are not the storm's.
        let smooth = |i: usize, j: usize| {
            let mut sum = 0.0;
            for dj in 0..3 {
                for di in 0..3 {
                    let at = |v: usize, d: usize| (v + d).saturating_sub(1).min(GROUND_SIDE - 1);
                    sum += heights[at(j, dj) * GROUND_SIDE + at(i, di)] * [0.25, 0.5, 0.25][di] * [0.25, 0.5, 0.25][dj];
                }
            }
            sum
        };
        let heights = (0..heights.len()).map(|index| smooth(index % GROUND_SIDE, index / GROUND_SIDE)).collect();
        TornadoGround { center: self.center, cell: self.cell, base: self.base, heights }
    }
}

impl Tornado {
    /// Looks over the ground around its foot whenever that has moved on: at once the first time, then a row a frame.
    fn look_over(&mut self, world: Option<&mut CollisionWorld>, foot: [f32; 2], base: f32, units: f32) {
        let Some(world) = world else { return };
        let wanted = Survey::at(foot, base, units, self.ground.as_deref());
        if self.ground.as_ref().is_some_and(|held| held.center == wanted.center && held.cell == wanted.cell) {
            self.survey = None;
            return;
        }
        let near = self.ground.as_ref().is_some_and(|held| held.cell == wanted.cell
            && held.center.iter().zip(wanted.center).all(|(a, b)| (a - b).abs() < wanted.cell * 8.0));
        let mut survey = self.survey.take().filter(|survey| near && survey.cell == wanted.cell).unwrap_or(wanted);
        survey.rows(world, units, if near { 1 } else { GROUND_SIDE });
        if survey.heights.len() == GROUND_SIDE * GROUND_SIDE { self.ground = Some(Arc::new(survey.finish())); } else { self.survey = Some(survey); }
    }
}

fn ease(x: f32) -> f32 { x * x * (3.0 - 2.0 * x) }

impl Base {
    /// The ground below the height `from`, or open water's depth where there is none.
    fn probe(world: Option<&mut CollisionWorld>, at: [f32; 3], surface: f32, from: f32) -> f32 {
        let point = |z: f32| [at[0], at[1], z];
        world.map(|world| world.trace(TraceQuery { start: point(from), mins: [0.0; 3], maxs: [0.0; 3],
                end: point(surface - GROUND_TRACE_RANGE), pass_entity: ENTITY_NONE, mask: 0x1 | 0x1000 }))
            .filter(|trace| trace.start_solid == 0 && trace.fraction < 1.0)
            .map_or(surface - OPEN_WATER_DEPTH, |trace| trace.end[2])
    }

    /// CG_WaterspoutOverWater: 0 on land to 1 on water, and the height it stands at.
    fn over_water(held: &mut Option<Self>, time: i32, surface: f32, probe: impl FnOnce() -> f32) -> (f32, f32) {
        let old = held.as_ref().filter(|base| (0..PROBE_MSEC).contains(&time.wrapping_sub(base.probed)));
        if old.is_none() {
            let ground = probe();
            let depth = surface - ground;
            let verdict = if depth <= LAND_ENTER_DEPTH { Some(0.0) } else if depth >= LAND_EXIT_DEPTH { Some(1.0) } else { None };
            match held {
                Some(base) => {
                    base.probed = time;
                    base.ground = ground;
                    base.target = verdict.unwrap_or(base.target);
                }
                None => {
                    let start = verdict.unwrap_or(if depth >= 0.5 * (LAND_ENTER_DEPTH + LAND_EXIT_DEPTH) { 1.0 } else { 0.0 });
                    *held = Some(Self { probed: time, advanced: time, ground, target: start, ramp: start });
                }
            }
        }
        let base = held.as_mut().expect("probed above");
        let step = (time.wrapping_sub(base.advanced) as f32 * 0.001 / STYLE_SECONDS).max(0.0);
        base.advanced = time;
        base.ramp += (base.target - base.ramp).clamp(-step, step);
        let eased = ease(base.ramp);
        (eased, base.ground + (surface - base.ground) * eased)
    }
}

impl App {
    /// Whether to show the tornado shape controls on the Weather page.
    pub(in crate::app) fn has_tornado(&self) -> bool {
        self.tornado.map.is_some() || self.tornado.test.is_some()
            || self.game_session.as_ref().is_some_and(|session| session.client_game.waterspout(session.cgame_time).is_some())
    }

    pub(in crate::app) fn tick_tornado(&mut self) {
        let playing = !self.front_end && self.loading.is_none();
        let time = match &self.game_session {
            Some(session) => session.cgame_time,
            None => self.tornado.clock.get_or_insert_with(Instant::now).elapsed().as_millis() as i32,
        };
        let seconds = f64::from(time) * 0.001;
        let live = self.game_session.as_ref().filter(|_| playing).and_then(|session| session.client_game.waterspout(time));
        // The server moves players with this wind, whatever is shown.
        if live.is_some() || self.tornado.fed {
            jka_movement::sailing_set_waterspout(live.as_ref().map(|(spout, _)| spout));
            self.tornado.fed = live.is_some();
        }

        let shown = playing && self.video.tornado_quality != TornadoQuality::OFF;
        let test = self.tornado.test.filter(|_| shown).map(|(spout, placed)| {
            let formed = ((seconds - placed) / FORM_SECONDS).clamp(0.0, 1.0) as f32;
            (SailingWaterspout { intensity: ease(formed), ..spout }, Some(jka_movement::WATERSPOUT_NOISE.to_owned()))
        });
        let map = self.tornado.map.as_ref().filter(|_| shown).map(|map| {
            (SailingWaterspout { origin: map.origin_at(seconds), ..map.state }, Some(map.noise.clone()))
        });
        let spout = test.or(live).or(map);
        if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
            // The server's own names it only while it stands.
            sound.set_tornado(spout.as_ref().filter(|(spout, _)| spout.intensity > 0.05).and_then(|(spout, noise)| {
                let units = spout.height / crate::tornado::FILM_HEIGHT * crate::tornado::SCALE;
                Some(TornadoSound { noise: noise.clone().filter(|noise| !noise.is_empty())?, foot: spout.origin,
                    height: (crate::tornado::HEIGHT * self.video.tornado_look.height * units).max(256.0), radius: crate::tornado::FILM_WAIST * units,
                    level: spout.intensity })
            }));
        }
        let Some((spout, _)) = spout.filter(|(spout, _)| shown && spout.intensity > 0.002) else {
            self.tornado.frame = None;
            (self.tornado.ground, self.tornado.survey) = (None, None);
            return;
        };

        let [x, y, z] = spout.origin;
        // jaPRO's sea looks for ground from high above it; other water only near the entity, under the map's sky.
        let surface = jka_movement::sailing_wave_height(x, y, time).map(|surface| (surface, surface + GROUND_TRACE_RANGE))
            .or_else(|| self.still_water_at(spout.origin).map(|surface| (surface, surface.max(z) + 64.0)));
        let (over_water, base) = match surface {
            Some((surface, from)) => {
                let world = self.map_collision.as_mut();
                Base::over_water(&mut self.tornado.base, time, surface, || Base::probe(world, spout.origin, surface, from))
            }
            None => (0.0, z),
        };
        let mut frame = TornadoFrame {
            origin: Vec3::from_array(crate::scene::render_position([x, y, base])),
            height: (z + spout.height - base).max(256.0),
            core_radius: spout.core_radius,
            intensity: spout.intensity,
            direction: if spout.tangential_speed < 0.0 { -1.0 } else { 1.0 },
            seed: spout.seed,
            color: self.tornado.map.as_ref().map_or(Vec3::ONE, |map| Vec3::from_array(map.cloud_color)),
            over_water,
            time: seconds,
            ground: None,
            water: surface.map(|(surface, _)| surface),
            look: self.video.tornado_look,
            quality: self.video.tornado_quality,
        };
        self.tornado.look_over(self.map_collision.as_mut(), [x, y], base, frame.units());
        frame.ground = self.tornado.ground.clone();
        self.tornado.frame = Some(frame);
    }

    /// The height of the map's own water at a tornado's foot, at most a step away from it.
    fn still_water_at(&mut self, [x, y, z]: [f32; 3]) -> Option<f32> {
        const WATER: i32 = 0x4;
        self.authored_oceans.iter().filter(|ocean| (ocean.mins[0]..=ocean.maxs[0]).contains(&x) && (ocean.mins[1]..=ocean.maxs[1]).contains(&y))
            .map(|ocean| ocean.height).min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs()))
            .or_else(|| self.map_collision.as_mut().map(|world| world.trace(TraceQuery { start: [x, y, z + 32.0], mins: [0.0; 3],
                    maxs: [0.0; 3], end: [x, y, z - 32.0], pass_entity: ENTITY_NONE, mask: 0x1 | 0x1000 | WATER }))
                .filter(|trace| trace.start_solid == 0 && trace.fraction < 1.0 && trace.contents & WATER != 0)
                .map(|trace| trace.end[2]))
    }

    /// `spawntornado`: a client-only one in place of the map's.
    pub(in crate::app) fn place_test_tornado(&mut self, origin: [f32; 3], core_radius: f32, height: f32, direction: f32) {
        let time = self.game_session.as_ref().map_or_else(
            || self.tornado.clock.get_or_insert_with(Instant::now).elapsed().as_secs_f64(),
            |session| f64::from(session.cgame_time) * 0.001);
        self.tornado.base = None;
        (self.tornado.ground, self.tornado.survey) = (None, None);
        self.tornado.test = Some((SailingWaterspout {
            origin, core_radius, height, radius: core_radius * 4.6, tangential_speed: 1000.0 * direction,
            seed: (origin[0] as i32 as u32).wrapping_mul(73_856_093) ^ (origin[1] as i32 as u32).wrapping_mul(19_349_663),
            ..Default::default()
        }, time));
    }

    pub(in crate::app) fn clear_test_tornado(&mut self) -> bool {
        self.tornado.base = None;
        self.tornado.test.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swell_never_flips_it_between_land_and_water_and_a_shore_takes_its_time() {
        let mut base = None;
        assert_eq!(Base::over_water(&mut base, 0, 100.0, || -400.0), (1.0, 100.0));
        // In between, the last verdict stands.
        assert_eq!(Base::over_water(&mut base, 100, 100.0, || 40.0).0, 1.0);
        let (half, height) = Base::over_water(&mut base, 2600, 100.0, || 90.0);
        assert!((half - 0.5).abs() < 1e-3 && (height - 95.0).abs() < 0.1);
        assert_eq!(Base::over_water(&mut base, 9000, 100.0, || 120.0), (0.0, 120.0));
    }

    #[test]
    fn ground_that_cannot_be_seen_goes_on_from_nearer_the_foot() {
        let mut survey = Survey::at([0.0; 2], 0.0, 1.0, None);
        // Seen only at x up to the middle, where it rises with x.
        survey.heights = (0..GROUND_SIDE * GROUND_SIDE).map(|index| Some((index % GROUND_SIDE) as f32).filter(|x| *x <= 16.0)).collect();
        let ground = survey.finish();
        assert_eq!(ground.heights[16 * GROUND_SIDE + 8], 8.0);
        assert_eq!(ground.heights[16 * GROUND_SIDE + 30], 16.0);
    }
}
