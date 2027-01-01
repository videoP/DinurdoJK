//! Tidewater coral reef: instanced authored corals (dinurdo-assets.pk4) on the submerged seabed. Purely
//! cosmetic; never modifies BSP or collision.
use crate::{ocean::{reef::{Settings, CORALS, CORAL_MESHES}, FishShadowWindow, CORAL_SPAN_M, WaterVolume, OCEAN_UNITS_PER_METER as U}, scene::{ClassicEntityLightGrid, DrawBatch, DrawClass, EntityLightGridStamp, GpuVertex, DirectionalSun}};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::sync::{Arc, atomic::{AtomicU32, Ordering}};
use crate::renderer::{outward_triangle, TriangleList, ao_fields::{AoCaster, MAX_REEF_CASTERS}};
use crate::renderer::brightness_settings::srgb_decode;
use crate::renderer::models::types::{sample_entity_base_light, EntityMapGrade, EntityWeatherLight};
use jka_assets::bsp::Visibility;
use jka_movement::{CollisionWorld, TraceWorld};
use std::{collections::{BTreeMap, BTreeSet}, ops::Range};
use wgpu::util::DeviceExt;
use crate::renderer::{screen_slang, lighting::shadow_resources::TidewaterReceiverBinding};
// Placement budget is local, not a map-wide stopping condition.
const MAX_CELL_TRIALS: usize = 512;
const CELLS_PER_FRAME: usize = 2;
/// Cached cells are kept this many cells (48 m) beyond the generated draw range, so turning back needs no regeneration.
const CACHE_MARGIN: i32 = 6;
/// Visible instances per frame, nearest first (also the instance buffer's size: 68 bytes each, 4.5 MB). A safety cap,
/// not the draw range: at 8192 a dense reef stopped in a disc of 25-30 m around the eye (user report 2026-12-19).
const MAX_VISIBLE: usize = 65_536;
pub(super) const CELL: f32 = 8.0;
const WATER: i32 = 4;
const SOLID: i32 = 1;
const MAX_TOP: f32 = 0.6;
/// Cached cells are generated at the smallest of these placement rates (relative to the original rate, the
/// slider's 5) that covers the wanted one; the live density then thins them. Changing step regenerates the cells.
const GENERATION_RATES: [f32; 7] = [0.2, 0.4, 0.6, 0.8, 1.0, 1.5, 2.0];
/// The slider's LOD scale at which the authored LOD distances below apply as written (JKA's r_lodscale default).
const LOD_SCALE_REFERENCE: f32 = 5.0;
/// Reef AO range at r_lodscale 5 in clear water, metres.
const AO_RANGE_METRES: f32 = 20.0;
/// Impostor LOD (reef_impostor.rs, `fs_impostor` in reef.wgsl): from this many radii of air distance a coral is
/// drawn as its octahedral impostor instead of its last mesh, up to the species' cull distance. The murky-water
/// LOD extra and r_lodbias do not move it (they pulled impostors to a few metres from the eye). Scaled by r_lodscale like the
/// mesh switches; r_lodbias steps into it like into any other LOD.
const IMPOSTOR_LOD: f32 = 40.0;
/// Below this many triangles in its last mesh a variant keeps the mesh: an impostor costs more than a small card.
const IMPOSTOR_MIN_TRIANGLES: usize = 32;
/// A coral in range this frame: (LOD distance, mesh or IMPOSTOR, instance, LOD0 mesh, radius m, soft, density threshold).
type Candidate=(f32,usize,Instance,usize,f32,bool,f32);
/// `visible` entry drawn as an impostor (its instance carries the impostor fields, see `fs_impostor`).
const IMPOSTOR: usize = usize::MAX;
/// Each coral's own fade window, as a share of the density ramp: while the range ramp (`RANGE_BAND`) sweeps past
/// its density threshold it dithers out (soft cards and impostors) or shrinks (hard meshes, which keep early
/// depth: no discard in `fs_hard`) instead of popping.
const FADE_BAND: f32 = 0.15;
/// Soft limits instead of hard lines: over these bands the density ramps from full to none, each coral
/// leaving at its own density threshold (the value r_reef thins by), so a limit reads as a reef thinning out.
/// The last share of the draw range (also the size cull).
const RANGE_BAND: f32 = 0.4;
/// Metres above r_reefMinDepth (the surf depth) and below r_reefMaxDepth.
const SHALLOW_BAND: f32 = 3.0;
const DEEP_BAND: f32 = 6.0;
/// Degrees under r_reefMaxSlope.
const SLOPE_BAND: f32 = 12.0;
/// Share of each band by which the colony's patch noise moves its start, so a limit follows irregular lobes
/// (world-fixed, about 14 m across) instead of a contour or a ring around the eye.
const EDGE_JITTER: f32 = 0.5;
/// Size of a colony at the outer end of a habitat band (depth, slope), growing to full size at its inner end:
/// marginal habitat holds smaller colonies.
const MARGIN_SCALE: f32 = 0.55;
/// Metres by which a trial's depth is jittered when picking its habitat zone, so the species mix blends
/// across zone boundaries instead of changing at a depth contour.
const ZONE_BLEND: f32 = 1.5;
/// Air range (metres) of the automatic draw distance when the eye is above water: there the water clarity limits
/// only the water part of the sight line. The old above-water cap of the large corals.
const AUTO_AIR_RANGE: f32 = 110.0;
/// Every coral draws out to this many radii of air distance (an angular radius of about 0.14 degrees, under two
/// pixels at 1080p and a 90 degree field of view), whatever it is drawn as. The range does not depend on the LOD
/// settings or on whether the coral has an impostor: those only choose mesh, LOD mesh or impostor inside it.
const SIZE_CULL_RADII: f32 = 400.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    origin_scale: [f32; 4],
    q: [f32; 4],
    colors_info: [f32; 4],
    stretch_flex: [f32; 4],
    /// The map's ambient light where the coral stands (`CoralLight`), linear.
    ambient: [u8; 4],
}
const INSTANCE_STRIDE: u64 = std::mem::size_of::<Instance>() as u64;
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Unorm8x4];
/// Coral ambient on a map without a light grid.
const NO_GRID_AMBIENT: f32 = 0.5;
/// Seconds between passes over the corals while their ambient light keeps changing.
pub(super) const LIGHT_SECONDS: f32 = 0.5;
/// What the corals' ambient light is read from: the light grid and tints the players use.
pub(in crate::renderer) struct CoralLight<'a> {
    pub(in crate::renderer) grid: Option<&'a ClassicEntityLightGrid>,
    pub(in crate::renderer) weather: Option<&'a EntityWeatherLight>,
    pub(in crate::renderer) grade: Option<EntityMapGrade>,
    /// `classic_light_linear`: the grid's light is linear, not display bytes.
    pub(in crate::renderer) linear: bool,
}
#[derive(PartialEq)]
pub(super) struct CoralLightKey {
    grid: Option<EntityLightGridStamp>,
    sky: Option<crate::scene::ModelSkyGain>,
    weather: Option<EntityWeatherLight>,
    grade: Option<EntityMapGrade>,
    linear: bool,
}
impl CoralLight<'_> {
    pub(super) fn key(&self) -> CoralLightKey {
        CoralLightKey { grid: self.grid.map(ClassicEntityLightGrid::ambient_stamp), sky: self.grid.and_then(|grid| grid.sky_gain), weather: self.weather.cloned(), grade: self.grade, linear: self.linear }
    }
    /// At `position` (engine units).
    pub(super) fn ambient(&self, position: Vec3) -> [u8; 4] {
        let light = self.grid.and_then(|grid| sample_entity_base_light(grid, to_jka(position), None, self.weather, self.grade.as_ref()));
        let rgb = light.map_or([NO_GRID_AMBIENT; 3], |light| light.ambient.map(|c| {
            let c = (c / 255.0).clamp(0.0, 1.0);
            if self.linear { c } else { srgb_decode(c) }
        }));
        let [r, g, b] = rgb.map(|c| (c * 255.0).round() as u8);
        [r, g, b, 255]
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Frame {
    pub view_proj: [[f32; 4]; 4],
    pub eye_time: [f32; 4],
    pub sun: [f32; 4],
    pub sun_color: [f32; 4],
    pub wind: [f32; 4],
}
struct Colony {
    instance: Instance,
    species: usize,
    variant: usize,
    radius: f32,
    material: u8,
    cluster: Option<usize>,
    /// 0..1: the colony is drawn while this is below the live density share of the generated cells.
    threshold: f32,
    water_level: f32,
    depth: f32,
    /// Seabed slope under the colony, degrees.
    slope: f32,
    /// 0..1 low-frequency noise of the colony's position: where inside each soft-limit band it starts thinning.
    patch: f32,
    /// Density share the depth and slope limits leave this colony, for `ReefCell::limits`.
    habitat: f32,
}
impl Colony {
    /// Where the map's light on it is read (engine units).
    fn lit_at(&self) -> Vec3 {
        (Vec3::from_slice(&self.instance.origin_scale[..3])+Vec3::Y*(self.radius*0.5))*U
    }
}
/// A generated 8 m cell: its colonies plus what lets `prepare_frame` reject the whole cell before walking them.
struct ReefCell {
    colonies: Vec<Colony>,
    /// Engine-unit box around every colony's bounding sphere (empty when there are no colonies).
    min: Vec3,
    max: Vec3,
    /// The distinct PVS clusters of the colonies: the cell is skipped when none is in the eye cluster's PVS, and
    /// with one cluster its colonies need no test of their own.
    clusters: Vec<Option<usize>>,
    /// The limits the colonies' `habitat` was found for: minimum and maximum depth, maximum slope.
    limits: [f32; 3],
    /// The `ReefMap::light` pass that lit the colonies (0: none yet).
    lit: u64,
}
impl ReefCell {
    fn new(colonies: Vec<Colony>) -> Self {
        let (mut min,mut max)=(Vec3::splat(f32::INFINITY),Vec3::splat(f32::NEG_INFINITY));
        let mut clusters=Vec::new();
        for c in &colonies {
            let pos=Vec3::from_array(c.instance.origin_scale[..3].try_into().unwrap());
            min=min.min(pos-Vec3::splat(c.radius)); max=max.max(pos+Vec3::splat(c.radius));
            if !clusters.contains(&c.cluster) {clusters.push(c.cluster);}
        }
        Self {colonies,min:min*U,max:max*U,clusters,limits:[f32::NAN;3],lit:0}
    }
    /// The corals stand still: one light grid sample each, taken again only when the map's light changes.
    fn set_light(&mut self, light: &CoralLight, pass: u64) {
        if self.lit==pass {return;}
        self.lit=pass;
        for c in &mut self.colonies {
            c.instance.ambient=light.ambient(c.lit_at());
        }
    }
    /// Habitat limits ramp the density down instead of cutting at a contour. The colonies stand still, so this
    /// runs once per cell and again only when a limit changes.
    fn set_limits(&mut self, limits: [f32; 3]) {
        if self.limits==limits {return;}
        self.limits=limits;
        let [min_depth,max_depth,max_slope]=limits;
        for c in &mut self.colonies {
            c.habitat=soft_edge((c.depth-min_depth)/SHALLOW_BAND,c.patch)*soft_edge((max_depth-c.depth)/DEEP_BAND,c.patch)
                *soft_edge((max_slope-c.slope)/SLOPE_BAND,c.patch);
        }
    }
}
/// Metres the eye moves before the corals' shadow map is laid out round it again.
pub(super) const SHADOW_STEP: f32 = 5.0;
/// Seconds between pictures while the cells round the eye are still being generated.
pub(super) const SHADOW_STREAM_SECONDS: f32 = 0.5;
/// The id of a new shadow map picture, unique among the corals' and the seabed rocks'.
pub(super) fn next_picture()->u64 {
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1,Ordering::Relaxed)
}
/// What a shadow map picture was made for.
#[derive(Clone, Copy, PartialEq)]
struct ShadowKey {
    /// The eye (x, z), metres.
    anchor: [f32; 2],
    slope: [f32; 2],
    plane: f32,
    settings: Settings,
    limits: [f32; 3],
    gen_rate: f32,
    /// `light_pass` for casters as strong as the sun is where they stand; None at full strength.
    lit: Option<u64>,
    /// Generated cells round the window. Each always holds the same corals, so their number stands for them.
    ready: usize,
}
#[derive(Default)]
struct ShadowPicture {
    key: Option<ShadowKey>,
    /// Where the picture lies, its id, and when it was laid out.
    shown: Option<(FishShadowWindow, u64, std::time::Instant)>,
    /// (mesh, soft, instances), the hard meshes first.
    draws: Vec<(usize, bool, Range<u32>)>,
}
pub(super) struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    fn range(&mut self, limits: [f32; 2]) -> f32 { limits[0] + self.next() * (limits[1] - limits[0]) }
    fn pick(&mut self, n: usize) -> usize { ((self.next() * n as f32) as usize).min(n-1) }
}
/// The way to the sun as the water bends it, like the corals' shadows, and how much the beam spreads: level ground
/// gets the same light as under the unbent sun, so the corals match the seabed. A sun below the horizon stays.
pub(super) fn under_water(sun: Vec3) -> (Vec3, f32) {
    const ETA: f32 = 1.0 / 1.333;
    if sun.y <= 0.0 { return (sun, 1.0); }
    let up = (1.0 - ETA * ETA * (1.0 - sun.y * sun.y)).max(0.0).sqrt();
    (Vec3::new(sun.x * ETA, up, sun.z * ETA), sun.y / up)
}
pub(super) fn to_jka(p: Vec3) -> [f32; 3] { [p.x, -p.z, p.y] }
pub(super) fn is_water(collision: &mut CollisionWorld, p: Vec3) -> bool {
    let c = collision.point_contents(to_jka(p), jka_movement::ENTITY_NONE);
    c & WATER != 0 && c & SOLID == 0
}
pub(super) fn is_solid(collision: &mut CollisionWorld, p: Vec3) -> bool {
    collision.point_contents(to_jka(p), jka_movement::ENTITY_NONE) & SOLID != 0
}
pub(super) fn cell(p: Vec3) -> (i32, i32) { ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32) }
/// Smoothed value noise on a unit lattice, 0..1.
fn value_noise(x: f32, z: f32) -> f32 {
    let lattice=|x: i32, z: i32| {
        let mut h=(x as u32).wrapping_mul(0x8da6_b343)^(z as u32).wrapping_mul(0xd816_3841);
        h^=h>>13; h=h.wrapping_mul(0x5bd1_e995); h^=h>>15;
        h as f32/u32::MAX as f32
    };
    let (fx,fz)=(x.floor(),z.floor()); let (ix,iz)=(fx as i32,fz as i32);
    let s=|t: f32| t*t*(3.0-2.0*t); let (u,v)=(s(x-fx),s(z-fz));
    let a=lattice(ix,iz)+(lattice(ix+1,iz)-lattice(ix,iz))*u;
    let b=lattice(ix,iz+1)+(lattice(ix+1,iz+1)-lattice(ix,iz+1))*u;
    a+(b-a)*v
}
/// A colony's patch value (metres in): two octaves, 14 m and 5 m.
fn patch_noise(p: Vec3) -> f32 { 0.65*value_noise(p.x/14.0,p.z/14.0)+0.35*value_noise(p.x/5.0+17.3,p.z/5.0-9.1) }
/// Density share of a soft limit: 0 at or past the limit (`x` <= 0), 1 a full band inside (`x` >= 1, `x` in bands);
/// the ramp starts `patch * EDGE_JITTER` into the band.
fn soft_edge(x: f32, patch: f32) -> f32 {
    let t=((x-patch*EDGE_JITTER)/(1.0-EDGE_JITTER)).clamp(0.0,1.0);
    t*t*(3.0-2.0*t)
}
/// One shape by its habitat weight in this depth zone (normalised over the zone, so every trial lands on a shape).
fn pick_coral(rng: &mut Rng, zone: usize) -> Option<usize> {
    let total: f32 = CORALS.iter().map(|t| t.weights[zone]).sum();
    let mut pick=rng.next()*total;
    CORALS.iter().position(|t| {pick-=t.weights[zone];pick<0.0})
}

#[derive(Clone, Copy)]
pub(super) struct Piece {
    pub vertices: [Vec3; 3],
    pub normal: Vec3,
    material: u8,
    pub cumulative_area: f32,
}

// Clip to the actual cell footprint before sampling. A huge terrain triangle
// must contribute to every intersected cell rather than exhaust a triangle cap.
fn clip_polygon(poly: &[Vec3], axis: usize, edge: f32, lower: bool) -> Vec<Vec3> {
    let mut out = Vec::new();
    let Some(&last) = poly.last() else { return out; };
    let mut prev = last;
    let inside = |p: Vec3| if lower { p[axis] >= edge } else { p[axis] <= edge };
    for &next in poly {
        if inside(prev) != inside(next) {
            let t = (edge - prev[axis]) / (next[axis] - prev[axis]);
            out.push(prev.lerp(next, t.clamp(0.0, 1.0)));
        }
        if inside(next) { out.push(next); }
        prev = next;
    }
    out
}

/// The submerged up-facing ground of `batches`, cut into cells: the reef and the seabed rocks grow on it.
pub(super) fn index_ground<'a>(vertices: &[GpuVertex], batches: impl Iterator<Item = &'a DrawBatch>, volumes: &[WaterVolume])
    -> BTreeMap<(i32,i32), Vec<Piece>> {
    let mut pieces = BTreeMap::<(i32,i32), Vec<Piece>>::new();
    let mut seen = BTreeSet::new();
    for b in batches {
        if !b.competitive_primary_stage || b.water || b.thermal_lava || b.acid_slime || b.force_sight_only
            || !matches!(b.pipeline.class, DrawClass::Opaque | DrawClass::Mask)
            || !seen.insert((b.vertices.start,b.vertices.end)) { continue; }
        let Some(vs) = vertices.get(b.vertices.start as usize..b.vertices.end as usize) else { continue; };
        for tri in vs.chunks_exact(3) {
            let [a,bp,c] = [0,1,2].map(|i| Vec3::from_array(tri[i].position));
            if !a.is_finite() || !bp.is_finite() || !c.is_finite() { continue; }
            let normal = Vec3::from_array(tri[0].normal) + Vec3::from_array(tri[1].normal) + Vec3::from_array(tri[2].normal);
            if !normal.is_finite() || normal.y <= 0.0 { continue; }
            let n = normal.normalize_or_zero();
            let lo = a.min(bp).min(c); let hi = a.max(bp).max(c);
            // Broadphase only: exact water contents checked during sampling.
            if !volumes.iter().any(|v| (0..3).all(|axis| hi[axis] + 2.0 >= v.minimum[axis] && lo[axis] <= v.maximum[axis])) { continue; }
            let (x0,z0) = cell(lo/U); let (x1,z1) = cell(hi/U);
            let step = CELL*U;
            for x in x0..=x1 {
                let xpoly = clip_polygon(&[a,bp,c],0,x as f32*step,true);
                let xpoly = clip_polygon(&xpoly,0,(x+1) as f32*step,false);
                if xpoly.len()<3 {continue;}
                for z in z0..=z1 {
                    if !volumes.iter().any(|v| x as f32*step <= v.maximum[0] && (x+1) as f32*step >= v.minimum[0]
                        && z as f32*step <= v.maximum[2] && (z+1) as f32*step >= v.minimum[2]
                        && hi.y+2.0 >= v.minimum[1] && lo.y <= v.maximum[1]) {continue;}
                    let poly = clip_polygon(&xpoly,2,z as f32*step,true);
                    let poly = clip_polygon(&poly,2,(z+1) as f32*step,false);
                    for i in 1..poly.len().saturating_sub(1) {
                        let v = [poly[0],poly[i],poly[i+1]];
                        let area = (v[1]-v[0]).cross(v[2]-v[0]).length()*0.5/(U*U);
                        if !area.is_finite() || area <= 0.000001 {continue;}
                        let list = pieces.entry((x,z)).or_default();
                        let cumulative_area = list.last().map_or(0.0, |p|p.cumulative_area)+area;
                        list.push(Piece {vertices:v,normal:n,material:b.surface_material,cumulative_area});
                    }
                }
            }
        }
    }
    pieces
}

pub(in crate::renderer) struct ReefMap {
    pieces: BTreeMap<(i32, i32), Vec<Piece>>,
    volumes: Vec<WaterVolume>,
    cells: BTreeMap<(i32, i32), ReefCell>,
    /// The eye's cell and the generated range (cells) of the last stream pass.
    last_cell: Option<((i32, i32), i32)>,
    /// The cells of that range, nearest first: the corals draw in this order, so near ones hide far ones
    /// before those are lit.
    cell_order: Vec<(i32, i32)>,
    /// `prepare_frame`'s candidate list, kept to reuse its allocation (empty between frames).
    visible: Vec<Candidate>,
    pending: Vec<(i32, i32)>,
    /// What the corals' ambient light was last read from, when, and the number of that pass (`ReefCell::lit`).
    light: Option<(CoralLightKey, std::time::Instant)>,
    light_pass: u64,
    gpu: Option<Gpu>,
    groups: Vec<Vec<Instance>>,
    flat: Vec<Instance>,
    draws: Vec<(usize, Range<u32>)>,
    /// The corals' shadow map picture (`prepare_shadow`).
    shadow: ShadowPicture,
    /// This frame's impostors: their instances in `flat` (after the mesh groups), one instanced quad draw.
    impostors: Vec<Instance>,
    /// This frame's impostors with their distances while they are sorted (empty between frames; reused buffer).
    impostor_order: Vec<(f32,Instance)>,
    impostor_range: Range<u32>,
    /// Atlas layer per species and variant (table order), None where the variant keeps its last mesh.
    impostor_layers: Vec<Vec<Option<u32>>>,
    /// The impostor bake (reef_impostor.rs) while it runs; `impostors_ready` once its atlases are bound.
    impostor_rx: Option<std::sync::mpsc::Receiver<Result<super::reef_impostor::Atlases,String>>>,
    impostors_ready: bool,
    /// Index in `draws` where the soft (alpha-masked) meshes start; `draws` is ordered hard first, soft after.
    soft_start: usize,
    ao_casters: Vec<AoCaster>,
    /// The placement rate the cached cells were generated at (0 until the first frame).
    gen_rate: f32,
    /// Last logged visible count and when.
    coral_log: (usize, Option<std::time::Instant>),
    /// The texture arrays (DDS bytes) read at world install, uploaded once and dropped; the views outlive GPU rebuilds.
    coral_maps: Option<CoralMaps>,
    coral_views: Option<[wgpu::TextureView; 5]>,
    /// `r_picmip` of the world this reef was built with, for the coral maps (latched like the map textures).
    picmip: u32,
    /// The impostor bake's fitted-card data (`impostor::outlines` per layer), bound at group 0 binding 7.
    impostor_outlines: Vec<[f32; 4]>,
    /// This frame's authored-glow replay is wanted (the glow source exists and r_pbr is on).
    coral_glow: bool,
    /// models/reef/corals.bin, read at world install and kept with the map: the GPU upload and the AO bake
    /// read it. None: missing or malformed, nothing drawn.
    pack: Option<MeshPack>,
    /// AO caster triangles per base mesh, decoded on first use (bounded by the pack's mesh count).
    ao_templates: Vec<Option<TriangleList>>,
}
/// In dinurdo-assets.pk4 (import_corals.py): the shapes' meshes, and three DDS 2D arrays with one layer per
/// texture set (the layer is each vertex's data.x): BC3 sRGB albedo (alpha = cutout on masked sets, metallic on
/// opaque ones), BC5 normal xy, and BC3 sRGB material (rgb = emissive, a = roughness).
const CORAL_PACK: &str = "models/reef/corals.bin";
const CORAL_ALBEDO:MapSpec=("textures/reef/corals_albedo.dds",image_dds::ImageFormat::BC3RgbaUnormSrgb,wgpu::TextureFormat::Bc3RgbaUnormSrgb,[138,102,56,0]);
const CORAL_MATERIAL:MapSpec=("textures/reef/corals_material.dds",image_dds::ImageFormat::BC3RgbaUnormSrgb,wgpu::TextureFormat::Bc3RgbaUnormSrgb,[0,0,0,191]);
const CORAL_NORMAL:MapSpec=("textures/reef/corals_normal.dds",image_dds::ImageFormat::BC5RgUnorm,wgpu::TextureFormat::Bc5RgUnorm,[128,128,0,255]);
/// The impostor atlases (reef_impostor.rs; the path is only a label), one layer per variant: BC3 sRGB albedo +
/// coverage and BC3 object-space normal + view depth. 1x1 placeholders until the bake arrives.
const CORAL_IMPOSTOR_ALBEDO:MapSpec=("coral impostor albedo",image_dds::ImageFormat::BC3RgbaUnormSrgb,wgpu::TextureFormat::Bc3RgbaUnormSrgb,[0,0,0,0]);
const CORAL_IMPOSTOR_NORMAL:MapSpec=("coral impostor normal",image_dds::ImageFormat::BC3RgbaUnorm,wgpu::TextureFormat::Bc3RgbaUnorm,[128,255,128,128]);
pub(in crate::renderer) type MapSpec=(&'static str,image_dds::ImageFormat,wgpu::TextureFormat,[u8;4]);
/// corals.bin: per mesh nv, ni (u32 LE), nv 40-byte vertices (pos3, normal3, data4 = texture set, ao, u, v),
/// ni u32 indices.
struct MeshPack { bytes: Vec<u8>, meshes: Vec<(usize, usize, usize)> }
impl MeshPack {
    fn parse(bytes: Vec<u8>) -> Result<Self, String> {
        let mut meshes=Vec::new(); let mut offset=0usize;
        while offset<bytes.len() {
            let word=|o:usize| bytes.get(o..o+4).map(|b|u32::from_le_bytes(b.try_into().unwrap()) as usize);
            let (Some(nv),Some(ni))=(word(offset),word(offset+4)) else {return Err(format!("truncated header of mesh {}",meshes.len()));};
            let end=nv.checked_mul(40).and_then(|v|ni.checked_mul(4).map(|i|offset+8+v+i)).filter(|&e|e<=bytes.len())
                .ok_or_else(||format!("mesh {} overruns the pack",meshes.len()))?;
            let indices=&bytes[offset+8+nv*40..end];
            if ni%3!=0 || indices.chunks_exact(4).any(|i|u32::from_le_bytes(i.try_into().unwrap()) as usize>=nv) {
                return Err(format!("mesh {} has bad indices",meshes.len()));
            }
            meshes.push((offset+8,nv,ni)); offset=end;
        }
        Ok(Self{bytes,meshes})
    }
    fn vertices(&self, mesh: usize) -> &[u8] { let (o,nv,_)=self.meshes[mesh]; &self.bytes[o..o+nv*40] }
    fn indices(&self, mesh: usize) -> &[u8] { let (o,nv,ni)=self.meshes[mesh]; &self.bytes[o+nv*40..o+nv*40+ni*4] }
    fn has(&self, species: &crate::ocean::reef::Species) -> bool { species.variants.iter().flat_map(|v|v.meshes.iter()).all(|&m|m<self.meshes.len()) }
}
/// The texture arrays (DDS bytes) read at world install, dropped once uploaded.
struct CoralMaps {albedo:Arc<Vec<u8>>,normal:Arc<Vec<u8>>,material:Vec<u8>}
/// The coral files of `ReefMap::read_assets`.
pub(in crate::renderer) struct ReefAssets {pack:MeshPack,maps:CoralMaps}
/// The smallest generation step covering the wanted placement rate.
fn generation_rate(want: f32) -> f32 { GENERATION_RATES.iter().copied().find(|&r| r >= want).unwrap_or(GENERATION_RATES[GENERATION_RATES.len()-1]) }
impl ReefMap {
    /// Index submerged terrain at world upload. Actual candidate generation is
    /// streamed near the camera; cached cells reproduce exactly after eviction.
    pub(in crate::renderer) fn prepare(vertices: &[GpuVertex], batches: &[DrawBatch], volumes: &[WaterVolume],
        has_collision: bool, picmip: u32) -> Option<Self> {
        if !has_collision {
            eprintln!("[REEF] skipped: no collision world");
            return None;
        }
        if volumes.is_empty() {
            eprintln!("[REEF] skipped: no BSP water brush bounds");
            return None;
        }
        let pieces=index_ground(vertices,batches.iter(),volumes);
        eprintln!("[REEF] indexed {} seabed cells; candidates stream near camera (no map-wide cap)",pieces.len());
        if pieces.is_empty() {return None;}
        Some(Self {pieces,volumes:volumes.to_vec(),cells:BTreeMap::new(),last_cell:None,cell_order:Vec::new(),visible:Vec::new(),pending:Vec::new(),light:None,light_pass:0,gpu:None,groups:Vec::new(),flat:Vec::new(),draws:Vec::new(),shadow:ShadowPicture::default(),
            impostors:Vec::new(),impostor_order:Vec::new(),impostor_range:0..0,impostor_layers:Vec::new(),impostor_rx:None,impostors_ready:false,ao_casters:Vec::new(),
            gen_rate:0.0,coral_log:(0,None),coral_maps:None,coral_views:None,picmip,impostor_outlines:Vec::new(),coral_glow:false,pack:None,ao_templates:Vec::new(),soft_start:0})
    }

    fn generate_cell(key: (i32,i32), pieces: &[Piece], volumes: &[WaterVolume], collision: &mut CollisionWorld,
        visibility: Option<&Visibility>, rate: f32) -> Vec<Colony> {
        let hash = (key.0 as u32).wrapping_mul(0x9e3779b9) ^ (key.1 as u32).wrapping_mul(0x85ebca6b);
        let total_area = pieces.last().map_or(0.0, |p|p.cumulative_area);
        let mut colonies = Vec::new();
        let mut rng = Rng((0x4e43_4f52 ^ hash).wrapping_mul(0x3c6e_f372) ^ 0xa54f_f53a);
        // four trials per square metre at rate 1 (the reef's original density)
        let samples = (total_area*4.0*rate + rng.next()).floor().min(MAX_CELL_TRIALS as f32) as usize;
        for _ in 0..samples {
            colonies.extend(Self::sample(&mut rng, pieces, total_area, volumes, collision, visibility));
        }
        colonies
    }

    /// One placement trial.
    fn sample(rng: &mut Rng, pieces: &[Piece], total_area: f32, volumes: &[WaterVolume], collision: &mut CollisionWorld,
        visibility: Option<&Visibility>) -> Option<Colony> {
        let pick = rng.next()*total_area;
        let piece = pieces.get(pieces.partition_point(|p|p.cumulative_area <= pick).min(pieces.len().saturating_sub(1)))?;
        let [a,bp,c]=piece.vertices;
        let n=piece.normal;
        let mut r = rng.next(); let mut s = rng.next();
        if r+s>1.0 { r=1.0-r; s=1.0-s; }
        let p = a+(bp-a)*r+(c-a)*s;
        let probe=p+Vec3::Y*2.0;
        let level = volumes.iter().filter(|v| (0..3).all(|axis| probe[axis] >= v.minimum[axis] && probe[axis] <= v.maximum[axis]))
            .map(|v| v.maximum[1]).fold(f32::NEG_INFINITY, f32::max);
        let depth=(level-p.y)/U;
        if !depth.is_finite() || depth <= 0.0 || !is_water(collision, probe) { return None; }
        // Adapt Tidewater's crest/fore/back/patch/deep proportions to
        // arbitrary BSP floors. No authored island coordinates.
        let zone_depth = depth + (rng.next()*2.0-1.0)*ZONE_BLEND;
        let zone = if zone_depth<3.0 {0} else if zone_depth<6.0 {2} else if zone_depth<12.0 {1} else if zone_depth<18.0 {3} else {4};
        let kind=pick_coral(rng, zone)?;
        let t=&CORALS[kind];
        let variant=rng.pick(t.variants.len());
        let v=&t.variants[variant];
        let mut scale=rng.range(t.scale); let sy=rng.range(t.sy); let sx=rng.range(t.sxz);
        let q=Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n,t.align).normalize_or_zero()) * Quat::from_rotation_y(rng.next()*std::f32::consts::TAU);
        // Conservative envelope includes tilt and warp; skip shapes
        // that cannot fit without shrinking far below their authored size.
        let stretch=Vec3::new(sx,sy,1.0/sx); let stretch_max=stretch.max_element();
        let fit=(depth-MAX_TOP)/(v.radius*stretch_max+0.01);
        scale=scale.min(fit);
        if scale<t.scale[0]*0.4 {return None;}
        let radius=v.radius*scale*stretch_max+0.1;
        let origin=p/U-Vec3::Y*(t.sink*v.top*scale*sy);
        let top=(origin+Vec3::Y*radius)*U;
        if !is_water(collision,top) {return None;}
        // Check the colony's center above the base as well as its top.
        // A sloped or stacked brush cannot spawn coral in air.
        let center=(origin+Vec3::Y*(radius*0.6))*U;
        if !is_water(collision,center) {return None;}
        let cluster=visibility.and_then(|vis|vis.cluster_at(to_jka(probe)));
        // x: the water level (metres), which the over-water glow refracts through.
        let colors_info=[level/U,0.0,rng.next(),t.surface as f32];
        let instance=Instance { origin_scale:[origin.x,origin.y,origin.z,scale], q:q.to_array(), colors_info,
            stretch_flex:[stretch.x,stretch.y,stretch.z,0.0], ambient:[0;4] };
        Some(Colony {instance,species:kind,variant,radius,material:piece.material,
            cluster,threshold:rng.next(),water_level:level/U,depth,slope:n.y.clamp(-1.0,1.0).acos().to_degrees(),patch:patch_noise(origin),habitat:0.0})
    }

    /// Generates the cells within `range` cells of the eye (the draw range, see `prepare_frame`), nearest first.
    fn stream(&mut self, eye: Vec3, range: i32, collision: &mut CollisionWorld, visibility: Option<&Visibility>) {
        let key = cell(eye/U);
        if self.last_cell != Some((key,range)) {
            self.last_cell=Some((key,range));
            let keep=range+CACHE_MARGIN;
            self.cells.retain(|&(x,z),_| (x-key.0).abs()<=keep && (z-key.1).abs()<=keep);
            self.cell_order.clear();
            for x in key.0-range..=key.0+range {for z in key.1-range..=key.1+range {
                if self.pieces.contains_key(&(x,z)) {self.cell_order.push((x,z));}
            }}
            self.cell_order.sort_unstable_by_key(|&(x,z)| (x-key.0).pow(2)+(z-key.1).pow(2));
            // Pop the nearest cells first. No global budget can starve another cell.
            self.pending.clear();
            self.pending.extend(self.cell_order.iter().rev().copied().filter(|k|!self.cells.contains_key(k)));
        }
        if self.pending.is_empty() {return;}
        let start=std::time::Instant::now();
        for _ in 0..CELLS_PER_FRAME {
            let Some(k)=self.pending.pop() else {break;};
            if let Some(p)=self.pieces.get(&k) {
                let colonies=Self::generate_cell(k,p,&self.volumes,collision,visibility,self.gen_rate);
                self.cells.insert(k,ReefCell::new(colonies)); // empty cells are also cached
            }
            if start.elapsed().as_secs_f32()>=0.0015 {break;}
        }
        if self.pending.is_empty() {
            let count: usize = self.cells.values().map(|c|c.colonies.len()).sum();
            // Placement-side counts (before live depth/slope/material filters and culling).
            eprintln!("[REEF] nearby cells ready: {} cached cells, {count} candidates",self.cells.len());
        }
    }

    fn upload_maps(&mut self, device:&wgpu::Device, queue:&wgpu::Queue) {
        if self.coral_views.is_some() {return;}
        let maps=self.coral_maps.take();
        self.coral_views=Some([
            texture_array(device,queue,maps.as_ref().map(|m|m.albedo.as_slice()),CORAL_ALBEDO,self.picmip),
            texture_array(device,queue,maps.as_ref().map(|m|m.normal.as_slice()),CORAL_NORMAL,self.picmip),
            texture_array(device,queue,maps.as_ref().map(|m|m.material.as_slice()),CORAL_MATERIAL,self.picmip),
            texture_array(device,queue,None,CORAL_IMPOSTOR_ALBEDO,0),
            texture_array(device,queue,None,CORAL_IMPOSTOR_NORMAL,0),
        ]);
    }
    fn land_impostors(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, result:Result<super::reef_impostor::Atlases,String>) {
        self.impostor_rx=None;
        match result {
            Ok(atlases)=>if let Some(views)=self.coral_views.as_mut() {
                use super::reef_impostor::{PARAMS,NORMAL_MIPS};
                let size=PARAMS.size();
                views[3]=impostor_array(device,queue,&atlases.albedo,size,atlases.layers,PARAMS.mips,CORAL_IMPOSTOR_ALBEDO);
                views[4]=impostor_array(device,queue,&atlases.normal,size/2,atlases.layers,NORMAL_MIPS,CORAL_IMPOSTOR_NORMAL);
                self.impostor_outlines=atlases.outlines;
                if let Some(g)=self.gpu.as_mut() {g.rebind(device,views,&self.impostor_outlines);}
                self.impostors_ready=true;
            },
            Err(error)=>eprintln!("[REEF] impostors: {error}; corals keep their last mesh"),
        }
    }
    /// The whole reef for a map already in play, GPU objects included, so that the frame it appears on only draws it.
    /// None: the map has no place for corals, their assets are missing, or the map is gone (nobody else holds `stage`).
    fn build_live(map:Arc<crate::scene::PreparedMap>, target:LiveReefTarget, stage:&Arc<AtomicU32>)->Option<Self> {
        let next=|at:u32| {stage.store(at,Ordering::Relaxed);Arc::strong_count(stage)>1};
        let mut reef=Self::prepare(&map.vertices,&map.batches,&map.water_brush_bounds,true,target.picmip)?;
        drop(map);
        if !next(1) {return None;}
        reef.load_assets(||Self::read_assets(&target.base,target.game.as_deref()));
        reef.pack.as_ref()?;
        let (device,queue)=(&target.device,&target.queue);
        reef.upload_maps(device,queue);
        if !next(2) {return None;}
        if let Some(result)=reef.impostor_rx.take().and_then(|rx|rx.recv().ok()) {reef.land_impostors(device,queue,result);}
        if !next(3) {return None;}
        let (pack,views)=(reef.pack.as_ref()?,reef.coral_views.as_ref()?);
        let mut gpu=Gpu::new(device,queue,target.format,target.samples,&target.receiver,MAX_VISIBLE,pack,views,&reef.impostor_outlines);
        if reef.impostors_ready {gpu.ensure_impostor(device);}
        if let Some((format,samples))=target.glow {gpu.ensure_glow(device,format,samples);gpu.ensure_glow_copy(device);}
        if let Some(format)=target.shadows {gpu.ensure_shadow(device,views,format);}
        reef.gpu=Some(gpu);
        Some(reef)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn prepare_frame(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, format:wgpu::TextureFormat,
        samples:u32, settings:Settings, view_proj:Mat4, eye:Vec3, time:f32, sun:DirectionalSun, coral_light:CoralLight,
        visibility:Option<&Visibility>, cluster:Option<usize>, pvs:bool, collision:Option<&mut CollisionWorld>,
        wireframe:bool, receiver:&TidewaterReceiverBinding, ao_enabled:bool, pbr:bool,
        glow_source:Option<(wgpu::TextureFormat,u32)>, lod:(f32,i32,f32,f32),
        wave_height:f32, render_height:u32) {
        self.draws.clear();
        self.impostors.clear();
        self.impostor_range=0..0;
        self.soft_start=0;
        self.coral_glow=false;
        self.ao_casters.clear();
        let Some(collision)=collision else {return;};
        if self.pack.is_none() {return;}
        // Cached cells are generated at a step of the placement rate; a different step regenerates them.
        let want=settings.rate();
        if want<=0.0 {return;}
        let generation=generation_rate(want);
        if generation!=self.gen_rate {
            self.gen_rate=generation;
            self.cells.clear(); self.pending.clear(); self.last_cell=None;
        }
        // Draw range: r_reefDistance metres, or by default as far as the water lets you see (lod.3: the underwater
        // medium's cull distance, metres) along the water part of the sight line, out to AUTO_AIR_RANGE in air.
        // Generation, the scan and the cull all use it; the LOD settings never change it.
        let clarity_m=lod.3.max(1.0);
        let fixed=(settings.distance>0.0).then_some(settings.distance);
        let scan=fixed.unwrap_or(clarity_m.max(AUTO_AIR_RANGE));
        let range=(scan/CELL).ceil() as i32;
        self.stream(eye,range,collision,visibility);
        self.upload_maps(device,queue);
        // The impostor bake: bind its atlases when it lands (the bind group is rebuilt, nothing else).
        if let Some(result)=self.impostor_rx.as_ref().and_then(|rx|rx.try_recv().ok()) {
            self.land_impostors(device,queue,result);
        }
        if self.gpu.as_ref().is_none_or(|g|g.format!=format || g.samples!=samples) {
            let (Some(pack),Some(views))=(self.pack.as_ref(),self.coral_views.as_ref()) else {return;};
            self.gpu=Some(Gpu::new(device,queue,format,samples,receiver,MAX_VISIBLE,pack,views,&self.impostor_outlines));
        }
        let Some(g)=self.gpu.as_mut() else {return;};
        g.sync_receiver(device,receiver);
        if let (true,Some((glow_format,glow_samples)))=(pbr,glow_source) {
            g.ensure_glow(device,glow_format,glow_samples);
            self.coral_glow=true;
        }
        self.groups.resize_with(g.meshes.len(),Vec::new);
        for group in &mut self.groups {group.clear();}
        let keep=want/self.gen_rate; let eye_m=eye/U;
        // Out of the surf zone: the minimum depth grows with the wave height (live, like the other filters).
        let min_depth=settings.surf_min_depth(wave_height);
        // r_lodscale / r_lodbias like the models: the scale moves the authored switch distances (5 keeps them
        // as authored, a larger scale keeps detail further out), the bias steps every coral down that many LODs.
        // lod.2: extra LOD metres per metre of water crossed (0 in clear water). Each coral's LOD distance is its distance plus
        // the water between the eye and it (down to its colony's water level) times this, so the LOD switches, draw ranges and
        // AO range all follow water clarity and depth instead of a separate coral rule.
        let water_extra=lod.2.max(0.0);
        let lod_distance=lod.0.clamp(0.0,20.0)/LOD_SCALE_REFERENCE; let lod_bias=lod.1.max(0) as usize;
        let frustum=crate::renderer::lighting::local_shadows::ClipFrustum::from_view_proj(view_proj);
        let limits=[min_depth,settings.max_depth,settings.max_slope];
        let light_key=coral_light.key();
        if self.light.as_ref().is_none_or(|(key,at)|*key!=light_key && at.elapsed().as_secs_f32()>=LIGHT_SECONDS) {
            self.light=Some((light_key,std::time::Instant::now()));
            self.light_pass+=1;
        }
        let mut visible=std::mem::take(&mut self.visible);
        visible.clear();
        for &(x,z) in &self.cell_order {
            // Whole cells past the range (horizontal distance to the cell's nearest point) are skipped.
            let gap=|eye:f32,lo:f32|(lo-eye).max(eye-lo-CELL).max(0.0);
            if gap(eye_m.x,x as f32*CELL).hypot(gap(eye_m.z,z as f32*CELL))>scan {continue;}
            let Some(reef_cell)=self.cells.get_mut(&(x,z)) else {continue;};
            if reef_cell.colonies.is_empty() {continue;}
            // Whole cells outside the view or the eye cluster's PVS are rejected before their colonies are walked.
            if !frustum.intersects_aabb(reef_cell.min.to_array(),reef_cell.max.to_array()) {continue;}
            let cell_pvs=pvs && visibility.is_some();
            if cell_pvs && !reef_cell.clusters.iter().any(|&to|visibility.is_some_and(|v|v.r_in_pvs(cluster,to))) {continue;}
            // One cluster that passed covers every colony; several are tested per colony.
            let colony_pvs=cell_pvs && reef_cell.clusters.len()>1;
            reef_cell.set_limits(limits);
            reef_cell.set_light(&coral_light,self.light_pass);
            for c in &reef_cell.colonies {
                // u: the colony's place in the live density (0 kept first .. 1 thinned first).
                let u=c.threshold/keep;
                if u>=1.0 || !settings.permits(c.material) {continue;}
                // Static: no fade, the colony is in or out of its habitat; marginal ones grow smaller.
                let habitat=c.habitat;
                if u>=habitat {continue;}
                if colony_pvs && visibility.is_some_and(|v| !v.r_in_pvs(cluster,c.cluster)) {continue;}
                let pos=Vec3::from_array(c.instance.origin_scale[..3].try_into().unwrap());
                // LOD distance: air distance plus the water crossed, weighted by clarity.
                let air_m=pos.distance(eye_m);
                let water_m=crate::ocean::optics::path_under_plane(eye_m.to_array(),pos.to_array(),c.water_level);
                let distance=air_m+water_m*water_extra;
                let t=&CORALS[c.species]; let v=&t.variants[c.variant];
                let soft=t.surface==25;
                let radius=c.radius.max(0.01);
                let d=distance/radius;
                let impostor=if self.impostors_ready {self.impostor_layers.get(c.species).and_then(|v|v[c.variant])} else {None};
                // How far into its range the coral is (1 = the end): the draw distance, then its size.
                let reach=match fixed {
                    Some(metres)=>air_m/metres,
                    None=>(water_m/clarity_m).max(air_m/clarity_m.max(AUTO_AIR_RANGE)),
                };
                let size=air_m/(radius*SIZE_CULL_RADII);
                let ratio=reach.max(size);
                if ratio>=1.0 {continue;}
                // The range thins the reef over its last RANGE_BAND in density order (the corals r_reef drops first
                // leave first), each coral fading over its own FADE_BAND window, so no ring forms around the eye.
                let range_keep=soft_edge((1.0-ratio)/RANGE_BAND,c.patch);
                let u_fade=u*(1.0-FADE_BAND);
                if u_fade>=range_keep {continue;}
                let fade=(1.0-(range_keep-u_fade)/FADE_BAND).clamp(0.0,1.0);
                let r=Vec3::splat(c.radius*U); let pos_u=pos*U;
                if !frustum.intersects_aabb((pos_u-r).to_array(),(pos_u+r).to_array()) {continue;}
                let last=v.meshes.len()-1;
                // r_impostorSkipLods: straight from the authored mesh to the impostor (the LOD1/LOD2 meshes are
                // import_corals.py simplifications, not authored).
                let lod=if settings.skip_lods>0 && impostor.is_some() {0} else {
                    let step=t.lod[..t.lod.len()-1].iter().filter(|&&limit|d>=limit*lod_distance).count();
                    (step+lod_bias).min(last)
                };
                let air=air_m/radius;
                let mut instance=c.instance;
                instance.origin_scale[3]*=MARGIN_SCALE+(1.0-MARGIN_SCALE)*habitat;
                if let (true,Some(layer))=(air>=IMPOSTOR_LOD*lod_distance,impostor) {
                    instance.colors_info=[v.top*0.5,v.radius,c.water_level,layer as f32];
                    instance.stretch_flex[3]=fade;
                    visible.push((distance,IMPOSTOR,instance,v.meshes[0],c.radius,soft,c.threshold));
                } else {
                    if soft {instance.stretch_flex[3]=fade;} else {instance.origin_scale[3]*=1.0-fade;}
                    visible.push((distance,v.meshes[lod],instance,v.meshes[0],c.radius,soft,c.threshold));
                }
            }
        }
        // Over the budget the range stays and the density gives: keep the lowest density thresholds (the same fixed
        // per-colony value r_reef thins by), so the reef thins evenly over the whole range instead of stopping in a
        // disc around the eye.
        let in_range=visible.len();
        if in_range>MAX_VISIBLE {
            // The list stays nearest first.
            let mut thresholds:Vec<f32>=visible.iter().map(|c|c.6).collect();
            let limit=*thresholds.select_nth_unstable_by(MAX_VISIBLE,f32::total_cmp).1;
            visible.retain(|c|c.6<limit);
        }
        {
            let count=visible.len(); let now=std::time::Instant::now(); let (last,at)=self.coral_log;
            if count!=last && ((last==0)!=(count==0) || at.is_none_or(|t|now.duration_since(t).as_secs_f32()>=5.0)) {
                eprintln!("[REEF] corals visible: {count} of {in_range} in range");
                self.coral_log=(count,Some(now));
            }
        }
        if ao_enabled {
            // Same filtered visible population, independent of render LOD. Select
            // by apparent size, not species or insertion order. Soft cards are
            // alpha-cutout surfaces, so baking their solid triangles is incorrect.
            // Distance LOD: range follows r_lodscale (the water crossed is already in the distance); strength fades out over the last 40%.
            let ao_range=AO_RANGE_METRES*crate::renderer::ao_fields::range_scale(lod.0);
            let mut candidates:Vec<_> = visible.iter().filter(|(d,_,_,_,r,soft,_)|
                !*soft && *d < ao_range && *d < *r * 32.0).collect();
            let score=|v:&&Candidate| v.0 / v.4.max(0.01);
            if candidates.len()>MAX_REEF_CASTERS {
                candidates.select_nth_unstable_by(MAX_REEF_CASTERS,|a,b|score(a).total_cmp(&score(b)));
                candidates.truncate(MAX_REEF_CASTERS);
            }
            candidates.sort_unstable_by(|a,b|score(a).total_cmp(&score(b)));
            for &(distance,_,instance,base,_,_,_) in candidates {
                let origin=Vec3::from_array(instance.origin_scale[..3].try_into().unwrap())*U;
                let stretch=Vec3::from_array(instance.stretch_flex[..3].try_into().unwrap());
                let matrix=Mat4::from_scale_rotation_translation(stretch*instance.origin_scale[3],Quat::from_array(instance.q),origin);
                let strength=crate::renderer::ao_fields::distance_fade(distance,ao_range);
                let Some(pack)=self.pack.as_ref() else {break;};
                self.ao_casters.push(AoCaster{triangles:ao_template(&mut self.ao_templates,pack,base),matrix,strength});
            }
        }
        for &(distance,mesh,instance,_,_,_,_) in &visible {
            if mesh==IMPOSTOR {self.impostor_order.push((distance,instance));} else {self.groups[mesh].push(instance);}
        }
        visible.clear();self.visible=visible;
        // Impostors front to back: their pass discards (coverage) and overlaps heavily, so nearest first lets the
        // depth test reject the hidden quads before the 3-view fetches instead of shading every layer.
        self.impostor_order.sort_unstable_by(|a,b|a.0.total_cmp(&b.0));
        self.impostors.extend(self.impostor_order.drain(..).map(|(_,instance)|instance));
        self.flat.clear();
        for (mesh,group) in self.groups.iter().enumerate() {
            if group.is_empty(){continue;}
            let start=self.flat.len() as u32;self.flat.extend_from_slice(group);self.draws.push((mesh,start..self.flat.len() as u32));
        }
        if !self.impostors.is_empty() {
            let start=self.flat.len() as u32;self.flat.extend_from_slice(&self.impostors);self.impostor_range=start..self.flat.len() as u32;
            g.ensure_impostor(device);
        }
        if self.flat.is_empty(){return;}
        // Hard meshes first, soft after, so each pipeline is one contiguous run.
        let groups=&self.groups;
        let is_soft=|mesh:usize| groups[mesh][0].colors_info[3] as u32==25;
        // Within a run the mesh with the nearest coral goes first; a group's first instance is its nearest.
        let nearest=|mesh:usize| Vec3::from_slice(&groups[mesh][0].origin_scale[..3]).distance_squared(eye_m);
        self.draws.sort_by(|(a,_),(b,_)|is_soft(*a).cmp(&is_soft(*b)).then(nearest(*a).total_cmp(&nearest(*b))));
        self.soft_start=self.draws.partition_point(|(mesh,_)|!is_soft(*mesh));
        if wireframe {g.ensure_wireframe(device);}
        queue.write_buffer(&g.instances,0,bytemuck::cast_slice(&self.flat));
        if let (false,Some(args))=(self.draws.is_empty(),g.args.as_ref()) {
            let records:Vec<crate::renderer::DrawIndexedIndirectArgs>=self.draws.iter().map(|(mesh,instances)|{
                let m=&g.meshes[*mesh];
                crate::renderer::DrawIndexedIndirectArgs{index_count:m.indices.end-m.indices.start,instance_count:instances.end-instances.start,
                    first_index:m.indices.start,base_vertex:m.base_vertex,first_instance:instances.start}
            }).collect();
            queue.write_buffer(args,0,bytemuck::cast_slice(&records));
        }
        let (light,beam)=under_water(-Vec3::from_array(sun.direction).normalize_or_zero());
        let f=Frame {view_proj:view_proj.to_cols_array_2d(),eye_time:[eye_m.x,eye_m.y,eye_m.z,time],
            sun:[light.x,light.y,light.z,(sun.intensity/100.0).clamp(0.0,2.0)*beam],sun_color:[sun.color[0],sun.color[1],sun.color[2],f32::from(u8::from(pbr))],
            // sun_color.w: r_pbr, for the corals' companion maps (normal, roughness, metallic, emissive).
            // wind.x: the render height in pixels (vs_impostor's mip estimate for the fitted card).
            // wind.y: an 8-bit scene target, where the shader rolls its highlights off before they clip.
            wind:[render_height as f32,f32::from(u8::from(format!=wgpu::TextureFormat::Rgba16Float)),0.0,0.0]};
        queue.write_buffer(&g.uniform,0,bytemuck::bytes_of(&f));
    }
    /// The corals' shadow map: lays its picture out again when something in it changed, and returns where it lies,
    /// the water plane it was made for and its id. The corals stand still, so that is when the eye has moved
    /// `SHADOW_STEP`, the sun or the water plane has moved, a density or habitat setting changed, or cells of the
    /// window were generated. After `prepare_frame`; `slope`, `plane`: `OceanGpu::tidewater_coral_sun`.
    /// `sun_share`: the sun's part of the light at a point (map units), for shadows laid over the scene
    /// (`life_shadows.rs`); None for Tidewater's receivers, which weigh the shadow themselves.
    pub(in crate::renderer) fn prepare_shadow(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, settings:Settings, eye:Vec3,
        slope:[f32;2], plane:f32, wave_height:f32, sun_share:Option<&dyn Fn(Vec3)->f32>) -> Option<(FishShadowWindow,f32,u64)> {
        let format=if sun_share.is_some() {crate::ocean::DECAL_FORMAT} else {crate::ocean::FISH_SHADOW_FORMAT};
        let want=settings.rate();
        let (Some(g),Some(views))=(self.gpu.as_mut(),self.coral_views.as_ref()) else {return None;};
        if want<=0.0 || self.gen_rate<=0.0 {return None;}
        let eye_m=eye/U;
        let s=&mut self.shadow;
        let held=s.key.as_ref();
        let near=held.filter(|k|(k.anchor[0]-eye_m.x).hypot(k.anchor[1]-eye_m.z)<SHADOW_STEP).map(|k|k.anchor);
        let anchor=near.unwrap_or([eye_m.x,eye_m.z]);
        // A slope step this small moves a shadow 10 m under its caster by 3 cm, a texel.
        let slope=held.filter(|k|(k.slope[0]-slope[0]).hypot(k.slope[1]-slope[1])<0.003).map_or(slope,|k|k.slope);
        let limits=[settings.surf_min_depth(wave_height),settings.max_depth,settings.max_slope];
        // Cells whose corals can land in the window: its half width, and a coral 10 m higher or lower.
        let reach=((CORAL_SPAN_M*0.5+10.0*slope[0].hypot(slope[1]))/CELL).ceil() as i32;
        let middle=cell(Vec3::new(anchor[0],0.0,anchor[1]));
        let keys=||(middle.0-reach..=middle.0+reach).flat_map(move |x|(middle.1-reach..=middle.1+reach).map(move |z|(x,z)));
        let ready=keys().filter(|k|self.cells.contains_key(k)).count();
        let key=ShadowKey{anchor,slope,plane,settings,limits,gen_rate:self.gen_rate,lit:sun_share.map(|_|self.light_pass),ready};
        let now=std::time::Instant::now();
        if let (true,Some(held),Some((window,id,at)))=(g.shadow.as_ref().is_some_and(|shadow|shadow.format==format),held,s.shown.as_ref()) {
            // Around a fresh eye the cells arrive a few per frame: a picture every so often, then the whole one.
            let streaming=!self.pending.is_empty() && ShadowKey{ready,..*held}==key
                && now.duration_since(*at).as_secs_f32()<SHADOW_STREAM_SECONDS;
            if *held==key || streaming {return Some((*window,plane,*id));}
        }
        let keep=want/self.gen_rate;
        let plane_m=plane/U;
        // Corals r_reefDistance does not draw cast nothing.
        let drawn=if settings.distance>0.0 {settings.distance} else {f32::INFINITY};
        let mut casters=Vec::<(usize,bool,Instance,f32)>::new();
        for k in keys() {
            let Some(reef_cell)=self.cells.get_mut(&k) else {continue;};
            reef_cell.set_limits(limits);
            for c in &reef_cell.colonies {
                if c.threshold/keep>=c.habitat.min(1.0) || !settings.permits(c.material) {continue;}
                let pos=Vec3::from_array(c.instance.origin_scale[..3].try_into().unwrap());
                if pos.distance(eye_m)>=drawn {continue;}
                let t=&CORALS[c.species];
                let strength=sun_share.map_or(1.0,|share|share(c.lit_at()));
                if strength<0.02 {continue;}
                let mut instance=c.instance;
                instance.origin_scale[3]*=MARGIN_SCALE+(1.0-MARGIN_SCALE)*c.habitat;
                instance.colors_info[1]=strength;
                casters.push((*t.variants[c.variant].meshes.last().unwrap(),t.surface==25,instance,c.radius));
            }
        }
        // The window lies at the corals' own height, so a low sun does not slide it off the seabed round the eye.
        let height=if casters.is_empty() {eye_m.y} else {casters.iter().map(|c|c.2.origin_scale[1]).sum::<f32>()/casters.len() as f32};
        let window=FishShadowWindow::corals(Vec3::new(anchor[0],height-plane_m,anchor[1]),slope);
        casters.retain(|(_,_,i,radius)|window.holds(Vec3::new(i.origin_scale[0],i.origin_scale[1]-plane_m,i.origin_scale[2]),*radius));
        // Hard meshes first, soft after, one run per mesh.
        casters.sort_unstable_by_key(|(mesh,soft,..)|(*soft,*mesh));
        s.draws.clear();
        for (i,(mesh,soft,..)) in casters.iter().enumerate() {
            let i=i as u32;
            match s.draws.last_mut() {
                Some((last,_,run)) if last==mesh=>run.end=i+1,
                _=>s.draws.push((*mesh,*soft,i..i+1)),
            }
        }
        let instances:Vec<Instance>=casters.iter().map(|c|c.2).collect();
        g.prepare_shadow(device,queue,views,&instances,&window,plane_m,format);
        let id=next_picture();
        s.key=Some(key);
        s.shown=Some((window,id,now));
        Some((window,plane,id))
    }
    /// Draws the picture `prepare_shadow` laid out (`OceanGpu::show_tidewater_coral_shadows`, `LifeShadowDecal::draw`).
    pub(in crate::renderer) fn draw_shadow(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some((g,shadow))=self.gpu.as_ref().and_then(|g|g.shadow.as_ref().map(|s|(g,s))) else {return;};
        if self.shadow.draws.is_empty() {return;}
        pass.set_bind_group(0,&shadow.bind,&[]);
        pass.set_vertex_buffer(0,g.vertices.slice(..));pass.set_vertex_buffer(1,shadow.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..),wgpu::IndexFormat::Uint32);
        let mut bound=None;
        for (mesh,soft,instances) in &self.shadow.draws {
            if bound!=Some(*soft) {pass.set_pipeline(&shadow.pipelines[usize::from(*soft)]);bound=Some(*soft);}
            let m=&g.meshes[*mesh];
            pass.draw_indexed(m.indices.clone(),m.base_vertex,instances.clone());
        }
    }
    /// Whether the picture `prepare_shadow` laid out has a coral in it.
    pub(in crate::renderer) fn casts_shadows(&self)->bool { !self.shadow.draws.is_empty() }
    pub(in crate::renderer) fn ao_casters(&self)->&[AoCaster] { &self.ao_casters }
    /// Read the coral meshes and texture arrays through the game asset path (dinurdo-assets.pk4). Needs no map,
    /// so a map load runs it beside the world upload.
    pub(in crate::renderer) fn read_assets(base:&std::path::Path, game:Option<&std::path::Path>)->Result<ReefAssets,String> {
        let mut assets=crate::renderer::AssetSearchPath::open_game(base,game).map_err(|error|format!("asset path: {error}"))?;
        let mut read=|qpath:&str| match assets.read(qpath,96*1024*1024) {
            Ok(Some(asset))=>Ok(asset.bytes),
            Ok(None)=>Err(format!("{qpath} missing (dinurdo-assets.pk4)")),
            Err(error)=>Err(format!("{qpath}: {error}")),
        };
        let pack=MeshPack::parse(read(CORAL_PACK)?)?;
        if pack.meshes.len()!=CORAL_MESHES {return Err(format!("{} meshes, the coral table expects {CORAL_MESHES} (rerun import_corals.py)",pack.meshes.len()));}
        if !CORALS.iter().all(|s|pack.has(s)) {return Err("the pack lacks the coral templates".to_owned());}
        let maps=CoralMaps{albedo:Arc::new(read(CORAL_ALBEDO.0)?),normal:Arc::new(read(CORAL_NORMAL.0)?),material:read(CORAL_MATERIAL.0)?};
        Ok(ReefAssets{pack,maps})
    }
    /// Install the corals' assets, from `read` unless they are already here; the maps are uploaded with the reef
    /// GPU state, then dropped. Any failure leaves the reef undrawn.
    pub(in crate::renderer) fn load_assets(&mut self, read:impl FnOnce()->Result<ReefAssets,String>) {
        if self.gpu.is_some() || (self.pack.is_some() && (self.coral_maps.is_some() || self.coral_views.is_some())) {return;}
        match read() {
            Ok(ReefAssets{pack,maps})=>{
                // Layers follow the table (species, then variant), like the bake.
                let mut layer=0u32;
                self.impostor_layers=CORALS.iter().map(|s|s.variants.iter().map(|v|{
                    let last=*v.meshes.last().unwrap();
                    let keep=(pack.meshes[last].2/3>=IMPOSTOR_MIN_TRIANGLES).then_some(layer);
                    layer+=1;keep
                }).collect()).collect();
                self.impostors_ready=false;
                self.impostor_rx=Some(super::reef_impostor::spawn(Arc::new(pack.bytes.clone()),pack.meshes.clone(),
                    Arc::clone(&maps.albedo),Arc::clone(&maps.normal)));
                self.pack=Some(pack);self.coral_maps=Some(maps);eprintln!("[REEF] corals: {} authored shapes ready",CORALS.len());
            }
            Err(error)=>eprintln!("[REEF] corals: {error}; reef not drawn"),
        }
    }
    /// One run per pipeline: a single multi_draw_indexed_indirect over the prepared args when the device has
    /// INDIRECT_FIRST_INSTANCE, else the per-mesh draw_indexed loop. `pipelines` is [hard, soft].
    fn submit(&self, pass:&mut wgpu::RenderPass<'_>, g:&Gpu, pipelines:[&wgpu::RenderPipeline;2]) {
        let n=self.draws.len();
        if let Some(args)=g.args.as_ref() {
            let stride=std::mem::size_of::<crate::renderer::DrawIndexedIndirectArgs>() as u64;
            if self.soft_start>0 {pass.set_pipeline(pipelines[0]);pass.multi_draw_indexed_indirect(args,0,self.soft_start as u32);}
            if self.soft_start<n {pass.set_pipeline(pipelines[1]);pass.multi_draw_indexed_indirect(args,self.soft_start as u64*stride,(n-self.soft_start) as u32);}
            return;
        }
        for (i,(mesh,instances)) in self.draws.iter().enumerate() {
            if i==0 || i==self.soft_start {pass.set_pipeline(pipelines[(i>=self.soft_start) as usize]);}
            let m=&g.meshes[*mesh];
            pass.draw_indexed(m.indices.clone(),m.base_vertex,instances.clone());
        }
    }
    fn bind(pass:&mut wgpu::RenderPass<'_>, g:&Gpu) {
        pass.set_bind_group(0,&g.bind,&[]);
        pass.set_bind_group(1,&g.receiver_bind,&[]);
        pass.set_vertex_buffer(0,g.vertices.slice(..));pass.set_vertex_buffer(1,g.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..),wgpu::IndexFormat::Uint32);
    }
    /// The coral meshes; `draw_impostors` after it (split so r_gpuTimings can time each).
    pub(in crate::renderer) fn draw(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=self.gpu.as_ref() else {return;};
        if self.draws.is_empty() {return;}
        Self::bind(pass,g);
        self.submit(pass,g,[&g.hard,&g.soft]);
    }
    /// Impostors last, nearest first: one instanced quad per coral, the instances read through slot 0 (no mesh
    /// vertices). Binds its own state, so it does not depend on `draw` having run.
    pub(in crate::renderer) fn draw_impostors(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=self.gpu.as_ref() else {return;};
        let (false,Some(pipeline))=(self.impostor_range.is_empty(),g.impostor.as_ref()) else {return;};
        Self::bind(pass,g);
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0,g.instances.slice(..));
        pass.set_index_buffer(g.card_indices.slice(..),wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..CARD_INDICES.len() as u32,0,self.impostor_range.clone());
    }
    /// JKA authored glow: the authored corals' emissive maps into the glow source (bloom), reusing the colour
    /// pass's filtered instance ranges and LODs. Needs the pipelines `prepare_frame` built for the glow source;
    /// nothing is drawn with r_pbr off (the emissive map is not shown then either).
    /// `over_water`: the frame captured `glow_copy_view` before its water surface and the eye is above water, so
    /// the glow tests against that copy instead of the scene depth (which holds the surface).
    pub(in crate::renderer) fn draw_glow(&self, pass:&mut wgpu::RenderPass<'_>, over_water:bool) {
        let Some(g)=self.gpu.as_ref() else {return;};
        let Some((_,_,pipelines))=g.glow.as_ref() else {return;};
        if !self.coral_glow || self.draws.is_empty() {return;}
        Self::bind(pass,g);
        if let (true,Some((_,_,copy)),Some((_,bind)))=(over_water,g.glow_copy.as_ref(),g.copy_bind.as_ref()) {
            pass.set_bind_group(2,bind,&[]);
            self.submit(pass,g,[&copy[0],&copy[1]]);
        } else {
            self.submit(pass,g,[&pipelines[0],&pipelines[1]]);
        }
    }
    /// After `prepare_frame`: ready the over-water glow for the ocean's pre-surface depth copy (pipelines on first
    /// use, the bind group when the view changes). No-op without this frame's glow replay.
    pub(in crate::renderer) fn prepare_glow_copy(&mut self, device:&wgpu::Device, depth:&wgpu::TextureView) {
        if !self.coral_glow || self.draws.is_empty() {return;}
        let Some(g)=self.gpu.as_mut() else {return;};
        g.ensure_glow_copy(device);
        if g.copy_bind.as_ref().is_some_and(|(view,_)|view==depth) {return;}
        let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef glow opaque depth copy"),layout:&g.copy_layout,
            entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(depth)}]});
        g.copy_bind=Some((depth.clone(),bind));
    }
    /// The depth copy view the over-water glow is bound to, if ready.
    pub(in crate::renderer) fn glow_copy_view(&self) -> Option<&wgpu::TextureView> {
        self.gpu.as_ref().filter(|g|g.glow_copy.is_some()).and_then(|g|g.copy_bind.as_ref()).map(|(view,_)|view)
    }
    pub(in crate::renderer) fn draw_wireframe(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=self.gpu.as_ref() else {return;};
        if let (false,Some(wire))=(self.draws.is_empty(),g.wire.as_ref()) {
            Self::bind(pass,g);
            self.submit(pass,g,[wire,wire]);
        }
        // Impostors: each as its fitted card (the octagon vs_impostor places).
        if let (false,Some(wire))=(self.impostor_range.is_empty(),g.wire_impostor.as_ref()) {
            Self::bind(pass,g);
            pass.set_pipeline(wire);
            pass.set_vertex_buffer(0,g.instances.slice(..));
            pass.set_index_buffer(g.card_indices.slice(..),wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..CARD_INDICES.len() as u32,0,self.impostor_range.clone());
        }
    }
}
// High-detail geometry of one base mesh in engine units, decoded on first actual AO use and
// shared by every caster of that variant while the map is loaded.
fn ao_template(cache:&mut Vec<Option<TriangleList>>,pack:&MeshPack,base:usize)->TriangleList {
    if cache.len()<pack.meshes.len() {cache.resize(pack.meshes.len(),None);}
    Arc::clone(cache[base].get_or_insert_with(|| {
        let (vertices,indices)=(pack.vertices(base),pack.indices(base));
        // Position at byte 0, normal at byte 12.
        let vec3=|i:usize,at:usize| -> [f32;3] {std::array::from_fn(|a| f32::from_le_bytes(vertices[i*40+at+a*4..i*40+at+a*4+4].try_into().unwrap()))};
        Arc::new(indices.chunks_exact(12).map(|t| {
            let corners:[usize;3]=std::array::from_fn(|j|u32::from_le_bytes(t[j*4..j*4+4].try_into().unwrap()) as usize);
            outward_triangle(corners.map(|i|vec3(i,0).map(|x|x*U)),corners.map(|i|vec3(i,12)))
        }).collect())
    }))
}
/// One authored texture array (the corals, the reef fish): every layer's mip chain as BC when the device supports it, else
/// decoded to RGBA8. A 1x1 single-layer constant when the file is absent or malformed (or the option is off).
/// `picmip` drops that many top mips (these are `textures/` images, so `r_picmip` applies to them).
pub(in crate::renderer) fn texture_array(device:&wgpu::Device,queue:&wgpu::Queue,bytes:Option<&[u8]>,spec:MapSpec,picmip:u32)->wgpu::TextureView {
    let (qpath,expected,bc_format,fallback)=spec;
    let srgb=bc_format==wgpu::TextureFormat::Bc3RgbaUnormSrgb;
    let rgba_format=if srgb {wgpu::TextureFormat::Rgba8UnormSrgb} else {wgpu::TextureFormat::Rgba8Unorm};
    let create=|format:wgpu::TextureFormat,width:u32,height:u32,layers:u32,mips:u32,data:&[u8]|device.create_texture_with_data(queue,&wgpu::TextureDescriptor{
        label:Some(qpath),size:wgpu::Extent3d{width,height,depth_or_array_layers:layers},mip_level_count:mips,sample_count:1,
        dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]},
        wgpu::util::TextureDataOrder::LayerMajor,data).create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()});
    let decoded=bytes.map(|bytes|->Result<wgpu::TextureView,String> {
        let dds=image_dds::ddsfile::Dds::read(std::io::Cursor::new(bytes)).map_err(|e|e.to_string())?;
        let surface=image_dds::Surface::from_dds(&dds).map_err(|e|e.to_string())?;
        if surface.image_format!=expected || surface.layers==0 || surface.layers>256 || surface.depth!=1 || surface.width%4!=0 || surface.height%4!=0
            || surface.mipmaps!=32-surface.width.max(surface.height).leading_zeros() {
            return Err(format!("unexpected layout {:?} {}x{}x{} ({} mips)",surface.image_format,surface.width,surface.height,surface.layers,surface.mipmaps));
        }
        // A BC base level must stay whole 4x4 blocks, which bounds the skip.
        let mut skip=picmip.min(surface.mipmaps-1);
        while skip>0 && [surface.width,surface.height].iter().any(|&side|side>>skip<4 || (side>>skip)%4!=0) {skip-=1;}
        let mut kept=Vec::new();
        let surface=if skip==0 {surface} else {
            for layer in 0..surface.layers {
                for mip in skip..surface.mipmaps {
                    kept.extend_from_slice(surface.get(layer,0,mip).ok_or_else(||format!("layer {layer} mip {mip} missing"))?);
                }
            }
            image_dds::Surface{width:surface.width>>skip,height:surface.height>>skip,depth:1,layers:surface.layers,
                mipmaps:surface.mipmaps-skip,image_format:surface.image_format,data:&kept[..]}
        };
        if device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            Ok(create(bc_format,surface.width,surface.height,surface.layers,surface.mipmaps,surface.data))
        } else {
            let rgba=surface.decode_rgba8().map_err(|e|e.to_string())?;
            Ok(create(rgba_format,rgba.width,rgba.height,rgba.layers,rgba.mipmaps,&rgba.data))
        }
    });
    match decoded {
        Some(Ok(view))=>view,
        Some(Err(error))=>{eprintln!("[REEF] {qpath}: {error}; drawn without its texture");create(rgba_format,1,1,1,1,&fallback)}
        None=>create(rgba_format,1,1,1,1,&fallback),
    }
}
/// A baked impostor atlas (BC3 2D array, layer-major with `mips` levels): as BC when the device has it, else
/// decoded to RGBA8.
pub(in crate::renderer) fn impostor_array(device:&wgpu::Device,queue:&wgpu::Queue,bc:&[u8],size:u32,layers:u32,mips:u32,spec:MapSpec)->wgpu::TextureView {
    let (label,image_format,bc_format,_)=spec;
    let srgb=bc_format==wgpu::TextureFormat::Bc3RgbaUnormSrgb;
    let (format,data)=if device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {(bc_format,std::borrow::Cow::Borrowed(bc))} else {
        let surface=image_dds::Surface{width:size,height:size,depth:1,layers,mipmaps:mips,image_format,data:bc};
        match surface.decode_rgba8() {
            Ok(rgba)=>(if srgb {wgpu::TextureFormat::Rgba8UnormSrgb} else {wgpu::TextureFormat::Rgba8Unorm},std::borrow::Cow::Owned(rgba.data)),
            Err(error)=>{eprintln!("[REEF] {label}: {error}");return texture_array(device,queue,None,spec,0);}
        }
    };
    device.create_texture_with_data(queue,&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:size,height:size,depth_or_array_layers:layers},
        mip_level_count:mips,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]},
        wgpu::util::TextureDataOrder::LayerMajor,&data).create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()})
}
/// What a reef built during play has to match.
pub(in crate::renderer) struct LiveReefTarget {
    pub device:wgpu::Device, pub queue:wgpu::Queue, pub format:wgpu::TextureFormat, pub samples:u32,
    pub receiver:TidewaterReceiverBinding,
    /// The authored glow source, if corals replay into it.
    pub glow:Option<(wgpu::TextureFormat,u32)>,
    /// The format of their shadow map, if they cast.
    pub shadows:Option<wgpu::TextureFormat>, pub picmip:u32,
    pub base:std::path::PathBuf, pub game:Option<std::path::PathBuf>,
}
/// `r_reef` switched on after the map was uploaded without it: the reef is built on a worker and handed over whole.
/// It belongs to the world, so a map change drops it.
pub(in crate::renderer) enum LiveReef {
    Wanted(Arc<crate::scene::PreparedMap>),
    Building { stage:Arc<AtomicU32>, result:std::sync::mpsc::Receiver<Option<Box<ReefMap>>> },
}
impl LiveReef {
    const STAGES:[&'static str;4]=["Finding the sea bed","Loading corals","Preparing distant corals","Building shaders"];
    pub(in crate::renderer) fn hud_progress(&self)->Option<(&'static str,u32,u32)> {
        let Self::Building{stage,..}=self else {return None;};
        let at=stage.load(Ordering::Relaxed);
        Some((Self::STAGES[at as usize],at,Self::STAGES.len() as u32))
    }
    pub(in crate::renderer) fn start(slot:&mut Option<Self>,target:impl FnOnce()->LiveReefTarget) {
        let map=match slot.take() {Some(Self::Wanted(map))=>map,other=>{*slot=other;return;}};
        let target=target();
        let stage=Arc::new(AtomicU32::new(0));let report=Arc::clone(&stage);
        let (tx,result)=std::sync::mpsc::channel();
        match std::thread::Builder::new().name("reef-live".into()).spawn(move || {
            crate::renderer::lighting::sun_bake::lower_priority();
            let started=std::time::Instant::now();
            let reef=ReefMap::build_live(map,target,&report);
            eprintln!("[REEF] live build: {} in {:.0} ms",if reef.is_some() {"ready"} else {"no reef"},started.elapsed().as_secs_f64()*1000.0);
            let _=tx.send(reef.map(Box::new));
        }) {
            Ok(_)=>*slot=Some(Self::Building{stage,result}),
            Err(error)=>eprintln!("[REEF] live build worker: {error}"),
        }
    }
    pub(in crate::renderer) fn finish(slot:&mut Option<Self>,reef:&mut Option<ReefMap>) {
        use std::sync::mpsc::TryRecvError;
        let Some(Self::Building{result,..})=slot.as_ref() else {return;};
        match result.try_recv() {
            Err(TryRecvError::Empty)=>return,
            Ok(built)=>*reef=built.map(|built|*built),
            Err(TryRecvError::Disconnected)=>eprintln!("[REEF] live build stopped; reef not drawn"),
        }
        *slot=None;
    }
}
struct Mesh {indices:Range<u32>,base_vertex:i32}
/// The impostor card's triangles: a fan over vs_impostor's eight fitted corners.
const CARD_INDICES:[u16;18]=[0,1,2,0,2,3,0,3,4,0,4,5,0,5,6,0,6,7];
struct Gpu {
    format:wgpu::TextureFormat,samples:u32,hard:wgpu::RenderPipeline,soft:wgpu::RenderPipeline,
    vertices:wgpu::Buffer,indices:wgpu::Buffer,instances:wgpu::Buffer,uniform:wgpu::Buffer,
    bind:wgpu::BindGroup,meshes:Vec<Mesh>,
    /// The impostor card: a fan over the eight corners vs_impostor fits per coral.
    card_indices:wgpu::Buffer,
    /// Group 0's layout and sampler, kept so the impostor atlases can be bound when their bake lands.
    bind_layout:wgpu::BindGroupLayout,sampler:wgpu::Sampler,
    /// Indirect args, one record per draw run entry (present when the device has INDIRECT_FIRST_INSTANCE).
    args:Option<wgpu::Buffer>,
    shader:wgpu::ShaderModule,layout:wgpu::PipelineLayout,wire:Option<wgpu::RenderPipeline>,wire_impostor:Option<wgpu::RenderPipeline>,
    /// The impostor quads (`vs_impostor` / `fs_impostor`), built on the first frame that draws one.
    impostor:Option<wgpu::RenderPipeline>,
    /// Authored-glow replay (hard, soft), built on first use for the glow source's format.
    glow:Option<(wgpu::TextureFormat,u32,[wgpu::RenderPipeline;2])>,
    /// Above-water glow replay against the ocean's pre-surface depth copy: its layout, the glow pipelines
    /// (hard, soft) for the glow format, and the bind group of the copy view it was built for.
    copy_layout:wgpu::BindGroupLayout, copy_pipeline_layout:wgpu::PipelineLayout,
    glow_copy:Option<(wgpu::TextureFormat,u32,[wgpu::RenderPipeline;2])>,
    copy_bind:Option<(wgpu::TextureView,wgpu::BindGroup)>,
    receiver_layout:wgpu::BindGroupLayout, receiver_bind:wgpu::BindGroup, receiver_generation:Option<u64>,
    /// The corals' shadow map pass, made when they first cast.
    shadow:Option<ShadowGpu>,
}
struct ShadowGpu {
    /// Of the map it draws into.
    format:wgpu::TextureFormat,
    /// Hard, soft.
    pipelines:[wgpu::RenderPipeline;2],
    uniform:wgpu::Buffer,bind:wgpu::BindGroup,
    instances:wgpu::Buffer,capacity:usize,
}
impl Gpu {
    fn new(device:&wgpu::Device,_queue:&wgpu::Queue,format:wgpu::TextureFormat,samples:u32,receiver:&TidewaterReceiverBinding,capacity:usize,pack:&MeshPack,coral:&[wgpu::TextureView;5],outlines:&[[f32;4]])->Self {
        let mut vertices=Vec::<u8>::new();let mut indices=Vec::<u8>::new();let mut meshes=Vec::new();
        for mesh in 0..pack.meshes.len() {
            let base_vertex=(vertices.len()/40) as i32;let start=(indices.len()/4) as u32;
            vertices.extend_from_slice(pack.vertices(mesh));
            indices.extend_from_slice(pack.indices(mesh));
            meshes.push(Mesh{indices:start..(indices.len()/4) as u32,base_vertex});
        }
        let vertices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef coral vertices"),contents:&vertices,usage:wgpu::BufferUsages::VERTEX});
        let indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef coral indices"),contents:&indices,usage:wgpu::BufferUsages::INDEX});
        let instances=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef visible instances"),size:(capacity*std::mem::size_of::<Instance>()) as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let args=device.features().contains(wgpu::Features::INDIRECT_FIRST_INSTANCE).then(||device.create_buffer(&wgpu::BufferDescriptor{
            label:Some("Reef indirect args"),size:(meshes.len()*std::mem::size_of::<crate::renderer::DrawIndexedIndirectArgs>()) as u64,
            usage:wgpu::BufferUsages::INDIRECT|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}));
        let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef frame"),size:std::mem::size_of::<Frame>() as u64,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Reef coral maps"),address_mode_u:wgpu::AddressMode::Repeat,address_mode_v:wgpu::AddressMode::Repeat,mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,anisotropy_clamp:8,..Default::default()});
        let array_entry=|binding:u32|wgpu::BindGroupLayoutEntry{binding,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None};
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Reef layout"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
            // 2-4: albedo / normal / material arrays, 5-6: impostor albedo / normal-depth atlases (sampled with binding 1)
            array_entry(2),array_entry(3),array_entry(4),array_entry(5),array_entry(6),
            // 7: the impostors' fitted-card data (impostor::outlines), read by vs_impostor
            wgpu::BindGroupLayoutEntry{binding:7,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only:true},has_dynamic_offset:false,min_binding_size:None},count:None},
        ]});
        let outline=Self::outline_buffer(device,outlines);
        let bind=Self::bind_group(device,&layout,&uniform,&sampler,coral,&outline);
        let card_indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef impostor card indices"),contents:bytemuck::cast_slice(&CARD_INDICES),usage:wgpu::BufferUsages::INDEX});
        // The corals read the light maps per vertex (reef_tw::stillLight).
        let receiver_entries:Vec<_>=TidewaterReceiverBinding::layout_entries(0, [11, 12]).into_iter()
            .map(|entry|wgpu::BindGroupLayoutEntry{visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,..entry}).collect();
        let receiver_layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Reef shared Tidewater receiver layout"),entries:&receiver_entries});
        let receiver_bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef shared Tidewater receiver"),layout:&receiver_layout,entries:&receiver.entries(0, [11, 12])});
        let pipeline_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Reef pipeline layout"),bind_group_layouts:&[Some(&layout),Some(&receiver_layout)],immediate_size:0});
        let copy_layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Reef glow opaque depth copy"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}]});
        let copy_pipeline_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Reef glow over-water pipeline layout"),bind_group_layouts:&[Some(&layout),Some(&receiver_layout),Some(&copy_layout)],immediate_size:0});
        let shader=crate::renderer::slang_source::no_module(device);
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        let make=|soft:bool|screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some(if soft{"Reef soft organisms"}else{"Reef hard colonies"}),layout:Some(&pipeline_layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES})],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some(if soft{"fs_soft"}else{"fs_hard"}),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:if soft{None}else{Some(wgpu::Face::Back)},..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(true),depth_compare:Some(crate::renderer::camera_depth_compare()),stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        });
        let hard=make(false);let soft=make(true);
        Self{format,samples,hard,soft,vertices,indices,instances,uniform,bind,meshes,card_indices,bind_layout:layout,sampler,shader,layout:pipeline_layout,wire:None,wire_impostor:None,impostor:None,glow:None,copy_layout,copy_pipeline_layout,glow_copy:None,copy_bind:None,receiver_layout,receiver_bind,receiver_generation:receiver.generation(),shadow:None,args}
    }

    /// The fitted-card data as a storage buffer (one zero record until the bake lands; no impostor draws then).
    fn outline_buffer(device:&wgpu::Device,outlines:&[[f32;4]])->wgpu::Buffer {
        let empty=[[0.0f32;4]];
        let data=if outlines.is_empty() {&empty[..]} else {outlines};
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef impostor outlines"),contents:bytemuck::cast_slice(data),usage:wgpu::BufferUsages::STORAGE})
    }
    fn bind_group(device:&wgpu::Device,layout:&wgpu::BindGroupLayout,uniform:&wgpu::Buffer,sampler:&wgpu::Sampler,coral:&[wgpu::TextureView;5],outline:&wgpu::Buffer)->wgpu::BindGroup {
        let view=|binding:u32|wgpu::BindGroupEntry{binding,resource:wgpu::BindingResource::TextureView(&coral[binding as usize-2])};
        device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef bindings"),layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::Sampler(sampler)},
            view(2),view(3),view(4),view(5),view(6),
            wgpu::BindGroupEntry{binding:7,resource:outline.as_entire_binding()},
        ]})
    }
    fn rebind(&mut self,device:&wgpu::Device,coral:&[wgpu::TextureView;5],outlines:&[[f32;4]]) {
        let outline=Self::outline_buffer(device,outlines);
        self.bind=Self::bind_group(device,&self.bind_layout,&self.uniform,&self.sampler,coral,&outline);
    }

    fn sync_receiver(&mut self,device:&wgpu::Device,receiver:&TidewaterReceiverBinding) {
        if self.receiver_generation==receiver.generation() {return;}
        self.receiver_bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef shared Tidewater receiver"),layout:&self.receiver_layout,entries:&receiver.entries(0, [11, 12])});
        self.receiver_generation=receiver.generation();
    }

    /// Uploads a shadow map picture: `Frame` as `vs_shadow` reads it, and the casters.
    fn prepare_shadow(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,coral:&[wgpu::TextureView;5],casters:&[Instance],window:&FishShadowWindow,plane:f32,format:wgpu::TextureFormat) {
        self.ensure_shadow(device,coral,format);
        let Some(s)=self.shadow.as_mut() else {return;};
        if s.capacity<casters.len() {s.capacity=casters.len().next_power_of_two();s.instances=Self::caster_buffer(device,s.capacity);}
        queue.write_buffer(&s.instances,0,bytemuck::cast_slice(casters));
        let frame=Frame{eye_time:window.at,sun:[window.slope[0],window.slope[1],plane,0.0],..Zeroable::zeroed()};
        queue.write_buffer(&s.uniform,0,bytemuck::bytes_of(&frame));
    }
    fn caster_buffer(device:&wgpu::Device,capacity:usize)->wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef shadow casters"),
            size:(capacity*std::mem::size_of::<Instance>()) as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false})
    }
    fn ensure_shadow(&mut self,device:&wgpu::Device,coral:&[wgpu::TextureView;5],format:wgpu::TextureFormat) {
        if self.shadow.as_ref().is_none_or(|shadow|shadow.format!=format) {
            let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef shadow frame"),size:std::mem::size_of::<Frame>() as u64,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
            let bind=Self::bind_group(device,&self.bind_layout,&uniform,&self.sampler,coral,&Self::outline_buffer(device,&[]));
            // Group 0 alone: the receiver reads the map this pass writes.
            let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Reef shadow pipeline layout"),bind_group_layouts:&[Some(&self.bind_layout)],immediate_size:0});
            const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
            // The highest caster wins, in both channels.
            let max=wgpu::BlendComponent{src_factor:wgpu::BlendFactor::One,dst_factor:wgpu::BlendFactor::One,operation:wgpu::BlendOperation::Max};
            let pipelines=[false,true].map(|soft|screen_slang::render(device,screen_slang::ScreenShader::ReefShadow,&wgpu::RenderPipelineDescriptor{
                label:Some(if soft{"Reef coral shadow (cut-out)"}else{"Reef coral shadow"}),layout:Some(&layout),
                vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs_shadow"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES})],compilation_options:Default::default()},
                fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some(if soft{"fs_shadow_soft"}else{"fs_shadow_hard"}),targets:&[Some(wgpu::ColorTargetState{format,blend:Some(wgpu::BlendState{color:max,alpha:max}),write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
                primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},
                depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
            }));
            self.shadow=Some(ShadowGpu{format,pipelines,uniform,bind,instances:Self::caster_buffer(device,1024),capacity:1024});
        }
    }

    /// The authored-glow replay pipelines: the emissive map only, depth tested against the finished scene
    /// (same compare as the colour pass, no depth write), into the glow source's format and sample count.
    fn ensure_glow(&mut self,device:&wgpu::Device,format:wgpu::TextureFormat,samples:u32) {
        if self.glow.as_ref().is_some_and(|(f,s,_)|*f==format && *s==samples) {return;}
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        let make=|soft:bool|screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some(if soft{"Reef coral glow (cut-out)"}else{"Reef coral glow"}),layout:Some(&self.layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES})],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some(if soft{"fs_glow_soft"}else{"fs_glow_hard"}),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:if soft{None}else{Some(wgpu::Face::Back)},..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(crate::renderer::camera_depth_compare()),stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        });
        self.glow=Some((format,samples,[make(false),make(true)]));
    }

    /// The over-water glow pipelines: as `ensure_glow`, but drawn where the water refracts each coral to
    /// (`vs_refracted`), with the shader's depth test against the pre-surface copy (compare Always, no write). Built on the first frame that needs them.
    fn ensure_glow_copy(&mut self,device:&wgpu::Device) {
        let Some((format,samples,_))=self.glow.as_ref().map(|(f,s,p)|(*f,*s,p)) else {return;};
        if self.glow_copy.as_ref().is_some_and(|(f,s,_)|*f==format && *s==samples) {return;}
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        let make=|soft:bool|screen_slang::render(device,screen_slang::ScreenShader::ReefGlowCopy,&wgpu::RenderPipelineDescriptor{
            label:Some(if soft{"Reef coral glow over water (cut-out)"}else{"Reef coral glow over water"}),layout:Some(&self.copy_pipeline_layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs_refracted"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES})],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some(if soft{"fs_glow_soft_copy"}else{"fs_glow_hard_copy"}),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:if soft{None}else{Some(wgpu::Face::Back)},..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::Always),stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        });
        self.glow_copy=Some((format,samples,[make(false),make(true)]));
    }

    /// The impostor PSO: the instances alone (slot 0), a quad per instance from the vertex index, two-sided,
    /// alpha-tested in the shader, same depth state as the meshes.
    fn ensure_impostor(&mut self,device:&wgpu::Device) {
        if self.impostor.is_some() {return;}
        self.impostor=Some(screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some("Reef coral impostors"),layout:Some(&self.layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs_impostor"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES})],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some("fs_impostor"),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(true),depth_compare:Some(crate::renderer::camera_depth_compare()),stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState{count:self.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        }));
    }

    // Lazy debug-only PSO; rebuilt only if the owning GPU target changes.
    fn ensure_wireframe(&mut self,device:&wgpu::Device) {
        if self.wire.is_some() || !device.features().contains(wgpu::Features::POLYGON_MODE_LINE) {return;}
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        self.wire=Some(screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some("Reef wireframe"),layout:Some(&self.layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs"),buffers:&[
                Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),
                Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES}),
            ],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some("fs_wireframe"),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            // Two-sided debug mesh; drawn through geometry (r_showtris is not depth tested).
            primitive:wgpu::PrimitiveState{polygon_mode:wgpu::PolygonMode::Line,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::Always),stencil:Default::default(),bias:wgpu::DepthBiasState{constant:16,slope_scale:0.0,clamp:0.0}}),
            multisample:wgpu::MultisampleState{count:self.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        }));
        self.wire_impostor=Some(screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some("Reef impostor wireframe"),layout:Some(&self.layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs_impostor"),buffers:&[
                Some(wgpu::VertexBufferLayout{array_stride:INSTANCE_STRIDE,step_mode:wgpu::VertexStepMode::Instance,attributes:&INSTANCE_ATTRIBUTES}),
            ],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some("fs_wireframe"),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{polygon_mode:wgpu::PolygonMode::Line,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::Always),stencil:Default::default(),bias:wgpu::DepthBiasState{constant:16,slope_scale:0.0,clamp:0.0}}),
            multisample:wgpu::MultisampleState{count:self.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        }));
    }
}
