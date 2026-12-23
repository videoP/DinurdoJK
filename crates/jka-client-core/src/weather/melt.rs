//! Melt mask of weather snow (`r_snowMelt`), after V0odo0's MeltTheSnow (MIT,
//! LICENSE-MeltTheSnow-MIT): there a brush adds into a render texture that is never
//! cleared, and one surface shader reads every colour, water and height curve from
//! it. Here the mask covers the whole map: hot surfaces (`field::build_heat`) are in
//! it from the start and lit saber blades add to it: ground is open water first, then its
//! middle dries to mask 1 while a band of water stays along the snow. Unlike the original,
//! whose particles go on adding for seconds, it stops as it is when the blade leaves
//! (`HEAT_SECONDS`), and what a blade melted fills in again (`REFILL_SECONDS`), from the
//! edges inwards; hot surfaces stay bare. Bolts (`melt_impacts`) leave a small wet hole at
//! once; explosions heat the ground for `BLAST_SECONDS`, from the middle outwards, and it
//! melts as under a blade.
//!
//! Two layers, R and G: the top storey of a column and those below it
//! (`CpuField::snow_levels`), so a walkway and the rock under it melt apart. They are
//! equal where there is one storey. `weather_snow_melt` (weather_cover.slang) reads the pixel's own.
use super::cpu_field::{value_noise, CpuField};
use super::field::STOREY;
use super::melt_impacts::MeltImpact;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex, PoisonError};

const TEXEL: f32 = 1.0;
const MAX_AXIS: u32 = 4096;
/// Mask at which the ground is open water.
const WATER: f32 = 0.6;
/// Seconds until the middle of a hole is open water; the ground shows after about half
/// of it. Towards the edge the snow melts slower, down to `EDGE_SPEED` of that, so a hole
/// opens from its middle.
const MELT_SECONDS: f32 = 2.0;
const EDGE_SPEED: f32 = 0.35;
/// Mask per second from open water to dry ground.
const DRY_SPEED: f32 = 0.08;
/// Small lights and blades melt snow this far to each side, touching it or not, and
/// less the higher they are: none from `SPOT_HEIGHT` up (the noise aside).
const SPOT_REACH: f32 = 20.0;
const BLADE_REACH: f32 = 12.0;
const SPOT_HEIGHT: f32 = 48.0;
/// Size of their outline and water band next to those of lava and lamps, which are
/// fitted to a hole of 48 units.
const SPOT_SCALE: f32 = SPOT_REACH / 48.0;
/// Farthest their outline can wander.
const SPOT_LIMIT: f32 = SPOT_REACH + LUMPS * SPOT_SCALE;
const BLADE_LIMIT: f32 = BLADE_REACH + LUMPS * SPOT_SCALE;
/// The deepest hole a blade leaves has filled in after this long; most are sooner.
const REFILL_SECONDS: f32 = 180.0;
/// How fast its edge closes in, in the outline's units per second.
const REFILL_SPEED: f32 = (BLADE_REACH / SPOT_SCALE + LUMPS) / REFILL_SECONDS;
/// Squares that only fill in are redrawn this often, and at most so many per tick on
/// average: with more of them, each waits longer.
const REFILL_PERIOD: f32 = 1.0;
const REFILLS_PER_TICK: f32 = 4.0;
/// Seconds between redraws of melting squares.
const MELT_PERIOD: f32 = 0.05;
/// Seconds between jobs while ground only fills in.
const REFILL_TICK: f32 = 0.1;
/// Ground goes on melting this long after a blade was last painted there: just over
/// `STILL_SECONDS`, or it would stop and start under a resting blade.
const HEAT_SECONDS: f32 = 0.3;
/// Ground goes on melting this long after an explosion.
const BLAST_SECONDS: f32 = 6.0;
/// The heated ground grows from this share of its radius to all of it, in so many seconds.
const BLAST_START: f32 = 0.2;
const BLAST_GROWTH: f32 = 4.0;
/// Seconds between two steps of that, and explosions that grow at a time.
const BLAST_STEP: f32 = 0.2;
const MAX_BLASTS: usize = 16;
/// Heat that would move the melt line by less than this, in the outline's units, waits:
/// ground under a blade is then renewed every few seconds, not every tick.
const REHEAT: f32 = 1.0;
/// A blade whose ends are both this close to where one was painted within the last
/// `STILL_SECONDS` is left out.
const STILL_DISTANCE: f32 = 3.0;
const STILL_SECONDS: f32 = 0.2;
/// Moving blades painted per tick; more take turns.
const BLADES_PER_TICK: usize = 6;
/// The melt line of a hole from this radius up wanders as far as that of lava; smaller
/// ones have a smaller pattern, so that none closes over its middle.
const FULL_HOLE: f32 = BLADE_REACH / SPOT_SCALE;
/// Small impacts melt the ground this far below them, explosions as far as sideways.
const IMPACT_HEIGHT: f32 = 24.0;
/// Blades, and impacts, that wait at most while the background lane is busy.
const MAX_QUEUED: usize = 128;
const TICK: f32 = 1.0 / 60.0;
/// Edge of the squares that blades have melted, in texels.
const TILE: usize = 64;

/// The melt line wanders at most this far either way.
const LUMPS: f32 = 18.0;
/// Narrowest and widest rise of the mask from 0 to 1.
const RISE: [f32; 2] = [3.0, 11.0];

/// Where the melt line runs at a point: its offset, and the rise of the mask there.
/// Bays, points and nicks, bent by a warp so that they do not follow the noise's
/// grid (user's choice over the original's plainer outline).
fn outline(x: f32, z: f32) -> [f32; 2] {
    let noise = |x: f32, z: f32, size: f32, shift: [f32; 2]| value_noise(x / size + shift[0], z / size + shift[1]) - 0.5;
    let wx = x + 18.0 * noise(x, z, 21.0, [3.0, 9.0]);
    let wz = z + 18.0 * noise(x, z, 21.0, [31.0, 13.0]);
    let line = 18.0 * noise(wx, wz, 34.0, [0.0, 0.0])
        + 13.0 * noise(wx, wz, 13.0, [7.0, 2.0])
        + 5.0 * noise(wx, wz, 5.5, [4.0, 11.0]);
    [line, RISE[0] + (RISE[1] - RISE[0]) * (noise(x, z, 40.0, [17.0, 5.0]) + 0.5)]
}

/// Mask at a point `inset` units inside the undisturbed melt line. The band of water
/// along the snow is this rise. Its width is fitted to a replay of the original brush
/// (particles added into an 8-bit target at 60 fps) and its video, at 38 units to its
/// metre. The fine fuzz on the line is the shader's.
fn melted(inset: f32, outline: impl FnOnce() -> [f32; 2]) -> f32 {
    if inset >= RISE[1] + LUMPS { return 1.0; }
    if inset <= -LUMPS { return 0.0; }
    let [line, rise] = outline();
    ((inset + line) / rise).clamp(0.0, 1.0)
}

/// Mask at `distance` (heights squashed, see `squash`) from a small light.
fn spot_mask(distance: f32, outline: impl FnOnce() -> [f32; 2]) -> f32 {
    melted((SPOT_REACH - distance) / SPOT_SCALE, outline)
}

fn spot_outline(x: f32, z: f32) -> [f32; 2] {
    outline(x / SPOT_SCALE, z / SPOT_SCALE)
}

/// Space in which a spot's reach is a ball.
fn squash(p: Vec3, reach: f32) -> Vec3 {
    Vec3::new(p.x, p.y * (reach / SPOT_HEIGHT), p.z)
}

/// Mask of a hot surface from its heat (1 at the surface, 0 at `reach`).
pub(super) fn source_mask(heat: f32, reach: f32, x: f32, z: f32) -> f32 {
    if heat <= 0.0 { 0.0 } else { melted((heat - 0.25) * reach, || outline(x, z)) }
}

/// `weather_snow_melt` x: how much of the snow is gone.
pub(super) fn bare(mask: f32) -> f32 {
    let ramp = |low: f32, high: f32| ((mask - low) / (high - low)).clamp(0.0, 1.0);
    0.009 * ramp(0.005, 0.079) + 0.925 * ramp(0.079, 0.298) + 0.017 * ramp(0.298, 0.48) + 0.049 * ramp(0.48, 1.0)
}

#[derive(Clone, Copy)]
struct Grid {
    min: Vec2,
    step: Vec2,
    width: usize,
    height: usize,
}

impl Grid {
    fn new(field: &CpuField) -> Self {
        let info = field.info();
        let extent = Vec2::new(1.0 / info.inv_extent_xz[0], 1.0 / info.inv_extent_xz[1]);
        let axis = |length: f32| ((length / TEXEL).ceil() as u32).clamp(64, MAX_AXIS);
        let (width, height) = (axis(extent.x), axis(extent.y));
        Self {
            min: Vec2::from(info.min_xz),
            step: extent / Vec2::new(width as f32, height as f32),
            width: width as usize,
            height: height as usize,
        }
    }

    fn centre(&self, x: usize, z: usize) -> Vec2 {
        self.min + (Vec2::new(x as f32, z as f32) + 0.5) * self.step
    }

    fn tiles_per_row(&self) -> usize {
        self.width.div_ceil(TILE)
    }

    /// Texels of a tile, as half-open ranges.
    fn tile_area(&self, index: usize) -> [std::ops::Range<usize>; 2] {
        let (x, z) = (index % self.tiles_per_row() * TILE, index / self.tiles_per_row() * TILE);
        [x..(x + TILE).min(self.width), z..(z + TILE).min(self.height)]
    }

    /// Texels whose centres can lie in `lo..hi`, as half-open ranges.
    fn texels(&self, lo: Vec2, hi: Vec2) -> [std::ops::Range<usize>; 2] {
        let (lo, hi) = ((lo - self.min) / self.step, (hi - self.min) / self.step);
        let range = |lo: f32, hi: f32, count: usize| {
            let end = (hi.ceil().max(0.0) as usize).min(count);
            (lo.floor().max(0.0) as usize).min(end)..end
        };
        [range(lo.x, hi.x, self.width), range(lo.y, hi.y, self.height)]
    }
}

/// `CpuField::snow_levels` at a texel, and whether the top storey ends there. Filtering
/// reaches one texel across the line where the ground beside a walkway or crate passes
/// from one layer to the other, so the texels along it hold that ground in both: inside,
/// `ends` adds it to the top layer; outside, it joins what lies below in the lower one
/// (the ground under a roof beside a taller one).
/// The line goes by cover, drawn or not, as in the shader.
fn texel_levels(field: &CpuField, grid: Grid, p: Vec2) -> Option<([f32; 3], bool)> {
    let mut levels = field.snow_levels(p.x, p.y)?;
    let mut ends = false;
    if levels[1] != levels[0] {
        let top = levels[0];
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let q = p + grid.step * Vec2::new(x, z);
            let Some(near) = field.cover_around(q.x, q.y) else { continue };
            if near > top + STOREY { levels = [top, top, levels[2]]; }
            ends |= near < top - STOREY;
        }
        // Not on the ledge itself: its rim is its own.
        ends = ends && field.exposure_at([p.x, levels[1], p.y]) > 0.5;
    }
    Some((levels, ends))
}

/// Per layer of the mask, from a value per storey. The lower storeys share one, and
/// where the top one `ends`, its layer has theirs too.
fn layers<T: Copy>((levels, ends): ([f32; 3], bool), mut value: impl FnMut(f32) -> T, pick: impl Fn(T, T) -> T) -> [T; 2] {
    let top = value(levels[0]);
    let next = if levels[1] == levels[0] { top } else { value(levels[1]) };
    let below = if levels[2] == levels[1] { next } else { pick(next, value(levels[2])) };
    [if ends { pick(top, below) } else { top }, below]
}

fn build_sources(field: &CpuField, grid: Grid) -> Vec<[u8; 2]> {
    let mut data = vec![[0u8; 2]; grid.width * grid.height];
    for (lo, hi) in field.warm_blocks() {
        let [xs, zs] = grid.texels(lo, hi);
        for z in zs {
            for x in xs.clone() {
                let p = grid.centre(x, z);
                let Some(levels) = texel_levels(field, grid, p) else { continue };
                data[z * grid.width + x] = layers(levels, |y| (field.source_melt([p.x, y, p.y]) * 255.0).round() as u8, u8::max);
            }
        }
    }
    melt_lights(&mut data, field, grid);
    data
}

/// Small lights set into a surface: the landing pad's marks. Distances first, so that
/// the outline is worked out once per texel however many points a light has.
fn melt_lights(data: &mut [[u8; 2]], field: &CpuField, grid: Grid) {
    let row = grid.tiles_per_row();
    let mut near: HashMap<usize, Box<[[f32; 2]]>> = HashMap::new();
    for &light in field.glow() {
        let Some(levels) = field.snow_levels(light.x, light.z) else { continue };
        if levels.iter().all(|y| (y - light.y).abs() >= SPOT_HEIGHT) { continue; }
        let centre = Vec2::new(light.x, light.z);
        let [xs, zs] = grid.texels(centre - SPOT_LIMIT, centre + SPOT_LIMIT);
        for z in zs {
            for x in xs.clone() {
                let p = grid.centre(x, z);
                if p.distance_squared(centre) >= SPOT_LIMIT * SPOT_LIMIT { continue; }
                let Some(levels) = texel_levels(field, grid, p) else { continue };
                let tile = near.entry(z / TILE * row + x / TILE).or_insert_with(|| vec![[f32::INFINITY; 2]; TILE * TILE].into());
                let cell = &mut tile[z % TILE * TILE + x % TILE];
                let distances = layers(levels, |y| squash(Vec3::new(p.x, y, p.y) - light, SPOT_REACH).length(), f32::min);
                for (least, distance) in cell.iter_mut().zip(distances) { *least = least.min(distance); }
            }
        }
    }
    for (index, tile) in near {
        for (cell, distances) in tile.iter().enumerate() {
            if distances[0].min(distances[1]) >= SPOT_LIMIT { continue; }
            let (x, z) = (index % row * TILE + cell % TILE, index / row * TILE + cell / TILE);
            let p = grid.centre(x, z);
            let outline = spot_outline(p.x, p.y);
            for (mask, &distance) in data[z * grid.width + x].iter_mut().zip(distances) {
                *mask = (*mask).max((spot_mask(distance, || outline) * 255.0).round() as u8);
            }
        }
    }
}

/// One square of the mask that blades have melted and that has not filled in yet.
struct Tile {
    /// The mask of the hot surfaces alone.
    base: Box<[[u8; 2]]>,
    /// How far inside the melt line a texel lies, in the outline's units, counted from a
    /// level that rises by `REFILL_SPEED` (`filled`): above it is melted. A
    /// later pass of a blade thus outlasts an earlier one, and holes close from the edge.
    inside: Box<[[f32; 2]]>,
    /// Clock when a blade last heated it, or until when an explosion does.
    heated: Box<[[f32; 2]]>,
    /// Rise of the mask there, from `outline`.
    rise: Box<[f32]>,
    /// Some of it is under a blade and has not melted as far as it will.
    melting: bool,
    /// An impact changed the mask since the last redraw.
    struck: bool,
    /// Clock at its last redraw.
    drawn: f32,
}

impl Tile {
    fn new(data: &[[u8; 2]], grid: Grid, [xs, zs]: &[std::ops::Range<usize>; 2]) -> Self {
        let mut base = vec![[0; 2]; TILE * TILE];
        for z in zs.clone() {
            let row = z % TILE * TILE;
            base[row..row + xs.len()].copy_from_slice(&data[z * grid.width + xs.start..z * grid.width + xs.end]);
        }
        Self { base: base.into(), inside: vec![[f32::NEG_INFINITY; 2]; TILE * TILE].into(),
            heated: vec![[f32::NEG_INFINITY; 2]; TILE * TILE].into(), rise: vec![RISE[1]; TILE * TILE].into(),
            melting: false, struck: false, drawn: 0.0 }
    }

    /// Mask that heat at a texel leads to.
    fn goal(&self, at: usize, layer: usize, filled: f32) -> u8 {
        let goal = (((self.inside[at][layer] - filled) / self.rise[at]).clamp(0.0, 1.0) * 255.0).round() as u8;
        goal.max(self.base[at][layer])
    }

    /// Moves what a blade heats towards its goal by `dt` seconds, and all of the square back
    /// as it fills in. `dither` (0..1, another each time) carries the fractions of a step. Returns whether it changed and whether
    /// any of it is still melted.
    fn step(&mut self, data: &mut [[u8; 2]], grid: Grid, [xs, zs]: &[std::ops::Range<usize>; 2], dt: f32, dither: f32, clock: f32) -> (bool, bool) {
        let filled = clock * REFILL_SPEED;
        let water = (WATER * 255.0) as u8;
        let melt = WATER / MELT_SECONDS * 255.0 * dt;
        let dry = (DRY_SPEED * 255.0 * dt + dither) as u8;
        let (mut changed, mut open) = (std::mem::take(&mut self.struck), false);
        self.melting = false;
        for z in zs.clone() {
            for x in xs.clone() {
                let at = z % TILE * TILE + x % TILE;
                for (layer, cell) in data[z * grid.width + x].iter_mut().enumerate() {
                    let inside = self.inside[at][layer] - filled;
                    open |= inside > 0.0;
                    let goal = self.goal(at, layer, filled);
                    let heated = clock - self.heated[at][layer] <= HEAT_SECONDS;
                    let next = if goal <= *cell {
                        goal
                    } else if !heated {
                        *cell
                    } else if *cell < water {
                        let depth = (inside * (SPOT_SCALE / BLADE_REACH)).clamp(EDGE_SPEED, 1.0);
                        let step = (melt * depth + dither) as u8;
                        cell.saturating_add(step).min(water.min(goal))
                    } else {
                        cell.saturating_add(dry).min(goal)
                    };
                    changed |= next != *cell;
                    self.melting |= heated && next < goal;
                    *cell = next;
                }
            }
        }
        (changed, open)
    }
}

/// By tile index. About 80 KB each, dropped once filled in, so only ground that blades
/// passed within `REFILL_SECONDS` counts.
type Tiles = HashMap<usize, Tile>;

/// `spot_outline` and `texel_levels` of a texel near blades.
#[derive(Clone, Copy)]
struct Ground {
    outline: [f32; 2],
    levels: Option<([f32; 3], bool)>,
}

/// Filled as needed, by tile index; about 130 KB each.
type Grounds = HashMap<usize, Box<[Option<Ground>]>>;
const MAX_GROUNDS: usize = 128;

/// Heats the ground around one blade.
fn paint_blade(data: &[[u8; 2]], tiles: &mut Tiles, grounds: &mut Grounds, grid: Grid, field: &CpuField, a: Vec3, b: Vec3, clock: f32) {
    let filled = clock * REFILL_SPEED;
    let [xs, zs] = grid.texels(
        Vec2::new(a.x.min(b.x), a.z.min(b.z)) - BLADE_LIMIT,
        Vec2::new(a.x.max(b.x), a.z.max(b.z)) + BLADE_LIMIT,
    );
    if xs.is_empty() || zs.is_empty() { return; }
    let (a, b) = (squash(a, BLADE_REACH), squash(b, BLADE_REACH));
    let along = b - a;
    let scale = along.length_squared().max(1.0e-4).recip();
    let (flat_a, flat) = (Vec2::new(a.x, a.z), Vec2::new(along.x, along.z));
    let flat_scale = flat.length_squared().max(1.0e-4).recip();
    for tile_z in zs.start / TILE..zs.end.div_ceil(TILE) {
        for tile_x in xs.start / TILE..xs.end.div_ceil(TILE) {
            let index = tile_z * grid.tiles_per_row() + tile_x;
            let area = grid.tile_area(index);
            let mut tile = tiles.remove(&index);
            let grounds = grounds.entry(index).or_insert_with(|| vec![None; TILE * TILE].into());
            for z in zs.start.max(area[1].start)..zs.end.min(area[1].end) {
                for x in xs.start.max(area[0].start)..xs.end.min(area[0].end) {
                    let p = grid.centre(x, z);
                    let t = ((p - flat_a).dot(flat) * flat_scale).clamp(0.0, 1.0);
                    if p.distance_squared(flat_a + flat * t) >= BLADE_LIMIT * BLADE_LIMIT { continue; }
                    let at = z % TILE * TILE + x % TILE;
                    let ground = *grounds[at]
                        .get_or_insert_with(|| Ground { outline: spot_outline(p.x, p.y), levels: texel_levels(field, grid, p) });
                    let Some(levels) = ground.levels else { continue };
                    let [line, rise] = ground.outline;
                    let inside = layers(levels, |y| {
                        let point = squash(Vec3::new(p.x, y, p.y), BLADE_REACH);
                        let t = ((point - a).dot(along) * scale).clamp(0.0, 1.0);
                        (BLADE_REACH - point.distance(a + along * t)) / SPOT_SCALE + line
                    }, f32::max);
                    if inside[0].max(inside[1]) <= 0.0 { continue; }
                    let tile = tile.get_or_insert_with(|| Tile::new(data, grid, &area));
                    tile.rise[at] = rise;
                    for (layer, new) in inside.into_iter().enumerate() {
                        if new <= 0.0 { continue; }
                        tile.heated[at][layer] = tile.heated[at][layer].max(clock);
                        let old = &mut tile.inside[at][layer];
                        if new + filled > *old + REHEAT { *old = new + filled; }
                        if !tile.melting && data[z * grid.width + x][layer] < tile.goal(at, layer, filled) {
                            (tile.melting, tile.drawn) = (true, clock);
                        }
                    }
                }
            }
            if let Some(tile) = tile { tiles.insert(index, tile); }
        }
    }
}

/// An explosion whose heat is still spreading.
struct Blast {
    impact: MeltImpact,
    start: f32,
    painted: f32,
}

/// Opens the hole of a bolt, or heats the ground around an explosion. `share` of the
/// radius is reached, and explosions heat it until the clock is `until`. All sizes fill in within `REFILL_SECONDS`.
fn paint_impact(data: &mut [[u8; 2]], tiles: &mut Tiles, grounds: &mut Grounds, grid: Grid, field: &CpuField, impact: &MeltImpact,
    share: f32, clock: f32, until: f32) {
    let filled = clock * REFILL_SPEED;
    let reach = impact.reach;
    let scale = (reach / FULL_HOLE).min(1.0);
    // World units per unit of `Tile::inside`.
    let unit = (reach / FULL_HOLE).max(SPOT_SCALE);
    let limit = reach + LUMPS * scale;
    let height = reach.max(IMPACT_HEIGHT) / reach;
    let centre = Vec2::new(impact.position.x, impact.position.z);
    let [xs, zs] = grid.texels(centre - limit, centre + limit);
    if xs.is_empty() || zs.is_empty() { return; }
    for tile_z in zs.start / TILE..zs.end.div_ceil(TILE) {
        for tile_x in xs.start / TILE..xs.end.div_ceil(TILE) {
            let index = tile_z * grid.tiles_per_row() + tile_x;
            let area = grid.tile_area(index);
            let mut tile = tiles.remove(&index);
            let grounds = grounds.entry(index).or_insert_with(|| vec![None; TILE * TILE].into());
            for z in zs.start.max(area[1].start)..zs.end.min(area[1].end) {
                for x in xs.start.max(area[0].start)..xs.end.min(area[0].end) {
                    let p = grid.centre(x, z);
                    if p.distance_squared(centre) >= limit * limit { continue; }
                    let at = z % TILE * TILE + x % TILE;
                    let ground = *grounds[at]
                        .get_or_insert_with(|| Ground { outline: spot_outline(p.x, p.y), levels: texel_levels(field, grid, p) });
                    let Some(levels) = ground.levels else { continue };
                    let line = outline(p.x / scale, p.y / scale)[0] * scale;
                    let inside = layers(levels, |y| {
                        let mut away = Vec3::new(p.x, y, p.y) - impact.position;
                        away.y /= height;
                        (reach * share - away.length() + line) / unit
                    }, f32::max);
                    if inside[0].max(inside[1]) <= 0.0 { continue; }
                    let tile = tile.get_or_insert_with(|| Tile { drawn: clock, ..Tile::new(data, grid, &area) });
                    // The blades' own, or one passing over the hole would shift its edge.
                    tile.rise[at] = ground.outline[1];
                    for (layer, new) in inside.into_iter().enumerate() {
                        if new <= 0.0 { continue; }
                        let old = &mut tile.inside[at][layer];
                        *old = old.max(new + filled);
                        let goal = tile.goal(at, layer, filled);
                        let cell = &mut data[z * grid.width + x][layer];
                        if impact.explosion {
                            let heated = &mut tile.heated[at][layer];
                            *heated = heated.max(until - HEAT_SECONDS);
                            if !tile.melting && *cell < goal { (tile.melting, tile.drawn) = (true, clock); }
                        } else {
                            let goal = goal.min((WATER * 255.0) as u8);
                            if goal > *cell { (*cell, tile.struck) = (goal, true); }
                        }
                    }
                }
            }
            if let Some(tile) = tile { tiles.insert(index, tile); }
        }
    }
}

/// The mask and what blades and impacts did to it. Belongs to the jobs on the background CPU lane.
struct Melter {
    field: Arc<CpuField>,
    grid: Grid,
    data: Vec<[u8; 2]>,
    tiles: Tiles,
    grounds: Grounds,
    blasts: Vec<Blast>,
    /// Seconds of snow since the mask was made.
    clock: f32,
    jobs: u32,
}

/// A changed square of the mask.
struct Patch {
    area: [std::ops::Range<usize>; 2],
    data: Vec<[u8; 2]>,
}

/// What a job sends back.
struct Melted {
    patches: Vec<Patch>,
    /// Some ground has not filled in yet, and some of it is still melting.
    open: bool,
    melting: bool,
}

impl Melter {
    fn run(&mut self, blades: &[(Vec3, Vec3)], impacts: &[MeltImpact], dt: f32) -> Melted {
        self.clock += dt;
        if self.grounds.len() > MAX_GROUNDS { self.grounds.clear(); }
        for &(a, b) in blades {
            paint_blade(&self.data, &mut self.tiles, &mut self.grounds, self.grid, &self.field, a, b, self.clock);
        }
        for impact in impacts {
            if impact.explosion {
                if self.blasts.len() >= MAX_BLASTS { self.blasts.remove(0); }
                self.blasts.push(Blast { impact: *impact, start: self.clock, painted: f32::NEG_INFINITY });
            } else {
                paint_impact(&mut self.data, &mut self.tiles, &mut self.grounds, self.grid, &self.field, impact, 1.0, self.clock, self.clock);
            }
        }
        let mut blasts = std::mem::take(&mut self.blasts);
        blasts.retain_mut(|blast| {
            if self.clock - blast.painted < BLAST_STEP { return true; }
            blast.painted = self.clock;
            let grown = ((self.clock - blast.start) / BLAST_GROWTH).min(1.0);
            let share = BLAST_START + (1.0 - BLAST_START) * grown;
            paint_impact(&mut self.data, &mut self.tiles, &mut self.grounds, self.grid, &self.field, &blast.impact, share, self.clock,
                blast.start + BLAST_SECONDS);
            grown < 1.0
        });
        self.blasts = blasts;
        self.jobs = self.jobs.wrapping_add(1) % 4096;
        let dither = (self.jobs as f32 * 0.618_034).fract();
        let spreading = !self.blasts.is_empty();
        let Self { grid, data, tiles, clock, .. } = self;
        let (grid, clock) = (*grid, *clock);
        let period = REFILL_PERIOD.max(tiles.len() as f32 * TICK / REFILLS_PER_TICK);
        let (mut patches, mut melting) = (Vec::new(), spreading);
        tiles.retain(|&index, tile| {
            let dt = clock - tile.drawn;
            if !tile.struck && dt < if tile.melting { MELT_PERIOD } else { period } {
                melting |= tile.melting;
                return true;
            }
            tile.drawn = clock;
            let area = grid.tile_area(index);
            let (changed, open) = tile.step(data, grid, &area, dt, dither, clock);
            melting |= tile.melting;
            if changed {
                let mut square = Vec::with_capacity(area[0].len() * area[1].len());
                for z in area[1].clone() {
                    square.extend_from_slice(&data[z * grid.width + area[0].start..z * grid.width + area[0].end]);
                }
                patches.push(Patch { area, data: square });
            }
            open
        });
        Melted { patches, open: spreading || !tiles.is_empty(), melting }
    }
}

pub struct MeltMask {
    field: Arc<CpuField>,
    grid: Grid,
    /// Works out the hot surfaces, once per map.
    build: Option<mpsc::Receiver<Vec<[u8; 2]>>>,
    melter: Option<Arc<Mutex<Melter>>>,
    /// The job on its way; one at a time.
    job: Option<mpsc::Receiver<Melted>>,
    texture: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Blades for the next job, and the seconds it covers.
    blades: Vec<(Vec3, Vec3)>,
    impacts: Vec<MeltImpact>,
    /// The newest impact taken.
    last_impact: u64,
    owed: f32,
    next_blade: usize,
    /// Blades queued within `STILL_SECONDS`, with the clock then.
    recent: Vec<(Vec3, Vec3, f32)>,
    clock: f32,
    last_tick: f32,
    last_seconds: Option<f32>,
    open: bool,
    melting: bool,
}

impl MeltMask {
    pub fn new(field: Arc<CpuField>) -> Self {
        let grid = Grid::new(&field);
        let (sender, build) = mpsc::channel();
        let source = field.clone();
        std::thread::spawn(move || { let _ = sender.send(build_sources(&source, grid)); });
        Self { field, grid, build: Some(build), melter: None, job: None, texture: None, blades: Vec::new(), impacts: Vec::new(), last_impact: 0, owed: 0.0, next_blade: 0,
            recent: Vec::new(), clock: 0.0, last_tick: 0.0, last_seconds: None, open: false, melting: false }
    }

    pub fn is_for(&self, field: &Arc<CpuField>) -> bool {
        Arc::ptr_eq(&self.field, field)
    }

    /// None until the hot surfaces are in.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.texture.as_ref().map(|(_, view)| view)
    }

    /// Queues the blades and new impacts and uploads what the last job changed. The melting itself runs
    /// on the background CPU lane; while that is busy, they wait for the next job.
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, blades: &[(Vec3, Vec3)], impacts: &[MeltImpact], seconds: f32) {
        if let Some(build) = &self.build {
            match build.try_recv() {
                Ok(data) => {
                    self.create_texture(device, queue, &data);
                    self.melter = Some(Arc::new(Mutex::new(Melter { field: self.field.clone(), grid: self.grid, data, tiles: Tiles::new(),
                        grounds: Grounds::new(), blasts: Vec::new(), clock: 0.0, jobs: 0 })));
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => log::warn!("[SNOW] melt mask worker failed; snow will not melt"),
            }
            self.build = None;
        }
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(melted) => {
                    for patch in &melted.patches { self.upload(queue, &patch.area, &patch.data); }
                    (self.open, self.melting) = (melted.open, melted.melting);
                    self.job = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    log::warn!("[SNOW] melt job failed; sabers will not melt snow until the mask is rebuilt");
                    self.job = None;
                    self.melter = None;
                }
            }
        }
        let Some(melter) = &self.melter else { return };
        let elapsed = (seconds - self.last_seconds.replace(seconds).unwrap_or(seconds)).clamp(0.0, 0.1);
        self.clock += elapsed;
        self.owed += elapsed;
        if self.clock - self.last_tick < TICK { return; }
        self.last_tick = self.clock;
        let clock = self.clock;
        self.recent.retain(|&(_, _, at)| clock - at < STILL_SECONDS);
        let (first, mut left) = (self.next_blade, BLADES_PER_TICK.min(MAX_QUEUED.saturating_sub(self.blades.len())));
        for i in 0..blades.len() {
            if left == 0 { break; }
            self.next_blade = (first + i + 1) % blades.len();
            let (a, b) = blades[(first + i) % blades.len()];
            let near = |p: Vec3, q: Vec3| p.distance_squared(q) < STILL_DISTANCE * STILL_DISTANCE;
            if self.recent.iter().any(|&(c, d, _)| near(a, c) && near(b, d)) { continue; }
            self.recent.push((a, b, clock));
            self.blades.push((a, b));
            left -= 1;
        }
        for impact in impacts.iter().filter(|impact| impact.id > self.last_impact) {
            if self.impacts.len() < MAX_QUEUED { self.impacts.push(*impact); }
        }
        self.last_impact = impacts.iter().map(|impact| impact.id).fold(self.last_impact, u64::max);
        if self.job.is_some() { return; }
        if self.blades.is_empty() && self.impacts.is_empty() {
            if !self.open { self.owed = 0.0; }
            if self.owed < if self.melting { MELT_PERIOD } else { REFILL_TICK } { return; }
        }
        let (sender, job) = mpsc::channel();
        let (melter, blades, impacts, dt) = (melter.clone(), self.blades.clone(), self.impacts.clone(), self.owed);
        let work = move || {
            let melted = melter.lock().unwrap_or_else(PoisonError::into_inner).run(&blades, &impacts, dt);
            let _ = sender.send(melted);
        };
        let queued = match crate::cpu_job_handle::shared() {
            Some(lane) => lane.submit(work).is_ok(),
            None => { work(); true }
        };
        // A full lane: the same ones go with the next try.
        if queued {
            self.job = Some(job);
            self.blades.clear();
            self.impacts.clear();
            self.owed = 0.0;
        }
    }

    fn create_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[[u8; 2]]) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("JKA weather snow melt mask"),
            size: wgpu::Extent3d { width: self.grid.width as u32, height: self.grid.height as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.texture = Some((texture, view));
        self.upload(queue, &[0..self.grid.width, 0..self.grid.height], data);
    }

    fn upload(&self, queue: &wgpu::Queue, [xs, zs]: &[std::ops::Range<usize>; 2], data: &[[u8; 2]]) {
        let Some((texture, _)) = &self.texture else { return };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: xs.start as u32, y: zs.start as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(data),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2 * xs.len() as u32), rows_per_image: None },
            wgpu::Extent3d { width: xs.len() as u32, height: zs.len() as u32, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::rain::WeatherOcclusionInfo;

    #[test]
    fn a_blade_melts_snow_without_touching_it_and_it_fills_in_again() {
        let info = WeatherOcclusionInfo { min_xz: [0.0; 2], inv_extent_xz: [1.0 / 512.0; 2], width: 64, height: 64 };
        let field = CpuField::new(info, vec![[0.0, 0.0, 1.0, 0.0]; 64 * 64]);
        let grid = Grid::new(&field);
        let mut data = build_sources(&field, grid);
        assert!(data.iter().all(|m| *m == [0; 2]));
        let at = |data: &[[u8; 2]], x: f32, z: f32| f32::from(data[(z / grid.step.y) as usize * grid.width + (x / grid.step.x) as usize][0]) / 255.0;
        // Just above the ground.
        let (a, b) = (Vec3::new(240.0, 2.0, 256.0), Vec3::new(280.0, 2.0, 256.0));
        let (mut tiles, mut grounds) = (Tiles::new(), Grounds::new());
        // Out of reach.
        paint_blade(&data, &mut tiles, &mut grounds, grid, &field, a + Vec3::Y * 100.0, b + Vec3::Y * 100.0, 0.0);
        assert!(tiles.is_empty());
        let run = |data: &mut [[u8; 2]], tiles: &mut Tiles, ticks: std::ops::Range<usize>| for tick in ticks {
            let clock = tick as f32 * TICK;
            tiles.retain(|&i, tile| tile.step(data, grid, &grid.tile_area(i), TICK, (tick as f32 * 0.618_034).fract(), clock).1);
        };
        // A short pass leaves it half melted, and it stays so without the blade.
        paint_blade(&data, &mut tiles, &mut grounds, grid, &field, a, b, 0.0);
        run(&mut data, &mut tiles, 0..30);
        let early = at(&data, 260.0, 256.0);
        assert!(early > 0.0 && bare(early) < 0.5, "{early}");
        run(&mut data, &mut tiles, 30..300);
        assert_eq!(at(&data, 260.0, 256.0), early);
        assert!(tiles.values().all(|tile| !tile.melting));
        // Bare ground once it has been there for long enough.
        for tick in 300..1200 {
            if tick % 12 == 0 { paint_blade(&data, &mut tiles, &mut grounds, grid, &field, a, b, tick as f32 * TICK); }
            run(&mut data, &mut tiles, tick..tick + 1);
        }
        assert!(at(&data, 260.0, 256.0) > 0.9);
        assert_eq!(at(&data, 260.0, 256.0 + 32.0), 0.0);
        // The hole gets smaller, then it is gone.
        let hole = |data: &[[u8; 2]]| data.iter().filter(|m| m[0] > 0).count();
        let full = hole(&data);
        let later = |seconds: f32| { let tick = 1200 + (seconds / TICK) as usize; tick..tick + 1 };
        run(&mut data, &mut tiles, later(REFILL_SECONDS * 0.3));
        assert!(hole(&data) > 0 && hole(&data) < full);
        run(&mut data, &mut tiles, later(REFILL_SECONDS));
        assert_eq!(hole(&data), 0);
        assert!(tiles.is_empty());
    }
}
