//! `spawnspeaker` (a sound at a point) and `s_positionalAudioDebug`
//! (what the positional-audio engine does with each sound, drawn into the
//! level and over it). Steam Audio has its own layers. The other engines
//! share an overlay for source playback, authored zones, and the soundscape.
//!
//! Steam Audio does not show the rays it traces. The rays drawn here are
//! traced through a grid-indexed copy of the mesh it was given and bounce off
//! the walls as off a mirror, where Steam Audio scatters some of them: they
//! show which walls a sound can reach and what they are made of, not what
//! Steam Audio did with each ray. The ways round corners are Steam Audio's
//! own, from the probe-to-probe visibility tests of the last path pass.
use super::*;
use crate::audio::{
    AudioDebugEngine, AudioDebugSnapshot, AudioInfo,
    STEAM_AUDIO_DEBUG_DIRECT, STEAM_AUDIO_DEBUG_HRTF, STEAM_AUDIO_DEBUG_LOOP, STEAM_AUDIO_DEBUG_MERGED,
    STEAM_AUDIO_DEBUG_OWN, STEAM_AUDIO_DEBUG_PATHING, STEAM_AUDIO_DEBUG_STEAM, STEAM_AUDIO_DEBUG_TEST,
};
use jka_assets::bsp::AcousticMesh;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, Weak};

/// `s_positionalAudioDebug` bits; 1 means all of them.
pub(in crate::app) const DEBUG_LABELS: u8 = 2;
/// Ways round the corners of the last path pass, probe to probe.
pub(in crate::app) const DEBUG_PATHS: u8 = 4;
/// Listener-side scan or geometric preview (engine-dependent).
pub(in crate::app) const DEBUG_RAYS: u8 = 8;
pub(in crate::app) const DEBUG_PANEL: u8 = 16;
pub(in crate::app) const DEBUG_PROBES: u8 = 32;
/// Sound particles: rays from the loudest sounds bouncing off the walls, a dot
/// where each lands, bright where that wall can be heard from the listener.
pub(in crate::app) const DEBUG_PARTICLES: u8 = 64;

static DEBUG_MASK: AtomicU8 = AtomicU8::new(0);
static EAP_MATERIAL_COLORS: AtomicBool = AtomicBool::new(false);
static STEAM_MATERIAL_COLORS: AtomicBool = AtomicBool::new(false);

pub(in crate::app) fn steam_material_colors() -> bool { STEAM_MATERIAL_COLORS.load(Ordering::Relaxed) }
pub(in crate::app) fn set_steam_material_colors(enabled: bool) { STEAM_MATERIAL_COLORS.store(enabled, Ordering::Relaxed); }


pub(in crate::app) fn eap_material_colors() -> bool { EAP_MATERIAL_COLORS.load(Ordering::Relaxed) }
pub(in crate::app) fn set_eap_material_colors(enabled: bool) { EAP_MATERIAL_COLORS.store(enabled, Ordering::Relaxed); }

// Shared semantic palette for all acoustic engines. Geometry previews and
// actual solver paths use the same roles, but their labels distinguish them.
const LISTENER_RETAINED: [u8; 3] = [117, 64, 189];
const LISTENER_ACCUMULATING: [u8; 3] = [143, 85, 224];
const LISTENER_LATEST: [u8; 3] = [164, 106, 255];
const SOURCE_SEARCH: [u8; 3] = [50, 157, 255];
const SOURCE_GUIDED: [u8; 3] = [255, 227, 43];
const ROUTE_UNUSED: [u8; 3] = [128, 128, 128];
const ROUTE_DIRECT: [u8; 3] = [57, 255, 20];
const PLAYBACK_MAIN: [u8; 3] = [255, 80, 230];
const PLAYBACK_EARLY: [u8; 3] = [255, 149, 0];
const ROUTE_BLOCKED: [u8; 3] = [255, 48, 48];
// Authored geometry is neither a ray nor a playback bearing.
const AUTHORED_FEATURE: [u8; 3] = [182, 145, 255];

pub(in crate::app) fn debug_level() -> u8 { DEBUG_MASK.load(Ordering::Relaxed) }
pub(in crate::app) fn set_debug_level(level: u8) {
    DEBUG_MASK.store(level, Ordering::Relaxed);
    jka_audio::eal_worker::set_sauerract_debug_mask(if level == 1 { 0x7e } else { level });
    // The room worker only records probe-to-probe stretches while they are drawn.
    jka_audio::audio::steam_room::set_debug_segments(level == 1 || level & DEBUG_PATHS != 0);
    // The native EAL/Echofield scene records what it does with each sound
    // only while the view is on (off: one atomic load per audio block).
    jka_audio::eal_worker::set_debug(level != 0, level == 1 || level & (DEBUG_RAYS | DEBUG_PROBES) != 0, level == 1 || level & DEBUG_PATHS != 0, level == 1 || level & DEBUG_PATHS != 0);
}

/// A colour per EAL preset / zone.
fn zone_rgb(index: i64) -> [u8; 3] {
    const COLORS: [[u8; 3]; 8] = [[255, 90, 220], [90, 200, 255], [255, 200, 60], [120, 255, 140], [255, 120, 90], [170, 140, 255], [80, 255, 230], [255, 255, 255]];
    COLORS[index.rem_euclid(COLORS.len() as i64) as usize]
}

fn mb_db(millibels: i32) -> f32 { millibels as f32 / 100.0 }

/// Each reverb's live level (amplitude) and when it was last updated.
static ROOM_LEVELS: Mutex<([f32; 4], f64)> = Mutex::new(([0.0; 4], 0.0));

/// What is sounding right now, from what the engine does with each voice.
/// A room's reverb is fed by every sound routed to it (its live level x its
/// volume x the room's preset level, less what exclusion/occlusion take; in
/// Echofield its send to that slot x the slot gain) and dies away 60 dB over
/// the room's decay time. Returns each room's level and, per voice, the
/// level of its direct path (after the muffling the engine applies).
fn live_levels(
    snapshot: &AudioDebugSnapshot,
    native: Option<&jka_audio::eal_native::EalDebug>,
    echo: Option<&jka_audio::EchoDebug>,
    now: f64,
) -> ([f32; 4], Vec<f32>) {
    let amp = |db: f32| 10f32.powf(db / 20.0);
    let eal = native.filter(|eal| eal.echo_mode == 0);
    let vercidium = native.filter(|_| snapshot.engine == AudioDebugEngine::Vercidium);
    let mut feed = [0.0f32; 4];
    let mut decay = [1.0f32; 4];
    if let Some(eal) = eal { for (i, room) in eal.rooms.iter().enumerate() { decay[i] = room.decay_time; } }
    if let Some(vercidium) = vercidium {
        for (i, room) in vercidium.rooms.iter().enumerate() { decay[i] = room.decay_time; }
    }
    if let Some(echo) = echo { for (i, slot) in echo.slots.iter().enumerate() { decay[i] = slot.decay_time; } }
    let mut heard = Vec::with_capacity(snapshot.voices.len());
    for voice in &snapshot.voices {
        let source = voice.signal * voice.gain;
        let mut direct = source;
        if let Some((eal, result)) = eal.and_then(|eal| eal.voices.iter().find(|r| r.id != 0 && r.id == voice.eal_id).map(|r| (eal, r))) {
            direct *= amp(mb_db(result.direct_mb.min(0) + result.obstruction_mb + result.occlusion_mb));
            if let Some(room) = usize::try_from(result.room).ok().filter(|room| *room < 4) {
                let level = eal.rooms[room].room_mb + result.exclusion_mb + (result.occlusion_mb as f32 * result.occlusion_room) as i32;
                feed[room] += (source * amp(mb_db(level))).powi(2);
            }
        } else if let Some((native, result)) = vercidium.and_then(|native| {
            native.voices.iter().find(|r| r.id != 0 && r.id == voice.eal_id).map(|r| (native, r))
        }) {
            direct *= amp(mb_db(result.direct_mb));
            if let Some(room) = usize::try_from(result.room).ok().filter(|room| *room < feed.len()) {
                feed[room] += (source * result.send_gain * amp(mb_db(native.rooms[room].room_mb))).powi(2);
            }
        } else if let Some((echo, traced)) = echo.and_then(|echo| echo.voices.iter().find(|t| t.id != 0 && t.id == voice.eal_id).map(|t| (echo, t))) {
            direct *= traced.direct_gain;
            for slot in 0..4 { feed[slot] += (source * traced.send_gain[slot] * echo.slots[slot].gain).powi(2); }
        }
        heard.push(direct);
    }
    let mut state = ROOM_LEVELS.lock().unwrap_or_else(|error| error.into_inner());
    let dt = (now - state.1).clamp(0.0, 0.25) as f32;
    state.1 = now;
    for slot in 0..4 {
        let tail = state.0[slot] * 10f32.powf(-3.0 * dt / decay[slot].max(0.1));
        state.0[slot] = feed[slot].sqrt().max(tail);
    }
    (state.0, heard)
}

/// Echofield wall materials (`EchoDebugTap::material`).
const ECHO_MATERIALS: [(&str, [u8; 3]); 5] = [
    ("hard", [210, 215, 225]), ("soft", [255, 150, 70]), ("foliage", [110, 230, 90]), ("wood", [200, 140, 80]), ("default", [110, 170, 255]),
];
fn echo_material(material: u8) -> (&'static str, [u8; 3]) { ECHO_MATERIALS[usize::from(material).min(4)] }
/// 1 enables every layer, including baked probes for Steam Audio.
fn debug_mask() -> u8 {
    match debug_level() { 1 => 2 | 4 | 8 | 16 | 32 | 64, mask => mask }
}

const UNITS_PER_METER: f32 = crate::steam_audio::JKA_UNITS_PER_METER;
const AIM_RANGE: f32 = 16384.0;
/// A test source is put this far off the wall it was aimed at, so it is not
/// inside the brush that Steam Audio traces from.
const TEST_WALL_OFFSET: f32 = 16.0;
const LEAST_LABEL_GAIN: f32 = 0.005;
/// How far below the ears the reverb rings round the listener lie.
const EAL_ZONE_DROP: f32 = 56.0;
/// EAL zone cells are drawn within this many units of the listener.
const EAL_VIEW_RANGE: f32 = 3072.0;

fn rgb_color(c: [u8; 3]) -> egui::Color32 { egui::Color32::from_rgb(c[0], c[1], c[2]) }
const PROBE_DRAW_RANGE: f32 = 3072.0;
const LABEL_RANGE: f32 = 6144.0;
/// Rays from the listener and how often each bounces at most; traced again
/// this often, or when the listener moved.
const RAY_COUNT: usize = 48;
const RAY_BOUNCES: u32 = 4;
const RAY_LENGTH: f32 = 8192.0;
const RAY_REFRESH: Duration = Duration::from_millis(250);
/// Units of a ray from the head that are not drawn: there all of them would
/// be one patch in front of the camera.
const RAY_SKIP: f32 = 48.0;
/// Grid of the mesh copy: cells along its longest side, none smaller than
/// `GRID_LEAST_CELL` units, and at most this many triangle entries.
const GRID_CELLS: f32 = 64.0;
const GRID_LEAST_CELL: f32 = 64.0;
const GRID_MOST_ENTRIES: usize = 8 * 1024 * 1024;
const NEAR_CLIP: f32 = 4.0;

/// Common projection for the Steam and non-Steam diagnostic overlays.
struct DebugProjection<'a> {
    camera: &'a Camera,
    width: u32,
    height: u32,
    pixels_per_point: f32,
    eye: glam::Vec3,
    forward: glam::Vec3,
}

impl DebugProjection<'_> {
    fn to_screen(&self, point: glam::Vec3) -> Option<egui::Pos2> {
        self.camera.project_to_screen(self.width, self.height, point)
            .map(|screen| egui::pos2(screen.x / self.pixels_per_point, screen.y / self.pixels_per_point))
    }

    fn line(&self, painter: &egui::Painter, from: [f32; 3], to: [f32; 3], stroke: egui::Stroke) {
        let render = |p: [f32; 3]| glam::Vec3::from_array(crate::scene::render_position(p));
        let (mut a, mut b) = (render(from), render(to));
        let (da, db) = ((a - self.eye).dot(self.forward), (b - self.eye).dot(self.forward));
        if da < NEAR_CLIP && db < NEAR_CLIP { return; }
        if da < NEAR_CLIP { a += (b - a) * ((NEAR_CLIP - da) / (db - da)); }
        if db < NEAR_CLIP { b += (a - b) * ((NEAR_CLIP - db) / (da - db)); }
        if let (Some(a), Some(b)) = (self.to_screen(a), self.to_screen(b)) { painter.line_segment([a, b], stroke); }
    }
}
/// Level meters follow at this rate each time they are read.
const LEVEL_SMOOTH: f32 = 0.25;
/// Sound particles: from this many of the loudest sounds (test sources
/// first), this many rays each, bounced this often, refreshed this often.
const PARTICLE_SOURCES: usize = 4;
const PARTICLE_RAYS: usize = 768;
const PARTICLE_BOUNCES: u32 = 6;
const PARTICLE_LENGTH: f32 = 4096.0;
const PARTICLE_REFRESH: Duration = Duration::from_millis(250);
/// The level at a particle falls with the way it travelled as a real
/// source's does (1/r) past this distance (units, about 1.6 m), and with what
/// each wall on the way swallowed. Drawn over `PARTICLE_RANGE_DB` below 0 dB.
const PARTICLE_NEAR: f32 = 64.0;
const PARTICLE_RANGE_DB: f32 = 40.0;

/// Steam Audio's materials as the scene has them (steam_audio.rs), and the
/// colour each is drawn in.
const MATERIAL_COLORS: [[u8; 3]; 12] = [
    [153, 153, 153], // generic
    [204, 77, 51],   // brick
    [204, 204, 179], // concrete
    [153, 230, 230], // ceramic
    [204, 179, 102], // gravel
    [179, 77, 204],  // carpet
    [51, 230, 255],  // glass
    [255, 230, 179], // plaster
    [230, 128, 26],  // wood
    [102, 153, 255], // metal
    [128, 179, 102], // rock
    [77, 128, 230],  // sky
];
#[derive(Clone)]
struct AimHit {
    distance: f32,
    material: u8,
    flags: u8,
}

struct GridTri {
    v0: [f32; 3],
    e1: [f32; 3],
    e2: [f32; 3],
    normal: [f32; 3],
    index: u32,
}

/// The acoustic mesh in a uniform grid, for rays drawn many times a second.
struct DebugGrid {
    key: usize,
    tris: Vec<GridTri>,
    mins: [f32; 3],
    cell: f32,
    dims: [usize; 3],
    cell_start: Vec<u32>,
    cell_tris: Vec<u32>,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn along(origin: [f32; 3], dir: [f32; 3], t: f32) -> [f32; 3] {
    [origin[0] + dir[0] * t, origin[1] + dir[1] * t, origin[2] + dir[2] * t]
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 1e-8 { v.map(|c| c / length) } else { [0.0, 0.0, 1.0] }
}

impl DebugGrid {
    fn build(mesh: &Arc<AcousticMesh>) -> Option<Self> {
        let mut tris = Vec::with_capacity(mesh.triangles.len());
        let mut mins = [f32::INFINITY; 3];
        let mut maxs = [f32::NEG_INFINITY; 3];
        // The world alone: doors and lifts move, the copy would not.
        for (index, triangle) in mesh.triangles[..mesh.world_triangles()].iter().enumerate() {
            let get = |i: usize| mesh.vertices.get(triangle[i] as usize).copied();
            let (Some(a), Some(b), Some(c)) = (get(0), get(1), get(2)) else { continue };
            let (e1, e2) = (sub(b, a), sub(c, a));
            let n = cross(e1, e2);
            if dot(n, n) < 1e-10 { continue; }
            for p in [a, b, c] {
                for axis in 0..3 { mins[axis] = mins[axis].min(p[axis]); maxs[axis] = maxs[axis].max(p[axis]); }
            }
            tris.push(GridTri { v0: a, e1, e2, normal: normalize(n), index: index as u32 });
        }
        if tris.is_empty() { return None; }
        let longest = (0..3).map(|axis| maxs[axis] - mins[axis]).fold(0.0_f32, f32::max);
        // Huge faces (the sky, the outer hull) cover many cells: a grid too fine
        // for them is made coarser until it fits, never given up.
        let mut cell = (longest / GRID_CELLS).max(GRID_LEAST_CELL);
        for _ in 0..8 {
            if let Some(grid) = Self::build_cells(mesh, &tris, mins, maxs, cell) {
                return Some(Self { tris, ..grid });
            }
            cell *= 2.0;
        }
        None
    }

    fn build_cells(mesh: &Arc<AcousticMesh>, tris: &[GridTri], mins: [f32; 3], maxs: [f32; 3], cell: f32) -> Option<Self> {
        let dims: [usize; 3] = std::array::from_fn(|axis| (((maxs[axis] - mins[axis]) / cell).floor() as usize + 1).max(1));
        let cells = dims[0] * dims[1] * dims[2];
        let cell_of = |p: f32, axis: usize| (((p - mins[axis]) / cell).floor().max(0.0) as usize).min(dims[axis] - 1);
        let range = |tri: &GridTri| {
            let points = [tri.v0, along(tri.v0, tri.e1, 1.0), along(tri.v0, tri.e2, 1.0)];
            let lo: [usize; 3] = std::array::from_fn(|axis| cell_of(points.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min), axis));
            let hi: [usize; 3] = std::array::from_fn(|axis| cell_of(points.iter().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max), axis));
            (lo, hi)
        };
        let mut counts = vec![0_u32; cells + 1];
        let mut entries = 0_usize;
        for tri in tris {
            let (lo, hi) = range(tri);
            for z in lo[2]..=hi[2] { for y in lo[1]..=hi[1] { for x in lo[0]..=hi[0] {
                counts[(z * dims[1] + y) * dims[0] + x] += 1;
                entries += 1;
            } } }
            if entries > GRID_MOST_ENTRIES { return None; }
        }
        let mut cell_start = vec![0_u32; cells + 1];
        for i in 0..cells { cell_start[i + 1] = cell_start[i] + counts[i]; }
        let mut fill = cell_start.clone();
        let mut cell_tris = vec![0_u32; entries];
        for (t, tri) in tris.iter().enumerate() {
            let (lo, hi) = range(tri);
            for z in lo[2]..=hi[2] { for y in lo[1]..=hi[1] { for x in lo[0]..=hi[0] {
                let c = (z * dims[1] + y) * dims[0] + x;
                cell_tris[fill[c] as usize] = t as u32;
                fill[c] += 1;
            } } }
        }
        Some(Self { key: Arc::as_ptr(mesh) as usize, tris: Vec::new(), mins, cell, dims, cell_start, cell_tris })
    }

    fn hit(tri: &GridTri, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
        let p = cross(dir, tri.e2);
        let det = dot(tri.e1, p);
        if det.abs() < 1e-8 { return None; }
        let inv = 1.0 / det;
        let s = sub(origin, tri.v0);
        let u = dot(s, p) * inv;
        if !(0.0..=1.0).contains(&u) { return None; }
        let q = cross(s, tri.e1);
        let v = dot(dir, q) * inv;
        if v < 0.0 || u + v > 1.0 { return None; }
        let t = dot(tri.e2, q) * inv;
        (t > 0.01).then_some(t)
    }

    /// Closest triangle along a normalized ray: (t, index into `tris`).
    fn trace(&self, origin: [f32; 3], dir: [f32; 3], length: f32) -> Option<(f32, usize)> {
        let maxs: [f32; 3] = std::array::from_fn(|axis| self.mins[axis] + self.dims[axis] as f32 * self.cell);
        // Into the box of the grid.
        let (mut t_enter, mut t_exit) = (0.0_f32, length);
        for axis in 0..3 {
            if dir[axis].abs() < 1e-9 {
                if origin[axis] < self.mins[axis] || origin[axis] > maxs[axis] { return None; }
                continue;
            }
            let inv = 1.0 / dir[axis];
            let (mut a, mut b) = ((self.mins[axis] - origin[axis]) * inv, (maxs[axis] - origin[axis]) * inv);
            if a > b { std::mem::swap(&mut a, &mut b); }
            t_enter = t_enter.max(a);
            t_exit = t_exit.min(b);
        }
        if t_enter > t_exit { return None; }
        let start = along(origin, dir, t_enter);
        let mut cell: [isize; 3] = std::array::from_fn(|axis| {
            (((start[axis] - self.mins[axis]) / self.cell).floor() as isize).clamp(0, self.dims[axis] as isize - 1)
        });
        let step: [isize; 3] = std::array::from_fn(|axis| if dir[axis] > 0.0 { 1 } else if dir[axis] < 0.0 { -1 } else { 0 });
        let mut t_max: [f32; 3] = std::array::from_fn(|axis| {
            if step[axis] == 0 { return f32::INFINITY; }
            let boundary = self.mins[axis] + (cell[axis] + if step[axis] > 0 { 1 } else { 0 }) as f32 * self.cell;
            (boundary - origin[axis]) / dir[axis]
        });
        let t_delta: [f32; 3] = std::array::from_fn(|axis| if step[axis] == 0 { f32::INFINITY } else { self.cell / dir[axis].abs() });
        let mut best: Option<(f32, usize)> = None;
        loop {
            let c = (cell[2] as usize * self.dims[1] + cell[1] as usize) * self.dims[0] + cell[0] as usize;
            for &t in &self.cell_tris[self.cell_start[c] as usize..self.cell_start[c + 1] as usize] {
                if let Some(hit) = Self::hit(&self.tris[t as usize], origin, dir) {
                    if hit <= length && best.is_none_or(|(closest, _)| hit < closest) { best = Some((hit, t as usize)); }
                }
            }
            let axis = if t_max[0] < t_max[1] { if t_max[0] < t_max[2] { 0 } else { 2 } } else if t_max[1] < t_max[2] { 1 } else { 2 };
            // Nothing further along can be closer than a hit inside this cell.
            if best.is_some_and(|(closest, _)| closest <= t_max[axis]) || t_max[axis] > t_exit { return best; }
            cell[axis] += step[axis];
            if cell[axis] < 0 || cell[axis] >= self.dims[axis] as isize { return best; }
            t_max[axis] += t_delta[axis];
        }
    }
}

#[derive(Clone, Copy)]
struct RaySegment {
    from: [f32; 3],
    to: [f32; 3],
    /// Steam Audio material index, or None: out of the level.
    material: Option<u8>,
    bounce: u32,
}

struct RayCache {
    at: Instant,
    from: [f32; 3],
    key: usize,
    bounces: u32,
    segments: Vec<RaySegment>,
}

/// Where a sound particle landed.
#[derive(Clone, Copy)]
struct Particle {
    point: [f32; 3],
    /// Sound level arriving here (amplitude, 1 = the sound's own level up
    /// close): its volume, what the walls on the way kept, and 1/r over the
    /// way it travelled.
    energy: f32,
    /// The listener can see this point: the wall sends sound to the ears.
    heard: bool,
    /// Which of the traced sounds it came from, for its live signal.
    source: u8,
}

struct ParticleCache {
    at: Instant,
    key: usize,
    sources: Vec<[f32; 3]>,
    listener: [f32; 3],
    particles: Vec<Particle>,
}

static PARTICLES: Mutex<Option<ParticleCache>> = Mutex::new(None);
thread_local! {
    /// (sources, hits, heard) of the particles drawn this frame, for the panel.
    static PARTICLE_STATS: std::cell::Cell<(usize, usize, usize)> = const { std::cell::Cell::new((0, 0, 0)) };
}
static GRID: Mutex<Option<Arc<DebugGrid>>> = Mutex::new(None);
static RAYS: Mutex<Option<RayCache>> = Mutex::new(None);
static AIM: Mutex<Option<(Instant, Option<AimHit>)>> = Mutex::new(None);
static LEVELS: Mutex<(f32, f32)> = Mutex::new((-96.0, -96.0));
const AIM_REFRESH: Duration = Duration::from_millis(100);

static EAL_CELLS: Mutex<Option<(Weak<crate::eal::EalMap>, Arc<Vec<crate::eal::EalCell>>)>> = Mutex::new(None);

/// The cells of the current .eal's tree, worked out once per file.
fn eal_cells(map: &Arc<crate::eal::EalMap>) -> Arc<Vec<crate::eal::EalCell>> {
    let mut slot = EAL_CELLS.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((_, cells)) = slot.as_ref().filter(|(at, _)| at.as_ptr() == Arc::as_ptr(map)) { return Arc::clone(cells); }
    let cells = Arc::new(map.cells_jka());
    *slot = Some((Arc::downgrade(map), Arc::clone(&cells)));
    cells
}

/// A convex polygon cut to the cube `range` units round `center`.
fn clip_to_box(points: &[[f32; 3]], center: [f32; 3], range: f32) -> Vec<[f32; 3]> {
    let mut polygon = points.to_vec();
    for axis in 0..3 {
        for sign in [1.0f32, -1.0] {
            if polygon.len() < 3 { return Vec::new(); }
            let limit = center[axis] + sign * range;
            let side = |p: &[f32; 3]| (limit - p[axis]) * sign;
            let mut clipped = Vec::with_capacity(polygon.len() + 1);
            for k in 0..polygon.len() {
                let (a, b) = (polygon[k], polygon[(k + 1) % polygon.len()]);
                let (sa, sb) = (side(&a), side(&b));
                if sa >= 0.0 { clipped.push(a); }
                if (sa >= 0.0) != (sb >= 0.0) {
                    let t = sa / (sa - sb);
                    clipped.push(std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t));
                }
            }
            polygon = clipped;
        }
    }
    polygon
}

/// The grid of the current acoustic mesh, made once per mesh.
fn debug_grid(mesh: &Arc<AcousticMesh>) -> Option<Arc<DebugGrid>> {
    let mut slot = GRID.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(grid) = slot.as_ref().filter(|grid| grid.key == Arc::as_ptr(mesh) as usize) {
        return Some(Arc::clone(grid));
    }
    let grid = Arc::new(DebugGrid::build(mesh)?);
    *slot = Some(Arc::clone(&grid));
    Some(grid)
}

fn steam_material(mesh: &AcousticMesh, triangle: usize) -> u8 {
    crate::steam_audio::steam_material_index(
        mesh.materials.get(triangle).copied().unwrap_or(0),
        mesh.acoustic_flags.get(triangle).copied().unwrap_or(0),
    )
}

/// Rays from the listener, spread evenly round him (a Fibonacci spiral, the
/// same every time), off the walls as off a mirror.
fn trace_rays(grid: &DebugGrid, mesh: &AcousticMesh, from: [f32; 3], bounces: u32) -> Vec<RaySegment> {
    let mut segments = Vec::with_capacity(RAY_COUNT * bounces as usize);
    for r in 0..RAY_COUNT {
        let z = 1.0 - 2.0 * (r as f32 + 0.5) / RAY_COUNT as f32;
        let ring = (1.0 - z * z).max(0.0).sqrt();
        let a = r as f32 * 2.399_963_2;
        let mut origin = from;
        let mut dir = [ring * a.cos(), ring * a.sin(), z];
        for bounce in 0..bounces {
            match grid.trace(origin, dir, RAY_LENGTH) {
                None => {
                    segments.push(RaySegment { from: origin, to: along(origin, dir, RAY_LENGTH), material: None, bounce });
                    break;
                }
                Some((t, tri)) => {
                    let hit = along(origin, dir, t);
                    let triangle = &grid.tris[tri];
                    let material = steam_material(mesh, triangle.index as usize);
                    segments.push(RaySegment { from: origin, to: hit, material: Some(material), bounce });
                    if material == 11 { break; } // the sky swallows it
                    let d = dot(dir, triangle.normal);
                    dir = normalize(sub(dir, triangle.normal.map(|n| 2.0 * d * n)));
                    origin = along(hit, dir, 0.5);
                }
            }
        }
    }
    segments
}

/// Rays from `source` evenly round it, bounced off the walls as off a mirror,
/// each hit losing what its material swallows (Steam Audio's absorption, the
/// mean of its bands) and fading with the way travelled.
fn trace_particles(grid: &DebugGrid, mesh: &AcousticMesh, from: [f32; 3], source: u8, listener: [f32; 3], out: &mut Vec<Particle>) {
    for r in 0..PARTICLE_RAYS {
        let z = 1.0 - 2.0 * (r as f32 + 0.5) / PARTICLE_RAYS as f32;
        let ring = (1.0 - z * z).max(0.0).sqrt();
        let a = r as f32 * 2.399_963_2;
        let mut origin = from;
        let mut dir = [ring * a.cos(), ring * a.sin(), z];
        let mut carried = 1.0_f32;
        let mut travelled = 0.0_f32;
        for _ in 0..PARTICLE_BOUNCES {
            let Some((t, tri)) = grid.trace(origin, dir, PARTICLE_LENGTH) else { break };
            let hit = along(origin, dir, t);
            travelled += t;
            let triangle = &grid.tris[tri];
            let material = steam_material(mesh, triangle.index as usize);
            if material == 11 { break; } // the sky swallows it
            let absorption = crate::steam_audio::steam_material_absorption(material);
            carried *= 1.0 - (absorption[0] + absorption[1] + absorption[2]) / 3.0;
            let energy = carried * (PARTICLE_NEAR / travelled.max(PARTICLE_NEAR));
            // Off the wall a little, toward the ears: is the way free?
            let lifted = along(hit, triangle.normal.map(|n| n * if dot(dir, triangle.normal) > 0.0 { -1.0 } else { 1.0 }), 1.0);
            let to_ear = sub(listener, lifted);
            let ear_distance = dot(to_ear, to_ear).sqrt();
            let heard = ear_distance > 1.0 && grid.trace(lifted, to_ear.map(|c| c / ear_distance), ear_distance).is_none();
            out.push(Particle { point: hit, energy, heard, source });
            if energy < 0.0001 { break; }
            let d = dot(dir, triangle.normal);
            dir = normalize(sub(dir, triangle.normal.map(|n| 2.0 * d * n)));
            origin = along(hit, dir, 0.5);
        }
    }
}

impl App {
    /// The sound particles of the loudest sounds, traced again when they or
    /// the listener moved, or after `PARTICLE_REFRESH`.
    fn steam_audio_particles(&self, sources: &[([f32; 3], f32)], listener: [f32; 3]) -> Vec<Particle> {
        let Some(mesh) = self.steam_audio_acoustic_mesh.as_ref() else { return Vec::new() };
        let key = Arc::as_ptr(mesh) as usize;
        let moved = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>() >= 4.0;
        let mut cache = PARTICLES.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(old) = cache.as_ref() {
            let same = old.key == key && old.sources.len() == sources.len()
                && old.sources.iter().zip(sources).all(|(a, b)| !moved(*a, b.0)) && !moved(old.listener, listener);
            if same && old.at.elapsed() < PARTICLE_REFRESH { return old.particles.clone(); }
        }
        let Some(grid) = debug_grid(mesh) else { return Vec::new() };
        let mut particles = Vec::with_capacity(sources.len() * PARTICLE_RAYS * 2);
        for (index, &(source, _)) in sources.iter().enumerate() { trace_particles(&grid, mesh, source, index as u8, listener, &mut particles); }
        *cache = Some(ParticleCache { at: Instant::now(), key, sources: sources.iter().map(|s| s.0).collect(), listener, particles: particles.clone() });
        particles
    }

    /// Eye and forward of the view in JKA world units.
    fn steam_audio_view_ray(&self) -> ([f32; 3], [f32; 3]) {
        let eye = crate::scene::jka_position(self.camera.position.to_array());
        let forward = crate::scene::jka_position(self.camera.forward().to_array());
        (eye, normalize(forward))
    }

    fn steam_audio_aim(&self) -> Option<AimHit> {
        let mesh = self.steam_audio_acoustic_mesh.as_ref()?;
        let (eye, forward) = self.steam_audio_view_ray();
        let (distance, triangle) = match debug_grid(mesh) {
            Some(grid) => grid.trace(eye, forward, AIM_RANGE).map(|(t, tri)| (t, grid.tris[tri].index as usize))?,
            None => crate::steam_audio::raycast_acoustic_mesh(mesh, eye, forward, AIM_RANGE)?,
        };
        Some(AimHit {
            distance,
            material: mesh.materials.get(triangle).copied().unwrap_or(0),
            flags: mesh.acoustic_flags.get(triangle).copied().unwrap_or(0),
        })
    }

    fn steam_audio_aim_cached(&self) -> Option<AimHit> {
        let mut cache = AIM.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((at, hit)) = cache.as_ref() {
            if at.elapsed() < AIM_REFRESH { return hit.clone(); }
        }
        let hit = self.steam_audio_aim();
        *cache = Some((Instant::now(), hit.clone()));
        hit
    }

    fn steam_audio_rays(&self, listener: [f32; 3]) -> Vec<RaySegment> {
        let Some(mesh) = self.steam_audio_acoustic_mesh.as_ref() else { return Vec::new() };
        let key = Arc::as_ptr(mesh) as usize;
        let bounces = jka_audio::audio::steam_room::bounces().clamp(1, RAY_BOUNCES);
        let mut cache = RAYS.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(rays) = cache.as_ref() {
            let moved = (0..3).map(|i| (rays.from[i] - listener[i]).powi(2)).sum::<f32>() >= 1.0;
            if rays.key == key && rays.bounces == bounces && rays.at.elapsed() < RAY_REFRESH && !moved { return rays.segments.clone(); }
        }
        let Some(grid) = debug_grid(mesh) else { return Vec::new() };
        let segments = trace_rays(&grid, mesh, listener, bounces);
        *cache = Some(RayCache { at: Instant::now(), from: listener, key, bounces, segments: segments.clone() });
        segments
    }

    /// `spawnspeaker <file> [aim|here] [volume] [once]`, `spawnspeaker clear`.
    pub(in crate::app) fn steam_audio_test_command(&mut self, command: &str) {
        const USAGE: &str = "^3usage:^7 spawnspeaker <file|\"path with spaces\"> [aim|here] [volume 0..1, default 1, or 0.6 under Steam Audio] [once]  |  spawnspeaker clear";
        let rest = command.trim_start().split_once(char::is_whitespace).map_or("", |(_, rest)| rest).trim();
        let (file, options) = if let Some(quoted) = rest.strip_prefix('"') {
            match quoted.split_once('"') {
                Some((file, options)) => (file.to_owned(), options),
                None => (quoted.to_owned(), ""),
            }
        } else {
            match rest.split_once(char::is_whitespace) {
                Some((file, options)) => (file.to_owned(), options),
                None => (rest.to_owned(), ""),
            }
        };
        if file.is_empty() {
            self.push_console_line(USAGE.to_owned());
            return;
        }
        let mut here = false;
        let mut looping = true;
        // The reference's boombox plays songs at 0.6 by default (v_boomboxVolume);
        // at 1.0 a loud song went past full scale near the speaker (crackle).
        // Steam Audio levels a test speaker like a boombox (x2.5 under HRTF,
        // x1.75 panned), so it starts lower there to stay clear of clipping;
        // every other mode plays it on the stock path at full volume.
        let impulse = file.eq_ignore_ascii_case("impulse");
        if impulse { looping = false; }
        let mut volume = if impulse { 0.5 } else if self.steam_engine_active() && !jka_audio::audio::steam_room::neutral_comparison() { 0.6_f32 } else { 1.0 };
        for word in options.split_whitespace() {
            match word.to_ascii_lowercase().as_str() {
                "aim" => here = false,
                "here" => here = true,
                "once" => looping = false,
                "loop" => looping = true,
                value => match value.parse::<f32>() {
                    Ok(level) if level.is_finite() => volume = level.clamp(0.0, 1.0),
                    _ => {
                        self.push_console_line(USAGE.to_owned());
                        return;
                    }
                },
            }
        }

        if file.eq_ignore_ascii_case("clear") {
            let removed = self.game_session.as_mut()
                .and_then(|session| session.sound_presenter.as_mut())
                .map_or(0, |sound| sound.clear_steam_audio_tests());
            self.push_console_line(format!("^3spawnspeaker:^7 removed {removed} test source(s)"));
            return;
        }

        let (eye, forward) = self.steam_audio_view_ray();
        let (origin, placement) = if here {
            (eye, "at the eye".to_owned())
        } else {
            use jka_movement::{TraceQuery, TraceWorld};
            const CONTENTS_SOLID: i32 = 1;
            let Some(world) = self.map_collision.as_mut() else {
                self.push_console_line("^3spawnspeaker:^7 aim needs a loaded collision world. Use here to place at the eye.".to_owned());
                return;
            };
            let hit = world.trace(TraceQuery {
                start: eye,
                end: along(eye, forward, AIM_RANGE),
                mins: [0.0; 3],
                maxs: [0.0; 3],
                pass_entity: -1,
                mask: CONTENTS_SOLID,
            });
            if hit.start_solid != 0 || hit.all_solid != 0 || hit.fraction >= 1.0 {
                self.push_console_line("^3spawnspeaker:^7 aim at a solid surface from open space, or use here to place at the eye.".to_owned());
                return;
            }
            let distance = (hit.fraction * AIM_RANGE - TEST_WALL_OFFSET).max(0.0);
            let point = along(eye, forward, distance);
            if world.point_contents(point, -1) & CONTENTS_SOLID != 0 {
                self.push_console_line("^3spawnspeaker:^7 the aimed placement is inside solid geometry.".to_owned());
                return;
            }
            (point, format!("{:.1} m ahead, off the collision surface", distance / UNITS_PER_METER))
        };

        let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) else {
            self.push_console_line("^3spawnspeaker:^7 no active game sound system".to_owned());
            return;
        };
        // A file on disk first (absolute or relative to the working directory),
        // else a game asset path through the VFS.
        let disk = std::path::Path::new(&file);
        let decoded = if impulse {
            Ok(jka_audio::audio::RegisteredSound::acoustic_test_impulse())
        } else if disk.is_file() {
            std::fs::read(disk)
                .map_err(|error| format!("could not read {}: {error}", disk.display()))
                .and_then(crate::audio::decode_test_sound)
        } else {
            sound.register_test_sound(&file)
        };
        let label = disk.file_name().map_or_else(|| file.clone(), |name| name.to_string_lossy().into_owned());
        match decoded {
            Ok(registered) => {
                sound.play_steam_audio_test(&format!("test: {label}"), registered, origin, volume, looping);
                self.push_console_line(format!(
                    "^3spawnspeaker:^7 {label} {} at ({:.0} {:.0} {:.0}), {placement}, volume {volume:.2}",
                    if looping { "looping" } else { "once" }, origin[0], origin[1], origin[2],
                ));
            }
            Err(error) => self.push_console_line(format!("^3spawnspeaker:^7 {file}: {error}")),
        }
    }

    /// First panel lines for every engine: which optional layers this run
    /// has on (Echofield soundscape/supplements, authored EAL data), so a
    /// capture states its own settings.
    fn audio_layer_status_lines(&self, info: Option<&AudioInfo>) -> Vec<(String, egui::Color32)> {
        let status = egui::Color32::from_rgb(120, 230, 255);
        let echo = &self.audio.echofield_settings;
        let on = |enabled: bool| if enabled { "ON" } else { "OFF" };
        let wind = self.world_effects.wind_override().unwrap_or(self.video.weather_wind);
        let eal_file = info.and_then(|info| info.eal_file.as_deref());
        vec![
            (format!(
                "ECHOFIELD EFFECTS {} (s_echoFieldEnhancements) | acoustic supplements {} | emitters {} | weather {:?}, wind {:.1} m/s",
                on(echo.enhancements), on(echo.acoustic_enhancements), on(echo.emitters),
                self.effective_weather_type(), wind.speed / crate::ocean::OCEAN_UNITS_PER_METER,
            ), status),
            (format!(
                "EAL DATA {} (s_acousticData) | {} | fallback {:?}",
                on(self.audio.acoustic_data_eal),
                eal_file.map_or_else(|| "no .eal for this map".to_owned(), |file| format!("map has {file}")),
                self.audio.eal_fallback,
            ), status),
        ]
    }

    pub(in crate::app) fn egui_positional_audio_debug(&mut self, ui: &mut egui::Ui) {
        let mask = debug_mask();
        if mask == 0 { return; }
        let Some(window) = self.window.as_ref() else { return };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 { return; }
        let Some(sound) = self.game_session.as_ref().and_then(|session| session.sound_presenter.as_ref()) else { return };
        let snapshot = sound.audio_debug().unwrap_or_default();
        let info = sound.info();
        if snapshot.engine != AudioDebugEngine::Steam {
            self.egui_echofield_debug(ui, mask, (size.width, size.height), &snapshot, info.as_ref());
            return;
        }
        let eal_map = if mask & (DEBUG_PROBES | DEBUG_PATHS) != 0 && self.audio.acoustic_data_eal {
            sound.eal_map()
        } else {
            None
        };
        self.egui_steam_audio_debug(ui, mask, (size.width, size.height), &snapshot, info.as_ref(), eal_map);
    }

    fn egui_steam_audio_debug(&self, ui: &mut egui::Ui, mask: u8, (width, height): (u32, u32),
        snapshot: &AudioDebugSnapshot, info: Option<&AudioInfo>, eal_map: Option<&Arc<crate::eal::EalMap>>) {
        let pixels_per_point = ui.ctx().pixels_per_point().max(0.001);
        let painter = ui.painter().clone();
        let camera = &self.camera;
        let eye = camera.position;
        let forward = camera.forward();
        let render = |p: [f32; 3]| glam::Vec3::from_array(crate::scene::render_position(p));
        let projection = DebugProjection { camera, width, height, pixels_per_point, eye, forward };
        let to_screen = |point: glam::Vec3| projection.to_screen(point);
        let project = |origin: [f32; 3]| to_screen(render(origin));
        let line = |from: [f32; 3], to: [f32; 3], stroke: egui::Stroke| projection.line(&painter, from, to, stroke);
        let font = egui::FontId::monospace(11.0);
        let line_height = 13.0;
        let rgb = |c: [u8; 3], alpha: f32| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8);
        if let Some(map) = eal_map {
            let stroke = egui::Stroke::new(1.5, rgb(AUTHORED_FEATURE, 1.0));
            let face_stroke = egui::Stroke::new(0.8, rgb(AUTHORED_FEATURE, 0.35));
            for cell in eal_cells(map).iter() {
                for face in &cell.faces {
                    let polygon = clip_to_box(&face.points, snapshot.listener, EAL_VIEW_RANGE);
                    for (&from, &to) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                        line(from, to, face_stroke);
                    }
                }
            }
            for aperture in &map.apertures {
                if eye.distance(render(aperture.a)).min(eye.distance(render(aperture.b))) <= EAL_VIEW_RANGE {
                    line(aperture.a, aperture.b, stroke);
                }
            }
            for bounds in &map.diffraction_boxes {
                let center = std::array::from_fn(|i| (bounds.mins[i] + bounds.maxs[i]) * 0.5);
                if eye.distance(render(center)) > EAL_VIEW_RANGE { continue; }
                let corner = |k: usize| std::array::from_fn(|i| {
                    if k & (1 << i) == 0 { bounds.mins[i] } else { bounds.maxs[i] }
                });
                for k in 0..8 {
                    for bit in [1, 2, 4] {
                        if k & bit == 0 { line(corner(k), corner(k | bit), stroke); }
                    }
                }
            }
        }
        // Nothing to trace against: say so rather than draw nothing.
        if self.steam_audio_acoustic_mesh.is_none() {
            let why = if self.steam_audio_bake_progress.is_some() {
                "s_positionalAudioDebug: preparing this map's Steam Audio scene..."
            } else {
                "s_positionalAudioDebug: this map has no Steam Audio scene (loaded with another engine): snd_restart"
            };
            super::egui_theme::glow_text(&painter, egui::pos2(8.0, 120.0), egui::Align2::LEFT_TOP, why, font.clone(), egui::Color32::from_rgb(255, 210, 80));
        }

        if mask & DEBUG_PROBES != 0 {
            if let Some(bake) = &self.steam_audio_bake {
                let color = rgb(LISTENER_RETAINED, 0.85);
                let first_guided = bake.probe_points.len().saturating_sub(bake.guided_probe_count);
                for (index, &point) in bake.probe_points.iter().enumerate() {
                    if eye.distance(render(point)) > PROBE_DRAW_RANGE { continue; }
                    if let Some(at) = project(point) {
                        painter.circle_filled(at, 2.0, color);
                        if index >= first_guided {
                            painter.circle_stroke(at, 4.0, egui::Stroke::new(1.5, rgb(SOURCE_GUIDED, 1.0)));
                        }
                    }
                }
            }
        }

        // A glowing world line: a wide faint halo under a bright core.
        let glow = |from: [f32; 3], to: [f32; 3], color: [u8; 3], strength: f32, width: f32| {
            line(from, to, egui::Stroke::new(width * 3.5, rgb(color, 0.22 * strength)));
            line(from, to, egui::Stroke::new(width, rgb(color, strength)));
        };
        if mask & DEBUG_PATHS != 0 {
            if let Some(room) = &snapshot.room {
                for segment in &room.segments {
                    let color = if segment.authored { SOURCE_GUIDED } else if segment.blocked { ROUTE_BLOCKED } else { ROUTE_DIRECT };
                    glow(segment.from, segment.to, color, 0.85, 1.75);
                }
            }
        }

        // Host preview only: not the SDK's internal reflection rays.
        if mask & DEBUG_RAYS != 0 {
            for segment in self.steam_audio_rays(snapshot.listener) {
                let color = if steam_material_colors() {
                    segment.material.map_or(LISTENER_ACCUMULATING, |m| MATERIAL_COLORS[usize::from(m.min(11))])
                } else { LISTENER_LATEST };
                let mut from = segment.from;
                if segment.bounce == 0 {
                    let dir = sub(segment.to, segment.from);
                    let length = dot(dir, dir).sqrt();
                    if length > 1e-3 { from = along(segment.from, dir.map(|c| c / length), RAY_SKIP.min(length * 0.5)); }
                }
                // Fade by bounce order for legibility, not measured acoustic energy.
                let alpha = if segment.material.is_some() { 0.85 } else { 0.28 };
                glow(from, segment.to, color, alpha / (1.0 + 0.6 * segment.bounce as f32), 1.25);
                if segment.material.is_some() {
                    if let Some(at) = project(segment.to) { painter.circle_filled(at, 2.0, rgb(color, alpha)); }
                }
            }
        }

        if mask & DEBUG_PARTICLES != 0 {
            // The loudest sounds, test sources first.
            let mut loudest: Vec<&crate::audio::AudioDebugVoice> = snapshot.voices.iter()
                .filter(|voice| voice.gain >= LEAST_LABEL_GAIN || voice.flags & STEAM_AUDIO_DEBUG_TEST != 0)
                .collect();
            loudest.sort_by(|a, b| (b.flags & STEAM_AUDIO_DEBUG_TEST).cmp(&(a.flags & STEAM_AUDIO_DEBUG_TEST)).then(b.gain.total_cmp(&a.gain)));
            // Each sound at its own level, relative to the loudest of them.
            let top = loudest.iter().take(PARTICLE_SOURCES).map(|voice| voice.gain).fold(1e-6_f32, f32::max);
            let sources: Vec<([f32; 3], f32)> = loudest.iter().take(PARTICLE_SOURCES).map(|voice| (voice.origin, (voice.gain / top).clamp(0.0, 1.0))).collect();
            // What each plays right now: the dots follow the music.
            let signals: Vec<f32> = loudest.iter().take(PARTICLE_SOURCES).map(|voice| voice.signal).collect();
            let particles = self.steam_audio_particles(&sources, snapshot.listener);
            let heard = particles.iter().filter(|p| p.heard).count();
            for particle in &particles {
                if eye.distance(render(particle.point)) > LABEL_RANGE { continue; }
                let Some(at) = project(particle.point) else { continue };
                // Estimated incident level, relative to the loudest selected source.
                // Apply live gains here, not in the position-keyed geometry cache.
                let index = usize::from(particle.source);
                let signal = signals.get(index).copied().unwrap_or(0.0);
                let gain = sources.get(index).map_or(0.0, |s| s.1);
                let db = 20.0 * (particle.energy * gain * signal).max(1e-9).log10();
                let strength = ((db + PARTICLE_RANGE_DB) / PARTICLE_RANGE_DB).clamp(0.0, 1.0);
                if strength <= 0.0 { continue; }
                if particle.heard {
                    painter.circle_filled(at, 1.2 + 3.8 * strength, rgb(SOURCE_SEARCH, 0.25 + 0.75 * strength));
                } else {
                    painter.circle_filled(at, 1.0 + strength, rgb(SOURCE_SEARCH, 0.12 + 0.25 * strength));
                }
            }
            PARTICLE_STATS.with(|stats| stats.set((sources.len(), particles.len(), heard)));
        }

        if mask & DEBUG_LABELS != 0 {
            for voice in &snapshot.voices {
                let test = voice.flags & STEAM_AUDIO_DEBUG_TEST != 0;
                if voice.gain < LEAST_LABEL_GAIN && !test { continue; }
                if eye.distance(render(voice.origin)) > LABEL_RANGE { continue; }
                // Lime: nothing in its way; red: all of it hidden; grey: no result yet.
                let marker = voice.occlusion.map_or(egui::Color32::GRAY, |open| {
                    let open = open.clamp(0.0, 1.0);
                    rgb(std::array::from_fn(|i| {
                        let blocked = f32::from(ROUTE_BLOCKED[i]);
                        let clear = f32::from(ROUTE_DIRECT[i]);
                        (blocked * (1.0 - open) + clear * open).round() as u8
                    }), 1.0)
                });
                // Pink is a rendering bearing, not a claimed clear ray through the scene.
                // Steam Audio can play the filtered main source AND a separate pathing field.
                let spatial = voice.flags & STEAM_AUDIO_DEBUG_STEAM != 0 && voice.flags & STEAM_AUDIO_DEBUG_MERGED == 0;
                let direct = voice.occlusion.map_or(1.0, |open| {
                    let open = open.clamp(0.0, 1.0);
                    open + (1.0 - open) * (voice.transmission.iter().sum::<f32>() / 3.0).clamp(0.0, 1.0)
                });
                let main = if spatial { PLAYBACK_MAIN } else { ROUTE_UNUSED };
                line(voice.origin, snapshot.listener, egui::Stroke::new(if test { 2.5 } else { 1.25 }, rgb(main, 0.2 + 0.65 * direct)));
                // This is an aggregate first-order SH bearing, not the position of a corner.
                let pathing = spatial && jka_audio::audio::steam_room::paths()
                    && snapshot.room.as_ref().is_some_and(|room| room.active && room.paths)
                    && voice.flags & STEAM_AUDIO_DEBUG_DIRECT != 0
                    && voice.flags & STEAM_AUDIO_DEBUG_PATHING != 0
                    && voice.occlusion.is_some_and(|open| open < 0.99);
                if let Some((dir, eq)) = voice.path_arrival.filter(|_| pathing) {
                    let level = ((eq[0] + eq[1] + eq[2]) / 3.0).clamp(0.0, 1.0);
                    let length = 48.0 + 160.0 * level.sqrt();
                    let tip = along(snapshot.listener, dir, length);
                    let pink = rgb(PLAYBACK_MAIN, 1.0);
                    glow(snapshot.listener, tip, PLAYBACK_MAIN, 0.95, 3.0);
                    if let Some(at) = project(tip) {
                        super::egui_theme::glow_text(&painter, at, egui::Align2::CENTER_BOTTOM,
                            &format!("pathing bearing | EQ L/M/H {:.0}/{:.0}/{:.0}%", eq[0] * 100.0, eq[1] * 100.0, eq[2] * 100.0), font.clone(), pink);
                    }
                }
                let Some(at) = project(voice.origin) else { continue };
                let stroke = egui::Stroke::new(2.5, marker);
                painter.circle_stroke(at, if test { 10.0 } else { 6.0 }, stroke);
                painter.line_segment([at + egui::vec2(-9.0, 0.0), at + egui::vec2(9.0, 0.0)], stroke);
                painter.line_segment([at + egui::vec2(0.0, -9.0), at + egui::vec2(0.0, 9.0)], stroke);

                let distance = voice.origin.iter().zip(snapshot.listener).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
                let walls = match voice.occlusion {
                    Some(open) => format!(
                        "visibility {:.0}% | transmission L/M/H {:.0}/{:.0}/{:.0}%",
                        open * 100.0, voice.transmission[0] * 100.0,
                        voice.transmission[1] * 100.0, voice.transmission[2] * 100.0,
                    ),
                    None => "occlusion/transmission: no result yet".to_owned(),
                };
                let mut route = Vec::new();
                let warn = if voice.flags & STEAM_AUDIO_DEBUG_STEAM == 0 {
                    route.push("stock mixer: no Steam processing");
                    true
                } else if voice.flags & STEAM_AUDIO_DEBUG_MERGED != 0 {
                    route.push("merged loop: no single acoustic origin");
                    true
                } else {
                    route.push(if voice.flags & STEAM_AUDIO_DEBUG_HRTF != 0 { "HRTF" } else { "panned" });
                    if voice.flags & STEAM_AUDIO_DEBUG_DIRECT != 0 {
                        route.push(if voice.flags & STEAM_AUDIO_DEBUG_OWN != 0 { "own echo" } else { "room echo" });
                    }
                    if pathing { route.push("pathing result"); }
                    false
                };
                if voice.flags & STEAM_AUDIO_DEBUG_LOOP != 0 { route.push("loop"); }
                let name = voice.name.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
                let lines = [
                    name,
                    format!("{:.1} m  vol {:.0}%  {walls}", distance / UNITS_PER_METER, voice.gain * 100.0),
                    route.join(", "),
                ];
                let color = if warn { egui::Color32::from_rgb(255, 225, 80) } else { egui::Color32::WHITE };
                let mut y = at.y - 8.0 - line_height * lines.len() as f32;
                for text in &lines {
                    super::egui_theme::glow_text(&painter, egui::pos2(at.x, y), egui::Align2::CENTER_TOP, text, font.clone(), color);
                    y += line_height;
                }
            }
        }

        if mask & DEBUG_PANEL != 0 {
            let aim = self.steam_audio_aim_cached();
            let white = egui::Color32::WHITE;
            let yellow = egui::Color32::from_rgb(255, 225, 80);
            let red = egui::Color32::from_rgb(255, 110, 80);
            let mut lines: Vec<(String, egui::Color32)> = self.audio_layer_status_lines(info);
            lines.push(("Steam Audio | SDK results vs host geometry previews".to_owned(), white));
            if mask & DEBUG_LABELS != 0 {
                lines.push(("2 Playback: pink main bearing / thick pink aggregate pathing bearing (not ray paths)".to_owned(), rgb(PLAYBACK_MAIN, 1.0)));
                lines.push(("  Source marker: lime visible, red occluded, gray no result; transmission is separate".to_owned(), white));
            }
            if mask & DEBUG_PATHS != 0 {
                lines.push(("4 SDK probe visibility tests: lime clear / red blocked. Yellow: validated EAL routes.".to_owned(), rgb(ROUTE_DIRECT, 1.0)));
            }
            if mask & DEBUG_RAYS != 0 {
                lines.push((format!("8 Host listener preview: {} rays, up to {} bounces, {} (not SDK rays)", RAY_COUNT,
                    jka_audio::audio::steam_room::bounces().clamp(1, RAY_BOUNCES),
                    if steam_material_colors() { "material colors" } else { "violet" }), rgb(LISTENER_LATEST, 1.0)));
            }
            if mask & DEBUG_PROBES != 0 {
                lines.push(("32 Baked probes: dark violet points. Yellow rings: EAL-guided probes.".to_owned(), rgb(LISTENER_RETAINED, 1.0)));
            }
            if mask & (DEBUG_RAYS | DEBUG_PARTICLES) != 0 {
                lines.push(("Host previews use static mesh only; not live SDK simulation or moving brush geometry".to_owned(), yellow));
            }
            match info {
                Some(info) if info.steam_audio_enabled => {
                    lines.push((format!(
                        "Steam Audio: HRTF {} ({} voices){}",
                        if info.steam_audio_binaural_active { "on" } else { "off" },
                        info.steam_audio_hrtf_voice_count,
                        info.steam_audio_hrtf_error.as_deref().map(|e| format!("  error: {e}")).unwrap_or_default(),
                    ), white));
                    lines.push((format!(
                        "walls: {} | {} sources, {:.2} ms, {} updates | scene {} tris",
                        if info.steam_audio_environmental_active { "volumetric occlusion + transmission" } else { "off" },
                        info.steam_audio_environment_voice_count,
                        info.steam_audio_environment_last_ms,
                        info.steam_audio_environment_updates,
                        info.steam_audio_scene_triangles,
                    ), if info.steam_audio_environmental_active { white } else { yellow }));
                    if let Some(error) = &info.steam_audio_environmental_error {
                        lines.push((format!("  walls error: {error}"), red));
                    }
                    // Past full scale the final mix is cut off: heard as crackle.
                    let peak_db = 20.0 * info.peak_before_limiter.max(1e-6).log10();
                    lines.push((format!("master: peak {peak_db:+.1} dBFS, {} samples clipped so far", info.overload_samples),
                        if info.overload_samples > 0 { red } else { white }));
                }
                _ => lines.push(("Steam Audio: off (s_positionalAudio)".to_owned(), yellow)),
            }
            match &snapshot.room {
                Some(room) if room.active => {
                    lines.push((format!(
                        "SDK reflections {}: {} rays, {} bounces, pass {:.1} ms, {} passes, {} thread(s)",
                        if room.reflections { "on" } else { "OFF" }, room.rays, room.bounces, room.pass_ms, room.passes, room.threads,
                    ), if room.reflections { white } else { yellow }));
                    lines.push((format!("Per-source reflection slots: {}/{} (s_steamAudioSources)", room.slots_used, room.slots), white));
                    if let Some([low, mid, high]) = room.authored_rt60 {
                        lines.push((format!("EAL room RT60: {low:.2}/{mid:.2}/{high:.2} s (parametric)"), white));
                    } else if room.reflections {
                        if room.echo && room.echo_state == 2 {
                            lines.push((format!("echo: precalculated (s_steamAudioEcho 1), looked up at {} probes", room.echo_probes), white));
                        } else {
                            if room.settled_passes < 4 {
                                let why = match room.reset_reason { 2 => "a door or lift moved", 1 => "the listener moved", _ => "just started" };
                                lines.push((format!("echo: live, starting over ({why}), {} passes settled", room.settled_passes), yellow));
                            } else {
                                lines.push((format!("echo: live, settled over {} passes", room.settled_passes), white));
                            }
                            if room.echo {
                                match room.echo_state {
                                    1 => lines.push((format!("  precalculated echo being worked out: {}%", room.echo_progress), yellow)),
                                    3 => lines.push(("  the precalculated echo could not be worked out".to_owned(), red)),
                                    _ => lines.push(("  precalculated echo: waiting for the paths bake".to_owned(), yellow)),
                                }
                            }
                        }
                    }
                    if room.dsp_errors > 0 {
                        lines.push((format!("DSP errors on the audio thread: {}", room.dsp_errors), red));
                    }
                    let guided_probes = self.steam_audio_bake.as_ref().map_or(0, |bake| bake.guided_probe_count);
                    lines.push((format!("EAL routes: {} | EAL-guided baked probes: {guided_probes}", room.authored_paths), white));
                    if room.probes == 0 {
                        let why = match (self.steam_audio_bake_progress, &self.steam_audio_bake_error) {
                            (Some(progress), _) => format!("paths: waiting for the bake ({:.0}%)", progress * 100.0),
                            (None, Some(error)) => format!("paths: none, the bake failed: {error}"),
                            (None, None) => "paths: no baked probes for this level".to_owned(),
                        };
                        lines.push((why, yellow));
                    } else {
                        lines.push((format!(
                            "paths {}: {} probes; {} sounds looked up, {} found a way{}",
                            if room.paths { "on" } else { "OFF" }, room.probes, room.path_sources, room.paths_found,
                            if self.steam_audio_bake.as_ref().is_some_and(|bake| bake.probe_spacing_m > 0.0) {
                                format!(", probes {:.1} m apart", self.steam_audio_bake.as_ref().map_or(0.0, |bake| bake.probe_spacing_m))
                            } else { String::new() },
                        ), if room.paths { white } else { yellow }));
                    }
                    if let Some(error) = &room.error { lines.push((format!("room error: {error}"), red)); }
                }
                Some(_) => lines.push(("room: starting".to_owned(), yellow)),
                None => lines.push((
                    snapshot.room_error.as_ref().map_or_else(|| "room: not running (needs s_steamAudioEnvironmental 1 and a level)".to_owned(), |e| format!("room: failed: {e}")),
                    if snapshot.room_error.is_some() { red } else { yellow },
                )),
            }
            lines.push((format!("doors and other brush models: {} in the scene, {} placed by the game this frame", snapshot.movers_total, snapshot.movers_placed), white));
            if mask & DEBUG_PARTICLES != 0 {
                let (sources, hits, heard) = PARTICLE_STATS.with(std::cell::Cell::get);
                lines.push((format!("64 Host source preview: {sources} sources x {PARTICLE_RAYS} rays, up to {PARTICLE_BOUNCES} bounces; {hits} hits, {heard} listener-visible"), rgb(SOURCE_SEARCH, 1.0)));
                lines.push(("  Blue preview dots: estimated incident energy (size/brightness); bright = listener-visible, dim = blocked".to_owned(), rgb(SOURCE_SEARCH, 1.0)));
            }
            let merged = snapshot.voices.iter().filter(|v| v.flags & STEAM_AUDIO_DEBUG_MERGED != 0).count();
            let stock = snapshot.voices.iter().filter(|v| v.flags & STEAM_AUDIO_DEBUG_STEAM == 0).count();
            lines.push((format!("sounds {}: {merged} merged loops without walls, {stock} on the stock mixer", snapshot.voices.len()),
                if merged + stock > 0 { yellow } else { white }));
            match &aim {
                Some(hit) => {
                    let (jka, steam) = crate::steam_audio::material_debug_names(hit.material, hit.flags);
                    let source = if hit.flags & crate::steam_audio::ACOUSTIC_MATERIAL_BY_TABLE != 0 {
                        "by steamaudio/materials.txt"
                    } else if hit.flags & jka_assets::bsp::ACOUSTIC_SKY != 0 {
                        "sky surface"
                    } else {
                        "by the BSP surface flags"
                    };
                    lines.push((format!("wall: {jka} -> {steam} ({source}), {:.1} m", hit.distance / UNITS_PER_METER), white));
                }
                None => lines.push(("wall: none under the crosshair".to_owned(), white)),
            }

            let mut y = 120.0;
            for (text, color) in &lines {
                super::egui_theme::glow_text(&painter, egui::pos2(8.0, y), egui::Align2::LEFT_TOP, text, font.clone(), *color);
                y += line_height;
            }
            // Level meters, -60..0 dB of full scale.
            if let Some(room) = &snapshot.room {
                let mut levels = LEVELS.lock().unwrap_or_else(|error| error.into_inner());
                if let Some(db) = room.direct_db { levels.0 += (db - levels.0) * LEVEL_SMOOTH; }
                if let Some(db) = room.reverb_db { levels.1 += (db - levels.1) * LEVEL_SMOOTH; }
                for (label, db, color, extra) in [
                    ("direct", levels.0, rgb(PLAYBACK_MAIN, 1.0), String::new()),
                    ("reverb", levels.1, egui::Color32::from_rgb(102, 153, 255), format!("(s_steamAudioReverb {:.2})", room.reverb_gain)),
                ] {
                    super::egui_theme::glow_text(&painter, egui::pos2(8.0, y), egui::Align2::LEFT_TOP, &format!("{label} {db:4.0} dB"), font.clone(), white);
                    let bar = egui::Rect::from_min_size(egui::pos2(110.0, y + 2.0), egui::vec2(120.0, line_height - 4.0));
                    painter.rect_filled(bar, 0.0, egui::Color32::from_black_alpha(128));
                    let fill = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
                    painter.rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * fill, bar.height())), 0.0, color);
                    if !extra.is_empty() {
                        super::egui_theme::glow_text(&painter, egui::pos2(240.0, y), egui::Align2::LEFT_TOP, &extra, font.clone(), white);
                    }
                    y += line_height;
                }
            }
            if steam_material_colors() {
                y += 4.0;
                for (i, name) in crate::steam_audio::STEAM_MATERIAL_NAMES.iter().enumerate() {
                    let at = egui::pos2(8.0 + (i % 4) as f32 * 72.0, y + (i / 4) as f32 * line_height);
                    super::egui_theme::glow_text(&painter, at, egui::Align2::LEFT_TOP, name, font.clone(), rgb(MATERIAL_COLORS[i], 1.0));
                }
            }
        }
    }
}

impl App {
    /// Shared positional debug overlay for EAX, EchoField, Vercidium, and Vanilla.
    fn egui_echofield_debug(&self, ui: &mut egui::Ui, mask: u8, (width, height): (u32, u32), snapshot: &AudioDebugSnapshot, info: Option<&AudioInfo>) {
        let pixels_per_point = ui.ctx().pixels_per_point().max(0.001);
        let painter = ui.painter().clone();
        let camera = &self.camera;
        let eye = camera.position;
        let forward = camera.forward();
        let render = |p: [f32; 3]| glam::Vec3::from_array(crate::scene::render_position(p));
        let projection = DebugProjection { camera, width, height, pixels_per_point, eye, forward };
        let to_screen = |point: glam::Vec3| projection.to_screen(point);
        let project = |origin: [f32; 3]| to_screen(render(origin));
        let line = |from: [f32; 3], to: [f32; 3], stroke: egui::Stroke| projection.line(&painter, from, to, stroke);
        let font = egui::FontId::monospace(11.0);
        let line_height = 13.0;
        let white = egui::Color32::WHITE;
        let yellow = egui::Color32::from_rgb(255, 225, 80);
        let red = egui::Color32::from_rgb(255, 110, 80);
        let cyan = egui::Color32::from_rgb(64, 224, 255);
        let soundscape_color = rgb_color(SOURCE_SEARCH);
        let rgb = |c: [u8; 3], alpha: f32| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8);
        let reverb_engine = matches!(snapshot.engine, AudioDebugEngine::Eal | AudioDebugEngine::Echofield | AudioDebugEngine::Vercidium | AudioDebugEngine::Sauerract);
        let short = |name: &str| name.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
        // The presenter retains the parsed map even when EAL is disabled. Gate
        // authored geometry on the data-source switch AND the running consumer.
        let eal_map = (self.audio.acoustic_data_eal && reverb_engine && snapshot.engine != AudioDebugEngine::Sauerract)
            .then(|| self.game_session.as_ref().and_then(|session| session.sound_presenter.as_ref()).and_then(|sound| sound.eal_map()))
            .flatten();
        // Vercidium uses the authored listener room and its own obstruction filters.
        let show_eal_obstructions = !matches!(snapshot.engine, AudioDebugEngine::Vercidium | AudioDebugEngine::Sauerract);

        let native = snapshot.eal.as_deref();
        let echo = snapshot.echo.as_deref().filter(|_| snapshot.engine == AudioDebugEngine::Echofield);
        let vercidium = (snapshot.engine == AudioDebugEngine::Vercidium)
            .then(jka_audio::eal_worker::vercidium_debug)
            .flatten();
        let now = ui.input(|input| input.time);
        // -60..0 dB as 0..1.
        let norm = |amp: f32| ((20.0 * amp.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
        let (room_level, heard) = live_levels(snapshot, native, echo, now);
        // Pulses running along a path toward the ears, as many and as bright
        // as the level that travels it.
        let pulses = |points: &[[f32; 3]], level: f32, color: egui::Color32| {
            let strength = norm(level);
            if strength <= 0.0 { return; }
            const SPACING: f32 = 48.0;
            const SPEED: f64 = 480.0;
            let phase = ((now * SPEED) % f64::from(SPACING)) as f32;
            for pair in points.windows(2) {
                let d = sub(pair[1], pair[0]);
                let length = dot(d, d).sqrt();
                if length < 1.0 { continue; }
                let dir = d.map(|c| c / length);
                let mut t = phase;
                for _ in 0..256 {
                    if t >= length { break; }
                    let point = along(pair[0], dir, t);
                    if eye.distance(render(point)) <= LABEL_RANGE {
                        if let Some(at) = project(point) {
                            painter.circle_filled(at, 1.0 + 3.5 * strength, color.gamma_multiply(0.25 + 0.75 * strength));
                        }
                    }
                    t += SPACING;
                }
            }
        };

        // Sauerract's original voxel colors and A* passability, projected using the existing overlay.
        if let Some(grid) = snapshot.sauerract.as_deref().filter(|_| snapshot.engine == AudioDebugEngine::Sauerract) {
            if mask & DEBUG_PROBES != 0 {
                let h = grid.cell_size * 0.5;
                for cell in &grid.cells {
                    let color = egui::Color32::from_rgba_unmultiplied(
                        ((if cell.boundary != 0 { 255.0 } else { 80.0 }) + cell.near_wall * 80.0).clamp(0.0, 255.0) as u8,
                        (90.0 + cell.outdoor * 150.0).clamp(0.0, 255.0) as u8,
                        (220.0 - cell.outdoor * 130.0).clamp(0.0, 255.0) as u8, 110);
                    let corners: [[f32;3];8] = std::array::from_fn(|i| std::array::from_fn(|a| cell.center[a] + if i & (1<<a) != 0 {h} else {-h}));
                    for i in 0..8 { for axis in 0..3 { if i & (1<<axis) == 0 {line(corners[i], corners[i | (1<<axis)], egui::Stroke::new(1.0,color));} } }
                }
            }
            if mask & DEBUG_RAYS != 0 {
                let h=grid.astar_size*0.5;
                for cell in &grid.astar_cells {
                    let [x,y,z]=cell.center;
                    let p=[[x-h,y-h,z],[x+h,y-h,z],[x+h,y+h,z],[x-h,y+h,z]];
                    let color=if cell.boundary!=0 {egui::Color32::from_rgba_unmultiplied(255,48,48,190)} else {egui::Color32::from_rgba_unmultiplied(255,255,255,80)};
                    for i in 0..4 {line(p[i],p[(i+1)%4],egui::Stroke::new(1.0,color));}
                }
            }
            if mask & DEBUG_PATHS != 0 {
                for path in &grid.paths {
                    for pair in path.windows(2) {line(pair[0],pair[1],egui::Stroke::new(3.0,egui::Color32::from_rgb(48,128,255)));}
                }
            }
        }

        // EAL zones as the .eal defines them: every cell of its tree of split
        // planes drawn as the shape it covers, near the listener. A face
        // between two zones is a wall of the obstacle table: filled in the
        // zone's colour (brighter while its reverb rings). A split inside one
        // zone is a faint line. Each zone is labelled with what the table
        // gives a sound in it heard from the listener's zone; diffraction
        // boxes are drawn as boxes.
        if mask & DEBUG_PATHS != 0 {
            if let Some(map) = eal_map {
                let cells = eal_cells(map);
                let here = map.environment_at_jka(snapshot.listener);
                let (here_zone, here_cell) = (here.map(|zone| zone.environment), here.map(|zone| zone.zone_index));
                let live = native.filter(|eal| snapshot.engine == AudioDebugEngine::Eal && eal.echo_mode == 0);
                let ringing = |preset: i32| live.and_then(|eal| eal.rooms.iter().position(|room| room.active != 0 && room.environment == preset))
                    .map_or(0.0, |slot| norm(room_level[slot]));
                let center = snapshot.listener;
                let fade = |p: [f32; 3]| (1.0 - dot(sub(p, center), sub(p, center)).sqrt() / EAL_VIEW_RANGE).clamp(0.0, 1.0);
                let mut labels: std::collections::HashMap<i32, ([f32; 3], f32)> = std::collections::HashMap::new();
                for cell in cells.iter() {
                    let base = if cell.zone < -1 { [150, 150, 150] } else { zone_rgb(i64::from(cell.preset)) };
                    let mine = here_cell == Some(cell.cell);
                    let glow = ringing(cell.preset);
                    let mut sum = [0.0f32; 3];
                    let mut count = 0.0f32;
                    for face in &cell.faces {
                        let polygon = clip_to_box(&face.points, center, EAL_VIEW_RANGE);
                        if polygon.len() < 3 { continue; }
                        let middle = polygon.iter().fold([0.0; 3], |acc, p| [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]])
                            .map(|c| c / polygon.len() as f32);
                        for p in &polygon { for c in 0..3 { sum[c] += p[c]; } count += 1.0; }
                        let across = map.environment_at_jka(along(middle, face.outward, 4.0)).map(|zone| zone.environment);
                        let wall = across != Some(cell.zone);
                        let alpha = fade(middle);
                        if alpha <= 0.0 { continue; }
                        if wall {
                            let fill = (if mine { 0.16 } else { 0.07 } + 0.25 * glow) * alpha;
                            let screen: Option<Vec<egui::Pos2>> = polygon.iter().map(|&p| {
                                let point = render(p);
                                ((point - eye).dot(forward) >= NEAR_CLIP).then(|| to_screen(point)).flatten()
                            }).collect();
                            if let Some(screen) = screen {
                                painter.add(egui::Shape::convex_polygon(screen, rgb(base, fill), egui::Stroke::NONE));
                            }
                        }
                        let stroke = if wall {
                            egui::Stroke::new(if mine { 2.5 } else { 1.8 }, rgb(base, (0.35 + 0.45 * glow + if mine { 0.2 } else { 0.0 }) * alpha + 0.1))
                        } else {
                            egui::Stroke::new(1.0, rgb(base, 0.18 * alpha))
                        };
                        for k in 0..polygon.len() { line(polygon[k], polygon[(k + 1) % polygon.len()], stroke); }
                    }
                    if count > 0.0 {
                        let middle = sum.map(|c| c / count);
                        let distance = dot(sub(middle, center), sub(middle, center));
                        let entry = labels.entry(cell.zone).or_insert((middle, f32::MAX));
                        if mine { *entry = (middle, -1.0); } else if distance < entry.1 { *entry = (middle, distance); }
                    }
                }
                for (zone, (middle, _)) in labels {
                    let Some(at) = project(middle) else { continue };
                    let preset = map.zone_preset(zone);
                    let name = if zone < -1 { "no zone".to_owned() } else {
                        format!("zone {zone}: {}", map.preset_by_id(preset).map_or("?", |preset| preset.name.as_str()))
                    };
                    let table = if Some(zone) == here_zone {
                        " (you are here)".to_owned()
                    } else if show_eal_obstructions {
                        match here_zone.and_then(|from| map.obstacle_between(from, zone)) {
                            Some((_, obstacle)) if obstacle.level_mb != 0 => format!(" - authored table: {} {:+.1} dB",
                                if obstacle.obstructs { "obstructed" } else { "occluded" }, mb_db(obstacle.level_mb)),
                            Some(_) => " - authored table: no obstruction".to_owned(),
                            None => String::new(),
                        }
                    } else {
                        String::new()
                    };
                    let color = if zone < -1 { rgb_color([150, 150, 150]) } else { rgb_color(zone_rgb(i64::from(preset))) };
                    super::egui_theme::glow_text(&painter, at, egui::Align2::CENTER_CENTER, &format!("{name}{table}"), font.clone(), color);
                }
                for diffraction in &map.diffraction_boxes {
                    let (lo, hi) = (diffraction.mins, diffraction.maxs);
                    let middle: [f32; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
                    let alpha = fade(middle);
                    if alpha <= 0.0 { continue; }
                    let color = rgb_color(AUTHORED_FEATURE);
                    let stroke = egui::Stroke::new(1.5, color.gamma_multiply(0.3 + 0.7 * alpha));
                    let corner = |k: usize| [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }];
                    for k in 0..8 {
                        for bit in [1, 2, 4] {
                            if k & bit == 0 { line(corner(k), corner(k | bit), stroke); }
                        }
                    }
                    if let Some(at) = project(middle) {
                        super::egui_theme::glow_text(&painter, at, egui::Align2::CENTER_CENTER, &format!("diffraction box (zone {})", diffraction.zone), font.clone(), color);
                    }
                }
            }
        }

        let preset_name = |environment: i32| -> String {
            eal_map.and_then(|map| map.preset_by_id(environment)).map_or_else(|| format!("preset {environment}"), |preset| preset.name.clone())
        };
        // Authored apertures come from the shared map, not the EAX worker's
        // bounded debug result. Live panning is an EAX-only annotation.
        if mask & DEBUG_PATHS != 0 {
            if let Some(map) = eal_map {
                let live = native.filter(|eal| snapshot.engine == AudioDebugEngine::Eal && eal.echo_mode == 0);
                for opening in &map.apertures {
                    let middle: [f32; 3] = std::array::from_fn(|i| (opening.a[i] + opening.b[i]) * 0.5);
                    if eye.distance(render(middle)) > LABEL_RANGE { continue; }
                    let lit_slot = live.and_then(|eal| eal.rooms.iter().position(|room| room.active != 0 && room.has_aperture != 0
                        && room.environment == opening.preset
                        && (0..3).map(|i| (room.aperture[i] - middle[i]).powi(2)).sum::<f32>() < 1.0));
                    let level = lit_slot.map_or(0.0, |slot| norm(room_level[slot]));
                    let color = rgb_color(AUTHORED_FEATURE);
                    line(opening.a, opening.b, egui::Stroke::new(2.5, color));
                    for end in [opening.a, opening.b] {
                        line(end, [end[0], end[1], end[2] + 48.0], egui::Stroke::new(1.5, color.gamma_multiply(0.7)));
                    }
                    if let Some(slot) = lit_slot {
                        let live_color = rgb_color(zone_rgb(i64::from(opening.preset)));
                        line(opening.a, opening.b, egui::Stroke::new(3.0 + 9.0 * level, live_color.gamma_multiply(0.45 + 0.55 * level)));
                        pulses(&[middle, snapshot.listener], room_level[slot], live_color);
                    }
                    if let Some(at) = project(middle) {
                        let text = format!("EAL aperture into {}{}", preset_name(opening.preset), if lit_slot.is_some() { " (EAX reverb panned here)" } else { "" });
                        super::egui_theme::glow_text(&painter, at + egui::vec2(0.0, -4.0), egui::Align2::CENTER_BOTTOM, &text, font.clone(), color);
                    }
                }
                if let Some(eal) = live {
                    for room in eal.rooms.iter().filter(|room| room.active != 0 && room.has_aperture != 0 && room.primary == 0) {
                        let color = rgb_color(zone_rgb(i64::from(room.environment)));
                        line(snapshot.listener, room.aperture, egui::Stroke::new(1.5, color.gamma_multiply(0.5)));
                    }
                }
            }
            // The reverb of the room the listener is in, ringing round him:
            // rings on the floor as strong as its live level.
            if reverb_engine {
                let (level, color) = match (native.filter(|eal| eal.echo_mode == 0), echo) {
                    (Some(eal), _) => eal.rooms.iter().position(|room| room.primary != 0)
                        .map_or((0.0, cyan), |slot| (room_level[slot], rgb_color(zone_rgb(i64::from(eal.rooms[slot].environment))))),
                    (None, Some(_)) => (room_level.iter().copied().fold(0.0, f32::max), cyan),
                    _ => (0.0, cyan),
                };
                let strength = norm(level);
                if strength > 0.0 {
                    let z = snapshot.listener[2] - EAL_ZONE_DROP;
                    for ring in 0..3 {
                        let radius = ((now * 160.0 + f64::from(ring) * 128.0) % 384.0) as f32 + 16.0;
                        let fade = 1.0 - radius / 400.0;
                        let stroke = egui::Stroke::new(2.0, color.gamma_multiply(strength * fade));
                        let point = |k: usize| {
                            let a = k as f32 / 48.0 * std::f32::consts::TAU;
                            [snapshot.listener[0] + radius * a.cos(), snapshot.listener[1] + radius * a.sin(), z]
                        };
                        for k in 0..48 { line(point(k), point(k + 1), stroke); }
                    }
                }
            }
        }

        // Draw the recorded origins, not the camera's current position. EAP
        // samples accumulate over worker ticks and can span listener motion.
        if let Some(echo) = echo {
            let materials = eap_material_colors();
            let draw_probe = |probe: &jka_audio::EchoDebugProbe, layer_color: [u8; 3], alpha: f32, width: f32| {
                let mut from = probe.origin;
                for tap in &probe.hits {
                    let color = if materials { echo_material(tap.material).1 } else { layer_color };
                    let strength = tap.energy.clamp(0., 1.).sqrt();
                    let mut start = from;
                    if tap.order == 1 {
                        let d = sub(tap.position, from);
                        let length = dot(d, d).sqrt();
                        if length > 1e-3 { start = along(from, d.map(|c| c / length), RAY_SKIP.min(length * 0.5)); }
                    }
                    line(start, tap.position, egui::Stroke::new(width, rgb(color, alpha * (0.5 + 0.5 * strength))));
                    if let Some(at) = project(tap.position) { painter.circle_filled(at, 1.5 + 2.0 * strength, rgb(color, alpha)); }
                    from = tap.position;
                }
                if let Some(end) = probe.escaped_to {
                    // An escape has no material; retain the profiling layer's colour.
                    line(from, end, egui::Stroke::new(width * 0.7, rgb(layer_color, alpha * 0.45)));
                }
            };
            let show_batch = mask & DEBUG_RAYS != 0;
            // The last batch is already part of one of these two buffers, even
            // on the tick that completes a scan. Give each probe exactly one
            // visual layer when both debug bits are enabled.
            let older = |probe: &&jka_audio::EchoDebugProbe| !show_batch || probe.tick != echo.last_probe_tick;
            if mask & DEBUG_PROBES != 0 {
                for probe in echo.completed_probes.iter().filter(older) { draw_probe(probe, LISTENER_RETAINED, 0.65, 1.25); }
                for probe in echo.accumulating_probes.iter().filter(older) { draw_probe(probe, LISTENER_ACCUMULATING, 0.85, 1.5); }
            }
            if show_batch {
                for probe in echo.completed_probes.iter().chain(&echo.accumulating_probes)
                    .filter(|p| p.tick == echo.last_probe_tick) { draw_probe(probe, LISTENER_LATEST, 1.0, 2.0); }
            }
        }
        if mask & DEBUG_PATHS != 0 {
            if let Some(echo) = echo {
                for voice in &echo.voices {
                    // Actual source ray chains, independent of the OpenAL voice budget.
                    for ray in voice.rays.iter() {
                        let Some(&origin) = ray.points.first() else { continue };
                        if eye.distance(render(origin)) > LABEL_RANGE { continue; }
                        let color = if ray.guided { SOURCE_GUIDED } else { SOURCE_SEARCH };
                        for (i, pair) in ray.points.windows(2).enumerate() {
                            let alpha = if ray.escaped && i + 2 == ray.points.len() { 0.15 } else { 0.35 };
                            line(pair[0], pair[1], egui::Stroke::new(1.0, rgb(color, alpha)));
                        }
                    }
                    let peak = voice.contributions.first().map_or(1.0, |path| path.weight).max(1e-12);
                    // Each chain ends at the listener position used by the solver.
                    for path in voice.contributions.iter().rev() {
                        let Some(&origin) = path.route.first() else { continue };
                        if eye.distance(render(origin)) > LABEL_RANGE { continue; }
                        let strength = (path.weight / peak).sqrt().clamp(0.0, 1.0) as f32;
                        let base = if path.contributes_direction { ROUTE_DIRECT } else { ROUTE_UNUSED };
                        let color = if path.is_direct { rgb(ROUTE_DIRECT, 1.0) } else { rgb(base, 1.0).gamma_multiply(0.18 + 0.82 * strength) };
                        let stroke = egui::Stroke::new(0.6 + 1.8 * strength, color);
                        for pair in path.route.windows(2) {
                            line(pair[0], pair[1], stroke);
                        }
                        for &point in path.route.iter().skip(1).take(path.route.len().saturating_sub(2)) {
                            if let Some(at) = project(point) { painter.circle_filled(at, 1.0 + 2.0 * strength, color); }
                        }
                        if path.selected_route && path.route.len() >= 3 {
                            if let Some(at) = project(path.route[path.route.len() - 2]) {
                                let metres = path.weight.sqrt().recip();
                                let relative = 100.0 * path.weight / peak;
                                super::egui_theme::glow_text(&painter, at, egui::Align2::LEFT_BOTTOM,
                                    &format!("{metres:.1} m | {relative:.0}% of strongest"), font.clone(), color);
                            }
                        }
                    }
                }
            }
        }
        // The open-sky estimate belongs to the listener profiler, not the source rays.
        if mask & (DEBUG_RAYS | DEBUG_PROBES) != 0 {
            if let Some(echo) = echo.filter(|echo| echo.wind_exposure > 0.0) {
                let sky = rgb(LISTENER_ACCUMULATING, 1.0);
                let tip = along(echo.listener, echo.open_sky, 160.0);
                line(echo.listener, tip, egui::Stroke::new(3.0, sky.gamma_multiply(0.85)));
                if let Some(at) = project(tip) {
                    super::egui_theme::glow_text(&painter, at, egui::Align2::CENTER_BOTTOM, &format!("most open sky ({:.0}% open)", echo.wind_exposure * 100.0), font.clone(), sky);
                }
            }
        }

        // Vercidium's independent preview scan supplies only hit positions
        // and normals. These marks are not the actual propagation paths.
        if let Some(debug) = vercidium.as_deref() {
            let draw_hits = |hits: &[([f32; 3], [f32; 3])], color: [u8; 3], alpha: f32, width: f32| {
                let color = rgb(color, alpha);
                for &(point, normal) in hits {
                    if !debug.contains_bounce(point) || !(0.99..=1.01).contains(&dot(normal, normal)) { continue; }
                    if eye.distance(render(point)) > LABEL_RANGE { continue; }
                    line(point, along(point, normal, 8.0), egui::Stroke::new(width, color));
                    if let Some(at) = project(point) { painter.circle_filled(at, 1.0 + width, color); }
                }
            };
            if mask & DEBUG_PROBES != 0 {
                draw_hits(&debug.listener.history_bounces, LISTENER_RETAINED, 0.65, 1.0);
                if mask & DEBUG_RAYS == 0 { draw_hits(&debug.listener.bounces, LISTENER_ACCUMULATING, 0.85, 1.5); }
            }
            if mask & DEBUG_RAYS != 0 {
                draw_hits(&debug.listener.bounces, LISTENER_LATEST, 1.0, 2.0);
            }
            if mask & DEBUG_PATHS != 0 {
                for emitter in &debug.sources {
                    if eye.distance(render(emitter.origin)) > LABEL_RANGE { continue; }
                    draw_hits(&emitter.history_bounces, SOURCE_SEARCH, 0.55, 1.0);
                    // Bright raw source preview hits, not accepted or weighted paths.
                    draw_hits(&emitter.bounces, SOURCE_SEARCH, 1.0, 2.0);
                }
            }
            if mask & DEBUG_LABELS != 0 {
                // SDK position error is a diagnostic, not a playback direction.
                for emitter in std::iter::once(&debug.listener).chain(debug.sources.iter()) {
                    let off = sub(emitter.sdk_origin, emitter.origin);
                    if dot(off, off) <= 4.0 && emitter.within_world { continue; }
                    let color = if emitter.within_world { yellow } else { red };
                    line(emitter.origin, emitter.sdk_origin, egui::Stroke::new(1.5, color));
                    if let Some(at) = project(emitter.sdk_origin) {
                        let stroke = egui::Stroke::new(2.0, color);
                        painter.line_segment([at + egui::vec2(-5.0, -5.0), at + egui::vec2(5.0, 5.0)], stroke);
                        painter.line_segment([at + egui::vec2(-5.0, 5.0), at + egui::vec2(5.0, -5.0)], stroke);
                    }
                }
            }
        }

        if mask & DEBUG_LABELS != 0 {
            let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width as f32 / pixels_per_point, height as f32 / pixels_per_point));
            let mut offscreen_label_y = viewport.top() + 24.0;
            for (voice_index, voice) in snapshot.voices.iter().enumerate() {
                let test = voice.flags & STEAM_AUDIO_DEBUG_TEST != 0;
                let looping = voice.flags & STEAM_AUDIO_DEBUG_LOOP != 0;
                if voice.gain < LEAST_LABEL_GAIN && !test { continue; }
                if eye.distance(render(voice.origin)) > LABEL_RANGE { continue; }
                // What the native scene did with it in its latest block.
                let result = native.and_then(|eal| eal.voices.iter().find(|result| result.id != 0 && result.id == voice.eal_id));
                let traced = echo.and_then(|echo| echo.voices.iter().find(|traced| traced.id != 0 && traced.id == voice.eal_id));
                // Cyan: OpenAL Soft renders it with the reverb; yellow: its
                // source is still pre-rolling (dry); red: the reverb has no
                // source for it; white: no reverb engine, OpenJK panning.
                let (marker, route) = match voice.eal_source {
                    Some(true) if snapshot.engine == AudioDebugEngine::Vercidium => (rgb_color(PLAYBACK_MAIN), "OpenAL playback at source; filtered + reverb"),
                    Some(true) => (cyan, "OpenAL source, reverb"),
                    Some(false) => (yellow, "OpenAL source pre-rolling: dry"),
                    None if reverb_engine && looping => (red, "merged loop: dry, no reverb"),
                    None if reverb_engine => (red, "no OpenAL source free: dry"),
                    None => (white, "panned (OpenJK mixer)"),
                };
                // What it plays right now (-60..0 dB): the line and a ring
                // round the marker swell with it, so they follow the music.
                let signal_db = 20.0 * voice.signal.max(1e-6).log10();
                let live = ((signal_db + 60.0) / 60.0).clamp(0.0, 1.0);
                // Dimmer the more the walls between the zones take (direct
                // path, obstruction and occlusion together, -30..0 dB).
                let taken = result.map_or(0.0, |result| mb_db(result.direct_mb.min(0) + result.obstruction_mb + result.occlusion_mb));
                let open = ((taken + 30.0) / 30.0).clamp(0.15, 1.0);
                if snapshot.engine != AudioDebugEngine::Vercidium {
                    let via = result.filter(|result| result.diffracted != 0).map(|result| result.virtual_position)
                        .or_else(|| traced.and_then(|traced| traced.heard_from));
                    // A straight origin-to-listener line is only the playback
                    // bearing when an active OpenAL source has no redirection.
                    let bearing = if voice.eal_source == Some(true) && result.is_some() && via.is_none() {
                        rgb_color(PLAYBACK_MAIN)
                    } else {
                        rgb_color(ROUTE_UNUSED)
                    };
                    line(voice.origin, snapshot.listener, egui::Stroke::new((if test { 2.5 } else { 1.0 }) + 3.0 * live, bearing.gamma_multiply((0.35 + 0.55 * live) * open)));
                    let heard_level = heard.get(voice_index).copied().unwrap_or(0.0);
                    match via {
                        Some(corner) if snapshot.engine == AudioDebugEngine::Echofield => {
                            pulses(&[corner, snapshot.listener], heard_level, rgb_color(PLAYBACK_MAIN));
                        }
                        Some(corner) => {
                            pulses(&[voice.origin, corner, snapshot.listener], heard_level, rgb_color(PLAYBACK_MAIN));
                        }
                        None => pulses(&[voice.origin, snapshot.listener], heard_level, bearing),
                    }
                } else if voice.eal_source == Some(true) && result.is_some() {
                    // Vercidium filters the original source; this is the OpenAL
                    // playback bearing, not a line-of-sight or reflection test.
                    line(voice.origin, snapshot.listener, egui::Stroke::new(1.5 + 2.0 * live, marker.gamma_multiply(0.4 + 0.6 * live)));
                }
                // Heard round a corner: EalMan (or Echofield) puts it at an
                // opening; the sound reaches the ears from there.
                if let Some(result) = result.filter(|result| result.diffracted != 0) {
                    let magenta = rgb_color(PLAYBACK_MAIN);
                    if snapshot.engine != AudioDebugEngine::Echofield {
                        line(voice.origin, result.virtual_position, egui::Stroke::new(2.0, rgb_color(ROUTE_UNUSED).gamma_multiply(0.6)));
                    }
                    line(result.virtual_position, snapshot.listener, egui::Stroke::new(3.0 + 3.0 * live, magenta));
                    if let Some(at) = project(result.virtual_position) {
                        painter.circle_filled(at, 5.0, magenta);
                        super::egui_theme::glow_text(&painter, at + egui::vec2(0.0, -7.0), egui::Align2::CENTER_BOTTOM, &format!("{} heard from here", short(&voice.name)), font.clone(), magenta);
                    }
                }
                // Each path has its own screen position, even when the source is offscreen.
                if let Some(traced) = traced {
                    // Each wall on the way flashes with what hits it.
                    let hitting = 0.3 + 0.7 * norm(voice.signal * voice.gain);
                    for &(point, material) in &traced.walls {
                        let (name, color) = echo_material(material);
                        if let Some(at) = project(point) {
                            let stroke = egui::Stroke::new(1.5 + 3.0 * hitting, rgb(color, hitting));
                            painter.line_segment([at + egui::vec2(-6.0, -6.0), at + egui::vec2(6.0, 6.0)], stroke);
                            painter.line_segment([at + egui::vec2(-6.0, 6.0), at + egui::vec2(6.0, -6.0)], stroke);
                            super::egui_theme::glow_text(&painter, at + egui::vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, &format!("{name} wall"), font.clone(), rgb(color, 1.0));
                        }
                    }
                    if traced.heard_from.is_some() && result.is_none_or(|result| result.diffracted == 0) {
                        if let Some(from) = traced.heard_from {
                            let magenta = rgb_color(PLAYBACK_MAIN);
                            line(from, snapshot.listener, egui::Stroke::new(3.0, magenta));
                            if let Some(at) = project(from) {
                                painter.circle_filled(at, 5.0, magenta);
                            }
                        }
                    }
                    let reflection_color = rgb_color(PLAYBACK_EARLY);
                    let gain_db = |gain: f32| 20.0 * gain.max(1e-6).log10();
                    // Mark the extra arrival directions at the source range.
                    let played = result.map_or(0, |voice| voice.echo_paths as usize);
                    for path in traced.paths.iter().take(played) {
                        let (from, gain, delay) = (path.from, path.gain, path.delay);
                        let strength = ((gain_db(gain) + 50.0) / 50.0).clamp(0.0, 1.0);
                        let color = reflection_color.gamma_multiply(0.55 + 0.45 * strength);
                        line(from, snapshot.listener, egui::Stroke::new(1.5, color));
                        if let Some(at) = project(from) {
                            let label = format!("early reflection +{:.1} ms", delay * 1000.0);
                            painter.circle_filled(at, 5.0, color);
                            super::egui_theme::glow_text(&painter, at + egui::vec2(0.0, -7.0), egui::Align2::CENTER_BOTTOM,
                                &format!("{label} {:+.0} dB", gain_db(gain)), font.clone(), reflection_color);
                        }
                    }
                }
                let counts = result.filter(|_| snapshot.engine == AudioDebugEngine::Echofield).map(|result| {
                    let counts = format!("1 main direction | {} delayed reflections | {} source rays", result.echo_paths, result.echo_source_rays);
                    if let Some(traced) = traced.filter(|_| mask & DEBUG_PATHS != 0 && self.audio.echofield_settings.route_reuse) {
                        format!("{counts} | {} reused bridge routes", traced.reused_bridges)
                    } else {
                        counts
                    }
                });
                let Some(at) = project(voice.origin).filter(|at| viewport.contains(*at)) else {
                    if let Some(counts) = counts.as_deref().filter(|_| test) {
                        super::egui_theme::glow_text(&painter, egui::pos2(viewport.center().x, offscreen_label_y), egui::Align2::CENTER_TOP,
                            &format!("{} (offscreen) | {counts}", short(&voice.name)), font.clone(), yellow);
                        offscreen_label_y += line_height;
                    }
                    continue;
                };
                let stroke = egui::Stroke::new(2.5, marker);
                painter.circle_stroke(at, if test { 10.0 } else { 6.0 }, stroke);
                painter.circle_stroke(at, 10.0 + 22.0 * live, egui::Stroke::new(1.5, marker.gamma_multiply(0.25 + 0.6 * live)));
                painter.line_segment([at + egui::vec2(-9.0, 0.0), at + egui::vec2(9.0, 0.0)], stroke);
                painter.line_segment([at + egui::vec2(0.0, -9.0), at + egui::vec2(0.0, 9.0)], stroke);
                let distance = voice.origin.iter().zip(snapshot.listener).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
                let mut lines = vec![
                    short(&voice.name),
                    format!("{:.1} m  vol {:.0}%  playing {signal_db:+.0} dB", distance / UNITS_PER_METER, voice.gain * 100.0),
                    if looping { format!("{route}, loop") } else { route.to_owned() },
                ];
                // The .eal's own answer for this sound: its zone, and the
                // obstacle between that zone and the listener's.
                if let Some(map) = eal_map {
                    let zone = map.environment_at_jka(voice.origin)
                        .map_or_else(|| "outside the zones".to_owned(), |zone| format!("in zone {} ({})", zone.environment, zone.preset.name));
                    let authored_obstacle = show_eal_obstructions
                        .then(|| map.source_acoustics_jka(snapshot.listener, voice.origin))
                        .flatten();
                    let obstacle = match authored_obstacle {
                        Some(acoustics) if acoustics.obstruction.level_mb != 0 => format!(
                            ", the .eal table: {} {:+.1} dB (lows x{:.2}, room x{:.2})",
                            if acoustics.obstruction.obstructs { "obstructed" } else { "occluded" },
                            mb_db(acoustics.obstruction.level_mb), acoustics.obstruction.lf_ratio, acoustics.obstruction.room_ratio),
                        Some(_) => ", the .eal table: nothing in the way".to_owned(),
                        None => String::new(),
                    };
                    lines.push(format!("EAL authored reference: {zone}{obstacle}"));
                }
                if let Some(source) = vercidium.as_deref().and_then(|debug| debug.sources.iter().find(|source| source.id != 0 && source.id == voice.eal_id)) {
                    lines.push(format!("SDK target: {} | filter LF {:+.1} dB, HF/LF x{:.2} | {}",
                        if source.raytraced { "traced" } else { "not traced yet" },
                        20.0 * source.gain.max(1e-6).log10(), source.hf,
                        if source.group >= 0 { format!("reverb group {}", source.group) } else { "no reverb group".to_owned() }));
                    if mask & DEBUG_PATHS != 0 {
                        lines.push(format!("Source preview: {} latest / {} older hits | callback #{} | {}",
                            source.bounces.len(), source.history_bounces.len(), source.preview_callbacks,
                            source.preview_age_ms.map_or_else(|| "waiting".to_owned(), |age| format!("{age} ms old"))));
                    }
                    let off = sub(source.sdk_origin, source.origin);
                    lines.push(format!("SDK: raw filter {}, energy caps occlusion {:.2} permeation {:.2}, {}{}{}, SDK position off by {:.0} u",
                        source.raw_filter.map_or_else(|| "none yet".to_owned(), |[lf, hf]| format!("LF {lf:.3} HF {hf:.3}")),
                        source.occlusion_cap, source.permeation_cap,
                        if source.within_world { "in world" } else { "OUTSIDE WORLD (not traced)" },
                        if source.initialising { ", initialising" } else { "" },
                        if source.suspended { ", suspended" } else { "" },
                        dot(off, off).sqrt()));
                }
                if let Some(result) = result {
                    if native.is_some_and(|eal| eal.echo_mode != 0) {
                        let renderer = if snapshot.engine == AudioDebugEngine::Vercidium { "OpenAL" } else { "Echofield" };
                        lines.push(format!("{renderer}: direct {:+.1} dB, highs {:+.1} dB, reverb send {:.0}%{}",
                            mb_db(result.direct_mb), mb_db(result.direct_hf_mb), result.send_gain * 100.0,
                            if result.diffracted != 0 { ", round a corner" } else { "" }));
                        if let Some(counts) = counts { lines.push(counts); }
                    } else {
                        let mut parts = Vec::new();
                        if result.obstruction_mb != 0 { parts.push(format!("obstructed {:+.1} dB (lows x{:.2})", mb_db(result.obstruction_mb), result.obstruction_lf)); }
                        if result.occlusion_mb != 0 { parts.push(format!("occluded {:+.1} dB (lows x{:.2}, reverb x{:.2})", mb_db(result.occlusion_mb), result.occlusion_lf, result.occlusion_room)); }
                        if result.exclusion_mb != 0 { parts.push(format!("reverb excluded {:+.1} dB", mb_db(result.exclusion_mb))); }
                        if parts.is_empty() { parts.push("nothing in the way".to_owned()); }
                        lines.push(format!("EalMan: {}{}", parts.join(", "), if result.diffracted != 0 { ", round a corner" } else { "" }));
                        let room = native.and_then(|eal| usize::try_from(result.room).ok().and_then(|i| eal.rooms.get(i)));
                        lines.push(format!("direct {:+.1} dB (highs {:+.1}), reverb of {}{}",
                            mb_db(result.direct_mb), mb_db(result.direct_hf_mb),
                            room.map_or_else(|| "?".to_owned(), |room| preset_name(room.environment)),
                            if room.is_some_and(|room| room.primary == 0) { " (a neighbouring room)" } else { "" }));
                    }
                }
                if let Some(traced) = traced {
                    if mask & DEBUG_PATHS != 0 {
                        lines.push(format!("{} accepted routes, {} averaged | {} displayed{}", traced.arrival_candidates, traced.direction_candidates, traced.contributions.iter().filter(|path| !path.is_direct).count(),
                            if traced.contributions.iter().any(|path| path.is_direct) { " + direct (weight 1)" } else { "" }));
                        lines.push("Blue: search; yellow: guided; lime: averaged/direct; gray: unused".to_owned());
                        lines.push(format!("{} guided / {} captured source rays", traced.guided_rays, traced.rays.len()));
                    }
                    lines.push(match (traced.walls.len(), traced.occlusion) {
                        (0, _) => "Echofield: clear line to you".to_owned(),
                        (walls, occlusion) => format!("Echofield: {walls} wall(s) on the straight way, {occlusion:.1} blocks of wall{}",
                            if traced.heard_from.is_some() { ", heard round a corner" } else { "" }),
                    });
                }
                let mut y = at.y - 8.0 - line_height * lines.len() as f32;
                for text in &lines {
                    super::egui_theme::glow_text(&painter, egui::pos2(at.x, y), egui::Align2::CENTER_TOP, text, font.clone(), if test { yellow } else { marker });
                    y += line_height;
                }
            }
        }

        if mask & DEBUG_PARTICLES != 0 {
            for source in &snapshot.soundscape {
                if eye.distance(render(source.origin)) > LABEL_RANGE { continue; }
                // Brighter the more of it reaches the ears (-60..0 dB).
                let db = 20.0 * source.gain.max(1e-6).log10();
                let strength = ((db + 60.0) / 60.0).clamp(0.15, 1.0);
                // Where it plays from: a line to the ears, as for game sounds.
                line(source.origin, snapshot.listener, egui::Stroke::new(1.0, soundscape_color.gamma_multiply(0.6 * strength)));
                let Some(at) = project(source.origin) else { continue };
                let r = 6.0;
                let diamond = vec![at + egui::vec2(0.0, -r), at + egui::vec2(r, 0.0), at + egui::vec2(0.0, r), at + egui::vec2(-r, 0.0)];
                painter.add(egui::Shape::closed_line(diamond, egui::Stroke::new(2.0, soundscape_color.gamma_multiply(strength))));
                let distance = source.origin.iter().zip(snapshot.listener).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
                let lines = [
                    format!("{}{}", source.kind, if source.looping { "" } else { " (event)" }),
                    format!("{:.1} m of {:.0} m range  at ears {db:+.0} dB", distance / UNITS_PER_METER, source.range / UNITS_PER_METER),
                    format!("source level {:+.0} dB", 20.0 * source.source_gain.max(1e-6).log10()),
                ];
                let mut y = at.y - r - 2.0 - line_height * lines.len() as f32;
                for text in &lines {
                    super::egui_theme::glow_text(&painter, egui::pos2(at.x, y), egui::Align2::CENTER_TOP, text, font.clone(), soundscape_color.gamma_multiply(strength.max(0.6)));
                    y += line_height;
                }
            }
        }

        if mask & DEBUG_PANEL != 0 {
            let mut lines: Vec<(String, egui::Color32)> = self.audio_layer_status_lines(info);
            match snapshot.engine {
                AudioDebugEngine::Eal => lines.push((format!("Positional audio: EAL, {}",
                    info.and_then(|info| info.eal_file.as_deref()).unwrap_or("authored .eal")), white)),
                AudioDebugEngine::Echofield => lines.push((if eal_map.is_some() { "Positional audio: Echofield | BSP + authored EAL" } else { "Positional audio: Echofield | BSP" }.to_owned(), white)),
                AudioDebugEngine::Sauerract => {
                    lines.push(("Positional audio: Sauerract | baked voxel reverb + A*".to_owned(), white));
                    if let Some(grid) = &snapshot.sauerract {
                        lines.push((format!("{} voxels | {:.1} u/cell | {} | {} propagated paths",grid.total_cells,grid.cell_size,if grid.cache_hit {"disk cache"} else {"new bake"},grid.paths.len()),white));
                        lines.push(("32: acoustic voxel boxes | 8: A* passability | 4: actual paths".to_owned(),white));
                    } else { lines.push(("Waiting for baked grid / debug snapshot".to_owned(),yellow)); }
                }
                AudioDebugEngine::Vercidium => {
                    lines.push(("Positional audio: Vercidium 3D".to_owned(), white));
                    match vercidium.as_deref() {
                        Some(debug) => {
                            lines.push((match debug.authored_reverb {
                                Some(id) => format!("EAL listener preset {id} | SDK BSP occlusion and permeation"),
                                None => "SDK BSP occlusion, permeation, and reverb".to_owned(),
                            }, white));
                            lines.push((format!(
                                "Vercidium: {} rays this update, {} in the last second; raytracing {:.2} ms, prep {:.2} ms, analysis {:.2} ms, update {:.2} ms, latency {:.1} ms; {} emitters",
                                debug.rays_cast, debug.rays_last_second, debug.raytracing_ms, debug.preparation_ms,
                                debug.analysis_ms, debug.update_ms, debug.latency_ms, debug.emitters,
                            ), white));
                            let l = &debug.listener;
                            let off = sub(l.sdk_origin, l.origin);
                            lines.push((format!(
                                "listener: {}{}, trails {}x{} ({} refreshed per update), SDK position off by {:.0} u",
                                if l.within_world { "in world" } else { "OUTSIDE WORLD (rays not cast)" },
                                if l.suspended { ", suspended" } else { "" },
                                l.trails.0, l.trails.1, l.trail_refresh, dot(off, off).sqrt(),
                            ), if l.within_world { white } else { red }));
                            // Keep the in-game panel compact; full materials and
                            // per-target raw values remain in vercidium_status.
                            lines.push((format!("Geometry: {} material entries | wall loss {} | detailed materials: vercidium_status",
                                debug.materials.len(), if debug.wall_loss > 0.0 { format!("{:.2}", debug.wall_loss) } else { "SDK defaults".to_owned() }), white));
                            if let Some(entry) = debug.log.last() {
                                lines.push((format!("SDK last log: {entry}"), if entry.contains("error") { red } else { yellow }));
                            }
                            let traced = debug.sources.iter().filter(|source| source.raytraced).count();
                            lines.push((format!(
                                "rays x bounces: listener occlusion {}x{}, permeation {}x{}; per sound reverb {}x{}; {} sounds, {traced} traced",
                                debug.occlusion.0, debug.occlusion.1, debug.permeation.0, debug.permeation.1,
                                debug.reverb.0, debug.reverb.1, debug.sources.len(),
                            ), if traced < debug.sources.len() { yellow } else { white }));
                            lines.push(("Preview scans are separate from audio simulation trails; dots = hits, ticks = normals.".to_owned(), white));
                            lines.push((format!("Listener preview: {}x{} rays/bounces | callback #{} | {}",
                                l.rays, l.bounces_per_ray, l.preview_callbacks,
                                l.preview_age_ms.map_or_else(|| if mask & (DEBUG_RAYS | DEBUG_PROBES) == 0 { "off".to_owned() } else { "waiting".to_owned() }, |age| format!("{age} ms old"))), white));
                            lines.push((format!("8  Violet: latest listener batch ({} hits)", l.bounces.len()), rgb(LISTENER_LATEST, 1.0)));
                            lines.push((format!("32 Dark violet: listener scan history ({} older hits; 1 s max)", l.history_bounces.len()), rgb(LISTENER_RETAINED, 1.0)));
                            lines.push((format!("4  Blue: source preview ({} latest / {} older hits across sounds)",
                                debug.sources.iter().map(|s| s.bounces.len()).sum::<usize>(),
                                debug.sources.iter().map(|s| s.history_bounces.len()).sum::<usize>()), rgb(SOURCE_SEARCH, 1.0)));
                            lines.push(("2  Pink: actual source playback bearing, NOT a clear path. Yellow/red: SDK position problem.".to_owned(), rgb_color(PLAYBACK_MAIN)));
                        }
                        None => lines.push(("Vercidium: no simulation snapshot yet".to_owned(), yellow)),
                    }
                }
                _ => lines.push((match self.audio.positional_audio {
                    jka_audio::audio::PositionalAudio::Off => "Positional audio: Off (s_positionalAudio 0), OpenJK panning".to_owned(),
                    jka_audio::audio::PositionalAudio::Eal => "Positional audio: EAL, but this map has no .eal and s_ealFallback is 0: no reverb".to_owned(),
                    mode => format!("Positional audio: {} selected but not running on this level", mode.name()),
                }, yellow)),
            }
            if let Some(info) = info {
                if reverb_engine || info.echofield_ambience_sources > 0 || info.eal_effects_error.is_some() {
                    if let Some(error) = &info.eal_effects_error {
                        lines.push((format!("worker: unavailable: {error}"), red));
                    } else if info.eal_effects_active {
                        lines.push((format!(
                            "worker: running, {:.1} ms latency, render max {} us, {} underruns, {} overflows",
                            info.eal_latency_ms, info.eal_max_render_us, info.eal_underruns, info.eal_overflows,
                        ), if info.eal_underruns + info.eal_overflows > 0 { yellow } else { white }));
                    } else {
                        lines.push(("worker: starting".to_owned(), yellow));
                    }
                }
                if reverb_engine {
                    match snapshot.engine {
                        AudioDebugEngine::Eal => lines.push((format!("zone: {} ({} presets)",
                            info.eal_environment.as_deref().unwrap_or("none under the listener"), info.eal_preset_count),
                            if info.eal_environment.is_some() { white } else { yellow })),
                        _ => lines.push((format!("rooms: {} reverb sends", info.eal_rooms), if info.eal_rooms > 0 { white } else { yellow })),
                    }
                    lines.push((format!(
                        "OpenAL main sources: {} ({} filtered by walls, {} round corners), {} directional rooms, HRTF {}",
                        info.eal_sources, info.eal_filtered_sources, info.eal_diffracted_sources, info.eal_directional_rooms,
                        if info.eal_hrtf { "on" } else { "off" },
                    ), white));
                    let rendered = snapshot.voices.iter().filter(|voice| voice.eal_source == Some(true)).count();
                    let preroll = snapshot.voices.iter().filter(|voice| voice.eal_source == Some(false)).count();
                    let dry = snapshot.voices.iter().filter(|voice| voice.eal_source.is_none()).count();
                    lines.push((format!("sounds {}: {rendered} with the reverb, {preroll} pre-rolling, {dry} dry; {} merged loops without reverb",
                        snapshot.voices.len(), info.eal_fallback_loops), if dry + info.eal_fallback_loops > 0 { yellow } else { white }));
                } else {
                    lines.push((format!("sounds {}: all on the OpenJK mixer", snapshot.voices.len()), white));
                }
                let soundscape = if !self.audio.echofield_settings.enhancements { " (s_echoFieldEnhancements 0)" }
                    else if reverb_engine { "" } else { " (add-on, dry)" };
                lines.push((format!("Echofield soundscape: {} sources{soundscape}", info.echofield_ambience_sources), white));
                lines.push((format!("master: peak {:+.1} dBFS, {} samples clipped so far, {} channel replacements",
                    20.0 * info.peak_before_limiter.max(1e-6).log10(), info.overload_samples, info.capacity_kicks),
                    if info.overload_samples > 0 { red } else { white }));
            }
            // The reverbs EalMan mixes right now: the listener's room and up to
            // two neighbours, each with its preset and where it is panned from.
            if reverb_engine {
                match native {
                    Some(eal) => {
                        let echo = eal.echo_mode != 0;
                        for (i, room) in eal.rooms.iter().enumerate().filter(|(_, room)| room.active != 0) {
                            let name = if snapshot.engine == AudioDebugEngine::Vercidium {
                                if room.room_mb <= -10000 { continue; }
                                format!("Vercidium group {i}")
                            } else if echo { format!("Echofield slot {i}") } else { preset_name(room.environment) };
                            let role = if room.primary != 0 { "yours" } else if echo { "send" } else { "neighbour" };
                            let role = format!("{role}, now {:+.0} dB", 20.0 * room_level[i].max(1e-6).log10());
                            let pan = room.pan.iter().map(|v| v * v).sum::<f32>().sqrt();
                            let size = if room.size > 0.0 { format!(", size {:.1} m", room.size) } else { String::new() };
                            lines.push((format!(
                                "reverb {i}: {name} ({role}){size}, decay {:.2} s (highs x{:.2}), level {:+.1} dB (highs {:+.1}), early {:+.1} dB at {:.0} ms, late {:+.1} dB +{:.0} ms{}",
                                room.decay_time, room.decay_hf_ratio, mb_db(room.room_mb), mb_db(room.room_hf_mb),
                                mb_db(room.reflections_mb), room.reflections_delay * 1000.0, mb_db(room.reverb_mb), room.reverb_delay * 1000.0,
                                if pan > 0.01 { format!(", panned {:.0}% toward its opening", pan * 100.0) } else { String::new() },
                            ), rgb_color(zone_rgb(i64::from(room.environment)))));
                        }
                    }
                    None => lines.push(("native results: waiting for the worker".to_owned(), yellow)),
                }
            }
            if let Some(map) = eal_map {
                lines.push(("4 Authored EAL zones (preset colors), apertures and diffraction boxes (violet)".to_owned(), rgb_color(AUTHORED_FEATURE)));
                let cells = eal_cells(map);
                let here = map.environment_at_jka(snapshot.listener).map(|zone| zone.environment);
                lines.push((format!("EAL authored data: {} zones, {} cells, {} apertures, {} diffraction boxes; listener: {}",
                    map.zone_count(), cells.len(), map.apertures.len(), map.diffraction_boxes.len(),
                    here.map_or_else(|| "no zone".to_owned(), |zone| format!("your zone {zone}"))), white));
                if let Some(from) = here.filter(|_| snapshot.engine == AudioDebugEngine::Eal) {
                    for zone in -1..map.zone_count() as i32 {
                        let preset = map.zone_preset(zone);
                        let name = map.preset_by_id(preset).map_or("?", |preset| preset.name.as_str());
                        let entry = match map.obstacle_between(from, zone) {
                            Some((_, obstacle)) if obstacle.level_mb != 0 => format!("{} {:+.1} dB (lows x{:.2})",
                                if obstacle.obstructs { "obstructed" } else { "occluded" }, mb_db(obstacle.level_mb), obstacle.lf_ratio),
                            Some(_) => "nothing in the way".to_owned(),
                            None => "?".to_owned(),
                        };
                        let mark = if zone == from { " (yours)" } else { "" };
                        lines.push((format!("  zone {zone} {name}{mark}: {entry}"), rgb_color(zone_rgb(i64::from(preset)))));
                    }
                }
                if snapshot.engine == AudioDebugEngine::Echofield {
                    lines.push(("EAL table shown for reference; EchoField uses authored reverb and guidance, not EAX table playback".to_owned(), white));
                }
            }
            if let Some(echo) = echo {
                lines.push((format!(
                    "room profile ({} rays): enclosed {:.0}%, walls {:.1} m away on average (scatter {:.2}), RT60 {:.2} s, about {:.0} m3, critical distance {:.1} m",
                    echo.rays, echo.enclosure * 100.0, echo.average_return_m, echo.scatter, echo.rt60, echo.volume_m3, echo.critical_distance_m,
                ), white));
                lines.push((format!(
                    "  absorption {:.2} (lows {:.2}, mids {:.2}, highs {:.2}), balance {:.2}, open to the sky {:.0}%, canopy {:.0}%",
                    echo.absorption, echo.spectral[0], echo.spectral[1], echo.spectral[2], echo.balance, echo.wind_exposure * 100.0, echo.canopy * 100.0,
                ), white));
                lines.push((format!("  EAP: batch tick {} | {} reusable targets | bridge {}",
                    echo.last_probe_tick, echo.reusable_targets,
                    match echo.bridge_mode { 1 => "shared fresh", 2 => "reused EAP", _ => "not built this tick" }), white));
                let latest_count = echo.completed_probes.iter().chain(&echo.accumulating_probes)
                    .filter(|probe| probe.tick == echo.last_probe_tick).count();
                lines.push((format!("  EAP 32: dark violet, last complete scan ({} rays, retained until replacement)", echo.completed_probes.len()), rgb(LISTENER_RETAINED, 1.0)));
                lines.push((format!("  EAP 32: violet, building next scan ({}/{} rays)", echo.profile_progress.0, echo.profile_progress.1), rgb(LISTENER_ACCUMULATING, 1.0)));
                lines.push((format!("  EAP 8: bright violet, newest batch ({} rays) | {}", latest_count,
                    if eap_material_colors() { "material colors on" } else { "listener profiling colors" }), rgb(LISTENER_LATEST, 1.0)));
                lines.push(("  Source 4: blue search, yellow guided, lime averaged/direct, gray unused".to_owned(), white));
                lines.push(("  Playback 2: pink main Heard From, orange delayed copy (early reflection)".to_owned(), white));
                let mut counts = [0usize; 5];
                for tap in echo.taps.iter() { counts[usize::from(tap.material).min(4)] += 1; }
                let walls = counts.iter().enumerate().filter(|(_, n)| **n > 0)
                    .map(|(i, n)| format!("{} {n}", ECHO_MATERIALS[i].0)).collect::<Vec<_>>().join(", ");
                lines.push((format!("  walls the rays met: {}", if walls.is_empty() { "none".to_owned() } else { walls }), white));
            } else if snapshot.engine == AudioDebugEngine::Echofield {
                lines.push(("room profile: waiting for the worker".to_owned(), yellow));
            }
            let mut y = 120.0;
            for (text, color) in &lines {
                super::egui_theme::glow_text(&painter, egui::pos2(8.0, y), egui::Align2::LEFT_TOP, text, font.clone(), *color);
                y += line_height;
            }
            // What OpenAL Soft gives the mixer (each sound with its zone's
            // reverb), -60..0 dB: it moves with the music.
            if let Some(info) = info.filter(|_| reverb_engine) {
                let db = 20.0 * info.eal_output_level.max(1e-6).log10();
                super::egui_theme::glow_text(&painter, egui::pos2(8.0, y), egui::Align2::LEFT_TOP, &format!("OpenAL out {db:4.0} dB"), font.clone(), white);
                let bar = egui::Rect::from_min_size(egui::pos2(110.0, y + 2.0), egui::vec2(120.0, line_height - 4.0));
                painter.rect_filled(bar, 0.0, egui::Color32::from_black_alpha(128));
                let fill = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
                painter.rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * fill, bar.height())), 0.0, cyan);
                y += line_height;
            }
            if echo.is_some() && eap_material_colors() {
                y += 4.0;
                for (i, (name, color)) in ECHO_MATERIALS.iter().enumerate() {
                    super::egui_theme::glow_text(&painter, egui::pos2(8.0 + i as f32 * 72.0, y), egui::Align2::LEFT_TOP, name, font.clone(), rgb(*color, 1.0));
                }
            }
        }
    }
}

/// s_listenerPosition: false camera (OpenJK S_Respatialize at the refdef),
/// true the head of the player the view belongs to.
static LISTENER_AT_HEAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

impl App {
    /// s_listenerPosition 1: the ears are at the player's head, not the camera.
    pub(in crate::app) fn listener_at_head() -> bool {
        LISTENER_AT_HEAD.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Applies one archived Steam Audio room cvar (`s_steamAudio*`) to the
    /// audio settings the room and the voices read live.
    pub(in crate::app) fn apply_steam_room_cvar(name: &str, value: &str) -> Result<(), String> {
        use jka_audio::audio::steam_room as room;
        let int = |name: &str, value: &str| value.trim().parse::<i64>().map_err(|_| format!("{name}: expected an integer"));
        match name.to_ascii_lowercase().as_str() {
            "s_steamaudioealreverb" => room::set_eal_reverb(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioealobstruction" => room::set_eal_obstruction(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioealpaths" => room::set_eal_paths(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioealprobes" => room::set_eal_probes(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioreflections" => room::set_reflections(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioreverb" => room::set_reverb_gain(Self::parse_cvar_finite(name, value)?),
            "s_steamaudioreverbseconds" => room::set_reverb_seconds(Self::parse_cvar_finite(name, value)?),
            "s_steamaudiorays" => room::set_rays(int(name, value)?.clamp(256, 8192) as u32),
            "s_steamaudiobounces" => room::set_bounces(int(name, value)?.clamp(1, 128) as u32),
            "s_steamaudiopaths" => room::set_paths(Self::parse_cvar_bool(name, value)?),
            "s_steamaudiopathloss" => room::set_path_loss(Self::parse_cvar_bool(name, value)?),
            "s_steamaudiosources" => room::set_sources(int(name, value)?.clamp(0, 16) as u32),
            "s_steamaudioecho" => room::set_echo(Self::parse_cvar_bool(name, value)?),
            "s_steamaudioshock" => room::set_shock(Self::parse_cvar_finite(name, value)?),
            "s_positionalaudiophysical" => room::set_physical(Self::parse_cvar_bool(name, value)?),
            "s_doppler" => room::set_doppler_scale(Self::parse_cvar_finite(name, value)?),
            "s_listenerposition" => LISTENER_AT_HEAD.store(int(name, value)? != 0, std::sync::atomic::Ordering::Relaxed),
            _ => return Err(format!("{name}: not a Steam Audio room cvar")),
        }
        Ok(())
    }

    pub(in crate::app) fn cvar_set_steam_room(&mut self, name: &str, value: &str) -> Result<(), String> {
        Self::apply_steam_room_cvar(name, value)?;
        self.mark_config_dirty();
        Ok(())
    }
}

impl App {
    /// Where the level's Steam Audio files go: its bake cache folder, or the
    /// working directory before a bake exists.
    fn steam_audio_output_dir(&self) -> std::path::PathBuf {
        self.steam_audio_bake.as_ref().map_or_else(|| std::path::PathBuf::from("steam-audio"), |bake| bake.cache_dir.clone())
    }

    /// `s_steamAudioInfo`: the panel of `s_positionalAudioDebug 16` (Steam) and every sound, as text.
    pub(in crate::app) fn vercidium_status_command(&mut self) {
        let Some(debug) = jka_audio::eal_worker::vercidium_debug() else {
            self.push_console_line("^3vercidium_status:^7 no snapshot (Vercidium selected and s_positionalAudioDebug on?)".to_owned());
            return;
        };
        self.push_console_line(match debug.authored_reverb {
            Some(id) => format!("vercidium reverb: EAL listener preset {id}"),
            None => "vercidium reverb: SDK groups".to_owned(),
        });
        let empty = debug.listener.bounces.iter().filter(|(_, n)| dot(*n, *n) <= 0.25).count();
        let outside = debug.listener.bounces.iter().filter(|(p, _)| !debug.contains_bounce(*p)).count();
        let [min, max] = debug.world_bounds;
        self.push_console_line(format!("listener preview: callback #{} | age {:?} ms | {} latest / {} older hits",
            debug.listener.preview_callbacks, debug.listener.preview_age_ms, debug.listener.bounces.len(), debug.listener.history_bounces.len()));
        self.push_console_line(format!(
            "vercidium listener visualisation: {empty} of {} entries have no normal, {outside} outside SDK bounds, lowest bounce z {:.0}",
            debug.listener.bounces.len(),
            debug.listener.bounces.iter().map(|(p, _)| p[2]).fold(f32::INFINITY, f32::min),
        ));
        self.push_console_line(format!(
            "vercidium SDK world bounds: ({:.0} {:.0} {:.0}) to ({:.0} {:.0} {:.0})",
            min[0], min[1], min[2], max[0], max[1], max[2],
        ));
        {
            let l = &debug.listener;
            let mut dist: Vec<f32> = l.bounces.iter().map(|(p, _)| dot(sub(*p, l.origin), sub(*p, l.origin)).sqrt()).collect();
            dist.sort_by(f32::total_cmp);
            if !dist.is_empty() {
                self.push_console_line(format!("vercidium listener bounce distance: min {:.0} median {:.0} max {:.0} u",
                    dist[0], dist[dist.len() / 2], dist[dist.len() - 1]));
            }
            if let Some((index, (point, normal))) = l.bounces.iter().enumerate()
                .find(|(_, (point, _))| !debug.contains_bounce(*point)) {
                let [x, y, z] = *point;
                let [nx, ny, nz] = *normal;
                self.push_console_line(format!(
                    "vercidium first out-of-bounds bounce {index}: ({x:.0} {y:.0} {z:.0}) normal ({nx:.2} {ny:.2} {nz:.2})",
                ));
            }
        }
        let mut lines = vec![format!(
            "vercidium: wall loss {:.2}, rays {} ({} last second), listener at ({:.0} {:.0} {:.0}) {}",
            debug.wall_loss, debug.rays_cast, debug.rays_last_second,
            debug.listener.origin[0], debug.listener.origin[1], debug.listener.origin[2],
            if debug.listener.within_world { "in world" } else { "OUTSIDE WORLD" },
        )];
        lines.push(format!(
            "vercidium listener ray budget: occlusion {}x{}, permeation {}x{}",
            debug.occlusion.0, debug.occlusion.1, debug.permeation.0, debug.permeation.1,
        ));
        lines.push(format!("vercidium listener reverb {}x{}, source reverb {}x{}, {} pending tails",
            debug.listener_reverb.0, debug.listener_reverb.1, debug.reverb.0, debug.reverb.1, debug.pending_tails));
        for (i, slot) in debug.reverb_slots.iter().enumerate() {
            if let Some([effect, relative, decay, early, late]) = slot {
                lines.push(format!("vercidium slot {i}: effect gain {effect:.4}, relative send {relative:.4}, decay {decay:.3}s, early {early:.3}, late {late:.3}"));
            }
        }
        lines.push(format!("vercidium mix: distance {}, effects volume {:.0}%",
            if jka_audio::audio::steam_room::physical() { "inverse distance" } else { "legacy" },
            self.audio.effects_volume * 100.0));
        let playback = self.game_session.as_ref().and_then(|session| session.sound_presenter.as_ref())
            .and_then(|sound| sound.audio_debug());
        for m in &debug.materials {
            lines.push(if m.solid {
                format!("vercidium material: {} shells {} tris, depth to lose all LF {:.2} m HF {:.2} m", m.name, m.triangles, m.depth_lf, m.depth_hf)
            } else {
                format!("vercidium material: {} {} tris flat loss LF {:.2} HF {:.2}", m.name, m.triangles, m.flat_lost_lf, m.flat_lost_hf)
            });
        }
        use jka_movement::{TraceQuery, TraceWorld};
        const CONTENTS_SOLID: i32 = 1;
        let mut collision = self.map_collision.clone();
        for entry in &debug.log { lines.push(format!("SDK log: {entry}")); }
        for s in &debug.sources {
            lines.push(format!("source {} preview: callback #{} | age {:?} ms | {} latest / {} older hits", s.id,
                s.preview_callbacks, s.preview_age_ms, s.bounces.len(), s.history_bounces.len()));
            let line_of_sight = collision.as_mut().map_or("unknown", |collision| {
                let hit = collision.trace(TraceQuery {
                    start: debug.listener.origin, end: s.origin,
                    mins: [0.0; 3], maxs: [0.0; 3], pass_entity: -1, mask: CONTENTS_SOLID,
                });
                if hit.start_solid != 0 || hit.fraction < 1.0 { "blocked" } else { "clear" }
            });
            lines.push(format!(
                "vercidium source {}: game collision {line_of_sight}, {:.0} u away; {} of {} visualisation entries have no normal",
                s.id,
                dot(sub(s.origin, debug.listener.origin), sub(s.origin, debug.listener.origin)).sqrt(),
                s.bounces.iter().filter(|(_, n)| dot(*n, *n) <= 0.25).count(), s.bounces.len(),
            ));
            lines.push(format!(
                "vercidium source {}: at ({:.0} {:.0} {:.0}) traced {} gain {:.3} hf {:.3} raw {} group {} caps occ {:.2} perm {:.2}",
                s.id, s.origin[0], s.origin[1], s.origin[2], s.raytraced, s.gain, s.hf,
                s.raw_filter.map_or_else(|| "none".to_owned(), |[lf, hf]| format!("LF {lf:.3} HF {hf:.3}")),
                s.group, s.occlusion_cap, s.permeation_cap,
            ));
            if let Some(native) = playback.as_ref().and_then(|snapshot| snapshot.eal.as_deref()) {
                if let Some(voice) = native.voices.iter().find(|voice| voice.id == s.id) {
                    let room = usize::try_from(voice.room).ok().and_then(|index| native.rooms.get(index));
                    lines.push(format!(
                        "vercidium OpenAL source {}: direct {:+.1} dB, send {:.0}%, {}",
                        s.id, mb_db(voice.direct_mb), voice.send_gain * 100.0,
                        room.map_or_else(|| "no applied reverb slot".to_owned(), |room| {
                            format!("slot {} gain {:+.1} dB, decay {:.2} s", voice.room, mb_db(room.room_mb), room.decay_time)
                        }),
                    ));
                }
            }
        }
        for line in lines { self.push_console_line(line); }
    }

    pub(in crate::app) fn steam_audio_info_command(&mut self) {
        let Some(sound) = self.game_session.as_ref().and_then(|session| session.sound_presenter.as_ref()) else {
            self.push_console_line("^3s_steamAudioInfo:^7 no active game sound system".to_owned());
            return;
        };
        let snapshot = sound.audio_debug().unwrap_or_default();
        let info = sound.info();
        let mut lines = Vec::new();
        match &info {
            Some(info) if info.steam_audio_enabled => {
                lines.push(format!("Steam Audio: HRTF {}, walls {} ({} sources, {:.2} ms), scene {} tris",
                    if info.steam_audio_binaural_active { "on" } else { "off" },
                    if info.steam_audio_environmental_active { "on" } else { "off" },
                    info.steam_audio_environment_voice_count, info.steam_audio_environment_last_ms, info.steam_audio_scene_triangles));
            }
            _ => lines.push("Steam Audio: not the engine of this level (s_positionalAudio)".to_owned()),
        }
        match &snapshot.room {
            Some(room) => {
                lines.push(format!("room: reflections {} ({} rays, {} bounces, {} thread(s)), pass {:.1} ms, {} passes, settled over {}",
                    if room.reflections { "on" } else { "off" }, room.rays, room.bounces, room.threads, room.pass_ms, room.passes, room.settled_passes));
                lines.push(format!("echo: {} | echoes of their own {}/{} slots | paths {} at {} probes, {} looked up, {} found a way | DSP errors {}",
                    match (room.echo, room.echo_state) {
                        (true, 2) => format!("precalculated at {} probes", room.echo_probes),
                        (true, 1) => format!("live, precalculated being worked out {}%", room.echo_progress),
                        (true, 3) => "live, the precalculated bake failed".to_owned(),
                        _ => "live".to_owned(),
                    },
                    room.slots_used, room.slots,
                    if room.paths { "on" } else { "off" }, room.probes, room.path_sources, room.paths_found, room.dsp_errors));
                if let Some(error) = &room.error { lines.push(format!("room error: {error}")); }
            }
            None => lines.push(snapshot.room_error.as_ref().map_or_else(|| "room: not running".to_owned(), |e| format!("room: failed: {e}"))),
        }
        lines.push(format!("doors and other brush models: {} in the scene, {} placed this frame", snapshot.movers_total, snapshot.movers_placed));
        if let Some(info) = &info {
            lines.push(format!("master: peak {:+.1} dBFS, {} samples clipped so far", 20.0 * info.peak_before_limiter.max(1e-6).log10(), info.overload_samples));
        }
        for voice in &snapshot.voices {
            let distance = voice.origin.iter().zip(snapshot.listener).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
            let walls = voice.occlusion.map_or_else(|| "no result".to_owned(), |open| format!(
                "visibility {:.0}% | transmission L/M/H {:.0}/{:.0}/{:.0}%", open * 100.0,
                voice.transmission[0] * 100.0, voice.transmission[1] * 100.0, voice.transmission[2] * 100.0));
            let path = voice.path_arrival.map_or_else(String::new, |(_, eq)| format!(", cached pathing EQ L/M/H {:.0}/{:.0}/{:.0}%", eq[0] * 100.0, eq[1] * 100.0, eq[2] * 100.0));
            let route = if voice.flags & STEAM_AUDIO_DEBUG_STEAM == 0 { ", STOCK MIXER" }
                else if voice.flags & STEAM_AUDIO_DEBUG_MERGED != 0 { ", merged loop" }
                else if voice.flags & STEAM_AUDIO_DEBUG_OWN != 0 { ", own echo" } else { "" };
            lines.push(format!("  {} at ({:.0} {:.0} {:.0}) {:.1} m, vol {:.0}%, {walls}{path}{route}",
                voice.name, voice.origin[0], voice.origin[1], voice.origin[2], distance / UNITS_PER_METER, voice.gain * 100.0));
        }
        for line in lines { self.push_console_line(line); }
    }

    /// `s_steamAudioCapture <seconds>`.
    pub(in crate::app) fn steam_audio_capture_command(&mut self, command: &str) {
        let seconds = command.split_whitespace().nth(1).and_then(|value| value.parse::<f32>().ok()).filter(|s| s.is_finite() && *s > 0.0);
        let Some(seconds) = seconds else {
            self.push_console_line("^3usage:^7 s_steamAudioCapture <seconds>".to_owned());
            return;
        };
        let path = self.steam_audio_output_dir().join("capture.wav");
        let result = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut())
            .ok_or_else(|| "no game sound system".to_owned())
            .and_then(|sound| sound.start_steam_audio_capture(seconds, path.clone()));
        self.push_console_line(match result {
            Ok(()) => format!("^3s_steamAudioCapture:^7 recording {seconds:.1} s to {}", path.display()),
            Err(error) => format!("^3s_steamAudioCapture:^7 {error}"),
        });
    }

    /// `s_captureMix <seconds>`.
    pub(in crate::app) fn capture_mix_command(&mut self, command: &str) {
        let seconds = command.split_whitespace().nth(1).and_then(|value| value.parse::<f32>().ok()).filter(|s| s.is_finite() && *s > 0.0);
        let Some(seconds) = seconds else {
            self.push_console_line("^3usage:^7 s_captureMix <seconds> [float]".to_owned());
            return;
        };
        let float = command.split_whitespace().nth(2).is_some_and(|s| s.eq_ignore_ascii_case("float"));
        let stem = match jka_audio::audio::acoustic_stem() { 1 => "direct", 2 => "wet", _ => "final" };
        let path = std::env::current_dir().unwrap_or_default().join("DinurdoJK").join("captures")
            .join(format!("mix-{stem}-{}.wav", chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")));
        let started = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut())
            .is_some_and(|sound| sound.start_mix_capture(seconds, path.clone(), float));
        self.push_console_line(if started {
            format!("^3s_captureMix:^7 recording {seconds:.1} s of the whole mix to {}", path.display())
        } else {
            "^3s_captureMix:^7 no active game sound system".to_owned()
        });
    }

    /// `s_steamAudioSaveScene`.
    pub(in crate::app) fn steam_audio_save_scene_command(&mut self) {
        let path = self.steam_audio_output_dir().join("scene.obj");
        let scene = self.game_session.as_ref().and_then(|session| session.sound_presenter.as_ref()).and_then(|sound| sound.steam_audio_scene());
        let result = match scene {
            Some((mesh, movers)) => crate::steam_audio::save_scene_obj(&mesh, &movers, &path),
            None => Err("no Steam Audio scene (Steam is not the engine of this level, or no level)".to_owned()),
        };
        self.push_console_line(match result {
            Ok(()) => format!("^3s_steamAudioSaveScene:^7 wrote {}", path.display()),
            Err(error) => format!("^3s_steamAudioSaveScene:^7 {error}"),
        });
    }
}
