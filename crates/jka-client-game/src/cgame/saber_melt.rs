//! Enhanced saber-mark melt: a presentation-only simulation of a blade burning
//! into a wall, after the blast-door scene of Episode I.
//!
//! Each struck plane carries a sparse, chunked field anchored to it:
//!
//! * `heat` - white at the blade; cools fast while white and slowly once amber.
//! * `cut`  - the thin slot the blade leaves. Saturates at 1.
//! * `foam` - how far the metal around the slot has boiled up. Its dose grows
//!   with dwell time, so the foam band widens while the blade is held.
//! * `warm` - glow inside the foam. It fills the whole band and outlives the
//!   heat of the slot, so the foam stays lit from within while the slot reddens.
//!
//! On walls, `Drip`s run out of the lower edge of hot foam and freeze as lobes
//! and hanging drops. When a chunk is created its square is projected onto the
//! drawn world triangles, exactly as the stock marks are, so the melt lies on
//! curved patches and trims and stops at a door edge.
//! After a while cold every chunk eases back to the original wall.
//!
//! The field is coarse on purpose. `renderer::saber_melt` draws the bubbles,
//! the ragged slot and the spatter per pixel from it. Nothing here touches
//! gameplay or prediction.

use crate::fx::system::{FxDraw, FxLight, FxLightKind};
use crate::saber_melt::{
    MeltContact, MeltPoint, MeltScene, MeltSurface, MeltTexels, MeltTile, CELL_UNITS, MAX_TILES, TILE_BORDER, TILE_CELLS, TILE_NODES,
    TILE_VERTICES,
};
use jka_assets::bsp::{MarkBuffer, MarkSurfaces};
use std::{collections::HashMap, sync::Arc};

type Vec3 = [f32; 3];

// ---- Field layout -----------------------------------------------------------
const CELL: f32 = CELL_UNITS;
/// Nodes per chunk edge.
const CH: usize = TILE_CELLS;
const CH_I: i32 = CH as i32;
const N: usize = CH * CH;
/// Nodes per mesh cell: the spacing of the foam's relief.
const MESH_STRIDE: usize = 2;

const F_HEAT: usize = 0;
const F_CUT: usize = 1;
const F_FOAM: usize = 2;
const F_WARM: usize = 3;
const FIELDS: usize = 4;

// ---- Simulation tuning ------------------------------------------------------
const STEP_MS: i32 = 20;
/// Nodes across the widest foam profile, with room to spare.
const AXIS: usize = 2 * (3.0 * FOAM_SIGMA_FULL / CELL) as usize + 3;
const STEP_S: f32 = STEP_MS as f32 * 0.001;
const MAX_STEPS_PER_UPDATE: i32 = 8;
const HEAT_MAX: f32 = 1.6;
/// Slot profile (world units) and its dose: per second held, per unit travelled.
/// The travel dose keeps fast swipes cutting a line.
const CUT_SIGMA: f32 = 0.60;
const CUT_RATE: f32 = 9.0;
const CUT_TRAVEL: f32 = 0.85;
/// Foam profile; it widens with dwell.
const FOAM_SIGMA_START: f32 = 1.45;
const FOAM_SIGMA_FULL: f32 = 2.35;
const FOAM_WIDEN_MS: f32 = 1500.0;
const FOAM_RATE: f32 = 7.0;
const FOAM_TRAVEL: f32 = 0.15;
/// Heat at the slot and, as a share of it, in the foam around it.
const HEAT_RATE: f32 = 5.0;
const HEAT_TRAVEL: f32 = 0.55;
const HEAT_FOAM_SHARE: f32 = 0.60;
/// Cooling per second: linear loss plus a radiative term in heat squared.
const COOL_LINEAR: f32 = 0.12;
const COOL_RADIATIVE: f32 = 0.34;
const HEAT_DIFFUSE: f32 = 0.05;
/// Foam warmth: dose relative to the foam dose, loss per second, and its share
/// in the peak that keeps a chunk simulated.
const WARM_GAIN: f32 = 2.2;
const WARM_COOL: f32 = 0.13;
const WARM_COOL_LINEAR: f32 = 0.018;
const WARM_PEAK_SHARE: f32 = 0.5;
/// Hot foam keeps creeping outward after the blade has moved on.
const FOAM_CREEP: f32 = 0.030;
const COLD_PEAK: f32 = 0.05;
const ACTIVE_PEAK: f32 = 0.03;
const COLD_HOLD_MS: f32 = 14_000.0;
const REVERT_MS: f32 = 12_000.0;
/// The slow fade moves on every so many steps: each move uploads the tile.
const REVERT_STEPS: i32 = 5;
const EVICT_REVERT_MS: f32 = 2_500.0;
const STROKE_BREAK_MS: i32 = 140;
/// A stroke counts as touching (sparks, contact light) for this long.
const CONTACT_LIVE_MS: i32 = 60;
const SURFACE_PLANE_TOLERANCE: f32 = 0.9;
const SURFACE_NORMAL_DOT: f32 = 0.985;
/// A curved wall stays on one plane until it has turned or receded this far.
const CURVE_NORMAL_DOT: f32 = 0.80;
const CURVE_HEIGHT: f32 = 24.0;
/// Largest gap between a contact and the drawn surface it belongs to.
const LAYER_TOLERANCE: f32 = 3.5;
/// Nodes the projected square reaches past its chunk on every side.
const PROJECT_MARGIN: f32 = 2.0;

const MAX_DRIPS: usize = 28;
const DRIP_CHANCE_PER_STEP: f32 = 0.12;

const MAX_SURFACES: usize = 12;
const MAX_CHUNKS: usize = 140;
const HARD_MAX_CHUNKS: usize = MAX_TILES;

const EMIT_RANGE: f32 = 6000.0;

#[inline]
fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
fn madd(a: Vec3, d: Vec3, s: f32) -> Vec3 {
    [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]
}
fn normalize(a: Vec3) -> Vec3 {
    let l = dot(a, a).sqrt();
    if l > 1.0e-6 { scale(a, 1.0 / l) } else { [0.0, 0.0, 1.0] }
}
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Adds a dose to a field that saturates at 1.
fn saturate_dose(value: f32, dose: f32) -> f32 {
    1.0 - (1.0 - value) * (-dose).exp()
}
fn node_index(gi: i32, gj: i32) -> usize {
    gj.rem_euclid(CH_I) as usize * CH + gi.rem_euclid(CH_I) as usize
}
fn chunk_key(gi: i32, gj: i32) -> (i32, i32) {
    (gi.div_euclid(CH_I), gj.div_euclid(CH_I))
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

// ---- Data -------------------------------------------------------------------

struct Chunk {
    id: u64,
    f: [[f32; N]; FIELDS],
    mesh: Arc<Vec<MeltPoint>>,
    bounds: [f32; 4],
    /// Peak heat (or scaled foam warmth) after the last step.
    peak: f32,
    cold_ms: f32,
    /// 0 = fully present, 1 = fully reverted.
    revert: f32,
    touched_ms: i32,
    /// Over the chunk budget: skip the cold hold and revert quickly, then drop.
    evicting: bool,
    /// Bumped when this chunk or a neighbour in its border changed.
    revision: u64,
    texels: Option<(u64, Arc<MeltTexels>)>,
    /// Emission centre of a revision: strength and place, if it is hot enough.
    hot: Option<(u64, Option<(f32, Vec3)>)>,
}

impl Chunk {
    fn new(id: u64, now: i32, mesh: Vec<MeltPoint>) -> Self {
        Self {
            id,
            f: [[0.0; N]; FIELDS],
            bounds: bounds_of(&mesh),
            mesh: Arc::new(mesh),
            peak: 0.0,
            cold_ms: 0.0,
            revert: 0.0,
            touched_ms: now,
            evicting: false,
            revision: 1,
            texels: None,
            hot: None,
        }
    }

    fn presence(&self) -> f32 {
        1.0 - smoothstep(0.0, 1.0, self.revert)
    }
}

/// Sphere around a tile's mesh, with room for the raised foam.
fn bounds_of(mesh: &[MeltPoint]) -> [f32; 4] {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in mesh {
        for i in 0..3 {
            lo[i] = lo[i].min(p.position[i]);
            hi[i] = hi[i].max(p.position[i]);
        }
    }
    let half = scale(sub(hi, lo), 0.5);
    let centre = add(lo, half);
    [centre[0], centre[1], centre[2], dot(half, half).sqrt() + 3.0]
}

/// Bit `(dy + 1) * 3 + dx + 1` for each chunk whose tile, border included,
/// shows a node of this chunk. Bit 4 is the chunk itself.
const SEEN_BY: [u16; N] = {
    let mut seen = [0_u16; N];
    let mut i = 0;
    while i < N {
        let (x, y) = (i % CH, i / CH);
        let columns = 0b010 | (x <= TILE_BORDER) as u16 | ((x >= CH - TILE_BORDER) as u16) << 2;
        let mut mask = columns << 3;
        if y <= TILE_BORDER { mask |= columns; }
        if y >= CH - TILE_BORDER { mask |= columns << 6; }
        seen[i] = mask;
        i += 1;
    }
    seen
};

struct Surface {
    origin: Vec3,
    n: Vec3,
    u: Vec3,
    v: Vec3,
    /// Tangent-plane gravity in (u, v); zero on floors/ceilings.
    grav: [f32; 2],
    chunks: HashMap<(i32, i32), Chunk>,
    touched_ms: i32,
    wall_color: Option<Vec3>,
    seed: f32,
}

impl Surface {
    fn new(origin: Vec3, n: Vec3, now: i32, seed: f32) -> Self {
        let up = [0.0, 0.0, 1.0];
        let mut u = cross(up, n);
        if dot(u, u) < 0.04 {
            u = [1.0, 0.0, 0.0];
            u = normalize(sub(u, scale(n, dot(u, n))));
        } else {
            u = normalize(u);
        }
        let mut v = cross(n, u);
        if dot(v, up) < 0.0 && dot(n, up).abs() < 0.7 {
            u = scale(u, -1.0);
            v = cross(n, u);
        }
        let g = sub([0.0, 0.0, -1.0], scale(n, dot([0.0, 0.0, -1.0], n)));
        let mag = dot(g, g).sqrt();
        let grav = if mag > 0.25 { [dot(g, u), dot(g, v)] } else { [0.0, 0.0] };
        Self { origin, n, u, v, grav, chunks: HashMap::new(), touched_ms: now, wall_color: None, seed }
    }

    fn node_pos(&self, gx: f32, gy: f32, h: f32) -> Vec3 {
        add(add(self.origin, scale(self.u, gx * CELL)), add(scale(self.v, gy * CELL), scale(self.n, h)))
    }

    fn to_node(&self, p: Vec3) -> (f32, f32) {
        let d = sub(p, self.origin);
        (dot(d, self.u) / CELL, dot(d, self.v) / CELL)
    }

    fn spot(&self, p: Vec3) -> Spot {
        let (x, y) = self.to_node(p);
        Spot { x, y, h: dot(sub(p, self.origin), self.n) }
    }

    fn matches(&self, p: Vec3, n: Vec3) -> bool {
        dot(self.n, n) >= SURFACE_NORMAL_DOT && dot(sub(p, self.origin), self.n).abs() <= SURFACE_PLANE_TOLERANCE
    }

    /// The contact lies on the curved continuation of this surface.
    fn continues(&self, p: Vec3, n: Vec3) -> bool {
        let h = dot(sub(p, self.origin), self.n);
        if dot(self.n, n) < CURVE_NORMAL_DOT || h.abs() > CURVE_HEIGHT {
            return false;
        }
        let (x, y) = self.to_node(p);
        // One node holds one layer: a second wall behind it needs its own surface.
        !self.chunks.contains_key(&chunk_key(x.floor() as i32, y.floor() as i32))
            || self.height_at(x, y, h).is_some_and(|drawn| (drawn - h).abs() <= LAYER_TOLERANCE)
    }

    /// Height of the drawn surface over the plane near a node position; of
    /// several layers the one closest to `h`.
    fn height_at(&self, x: f32, y: f32, h: f32) -> Option<f32> {
        let key = chunk_key(x.floor() as i32, y.floor() as i32);
        let local = [x - (key.0 * CH_I) as f32, y - (key.1 * CH_I) as f32];
        self.chunks.get(&key)?.mesh.iter()
            .map(|p| ((p.local[0] - local[0]).hypot(p.local[1] - local[1]), dot(sub(p.position, self.origin), self.n)))
            .filter(|(d, _)| *d <= 4.0)
            .min_by(|a, b| (a.0 * CELL + (a.1 - h).abs()).total_cmp(&(b.0 * CELL + (b.1 - h).abs())))
            .map(|(_, height)| height)
    }

    fn value(&self, field: usize, gi: i32, gj: i32) -> f32 {
        self.chunks.get(&chunk_key(gi, gj)).map_or(0.0, |c| c.f[field][node_index(gi, gj)])
    }

    /// Marks a chunk and everything whose border shows it for upload.
    fn dirty(&mut self, key: (i32, i32)) {
        self.touch(key, 0x1ff);
    }

    /// Marks the chunks around `key` that a `SEEN_BY` mask names.
    fn touch(&mut self, key: (i32, i32), mask: u16) {
        for bit in (0..9).filter(|bit| mask >> bit & 1 != 0) {
            if let Some(c) = self.chunks.get_mut(&(key.0 + bit % 3 - 1, key.1 + bit / 3 - 1)) {
                c.revision += 1;
            }
        }
    }
}

/// A place on a surface: node coordinates and height over the plane.
#[derive(Clone, Copy, Debug)]
struct Spot {
    x: f32,
    y: f32,
    h: f32,
}

impl Spot {
    fn lerp(self, to: Self, t: f32) -> Self {
        Self { x: lerp(self.x, to.x, t), y: lerp(self.y, to.y, t), h: lerp(self.h, to.h, t) }
    }
}

#[derive(Clone, Copy)]
struct StrokeState {
    surface: usize,
    spot: Spot,
    position: Vec3,
    last_ms: i32,
    born_ms: i32,
}

/// Molten metal running down a wall: it draws a thin trail and ends in a drop.
#[derive(Clone, Copy, Debug)]
struct Drip {
    surface: usize,
    spot: Spot,
    /// Radius of the final drop, world units.
    radius: f32,
    /// World units per second.
    speed: f32,
    travelled: f32,
    length: f32,
    wander: f32,
}

pub struct SaberMelt {
    surfaces: Vec<Surface>,
    strokes: HashMap<u32, StrokeState>,
    drips: Vec<Drip>,
    marks: MarkBuffer,
    halo: Arc<str>,
    rng: Rng,
    next_id: u64,
    sim_ms: i32,
    started: bool,
}

impl Default for SaberMelt {
    fn default() -> Self {
        Self::new()
    }
}

impl SaberMelt {
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            strokes: HashMap::new(),
            drips: Vec::new(),
            marks: MarkBuffer::default(),
            halo: "gfx/effects/whiteGlow".into(),
            rng: Rng(0x2F6E_2B1D),
            next_id: 1,
            sim_ms: 0,
            started: false,
        }
    }

    pub fn clear(&mut self) {
        self.surfaces.clear();
        self.strokes.clear();
        self.drips.clear();
        self.started = false;
    }

    pub fn chunk_count(&self) -> usize {
        self.surfaces.iter().map(|s| s.chunks.len()).sum()
    }

    /// The blade stopped touching a wall (or left the world).
    pub fn end_stroke(&mut self, stroke: u32) {
        self.strokes.remove(&stroke);
    }

    // ---- Contact ------------------------------------------------------------

    /// Feed one blade/world contact. `wall_color` is the linear albedo of the
    /// struck material when known. Returns the heat now at the contact node.
    pub fn contact(
        &mut self,
        stroke: u32,
        position: Vec3,
        normal: Vec3,
        now: i32,
        drawn: Option<&MarkSurfaces>,
        wall_color: Option<Vec3>,
    ) -> f32 {
        let normal = normalize(normal);
        let previous = self.strokes.get(&stroke).copied()
            .filter(|s| now.saturating_sub(s.last_ms) <= STROKE_BREAK_MS);
        let si = match previous {
            Some(state) if self.surfaces.get(state.surface)
                .is_some_and(|s| s.matches(position, normal) || s.continues(position, normal)) => state.surface,
            _ => self.surface_for(position, normal, now),
        };
        // Read again: making room for a surface renumbers the others.
        let previous = previous.and_then(|_| self.strokes.get(&stroke).copied());
        let surface = &self.surfaces[si];
        let spot = surface.spot(position);
        // Where the blade was, on this surface. Around a curve the line goes on
        // across the hand-over; past a corner it starts afresh.
        let from = previous.and_then(|s| {
            if s.surface == si { return Some(s.spot); }
            let turned = self.surfaces.get(s.surface).is_none_or(|old| dot(old.n, surface.n) < 0.5);
            let spot = surface.spot(s.position);
            (!turned && spot.h.abs() <= CURVE_HEIGHT).then_some(spot)
        });
        let previous = previous.filter(|_| from.is_some());
        if let Some(color) = wall_color {
            let surface = &mut self.surfaces[si];
            surface.wall_color = Some(surface.wall_color.map_or(color, |old| {
                std::array::from_fn(|i| lerp(old[i], color[i], 0.02))
            }));
        }
        let seconds = previous.map_or(16, |s| now.saturating_sub(s.last_ms).clamp(4, 50)) as f32 * 0.001;
        let born_ms = previous.map_or(now, |s| s.born_ms);
        let widen = smoothstep(0.0, FOAM_WIDEN_MS, now.saturating_sub(born_ms) as f32);
        let foam_sigma = lerp(FOAM_SIGMA_START, FOAM_SIGMA_FULL, widen);

        let from = from.unwrap_or(spot);
        let length = (spot.x - from.x).hypot(spot.y - from.y) * CELL;
        let substeps = ((length / (CUT_SIGMA * 0.7)).ceil() as usize).clamp(1, 160);
        let share = seconds / substeps as f32;
        let travel = length / substeps as f32;
        let dose = Dose {
            heat: (HEAT_RATE * share).max(HEAT_TRAVEL * travel),
            cut: (CUT_RATE * share).max(CUT_TRAVEL * travel),
            foam: (FOAM_RATE * share).max(FOAM_TRAVEL * travel),
            foam_sigma,
        };
        self.deposit(si, from, spot, substeps, &dose, now, drawn);
        self.strokes.insert(stroke, StrokeState { surface: si, spot, position, last_ms: now, born_ms });
        self.surfaces[si].touched_ms = now;
        self.surfaces[si].value(F_HEAT, spot.x.round() as i32, spot.y.round() as i32)
    }

    fn surface_for(&mut self, position: Vec3, normal: Vec3, now: i32) -> usize {
        if let Some(i) = self.surfaces.iter().position(|s| s.matches(position, normal)) {
            return i;
        }
        let curved = (0..self.surfaces.len()).filter(|&i| self.surfaces[i].continues(position, normal))
            .max_by(|&a, &b| dot(self.surfaces[a].n, normal).total_cmp(&dot(self.surfaces[b].n, normal)));
        if let Some(i) = curved {
            return i;
        }
        if self.surfaces.len() >= MAX_SURFACES {
            // Drop the least recently touched surface.
            let victim = (0..self.surfaces.len())
                .min_by_key(|&i| self.surfaces[i].touched_ms)
                .unwrap_or(0);
            self.remove_surface(victim);
        }
        let seed = self.rng.range(0.0, 512.0).floor();
        self.surfaces.push(Surface::new(position, normal, now, seed));
        self.surfaces.len() - 1
    }

    /// Strokes and drips refer to surfaces by index; keep them consistent.
    fn remove_surface(&mut self, victim: usize) {
        self.surfaces.swap_remove(victim);
        let moved = self.surfaces.len();
        self.strokes.retain(|_, s| s.surface != victim);
        self.drips.retain(|d| d.surface != victim);
        for s in self.strokes.values_mut().filter(|s| s.surface == moved) {
            s.surface = victim;
        }
        for d in self.drips.iter_mut().filter(|d| d.surface == moved) {
            d.surface = victim;
        }
    }

    /// Burns the line `from..to` in `substeps` stamps. The profiles are
    /// Gaussians, so each stamp needs them per row and column only, and the
    /// saturating fields can take the sum of all doses at the end.
    #[allow(clippy::too_many_arguments)]
    fn deposit(&mut self, si: usize, from: Spot, to: Spot, substeps: usize, dose: &Dose, now: i32, drawn: Option<&MarkSurfaces>) {
        let reach_units = 3.0 * dose.foam_sigma;
        let reach = (reach_units / CELL).ceil() as i32;
        // Cut and foam dose per node of every chunk touched.
        let mut doses: Vec<((i32, i32), Box<[[f32; N]; 2]>)> = Vec::new();
        for k in 1..=substeps {
            let spot = from.lerp(to, k as f32 / substeps as f32);
            let (cx, cy) = (spot.x, spot.y);
            let (ci, cj) = (cx.round() as i32, cy.round() as i32);
            // Per offset from the centre node: squared distance, slot, foam.
            let axis = |centre: i32, at: f32| -> [[f32; 3]; AXIS] {
                std::array::from_fn(|i| {
                    let d2 = ((centre - reach + i as i32) as f32 - at).powi(2) * CELL * CELL;
                    [d2, (-d2 / (2.0 * CUT_SIGMA * CUT_SIGMA)).exp(), (-d2 / (2.0 * dose.foam_sigma * dose.foam_sigma)).exp()]
                })
            };
            let (columns, rows) = (axis(ci, cx), axis(cj, cy));
            let (lo, hi) = (chunk_key(ci - reach, cj - reach), chunk_key(ci + reach, cj + reach));
            for ky in lo.1..=hi.1 {
                for kx in lo.0..=hi.0 {
                    self.ensure_chunk(si, (kx, ky), spot, now, drawn);
                }
            }
            let surface = &mut self.surfaces[si];
            for ky in lo.1..=hi.1 {
                for kx in lo.0..=hi.0 {
                    let Some(chunk) = surface.chunks.get_mut(&(kx, ky)) else { continue };
                    chunk.cold_ms = 0.0;
                    chunk.evicting = false;
                    chunk.touched_ms = now;
                    let entry = doses.iter().position(|(key, _)| *key == (kx, ky)).unwrap_or_else(|| {
                        doses.push(((kx, ky), Box::new([[0.0; N]; 2])));
                        doses.len() - 1
                    });
                    let [cut_dose, foam_dose] = &mut *doses[entry].1;
                    for gj in (cj - reach).max(ky * CH_I)..=(cj + reach).min(ky * CH_I + CH_I - 1) {
                        let row = rows[(gj - cj + reach) as usize];
                        for gi in (ci - reach).max(kx * CH_I)..=(ci + reach).min(kx * CH_I + CH_I - 1) {
                            let column = columns[(gi - ci + reach) as usize];
                            if row[0] + column[0] > reach_units * reach_units {
                                continue;
                            }
                            let idx = node_index(gi, gj);
                            let (slot, foam) = (row[1] * column[1], row[2] * column[2]);
                            let heat = &mut chunk.f[F_HEAT][idx];
                            // The foam only glows amber; the slot goes on to white.
                            let foam_limit = lerp(0.62, 1.0, foam * foam) * HEAT_MAX * foam;
                            let warmed = *heat + dose.heat * HEAT_FOAM_SHARE * foam;
                            *heat = (heat.max(warmed.min(foam_limit)) + dose.heat * slot).min(HEAT_MAX);
                            chunk.peak = chunk.peak.max(*heat);
                            cut_dose[idx] += dose.cut * slot;
                            foam_dose[idx] += dose.foam * foam;
                        }
                    }
                }
            }
        }
        let surface = &mut self.surfaces[si];
        for (key, dose) in doses {
            let Some(chunk) = surface.chunks.get_mut(&key) else { continue };
            let mut mask = 0;
            for i in (0..N).filter(|&i| dose[1][i] > 0.0) {
                chunk.f[F_CUT][i] = saturate_dose(chunk.f[F_CUT][i], dose[0][i]);
                chunk.f[F_FOAM][i] = saturate_dose(chunk.f[F_FOAM][i], dose[1][i]);
                chunk.f[F_WARM][i] = saturate_dose(chunk.f[F_WARM][i], dose[1][i] * WARM_GAIN);
                mask |= SEEN_BY[i];
            }
            surface.touch(key, mask);
        }
    }

    /// `spot`: the place on this surface that asks for the chunk.
    fn ensure_chunk(&mut self, si: usize, key: (i32, i32), spot: Spot, now: i32, drawn: Option<&MarkSurfaces>) {
        if self.surfaces[si].chunks.contains_key(&key) {
            return;
        }
        if self.chunk_count() >= MAX_CHUNKS {
            self.evict_chunk();
        }
        // Fading chunks still count; never let a runaway stroke grow unbounded.
        while self.chunk_count() >= HARD_MAX_CHUNKS {
            self.drop_oldest_now();
        }
        let mesh = drawn.map(|drawn| conform(&self.surfaces[si], key, spot, drawn, &mut self.marks)).unwrap_or_default();
        let chunk = Chunk::new(self.next_id, now, mesh);
        self.next_id += 1;
        self.surfaces[si].chunks.insert(key, chunk);
        self.surfaces[si].dirty(key);
    }

    fn drop_oldest_now(&mut self) {
        let victim = self.surfaces.iter().enumerate()
            .flat_map(|(si, s)| s.chunks.iter().map(move |(key, c)| (c.touched_ms, si, *key)))
            .min();
        if let Some((_, si, key)) = victim {
            self.surfaces[si].chunks.remove(&key);
            self.surfaces[si].dirty(key);
        }
    }

    /// Ask the coldest, oldest chunk to fade out quickly (no popping).
    fn evict_chunk(&mut self) {
        let victim = self.surfaces.iter().enumerate()
            .flat_map(|(si, s)| s.chunks.iter().filter(|(_, c)| !c.evicting)
                .map(move |(key, c)| ((c.peak * 1000.0) as i32, c.touched_ms, si, *key)))
            .min();
        if let Some((_, _, si, key)) = victim {
            if let Some(c) = self.surfaces[si].chunks.get_mut(&key) {
                c.evicting = true;
            }
        }
    }

    // ---- Simulation ---------------------------------------------------------

    /// Advance the fixed-step simulation to `now`.
    pub fn update(&mut self, now: i32, drawn: Option<&MarkSurfaces>) {
        if self.started && now < self.sim_ms - 100 {
            self.clear();
        }
        if !self.started {
            self.started = true;
            self.sim_ms = now;
        }
        if now - self.sim_ms > STEP_MS * MAX_STEPS_PER_UPDATE {
            self.sim_ms = now - STEP_MS * MAX_STEPS_PER_UPDATE;
        }
        while self.sim_ms + STEP_MS <= now {
            self.sim_ms += STEP_MS;
            for si in 0..self.surfaces.len() {
                self.step_surface(si);
            }
            self.step_drips(self.sim_ms, drawn);
        }
        self.strokes.retain(|_, s| now.saturating_sub(s.last_ms) <= 400);
        for i in (0..self.surfaces.len()).rev() {
            if self.surfaces[i].chunks.is_empty() && !self.strokes.values().any(|s| s.surface == i) {
                self.remove_surface(i);
            }
        }
    }

    fn step_surface(&mut self, si: usize) {
        let surface = &mut self.surfaces[si];
        let active: Vec<(i32, i32)> = surface.chunks.iter()
            .filter(|(_, c)| c.peak >= ACTIVE_PEAK).map(|(key, _)| *key).collect();
        let results: Vec<_> = active.iter().map(|&key| (key, step_chunk(surface, key))).collect();
        for (key, [heat, foam]) in results {
            let chunk = surface.chunks.get_mut(&key).expect("active chunk exists");
            let (mut warmest, mut hottest, mut mask) = (0.0_f32, 0.0_f32, 0);
            for i in 0..N {
                let warm = (chunk.f[F_WARM][i] * (1.0 - WARM_COOL * STEP_S) - WARM_COOL_LINEAR * STEP_S).max(0.0);
                if heat[i] != chunk.f[F_HEAT][i] || foam[i] != chunk.f[F_FOAM][i] || warm != chunk.f[F_WARM][i] {
                    mask |= SEEN_BY[i];
                }
                chunk.f[F_WARM][i] = warm;
                warmest = warmest.max(warm);
                hottest = hottest.max(heat[i]);
            }
            chunk.f[F_HEAT] = heat;
            chunk.f[F_FOAM] = foam;
            chunk.peak = hottest.max(warmest * WARM_PEAK_SHARE);
            surface.touch(key, mask);
        }
        for &key in &active {
            self.maybe_drip(si, key);
        }

        let fades = self.sim_ms / STEP_MS % REVERT_STEPS == 0;
        let surface = &mut self.surfaces[si];
        let mut changed = Vec::new();
        for (&key, chunk) in &mut surface.chunks {
            let before = chunk.revert;
            if chunk.peak >= COLD_PEAK {
                chunk.cold_ms = 0.0;
                chunk.revert = (chunk.revert - STEP_S * 1.5).max(0.0);
            } else {
                chunk.cold_ms += STEP_MS as f32;
                if chunk.evicting {
                    chunk.revert += STEP_MS as f32 / EVICT_REVERT_MS;
                } else if fades && chunk.cold_ms > COLD_HOLD_MS {
                    chunk.revert += (STEP_MS * REVERT_STEPS) as f32 / REVERT_MS;
                }
            }
            if chunk.revert != before {
                changed.push(key);
            }
        }
        for key in changed {
            surface.dirty(key);
        }
        surface.chunks.retain(|_, c| c.revert < 1.0);
    }

    /// Hot foam lets go of a drip somewhere along its lower edge.
    fn maybe_drip(&mut self, si: usize, key: (i32, i32)) {
        let surface = &self.surfaces[si];
        let mag = surface.grav[0].hypot(surface.grav[1]);
        if mag < 0.4 || self.drips.len() >= MAX_DRIPS || surface.chunks[&key].peak < 0.45
            || self.rng.next() > DRIP_CHANCE_PER_STEP
        {
            return;
        }
        let gi = key.0 * CH_I + (self.rng.next() * CH as f32) as i32;
        let gj = key.1 * CH_I + (self.rng.next() * CH as f32) as i32;
        let foam = surface.value(F_FOAM, gi, gj);
        let below = surface.value(F_FOAM, gi + (surface.grav[0] / mag * 3.0).round() as i32,
            gj + (surface.grav[1] / mag * 3.0).round() as i32);
        if foam < 0.45 || below > foam * 0.55 || surface.value(F_HEAT, gi, gj) < 0.16 {
            return;
        }
        let Some(h) = surface.height_at(gi as f32, gj as f32, 0.0) else { return };
        let spot = Spot { x: gi as f32, y: gj as f32, h };
        self.drips.push(Drip {
            surface: si,
            spot,
            radius: self.rng.range(0.95, 1.7),
            speed: self.rng.range(3.0, 8.0),
            travelled: 0.0,
            length: self.rng.range(1.5, 7.5),
            wander: self.rng.range(-0.18, 0.18),
        });
    }

    fn step_drips(&mut self, now: i32, drawn: Option<&MarkSurfaces>) {
        for index in (0..self.drips.len()).rev() {
            let mut drip = self.drips[index];
            let grav = self.surfaces[drip.surface].grav;
            let mag = grav[0].hypot(grav[1]).max(1.0e-3);
            let t = (drip.travelled / drip.length).min(1.0);
            // Slows as it freezes.
            let step = drip.speed * lerp(1.0, 0.25, t) * STEP_S;
            let (dx, dy) = (grav[0] / mag, grav[1] / mag);
            drip.spot.x += (dx - dy * drip.wander) * step / CELL;
            drip.spot.y += (dy + dx * drip.wander) * step / CELL;
            let Spot { x, y, h } = drip.spot;
            drip.spot.h = self.surfaces[drip.surface].height_at(x, y, h).unwrap_or(h);
            drip.travelled += step;
            // A thin neck that swells into the drop at the end.
            let radius = drip.radius * lerp(0.62, 1.0, smoothstep(0.55, 1.0, t));
            self.stamp_drip(&drip, radius, now, drawn);
            if drip.travelled >= drip.length {
                self.drips.swap_remove(index);
            } else {
                self.drips[index] = drip;
            }
        }
    }

    fn stamp_drip(&mut self, drip: &Drip, radius: f32, now: i32, drawn: Option<&MarkSurfaces>) {
        let reach = (radius * 2.0 / CELL).ceil() as i32;
        let (ci, cj) = (drip.spot.x.round() as i32, drip.spot.y.round() as i32);
        let (lo, hi) = (chunk_key(ci - reach, cj - reach), chunk_key(ci + reach, cj + reach));
        for ky in lo.1..=hi.1 {
            for kx in lo.0..=hi.0 {
                self.ensure_chunk(drip.surface, (kx, ky), drip.spot, now, drawn);
            }
        }
        let surface = &mut self.surfaces[drip.surface];
        for gj in cj - reach..=cj + reach {
            for gi in ci - reach..=ci + reach {
                let d2 = ((gi as f32 - drip.spot.x).powi(2) + (gj as f32 - drip.spot.y).powi(2)) * CELL * CELL;
                // 0.5 (the shader's foam contour) falls near `radius`.
                let profile = (-0.75 * d2 / (radius * radius)).exp();
                let Some(chunk) = surface.chunks.get_mut(&chunk_key(gi, gj)) else { continue };
                let idx = node_index(gi, gj);
                let foam = &mut chunk.f[F_FOAM][idx];
                *foam = foam.max(profile * 0.95);
                let heat = &mut chunk.f[F_HEAT][idx];
                *heat = heat.max(profile * 0.42);
                let heat = *heat;
                let warm = &mut chunk.f[F_WARM][idx];
                *warm = warm.max((profile * 1.4).min(0.9));
                chunk.peak = chunk.peak.max(heat);
                chunk.cold_ms = 0.0;
            }
        }
        for ky in lo.1..=hi.1 {
            for kx in lo.0..=hi.0 {
                surface.dirty((kx, ky));
            }
        }
    }

    // ---- Presentation -------------------------------------------------------

    /// The fields for the renderer. Unchanged tiles are shared, not rebuilt.
    pub fn scene(&mut self, now: i32, view: Vec3) -> MeltScene {
        let mut scene = MeltScene { time_ms: now, ..MeltScene::default() };
        for (si, surface) in self.surfaces.iter_mut().enumerate() {
            scene.surfaces.push(MeltSurface {
                origin: surface.origin, normal: surface.n, u: surface.u, v: surface.v,
                wall_color: surface.wall_color, seed: surface.seed,
            });
            let keys: Vec<(i32, i32)> = surface.chunks.keys().copied().collect();
            for key in keys {
                let centre = surface.node_pos((key.0 * CH_I + CH_I / 2) as f32, (key.1 * CH_I + CH_I / 2) as f32, 0.0);
                let d = sub(centre, view);
                // Pieces that face away are dropped one by one in the shader.
                if dot(d, d) > EMIT_RANGE * EMIT_RANGE || dot(d, surface.n) > 0.85 * dot(d, d).sqrt() {
                    continue;
                }
                if surface.chunks[&key].mesh.is_empty() {
                    continue;
                }
                let revision = surface.chunks[&key].revision;
                let texels = match &surface.chunks[&key].texels {
                    Some((built, texels)) if *built == revision => Arc::clone(texels),
                    _ => {
                        let texels = Arc::new(gather(surface, key));
                        surface.chunks.get_mut(&key).expect("key exists").texels = Some((revision, Arc::clone(&texels)));
                        texels
                    }
                };
                if !texels.visible {
                    continue;
                }
                scene.tiles.push(MeltTile { id: surface.chunks[&key].id, revision, surface: si, key, texels,
                    bounds: surface.chunks[&key].bounds,
                    mesh: Arc::clone(&surface.chunks[&key].mesh) });
            }
        }
        scene.contacts.extend(self.strokes.iter()
            .filter(|(_, s)| now.saturating_sub(s.last_ms) <= CONTACT_LIVE_MS)
            .map(|(&stroke, s)| MeltContact { stroke, origin: s.position, normal: self.surfaces[s.surface].n }));
        scene
    }

    /// The hottest spots light the room and carry a soft halo. The halo stands
    /// in for bloom while `r_glow` is off.
    pub fn emit(&mut self, now: i32, view: Vec3, draws: &mut Vec<FxDraw>, lights: &mut Vec<FxLight>) {
        let mut hot: Vec<(f32, Vec3, usize)> = Vec::new();
        for (si, surface) in self.surfaces.iter_mut().enumerate() {
            let keys: Vec<(i32, i32)> = surface.chunks.iter()
                .filter(|(_, c)| c.peak >= 0.12 && c.revert <= 0.0).map(|(key, _)| *key).collect();
            for key in keys {
                let chunk = &surface.chunks[&key];
                let revision = chunk.revision;
                let spot = match chunk.hot {
                    Some((at, spot)) if at == revision => spot,
                    _ => {
                        let spot = hot_spot(surface, key);
                        surface.chunks.get_mut(&key).expect("key exists").hot = Some((revision, spot));
                        spot
                    }
                };
                let Some((strength, at)) = spot else { continue };
                let d = sub(at, view);
                if dot(d, d) > EMIT_RANGE * EMIT_RANGE || dot(d, surface.n) > 0.0 {
                    continue;
                }
                hot.push((strength, at, si));
            }
        }
        hot.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (i, &(heat, at, si)) in hot.iter().enumerate() {
            let surface = &self.surfaces[si];
            let h = heat.clamp(0.0, 1.0);
            let flicker = 0.95 + (now as f32 * 0.031 + at[0] * 0.7).sin() * 0.05;
            if i < 4 {
                let power = flicker * h * 0.55;
                lights.push(FxLight {
                    kind: FxLightKind::SaberMark,
                    origin: madd(at, surface.n, 5.0),
                    spot: None,
                    segment: None,
                    blade_segments: None,
                    radius: 36.0 + 70.0 * h,
                    source_radius: 0.0,
                    rgb: [power, 0.36 * power, 0.06 * power],
                });
            }
            let k = flicker * h * 0.22;
            draws.push(FxDraw::OrientedQuad {
                shader_time: 0.0,
                origin: madd(at, surface.n, 1.4),
                axis: [surface.n, surface.u, surface.v],
                radius: 13.0 + 9.0 * h,
                rotation: 0.0,
                rgba: [(255.0 * k) as u8, (70.0 * k) as u8, (4.0 * k) as u8, 255],
                shader: Arc::clone(&self.halo),
            });
        }
    }
}

/// What one contact sub-step adds at the centre of its profiles.
struct Dose {
    heat: f32,
    cut: f32,
    foam: f32,
    foam_sigma: f32,
}

/// Strength and place of a chunk's emission.
fn hot_spot(surface: &Surface, key: (i32, i32)) -> Option<(f32, Vec3)> {
    // Heat-weighted centre, so halo and light glide along the cut.
    let (mut sum, mut cx, mut cy) = (0.0_f32, 0.0_f32, 0.0_f32);
    for (i, &h) in surface.chunks[&key].f[F_HEAT].iter().enumerate() {
        let w = h * h;
        sum += w;
        cx += w * (i % CH) as f32;
        cy += w * (i / CH) as f32;
    }
    if sum < 0.25 {
        return None;
    }
    let (x, y) = ((key.0 * CH_I) as f32 + cx / sum, (key.1 * CH_I) as f32 + cy / sum);
    let h = surface.height_at(x, y, 0.0)?;
    // Mean emission over the chunk: small far corners stay dim.
    Some(((sum / N as f32).sqrt() * 1.9, surface.node_pos(x, y, h)))
}

fn gather(surface: &Surface, key: (i32, i32)) -> MeltTexels {
    let near: [Option<(&Chunk, f32)>; 9] = std::array::from_fn(|i| {
        surface.chunks.get(&(key.0 + i as i32 % 3 - 1, key.1 + i as i32 / 3 - 1)).map(|c| (c, c.presence()))
    });
    // Node range each neighbour contributes: left or lower, own, right or upper.
    let spans = [(0, CH - TILE_BORDER..CH), (1, 0..CH), (2, 0..TILE_BORDER + 1)];
    let mut field = Vec::with_capacity(TILE_NODES * TILE_NODES);
    for (down, rows) in spans.clone() {
        for y in rows {
            for (across, columns) in spans.clone() {
                let Some((chunk, presence)) = near[down * 3 + across] else {
                    field.resize(field.len() + columns.len(), [0.0; 4]);
                    continue;
                };
                let row = y * CH;
                field.extend(columns.map(|x| std::array::from_fn::<f32, 4, _>(|k| chunk.f[k][row + x] * presence)));
            }
        }
    }
    let glows = field.iter().any(|t| t[F_HEAT] > 0.0 || t[F_WARM] > 0.0);
    // The shader drops cells below this level.
    let visible = (0..=CH).any(|y| {
        let row = (y + TILE_BORDER) * TILE_NODES + TILE_BORDER;
        field[row..=row + CH].iter().any(|t| t[F_CUT].max(t[F_FOAM]) >= 0.01)
    });
    MeltTexels { field, visible, glows }
}

// ---- Chunk creation (conformance to the drawn world) ---------------------------

/// The drawn triangles under a chunk, clipped to it by the stock mark projector
/// and then to the cells of the foam relief.
fn conform(s: &Surface, key: (i32, i32), spot: Spot, drawn: &MarkSurfaces, marks: &mut MarkBuffer) -> Vec<MeltPoint> {
    let first = [(key.0 * CH_I) as f32, (key.1 * CH_I) as f32];
    // The projector drops what reaches less than half a unit into its square, so
    // that is larger than the chunk; `mesh_cells` cuts at the exact edge.
    let (lo, hi) = (-PROJECT_MARGIN, CH as f32 + PROJECT_MARGIN);
    // Wound as CG_CreateSaberMarks does: axis1 x axis2 points into the wall.
    let quad = [[lo, hi], [hi, hi], [hi, lo], [lo, lo]]
        .map(|c| s.node_pos(first[0] + c[0], first[1] + c[1], spot.h));
    drawn.project(&quad, scale(s.n, -1.0), marks);
    // Pieces as (node x, node y, height over the plane).
    let mut pieces: Vec<(Vec<Vec3>, Vec3)> = Vec::new();
    for (polygon, normal) in marks.iter() {
        let piece: Vec<Vec3> = polygon.iter().map(|&p| {
            let at = s.spot(p);
            [at.x - first[0], at.y - first[1], at.h]
        }).collect();
        // The projector also reaches layers behind and in front. Keep what a
        // slope of 45 degrees or a small step can connect with the contact.
        let centre = scale(piece.iter().fold([0.0; 3], |sum, &p| add(sum, p)), 1.0 / piece.len() as f32);
        let away = (centre[0] + first[0] - spot.x).hypot(centre[1] + first[1] - spot.y) * CELL;
        if (centre[2] - spot.h).abs() <= away + LAYER_TOLERANCE {
            pieces.push((piece, normal));
        }
    }
    // Dense geometry gets by without the finer relief cells.
    let mut stride = MESH_STRIDE;
    loop {
        let mesh = mesh_cells(s, first, &pieces, stride);
        if mesh.len() <= TILE_VERTICES || stride >= CH {
            let mut mesh = mesh;
            mesh.truncate(TILE_VERTICES);
            return mesh;
        }
        stride *= 2;
    }
}

fn mesh_cells(s: &Surface, first: [f32; 2], pieces: &[(Vec<Vec3>, Vec3)], stride: usize) -> Vec<MeltPoint> {
    let mut mesh = Vec::new();
    let (mut polygon, mut scratch) = (Vec::new(), Vec::new());
    for (piece, normal) in pieces {
        let range = |axis: usize| {
            let lo = piece.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min).clamp(0.0, CH as f32);
            let hi = piece.iter().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max).clamp(0.0, CH as f32);
            (lo / stride as f32).floor() as usize..(hi / stride as f32).ceil() as usize
        };
        for cy in range(1) {
            for cx in range(0) {
                polygon.clear();
                polygon.extend_from_slice(piece);
                for (axis, cell) in [(0, cx), (1, cy)] {
                    let lo = (cell * stride) as f32;
                    clip(&polygon, &mut scratch, axis, lo, 1.0);
                    clip(&scratch, &mut polygon, axis, lo + stride as f32, -1.0);
                }
                let at = |p: Vec3| MeltPoint {
                    position: s.node_pos(first[0] + p[0], first[1] + p[1], p[2]),
                    local: [p[0], p[1]],
                    normal: *normal,
                    cell: (cy * stride / MESH_STRIDE * (CH / MESH_STRIDE) + cx * stride / MESH_STRIDE) as u8,
                };
                for i in 2..polygon.len() {
                    mesh.extend([at(polygon[0]), at(polygon[i - 1]), at(polygon[i])]);
                }
            }
        }
    }
    mesh
}

/// Keeps the part of a convex polygon where `side * (p[axis] - at) >= 0`.
fn clip(input: &[Vec3], out: &mut Vec<Vec3>, axis: usize, at: f32, side: f32) {
    out.clear();
    for (i, &a) in input.iter().enumerate() {
        let b = input[(i + 1) % input.len()];
        let (da, db) = (side * (a[axis] - at), side * (b[axis] - at));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            let mut p = [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)];
            p[axis] = at;
            out.push(p);
        }
    }
}

// ---- One chunk simulation step ------------------------------------------------

/// New heat and foam. The slot itself only changes under the blade.
fn step_chunk(surface: &Surface, key: (i32, i32)) -> [[f32; N]; 2] {
    /// One node of the four neighbours on every side.
    const P: usize = CH + 2;
    let chunk = &surface.chunks[&key];
    let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(dx, dy)| surface.chunks.get(&(key.0 + dx, key.1 + dy)));
    let padded = |field: usize| {
        let mut grid = [0.0_f32; P * P];
        let own = &chunk.f[field];
        let at = |side: usize, node: usize| near[side].map_or(0.0, |c| c.f[field][node]);
        for i in 0..CH {
            grid[(i + 1) * P + 1..(i + 1) * P + 1 + CH].copy_from_slice(&own[i * CH..(i + 1) * CH]);
            grid[(i + 1) * P] = at(0, i * CH + CH - 1);
            grid[(i + 1) * P + CH + 1] = at(1, i * CH);
            grid[i + 1] = at(2, (CH - 1) * CH + i);
            grid[(CH + 1) * P + i + 1] = at(3, i);
        }
        grid
    };
    let (heat, foam) = (padded(F_HEAT), padded(F_FOAM));
    let mut out = [[0.0_f32; N]; 2];
    for y in 0..CH {
        for x in 0..CH {
            let (n, c) = (y * CH + x, (y + 1) * P + x + 1);
            let h = heat[c];
            let heat_sum = heat[c - 1] + heat[c + 1] + heat[c - P] + heat[c + P];
            let foam_max = foam[c].max(foam[c - 1]).max(foam[c + 1]).max(foam[c - P]).max(foam[c + P]);
            let cooled = h * (1.0 - (COOL_LINEAR + COOL_RADIATIVE * h * h) * STEP_S);
            let nh = cooled + HEAT_DIFFUSE * (heat_sum * 0.25 - h);
            out[0][n] = if nh < 0.01 { 0.0 } else { nh };
            out[1][n] = foam[c] + (foam_max - foam[c]) * FOAM_CREEP * smoothstep(0.35, 0.9, h);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drawn wall in the x = 0 plane facing +x, from y = -1000 to `end`.
    fn wall_to(end: f32) -> MarkSurfaces {
        let c = [[0.0, -1000.0, -1000.0], [0.0, end, -1000.0], [0.0, end, 1000.0], [0.0, -1000.0, 1000.0]];
        MarkSurfaces::from_world_triangles([[c[0], c[1], c[2]], [c[0], c[2], c[3]]].map(|t| (t, NORMAL)))
    }

    fn wall() -> MarkSurfaces {
        wall_to(1000.0)
    }

    const PILLAR: f32 = 60.0;

    /// Drawn pillar around the z axis, 5 degrees per facet like a patch.
    fn pillar() -> MarkSurfaces {
        let at = |i: i32, z: f32| {
            let a = (i as f32 * 5.0).to_radians();
            [PILLAR * a.cos(), PILLAR * a.sin(), z]
        };
        MarkSurfaces::from_world_triangles((0..72).flat_map(|i| {
            let a = (i as f32 * 5.0 + 2.5).to_radians();
            let c = [at(i, -100.0), at(i + 1, -100.0), at(i + 1, 100.0), at(i, 100.0)];
            [[c[0], c[1], c[2]], [c[0], c[2], c[3]]].map(|t| (t, [a.cos(), a.sin(), 0.0]))
        }))
    }

    const NORMAL: Vec3 = [1.0, 0.0, 0.0];

    /// Moves the blade from `a` to `b` (y, z on the wall) and steps along.
    fn stroke(melt: &mut SaberMelt, drawn: &MarkSurfaces, a: [f32; 2], b: [f32; 2], from_ms: i32, to_ms: i32) {
        let mut now = from_ms;
        while now <= to_ms {
            let t = (now - from_ms) as f32 / (to_ms - from_ms).max(1) as f32;
            melt.contact(1, [0.0, lerp(a[0], b[0], t), lerp(a[1], b[1], t)], NORMAL, now, Some(drawn), None);
            melt.update(now, Some(drawn));
            now += 8;
        }
    }

    /// Nodes of a field above `level`, as an area in square units.
    fn area(melt: &SaberMelt, field: usize, level: f32) -> f32 {
        melt.surfaces.iter().flat_map(|s| s.chunks.values())
            .flat_map(|c| c.f[field].iter()).filter(|&&v| v > level).count() as f32 * CELL * CELL
    }

    #[test]
    fn foam_band_is_several_times_wider_than_the_cut() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [40.0, 0.0], 1000, 3000);
        let (cut, foam) = (area(&melt, F_CUT, 0.5), area(&melt, F_FOAM, 0.5));
        assert!(cut > 20.0, "the blade leaves a slot: {cut}");
        assert!(foam > cut * 2.0, "foam {foam} must frame the slot {cut}");
    }

    #[test]
    fn foam_grows_with_dwell() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [0.0, 0.0], 1000, 1200);
        let early = area(&melt, F_FOAM, 0.5);
        stroke(&mut melt, &wall(), [0.0, 0.0], [0.0, 0.0], 1208, 3000);
        assert!(area(&melt, F_FOAM, 0.5) > early * 1.5);
    }

    #[test]
    fn fast_swipe_still_cuts_an_unbroken_line() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [60.0, 0.0], 1000, 1064);
        for i in 2..78 {
            assert!(melt.surfaces[0].value(F_CUT, i, 0).max(melt.surfaces[0].value(F_CUT, -i, 0)) > 0.4, "gap at node {i}");
        }
    }

    #[test]
    fn slot_cools_from_white_but_foam_stays_amber() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [0.0, 0.0], 1000, 2500);
        assert!(melt.surfaces[0].value(F_HEAT, 0, 0) > 1.3);
        for now in (2520..5500).step_by(20) {
            melt.update(now, Some(&wall()));
        }
        let heat = melt.surfaces[0].value(F_HEAT, 0, 0);
        assert!((0.2..0.9).contains(&heat), "three seconds on it glows amber: {heat}");
    }

    #[test]
    fn mark_reverts_and_frees_everything() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [20.0, 0.0], 1000, 1500);
        assert!(melt.chunk_count() > 0);
        let drawn = wall();
        for now in (1500..80_000).step_by(20) {
            melt.update(now, Some(&drawn));
        }
        assert_eq!(melt.chunk_count(), 0);
        assert!(melt.surfaces.is_empty() && melt.drips.is_empty());
    }

    #[test]
    fn drips_run_down_only() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [30.0, 0.0], 1000, 4000);
        for now in (4000..8000).step_by(20) {
            melt.update(now, Some(&wall()));
        }
        let s = &melt.surfaces[0];
        let reach = |down: bool| s.chunks.iter().flat_map(|(key, c)| c.f[F_FOAM].iter().enumerate()
            .filter(|(_, &f)| f > 0.5)
            .map(|(i, _)| s.node_pos(0.0, (key.1 * CH_I) as f32 + (i / CH) as f32, 0.0)[2]))
            .fold(0.0_f32, |m, z| m.max(if down { -z } else { z }));
        assert!(reach(true) > reach(false) + 1.0, "down {} up {}", reach(true), reach(false));
    }

    #[test]
    fn mesh_stops_at_a_ledge() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall_to(12.0), [8.0, 0.0], [11.5, 0.0], 1000, 1800);
        let scene = melt.scene(1800, [200.0, 0.0, 0.0]);
        assert!(!scene.tiles.is_empty());
        for p in scene.tiles.iter().flat_map(|t| t.mesh.iter()) {
            assert!(p.position[1] <= 12.0 + 1.0e-3 && p.position[0].abs() < 1.0e-3, "off the wall: {:?}", p.position);
        }
    }

    /// A seam just inside a chunk's edge must not cost the strip next to it.
    #[test]
    fn a_seam_near_a_chunk_edge_leaves_no_crack() {
        let seam = 0.3;
        let half = |a: f32, b: f32| {
            let c = [[0.0, a, -500.0], [0.0, b, -500.0], [0.0, b, 500.0], [0.0, a, 500.0]];
            [[c[0], c[1], c[2]], [c[0], c[2], c[3]]].map(|t| (t, NORMAL))
        };
        let drawn = MarkSurfaces::from_world_triangles(half(-500.0, seam).into_iter().chain(half(seam, 500.0)));
        let mut melt = SaberMelt::new();
        melt.contact(1, [0.0; 3], NORMAL, 1000, Some(&drawn), None);
        let edge = CH as f32 * CELL;
        for chunk in melt.surfaces[0].chunks.values() {
            let area: f32 = chunk.mesh.chunks_exact(3).map(|t| {
                let n = cross(sub(t[1].position, t[0].position), sub(t[2].position, t[0].position));
                dot(n, n).sqrt() * 0.5
            }).sum();
            assert!((area - edge * edge).abs() < 0.1, "covers {area} of {}", edge * edge);
        }
    }

    #[test]
    fn a_curved_wall_is_followed_without_gaps() {
        let (mut melt, drawn) = (SaberMelt::new(), pillar());
        // 90 degrees around the pillar in a third of a second.
        for i in 0..=40 {
            let a = (i as f32 * 2.25).to_radians();
            let n = [a.cos(), a.sin(), 0.0];
            melt.contact(1, scale(n, PILLAR), n, 1000 + i * 8, Some(&drawn), None);
        }
        assert!(melt.surfaces.len() <= 4, "{} planes for a quarter turn", melt.surfaces.len());
        for i in 0..=80 {
            let a = (i as f32 * 1.125).to_radians();
            let p = [PILLAR * a.cos(), PILLAR * a.sin(), 0.0];
            let cut = melt.surfaces.iter().map(|s| {
                let at = s.spot(p);
                s.value(F_CUT, at.x.round() as i32, at.y.round() as i32)
            }).fold(0.0, f32::max);
            assert!(cut > 0.35, "gap at {} degrees: {cut}", i as f32 * 1.125);
        }
        // Everything lies on the facets: between their inner and outer radius.
        let inner = PILLAR * 2.5_f32.to_radians().cos();
        for p in melt.surfaces.iter().flat_map(|s| s.chunks.values()).flat_map(|c| c.mesh.iter()) {
            let r = p.position[0].hypot(p.position[1]);
            assert!((inner - 0.01..=PILLAR + 0.01).contains(&r), "off the pillar: {r}");
        }
    }

    #[test]
    fn neighbouring_tiles_agree_on_their_shared_nodes() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [-20.0, -9.0], [20.0, 9.0], 1000, 2000);
        let scene = melt.scene(2000, [200.0, 0.0, 0.0]);
        let mut shared = 0;
        for a in &scene.tiles {
            for b in scene.tiles.iter().filter(|b| b.key == (a.key.0 + 1, a.key.1)) {
                for row in 0..TILE_NODES {
                    for x in 0..2 * TILE_BORDER + 1 {
                        assert_eq!(a.texels.field[row * TILE_NODES + TILE_CELLS + x], b.texels.field[row * TILE_NODES + x]);
                        shared += 1;
                    }
                }
            }
        }
        assert!(shared > 0);
    }

    #[test]
    fn cold_tiles_are_not_rebuilt() {
        let mut melt = SaberMelt::new();
        stroke(&mut melt, &wall(), [0.0, 0.0], [10.0, 0.0], 1000, 1200);
        for now in (1200..26_000).step_by(20) {
            melt.update(now, Some(&wall()));
        }
        let view = [200.0, 0.0, 0.0];
        let first = melt.scene(26_000, view);
        melt.update(26_020, Some(&wall()));
        let second = melt.scene(26_020, view);
        assert!(!first.tiles.is_empty());
        for (a, b) in first.tiles.iter().zip(&second.tiles) {
            assert!(a.revision == b.revision && Arc::ptr_eq(&a.texels, &b.texels));
        }
    }

    #[test]
    fn tile_budget_holds_under_long_strokes() {
        let mut melt = SaberMelt::new();
        let mut now = 1000;
        for row in 0..12 {
            let z = row as f32 * 14.0;
            stroke(&mut melt, &wall(), [0.0, z], [400.0, z], now, now + 400);
            now += 416;
            assert!(melt.chunk_count() <= HARD_MAX_CHUNKS);
        }
    }
}
