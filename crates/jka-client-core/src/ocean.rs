//! The map's promoted water: its bodies, settings and the renderer that draws them.
//! The clipmap layout is adapted from 2Retr0/GodotOceanWaves.
//! GodotOceanWaves is MIT licensed:
//! Copyright (c) 2024 Ethan Truong
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this
//! software and associated documentation files (the "Software"), to deal in the Software
//! without restriction, including without limitation the rights to use, copy, modify,
//! merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
//! permit persons to whom the Software is furnished to do so, subject to the following
//! conditions: the above copyright notice and this permission notice shall be included
//! in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS",
//! WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
//! WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.

use blue_water_gpu::sky_environment::{CelestialLight, EnvironmentMap};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

pub mod authoring;
pub mod optics;
pub mod appearance;
pub mod interaction;
pub mod surfaces;
pub mod reef;
pub mod bathymetry;
pub mod eye_wave;
pub mod native_surface;
pub use native_surface::near_plane_reach;
mod ninja_surface;
pub mod ninja_ocean;
pub mod ninja_coast;
pub mod ninja_coast_whitewater;
pub mod ninja_coast_dump;
pub mod ninja_vortex;
pub mod water_medium;
pub mod lens_drain;
pub use ninja_ocean::{Assets as NinjaOceanAssets, Authority as NinjaOceanAuthority};
pub use ninja_vortex::Assets as NinjaVortexAssets;
pub mod coast_bed;
pub mod lake_noise;
mod room_light;
pub mod lakes;
pub mod source_river;
pub mod tidewater;
pub use tidewater::{DiveLampParams, ReefLightParams, TidewaterLighting, TidewaterHookParams, AB_NO_LENS, AB_NO_WATERLINE, AB_SHORE_NO_RIBBON, AB_SHORE_NO_SPRAY};

/// Tidewater ShoreBreak GPU phases, timed by the renderer's profiler
/// (`r_gpuTimings 1`, printed by `r_perfTrace 1` as `[JKA SHORE PERF]`).
#[derive(Clone, Copy)]
pub enum ShorePhase { Crests, Grid, Particles, Exit, Ribbon, SprayVolume, Sand, Resolve, Droplets }
pub trait ShoreTimer {
    fn encoder(&mut self, encoder: &mut wgpu::CommandEncoder, phase: ShorePhase, end: bool);
    fn pass(&mut self, pass: &mut wgpu::RenderPass<'_>, phase: ShorePhase, end: bool);
}
pub mod lake_wakes;
pub mod ninja_lake;
pub mod wake_foam;
pub use lakes::{LakeSettings, SEA_SWELL};
pub use tidewater::{TidewaterSettings, FROZEN_BY_WEATHER};
pub use tidewater::{AirHaze, HazeInput, OpenWater};
pub use tidewater::fish_shadow::{sun_slope, DecalMaps, FishShadowWindow, DECAL_FORMAT};
pub use tidewater::fish_shadow::{CORAL_SPAN_M, FORMAT as FISH_SHADOW_FORMAT};
pub mod sky_extend;
pub mod water_kind;
pub mod volume;
pub mod footprint_index;
pub use authoring::{AtmosphericWind, OceanAuthoring, OceanWind};
pub const OCEAN_CASCADES: usize = 3;
/// Promoted water bodies per map; the rest, by area, keep their authored faces. Repeated by
/// passes/ocean_optics.slang, and sky_weather/rain_sim.slang.
pub const OCEAN_MAX_SURFACES: usize = 32;
/// One bit per promoted slot.
pub type OceanSlotMask = u32;
const _: () = assert!(OCEAN_MAX_SURFACES <= OceanSlotMask::BITS as usize);
/// Shared world-space sparse-footprint tile size. At the coastal bake's
/// default 16-unit spacing this is a 16x16-cell allocation tile.
pub const WATER_FOOTPRINT_TILE_SIZE: f32 = 256.0;
/// JKA units per metre of the ocean simulations.
pub const OCEAN_UNITS_PER_METER: f32 = 40.0;
// Innermost clipmap cell size for each mesh quality, matching the upstream
// clipmap_high (0.25 m) and clipmap_low (1 m) inner grids.
pub const OCEAN_MESH_SPACING_UNITS: f32 = 0.25 * OCEAN_UNITS_PER_METER;

/// Legacy half-width of every clipmap level, in cells. Authored oceans keep
/// this exact Godot-style footprint. Automatically promoted water may use a
/// smaller camera-centred ring width when its displacement amplitude is low.
const CLIPMAP_HALF_CELLS: i32 = 128;
/// The original six-level design remains the authored-ocean profile and, more
/// importantly, the CPU clipmap-centre snap cadence. Calm promoted water may
/// add two cheaper outer rings so shrinking the inner LOD radii never shrinks
/// the world-space coverage of the mesh.
const CLIPMAP_LEVELS: u32 = 6;
const PROMOTED_CLIPMAP_MAX_LEVELS: u32 = CLIPMAP_LEVELS + 2;
const PROMOTED_CLIPMAP_MIN_HALF_CELLS: i32 = 32;
const PROMOTED_CLIPMAP_CELL_QUANTUM: i32 = 8;
const PROMOTED_CLIPMAP_FULL_DETAIL_AMPLITUDE: f32 = 64.0;
/// Camera snap step of the promoted-water centre.
pub const PROMOTED_CENTRE_SNAP_UNITS: f32 = OCEAN_UNITS_PER_METER * (1u32 << (CLIPMAP_LEVELS - 1)) as f32;

/// Per-frame ocean submission counters.
///
/// These exist because the ocean's cost does not scale with how much water is
/// on screen: the clipmap is camera-centred, so one visible sliver of a
/// promoted surface submits that surface's whole mesh, and the shape mask then
/// discards the fragments outside the real outline. `triangles` is the number
/// that makes that visible; `clipmap_batches` vs `clipmaps_drawn` shows how
/// much of the PVS set the per-surface claim collapsed.
#[derive(Clone, Copy, Debug, Default)]
pub struct OceanDrawStats {
    /// CPU time of the whole surface preparation, only while a capture asks for it.
    pub prepare_ms: f64,
    /// CPU footprint queries/index regeneration, including work before acquire.
    pub topology_ms: f64,
    /// Promoted surfaces the loaded world carries, visible or not.
    pub promoted_surfaces: u32,
    /// Batches carrying a clipmap that survived area + frustum culling.
    pub clipmap_batches: u32,
    /// Clipmap draws actually encoded (one per surface id per pass).
    pub clipmaps_drawn: u32,
    /// Draws of the promoted water's own surface.
    pub surface_draws: u32,
    pub rejected_area: u32,
    pub rejected_frustum: u32,
    /// Collapsed by `claim_ocean_clipmap` because the surface was already drawn.
    pub rejected_duplicate: u32,
    /// Triangles submitted by those clipmap draws.
    pub triangles: u64,
    /// The glass captured the scene through the water this frame.
    pub optics_active: bool,
    pub submerged: bool,
    /// The simulation was skipped: no water seen recently.
    pub sim_hidden: bool,
    /// Ocean samples that passed depth, from the GPU occlusion query. This is
    /// the signal the gates use; compare it against `clipmaps_drawn`, which is
    /// a bounds test and reads 1 even when this is 0.
    pub visible_samples: u64,
    /// No occlusion readback has landed yet, so visibility is assumed.
    pub visibility_primed: bool,
}

/// Camera-following area of promoted water: how far it reaches and which wave
/// detail it starts at. The native surfaces take their extent and horizon from it.
#[derive(Clone, Debug)]
pub struct PromotedClipmapLayout {
    pub base_spacing: f32,
    pub extent: f32,
}

/// Camera-distance LOD radius for automatically promoted water.
///
/// Amplitude is the useful signal here: a five-unit ripple does not need the
/// same 1280-unit radius of 10-unit triangles as a 64+-unit ocean swell. Keep
/// the exact finest spacing beside the viewer, but make each 2:1 clipmap ring
/// physically narrower for calm water. `sqrt` is deliberately conservative:
/// medium seas recover detail radius faster than a linear rule would.
pub fn promoted_clipmap_half_cells(amplitude: f32) -> i32 {
    if !amplitude.is_finite() {
        return CLIPMAP_HALF_CELLS;
    }
    let minimum_amplitude = appearance::MIN_PROMOTED_AMPLITUDE;
    let t = ((amplitude.max(minimum_amplitude) - minimum_amplitude)
        / (PROMOTED_CLIPMAP_FULL_DETAIL_AMPLITUDE - minimum_amplitude))
        .clamp(0.0, 1.0)
        .sqrt();
    let cells = PROMOTED_CLIPMAP_MIN_HALF_CELLS as f32
        + (CLIPMAP_HALF_CELLS - PROMOTED_CLIPMAP_MIN_HALF_CELLS) as f32 * t;
    (((cells / PROMOTED_CLIPMAP_CELL_QUANTUM as f32).ceil() as i32)
        * PROMOTED_CLIPMAP_CELL_QUANTUM)
        .clamp(PROMOTED_CLIPMAP_MIN_HALF_CELLS, CLIPMAP_HALF_CELLS)
}

fn promoted_level_half_cells(level: u32, half_cells: i32) -> i32 {
    if level < CLIPMAP_LEVELS {
        half_cells
    } else {
        // Extra rings exist only to preserve distant coverage after narrowing
        // the near-field profile. At twice the spacing, half the previous
        // width reaches the same world-space radius; keep at least the calm
        // profile width so low-amplitude water continues expanding outward.
        PROMOTED_CLIPMAP_MIN_HALF_CELLS.max(half_cells / 2)
    }
}

fn promoted_levels_for(base_spacing: f32, extent: f32, half_cells: i32) -> u32 {
    for level in 0..PROMOTED_CLIPMAP_MAX_LEVELS {
        let spacing = base_spacing * (1u32 << level) as f32;
        let half = promoted_level_half_cells(level, half_cells) as f32;
        if spacing * (half - 0.5) >= extent {
            return level + 1;
        }
    }
    PROMOTED_CLIPMAP_MAX_LEVELS
}

impl PromotedClipmapLayout {
    pub fn new(extent: f32) -> Self {
        Self {
            base_spacing: OCEAN_MESH_SPACING_UNITS,
            extent,
        }
    }

    fn levels_for_half_cells(&self, half_cells: i32) -> u32 {
        promoted_levels_for(self.base_spacing, self.extent, half_cells)
    }

    pub fn outer_spacing_for_half_cells(&self, half_cells: i32) -> f32 {
        let levels = self.levels_for_half_cells(half_cells);
        self.base_spacing * (1u32 << levels.saturating_sub(1)) as f32
    }

    /// Exact outer radius of the levels that survived underwater distance culling.
    /// The analytic continuation starts only outside this square; it never
    /// overlays the displaced geometric clipmap or depends on arbitrary range.
    pub fn coverage_radius_for_limit(&self, half_cells: i32, minimum_level: u32, level_limit: u32) -> f32 {
        let level = self.levels_for_half_cells(half_cells)
            .min(level_limit.max(minimum_level.saturating_add(1))).saturating_sub(1);
        self.base_spacing * (1u32 << level) as f32
            * promoted_level_half_cells(level, half_cells) as f32
    }

    /// Select the finest level worth drawing from the shortest 3D distance to
    /// the water footprint. This is the piece the old camera-centred clipmap
    /// missed: altitude (JKA Z / renderer Y) must count just like horizontal
    /// separation, otherwise flying directly above a sea pins maximum LOD.
    pub fn minimum_level_for_distance(&self, half_cells: i32, distance: f32) -> u32 {
        let levels = self.levels_for_half_cells(half_cells);
        if levels <= 1 || !distance.is_finite() {
            return 0;
        }
        let mut level = 0;
        while level + 1 < levels {
            let spacing = self.base_spacing * (1u32 << level) as f32;
            let half = promoted_level_half_cells(level, half_cells) as f32;
            let reach = spacing * (half - 0.5);
            if distance < reach {
                break;
            }
            level += 1;
        }
        level
    }

    /// How many levels (counted from level 0) can contain anything within
    /// `radius` horizontally of a viewer who is `offset` from the clipmap centre.
    /// Level `n` starts where level `n - 1` ends.
    pub fn levels_within(&self, half_cells: i32, offset: f32, radius: f32) -> u32 {
        let levels = self.levels_for_half_cells(half_cells);
        for level in 1..levels {
            let previous = level - 1;
            let reach = self.base_spacing * (1u32 << previous) as f32
                * promoted_level_half_cells(previous, half_cells) as f32;
            if reach - offset >= radius {
                return level;
            }
        }
        levels
    }

}

/// Shortest render-space distance from the camera to the undisplaced
/// rectangular water footprint. Renderer Y is JKA Z, so flying above the sea
/// naturally increases this distance even when X/Z remain inside its bounds.
#[cfg(test)]
pub fn promoted_surface_distance(camera: [f32; 3], surface: OceanSurface) -> f32 {
    let axis_distance = |value: f32, minimum: f32, maximum: f32| {
        if value < minimum {
            minimum - value
        } else if value > maximum {
            value - maximum
        } else {
            0.0
        }
    };
    let dx = axis_distance(camera[0], surface.minimum[0], surface.maximum[0]);
    let dy = (camera[1] - surface.plane_height).abs();
    let dz = axis_distance(camera[2], surface.minimum[1], surface.maximum[1]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// True distance to the source water footprint when it is available. The
/// AABB calculation remains the conservative fallback for authored/legacy data.
pub fn promoted_footprint_distance(
    camera: [f32; 3],
    surface: OceanSurface,
    masks: &OceanMasks,
    slot: usize,
) -> f32 {
    let p = [camera[0], camera[2]];
    let nearest = masks.closest_point(slot, p).unwrap_or([
        p[0].clamp(surface.minimum[0], surface.maximum[0]),
        p[1].clamp(surface.minimum[1], surface.maximum[1]),
    ]);
    let horizontal_sq = (p[0] - nearest[0]).powi(2) + (p[1] - nearest[1]).powi(2);
    (horizontal_sq + (camera[1] - surface.plane_height).powi(2)).sqrt()
}

/// Capacity of the shape-mask triangle store, in vec4s. A triangle takes two.
pub const OCEAN_MASK_VEC4S: usize = 1024;
/// Outline triangles one pool may hold: the length of `SurfaceBoundary::triangles`.
pub const OCEAN_POOL_MASK_TRIANGLES: usize = 256;
/// Coarse exact-acceleration grid for promoted-water outlines. Each tile uses
/// two bits: 0 means test the source triangles, 1 is definitely outside and 2
/// is definitely inside. Boundary tiles therefore retain the original answer.
pub const OCEAN_MASK_TILE_AXIS: usize = 8;
/// Finer CPU-only grid used when pruning dry cells from the moving clipmap.
/// It never reaches a shader uniform, so improving topology precision costs
/// only 256 bytes per masked surface.
pub const OCEAN_PRUNE_TILE_AXIS: usize = 32;
pub const OCEAN_PRUNE_TILE_WORDS: usize = OCEAN_PRUNE_TILE_AXIS * OCEAN_PRUNE_TILE_AXIS * 2 / 32;
/// One bit per fine tile. PVS footprints need only visible/not-visible rather
/// than the outline accelerator's three states, so one u32 represents a row.
pub type OceanPvsTileMask = [u32; OCEAN_PRUNE_TILE_AXIS];

#[derive(Clone, Debug)]
struct OceanPvsPiece {
    slot: usize,
    tiles: OceanPvsTileMask,
}

/// Exact-PVS water-piece footprints, indexed in parallel with `full_batches`.
/// The renderer unions only the entries in the current cluster's existing FULL
/// visibility list, so memory scales with water pieces rather than with every
/// ocean x every BSP cluster.
#[derive(Clone, Debug, Default)]
pub struct OceanPvsFootprints {
    pieces: Vec<Option<OceanPvsPiece>>,
    known: [bool; OCEAN_MAX_SURFACES],
}

impl OceanPvsFootprints {
    pub fn with_batch_count(batch_count: usize) -> Self {
        Self {
            pieces: vec![None; batch_count],
            known: [false; OCEAN_MAX_SURFACES],
        }
    }

    /// Records the exact water geometry carried by one FULL/PVS batch.
    pub fn add_piece(
        &mut self,
        batch: usize,
        slot: usize,
        surface: OceanSurface,
        triangles: impl IntoIterator<Item = MaskTriangle>,
    ) {
        if batch >= self.pieces.len() || slot >= OCEAN_MAX_SURFACES {
            return;
        }
        let size = [
            surface.maximum[0] - surface.minimum[0],
            surface.maximum[1] - surface.minimum[1],
        ];
        let mut tiles = [0u32; OCEAN_PRUNE_TILE_AXIS];
        if size[0] <= 1.0e-4 || size[1] <= 1.0e-4 {
            tiles.fill(u32::MAX);
        } else {
            let tile = |value: f32, axis: usize| {
                (((value - surface.minimum[axis]) / size[axis]
                    * OCEAN_PRUNE_TILE_AXIS as f32)
                    .floor() as i32)
                    .clamp(0, OCEAN_PRUNE_TILE_AXIS as i32 - 1) as usize
            };
            for triangle in triangles {
                if triangle.iter().flatten().any(|value| !value.is_finite()) {
                    tiles.fill(u32::MAX);
                    break;
                }
                let lo = [0, 1].map(|axis| {
                    triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::INFINITY, f32::min)
                        - MASK_TOLERANCE
                });
                let hi = [0, 1].map(|axis| {
                    triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::NEG_INFINITY, f32::max)
                        + MASK_TOLERANCE
                });
                let (x0, x1, y0, y1) =
                    (tile(lo[0], 0), tile(hi[0], 0), tile(lo[1], 1), tile(hi[1], 1));
                for row in &mut tiles[y0..=y1] {
                    for x in x0..=x1 {
                        *row |= 1u32 << x;
                    }
                }
            }
        }
        self.known[slot] = true;
        self.pieces[batch] = Some(OceanPvsPiece { slot, tiles });
    }

    /// Unions water tiles from the renderer's exact visible-batch list. `None`
    /// means this surface lacked exact pieces and must remain conservative;
    /// `Some(all-zero)` means the surface is completely outside this PVS.
    pub fn visible_tiles(
        &self,
        visible_batches: &[usize],
    ) -> [Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES] {
        let mut visible = std::array::from_fn(|slot| self.known[slot].then_some([0; OCEAN_PRUNE_TILE_AXIS]));
        for &batch in visible_batches {
            let Some(piece) = self.pieces.get(batch).and_then(Option::as_ref) else {
                continue;
            };
            let Some(surface) = visible[piece.slot].as_mut() else {
                continue;
            };
            for (destination, source) in surface.iter_mut().zip(piece.tiles) {
                *destination |= source;
            }
        }
        visible
    }
}

/// One world-space xz triangle of a promoted water face.
pub type MaskTriangle = [[f32; 2]; 3];

/// The real outline of each promoted ocean surface. A clipmap is a square
/// grid folded into its footprint's bounding box, so the water fragments it
/// shades are cut back to these triangles; that is what keeps a hole or an
/// L-shape inside contiguous water from being painted over.
///
/// `ranges[slot]` is `[first triangle, triangle count, 0, 0]`. A count of zero
/// means "no mask": the surface fills its whole footprint.
#[derive(Clone, Debug, PartialEq)]
pub struct OceanMasks {
    pub ranges: [[f32; 4]; OCEAN_MAX_SURFACES],
    pub bounds: [[f32; 4]; OCEAN_MAX_SURFACES],
    pub tiles: [[u32; 4]; OCEAN_MAX_SURFACES],
    pub prune_tiles: [[u32; OCEAN_PRUNE_TILE_WORDS]; OCEAN_MAX_SURFACES],
    pub triangles: Vec<[f32; 4]>,
    /// CPU-side exact sparse footprints. These do not enter the shader
    /// uniform; they guide clipmap centering, LOD distance, and index pruning.
    pub footprints: [Option<std::sync::Arc<WaterFootprint>>; OCEAN_MAX_SURFACES],
    footprint_indices: [Option<std::sync::Arc<footprint_index::FootprintIndex>>; OCEAN_MAX_SURFACES],
    /// Shoreline and hole-rim segments `[x0, z0, x1, z1]` per masked slot, for
    /// the CPU-only water culling queries. Not uploaded.
    boundaries: [Option<std::sync::Arc<Vec<[f32; 4]>>>; OCEAN_MAX_SURFACES],
}

/// CPU twin of the promoted vertex shader's two-stage centre snapping. The
/// global clipmap moves on the legacy coarse lattice; each promoted surface
/// then clamps that point into its bounds and snaps it to its live outer ring.
#[cfg(test)]
pub fn promoted_clipmap_centre(
    camera: [f32; 3],
    surface: OceanSurface,
    global_spacing: f32,
    outer_spacing: f32,
) -> [f32; 2] {
    let global = global_spacing.max(1.0);
    let outer = outer_spacing.max(1.0);
    let camera = [
        (camera[0] / global).round() * global,
        (camera[2] / global).round() * global,
    ];
    [
        (camera[0].clamp(surface.minimum[0], surface.maximum[0]) / outer).round() * outer,
        (camera[1].clamp(surface.minimum[1], surface.maximum[1]) / outer).round() * outer,
    ]
}

/// Footprint-aware equivalent of [`promoted_clipmap_centre`]. An L-shaped
/// ocean therefore keeps its finest rings on the nearest real water instead
/// of centering them in the dry corner of its enclosing rectangle.
pub fn promoted_footprint_clipmap_centre(
    camera: [f32; 3],
    surface: OceanSurface,
    global_spacing: f32,
    outer_spacing: f32,
    masks: &OceanMasks,
    slot: usize,
) -> [f32; 2] {
    let global = global_spacing.max(1.0);
    let outer = outer_spacing.max(1.0);
    let snapped = [
        (camera[0] / global).round() * global,
        (camera[2] / global).round() * global,
    ];
    let nearest = masks.closest_point(slot, snapped).unwrap_or([
        snapped[0].clamp(surface.minimum[0], surface.maximum[0]),
        snapped[1].clamp(surface.minimum[1], surface.maximum[1]),
    ]);
    [
        (nearest[0] / outer).round() * outer,
        (nearest[1] / outer).round() * outer,
    ]
}

fn rect_intersects_pvs_tiles(
    surface: OceanSurface,
    tiles: &OceanPvsTileMask,
    lo: [f32; 2],
    hi: [f32; 2],
) -> bool {
    if hi[0] < surface.minimum[0]
        || hi[1] < surface.minimum[1]
        || lo[0] > surface.maximum[0]
        || lo[1] > surface.maximum[1]
    {
        return false;
    }
    let size = [
        (surface.maximum[0] - surface.minimum[0]).max(1.0e-4),
        (surface.maximum[1] - surface.minimum[1]).max(1.0e-4),
    ];
    let tile = |value: f32, axis: usize| {
        (((value - surface.minimum[axis]) / size[axis] * OCEAN_PRUNE_TILE_AXIS as f32).floor()
            as i32)
            .clamp(0, OCEAN_PRUNE_TILE_AXIS as i32 - 1) as usize
    };
    let (x0, x1, y0, y1) = (
        tile(lo[0], 0),
        tile(hi[0], 0),
        tile(lo[1], 1),
        tile(hi[1], 1),
    );
    (y0..=y1).any(|y| {
        (x0..=x1).any(|x| tiles[y] & (1u32 << x) != 0)
    })
}

/// Conservative cell admission. Only cells proved
/// outside the exact water footprint, visible BSP water tiles and active sky
/// contacts are removed. Boundary cells remain for the fragment mask.
/// `mask_slot == None` retains Godot's unmasked rectangular fallback.
pub fn promoted_ocean_cell_may_contain(
    surface: OceanSurface,
    masks: &OceanMasks,
    mask_slot: Option<usize>,
    pvs_tiles: Option<&OceanPvsTileMask>,
    sky: Option<&sky_extend::SkyExtension>,
    lo: [f32; 2],
    hi: [f32; 2],
) -> bool {
    let in_bounds = (0..2).all(|axis|
        hi[axis] >= surface.minimum[axis] && lo[axis] <= surface.maximum[axis]);
    let original = in_bounds && mask_slot.is_none_or(|slot| masks.rect_may_contain(slot, lo, hi));
    if let Some(sky) = sky {
        return original || sky.rect_may_contain(lo, hi);
    }
    original && pvs_tiles.is_none_or(|tiles| rect_intersects_pvs_tiles(surface, tiles, lo, hi))
}

#[cfg(test)]
mod native_clip_prune_tests {
    use super::*;

    #[test]
    fn unmasked_rectangle_and_empty_pvs_are_pruned_before_gpu_submission() {
        let source = OceanSurface {
            plane_height: 0.0, minimum: [100.0, 200.0], maximum: [300.0, 400.0],
        };
        let masks = OceanMasks::default();
        assert!(promoted_ocean_cell_may_contain(source, &masks, Some(0), None,
            None, [110.0, 210.0], [120.0, 220.0]));
        assert!(!promoted_ocean_cell_may_contain(source, &masks, Some(0), None,
            None, [-100.0, -100.0], [0.0, 0.0]));
        let pvs_none = [0u32; OCEAN_PRUNE_TILE_AXIS];
        assert!(!promoted_ocean_cell_may_contain(source, &masks, Some(0), Some(&pvs_none),
            None, [110.0, 210.0], [120.0, 220.0]));
        let mut pvs_visible = [0u32; OCEAN_PRUNE_TILE_AXIS];
        pvs_visible[2] = 1u32 << 2;
        assert!(promoted_ocean_cell_may_contain(source, &masks, Some(0), Some(&pvs_visible),
            None, [111.0, 211.0], [122.0, 222.0]));
        assert!(!promoted_ocean_cell_may_contain(source, &masks, Some(0), Some(&pvs_visible),
            None, [270.0, 370.0], [275.0, 375.0]));
    }
}

impl Default for OceanMasks {
    fn default() -> Self {
        Self {
            ranges: [[0.0; 4]; OCEAN_MAX_SURFACES],
            bounds: [[0.0; 4]; OCEAN_MAX_SURFACES],
            tiles: [[0; 4]; OCEAN_MAX_SURFACES],
            prune_tiles: [[0; OCEAN_PRUNE_TILE_WORDS]; OCEAN_MAX_SURFACES],
            triangles: Vec::new(),
            footprints: std::array::from_fn(|_| None),
            footprint_indices: std::array::from_fn(|_| None),
            boundaries: std::array::from_fn(|_| None),
        }
    }
}

/// Outline edges used by exactly one triangle: the shoreline and hole rims. An
/// edge split by a T-junction reads as extra boundary, which can only make the
/// derived clearance smaller, never larger.
fn outline_boundary(triangles: &[MaskTriangle]) -> Vec<[f32; 4]> {
    let key = |p: [f32; 2]| ((p[0] * 8.0).round() as i32, (p[1] * 8.0).round() as i32);
    let mut edges = std::collections::HashMap::<_, (u32, [f32; 4])>::new();
    for t in triangles {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            let entry = edges
                .entry(if ka < kb { (ka, kb) } else { (kb, ka) })
                .or_insert((0, [a[0], a[1], b[0], b[1]]));
            entry.0 += 1;
        }
    }
    edges.into_values().filter(|(uses, _)| *uses == 1).map(|(_, edge)| edge).collect()
}

fn segment_touches_rect(edge: [f32; 4], lo: [f32; 2], hi: [f32; 2]) -> bool {
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        let origin = edge[axis];
        let delta = edge[axis + 2] - origin;
        if delta.abs() < 1.0e-9 {
            if origin < lo[axis] || origin > hi[axis] {
                return false;
            }
            continue;
        }
        let (mut near, mut far) = ((lo[axis] - origin) / delta, (hi[axis] - origin) / delta);
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return false;
        }
    }
    true
}

const MASK_TILE_BOUNDARY: u32 = 0;
const MASK_TILE_OUTSIDE: u32 = 1;
const MASK_TILE_INSIDE: u32 = 2;
const MASK_TOLERANCE: f32 = 0.75;

fn mask_triangle_edges(t: MaskTriangle, p: [f32; 2]) -> [f32; 3] {
    let edge = |from: [f32; 2], to: [f32; 2]| {
        let d = [to[0] - from[0], to[1] - from[1]];
        (d[0] * (p[1] - from[1]) - d[1] * (p[0] - from[0]))
            / d[0].hypot(d[1]).max(1.0e-4)
    };
    [edge(t[0], t[1]), edge(t[1], t[2]), edge(t[2], t[0])]
}

fn mask_triangle_contains(t: MaskTriangle, p: [f32; 2]) -> bool {
    let e = mask_triangle_edges(t, p);
    e.iter().all(|&v| v >= -MASK_TOLERANCE)
        || e.iter().all(|&v| v <= MASK_TOLERANCE)
}

fn set_mask_tile(words: &mut [u32], tile: usize, code: u32) {
    let bit = tile * 2;
    words[bit / 32] |= code << (bit % 32);
}

/// A tile the outline (the triangles' union boundary) does not reach, even
/// grown by the mask tolerance, lies wholly on one side of it: inside or
/// outside by its centre. Only tiles the coastline crosses keep the triangle
/// test. Asking whether one triangle holds the whole tile instead left every
/// tile across two triangles' shared edge a boundary tile.
fn build_mask_tiles<const AXIS: usize, const WORDS: usize>(
    triangles: &[MaskTriangle],
    minimum: [f32; 2],
    maximum: [f32; 2],
) -> [u32; WORDS] {
    // An exact duplicate would hide its edges from `outline_boundary`.
    let key = |p: [f32; 2]| ((p[0] * 8.0).round() as i32, (p[1] * 8.0).round() as i32);
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<MaskTriangle> = triangles.iter().copied().filter(|t| {
        let mut corners = t.map(key);
        corners.sort_unstable();
        seen.insert(corners)
    }).collect();
    let outline = outline_boundary(&unique);
    let size = [maximum[0] - minimum[0], maximum[1] - minimum[1]];
    let mut tiles = [0u32; WORDS];
    for y in 0..AXIS {
        for x in 0..AXIS {
            let lo = [
                minimum[0] + size[0] * x as f32 / AXIS as f32,
                minimum[1] + size[1] * y as f32 / AXIS as f32,
            ];
            let hi = [
                minimum[0] + size[0] * (x + 1) as f32 / AXIS as f32,
                minimum[1] + size[1] * (y + 1) as f32 / AXIS as f32,
            ];
            let grown_lo = [lo[0] - MASK_TOLERANCE, lo[1] - MASK_TOLERANCE];
            let grown_hi = [hi[0] + MASK_TOLERANCE, hi[1] + MASK_TOLERANCE];
            let centre = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
            let code = if outline.iter().any(|&edge| segment_touches_rect(edge, grown_lo, grown_hi)) {
                MASK_TILE_BOUNDARY
            } else if unique.iter().any(|&t| mask_triangle_contains(t, centre)) {
                MASK_TILE_INSIDE
            } else {
                MASK_TILE_OUTSIDE
            };
            set_mask_tile(&mut tiles, y * AXIS + x, code);
        }
    }
    tiles
}

fn mask_tile_code(bounds: [f32; 4], words: [u32; 4], p: [f32; 2]) -> u32 {
    if p[0] < bounds[0] || p[1] < bounds[1] || p[0] > bounds[2] || p[1] > bounds[3] {
        return MASK_TILE_OUTSIDE;
    }
    let size = [(bounds[2] - bounds[0]).max(1.0e-4), (bounds[3] - bounds[1]).max(1.0e-4)];
    let x = (((p[0] - bounds[0]) / size[0] * OCEAN_MASK_TILE_AXIS as f32).floor() as i32)
        .clamp(0, OCEAN_MASK_TILE_AXIS as i32 - 1) as usize;
    let y = (((p[1] - bounds[1]) / size[1] * OCEAN_MASK_TILE_AXIS as f32).floor() as i32)
        .clamp(0, OCEAN_MASK_TILE_AXIS as i32 - 1) as usize;
    let bit = (y * OCEAN_MASK_TILE_AXIS + x) * 2;
    (words[bit / 32] >> (bit % 32)) & 3
}

fn packed_tile_code(words: &[u32], tile: usize) -> u32 {
    let bit = tile * 2;
    (words[bit / 32] >> (bit % 32)) & 3
}

/// Whether a promoted surface actually needs the per-fragment outline mask.
///
/// BSP water faces on one plane form a non-overlapping planar tessellation. If
/// their summed triangle area fills the cluster's axis-aligned footprint, the
/// clipmap rectangle already is the exact water silhouette and scanning those
/// triangles in the fragment shader is pure overhead. Irregular, rotated and
/// holed surfaces retain the exact triangle mask.
pub fn promoted_outline_needs_mask(
    minimum: [f32; 2],
    maximum: [f32; 2],
    triangles: &[MaskTriangle],
) -> bool {
    if triangles.is_empty() {
        return false;
    }
    let width = f64::from((maximum[0] - minimum[0]).max(0.0));
    let height = f64::from((maximum[1] - minimum[1]).max(0.0));
    let bounds_area = width * height;
    if bounds_area <= 1.0e-8 {
        return false;
    }
    let triangle_area: f64 = triangles
        .iter()
        .map(|t| {
            let ab = [
                f64::from(t[1][0]) - f64::from(t[0][0]),
                f64::from(t[1][1]) - f64::from(t[0][1]),
            ];
            let ac = [
                f64::from(t[2][0]) - f64::from(t[0][0]),
                f64::from(t[2][1]) - f64::from(t[0][1]),
            ];
            (ab[0] * ac[1] - ab[1] * ac[0]).abs() * 0.5
        })
        .sum();
    // Keep this much tighter than any meaningful map-space hole; f64 is used
    // specifically so a huge sea does not need a huge absolute tolerance.
    let tolerance = (bounds_area * 1.0e-8).max(0.01);
    (triangle_area - bounds_area).abs() > tolerance
}

impl OceanMasks {
    pub fn set_footprint(&mut self,slot:usize,footprint:&WaterFootprint) {
        if slot>=OCEAN_MAX_SURFACES {return;}
        self.footprint_indices[slot]=Some(std::sync::Arc::new(footprint_index::FootprintIndex::new(footprint)));
        self.footprints[slot]=Some(std::sync::Arc::new(footprint.clone()));
    }
    pub fn push_footprint(&mut self, slot: usize, footprint: &WaterFootprint) -> bool {
        if slot >= OCEAN_MAX_SURFACES {
            return false;
        }
        self.set_footprint(slot,footprint);
        self.push_surface(slot, &footprint.triangles)
    }

    /// Stores `triangles` for `slot`. Returns false, leaving the slot unmasked,
    /// when they do not fit; the surface then fills its bounding box.
    pub fn push_surface(&mut self, slot: usize, triangles: &[MaskTriangle]) -> bool {
        if slot >= OCEAN_MAX_SURFACES || triangles.is_empty()
            || triangles.len() > OCEAN_POOL_MASK_TRIANGLES
            || (self.triangles.len() / 2 + triangles.len()) * 2 > OCEAN_MASK_VEC4S
        {
            return false;
        }
        let minimum: [f32; 2] = std::array::from_fn(|axis| {
            triangles.iter().flat_map(|t| t.iter()).map(|p| p[axis]).fold(f32::INFINITY, f32::min)
        });
        let maximum: [f32; 2] = std::array::from_fn(|axis| {
            triangles.iter().flat_map(|t| t.iter()).map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max)
        });
        self.bounds[slot] = [minimum[0], minimum[1], maximum[0], maximum[1]];
        self.tiles[slot] = build_mask_tiles::<OCEAN_MASK_TILE_AXIS, 4>(
            triangles, minimum, maximum,
        );
        self.prune_tiles[slot] = build_mask_tiles::<OCEAN_PRUNE_TILE_AXIS, OCEAN_PRUNE_TILE_WORDS>(
            triangles, minimum, maximum,
        );
        self.ranges[slot] = [(self.triangles.len() / 2) as f32, triangles.len() as f32, 0.0, 0.0];
        self.boundaries[slot] = Some(std::sync::Arc::new(outline_boundary(triangles)));
        for t in triangles {
            self.triangles.push([t[0][0], t[0][1], t[1][0], t[1][1]]);
            self.triangles.push([t[2][0], t[2][1], 0.0, 0.0]);
        }
        true
    }

    /// Whether `slot` carries a real outline. Unmasked slots fill their box.
    pub fn is_masked(&self, slot: usize) -> bool {
        slot < OCEAN_MAX_SURFACES && self.ranges[slot][1] > 0.0
    }

    /// Whether the whole xz rectangle lies on the outline (no rim crosses or
    /// touches it). An unmasked slot fills its box, so the caller's box test
    /// decides; this returns true.
    pub fn rect_inside(&self, slot: usize, lo: [f32; 2], hi: [f32; 2]) -> bool {
        if !self.is_masked(slot) {
            return true;
        }
        let corners = [[lo[0], lo[1]], [hi[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]]];
        if !corners.iter().all(|&corner| self.contains(slot, corner)) {
            return false;
        }
        self.boundaries
            .get(slot)
            .and_then(Option::as_deref)
            .is_some_and(|edges| !edges.iter().any(|&edge| segment_touches_rect(edge, lo, hi)))
    }

    /// CPU twin of `ocean_mask_contains` in bsp.wgsl, rain_sim.wgsl and
    /// ocean_optics.slang: whether the world xz point `p` lies on the slot's
    /// outline, with the same 0.75 unit growth. Unmasked slots contain everything.
    pub fn contains(&self, slot: usize, p: [f32; 2]) -> bool {
        if !self.is_masked(slot) {
            return true;
        }
        match mask_tile_code(self.bounds[slot], self.tiles[slot], p) {
            MASK_TILE_OUTSIDE => return false,
            MASK_TILE_INSIDE => return true,
            _ => {}
        }
        let first = self.ranges[slot][0] as usize;
        let count = self.ranges[slot][1] as usize;
        for i in first..first + count {
            let (Some(t0), Some(t1)) = (self.triangles.get(i * 2), self.triangles.get(i * 2 + 1))
            else {
                break;
            };
            let (a, b, c) = ([t0[0], t0[1]], [t0[2], t0[3]], [t1[0], t1[1]]);
            if (0..2).any(|axis| {
                p[axis] < a[axis].min(b[axis]).min(c[axis]) - MASK_TOLERANCE
                    || p[axis] > a[axis].max(b[axis]).max(c[axis]) + MASK_TOLERANCE
            }) {
                continue;
            }
            if mask_triangle_contains([a, b, c], p) {
                return true;
            }
        }
        false
    }

    /// Conservative cell/footprint overlap used to remove dry clipmap cells.
    /// Fine-grid boundary tiles remain present for the fragment mask to trim;
    /// only cells covered entirely by proven-dry tiles are omitted.
    pub fn rect_may_contain(&self, slot: usize, lo: [f32; 2], hi: [f32; 2]) -> bool {
        if let Some(index)=self.footprint_indices.get(slot).and_then(Option::as_deref) {
            if !index.rect_may_contain(lo,hi) {return false;}
        } else if let Some(footprint) = self.footprints.get(slot).and_then(Option::as_deref) {
            let intersects_sparse_tile = footprint.tiles.iter().any(|tile| {
                hi[0] >= tile.minimum[0]
                    && hi[1] >= tile.minimum[1]
                    && lo[0] <= tile.maximum[0]
                    && lo[1] <= tile.maximum[1]
            });
            if !intersects_sparse_tile {
                return false;
            }
        }
        if !self.is_masked(slot) {
            return true;
        }
        let bounds = self.bounds[slot];
        if hi[0] < bounds[0] || hi[1] < bounds[1] || lo[0] > bounds[2] || lo[1] > bounds[3] {
            return false;
        }
        let size = [(bounds[2] - bounds[0]).max(1.0e-4), (bounds[3] - bounds[1]).max(1.0e-4)];
        let cell = |value: f32, axis: usize| {
            (((value - bounds[axis]) / size[axis] * OCEAN_PRUNE_TILE_AXIS as f32).floor() as i32)
                .clamp(0, OCEAN_PRUNE_TILE_AXIS as i32 - 1) as usize
        };
        let x0 = cell(lo[0], 0);
        let x1 = cell(hi[0], 0);
        let y0 = cell(lo[1], 1);
        let y1 = cell(hi[1], 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                if packed_tile_code(&self.prune_tiles[slot], y * OCEAN_PRUNE_TILE_AXIS + x)
                    != MASK_TILE_OUTSIDE
                {
                    return true;
                }
            }
        }
        false
    }

    pub fn closest_point(&self, slot: usize, p: [f32; 2]) -> Option<[f32; 2]> {
        if let Some(index)=self.footprint_indices.get(slot).and_then(Option::as_deref) {
            return index.closest_point(p);
        }
        let footprint = self.footprints.get(slot)?.as_deref()?;
        let mut best = None::<([f32; 2], f32)>;
        for triangle in &footprint.triangles {
            if mask_triangle_contains(*triangle, p) {
                return Some(p);
            }
            for edge in 0..3 {
                let a = triangle[edge];
                let b = triangle[(edge + 1) % 3];
                let ab = [b[0] - a[0], b[1] - a[1]];
                let length_sq = ab[0] * ab[0] + ab[1] * ab[1];
                let t = if length_sq > 1.0e-8 {
                    (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / length_sq)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
                let distance_sq = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
                if best.is_none_or(|(_, old)| distance_sq < old) {
                    best = Some((q, distance_sq));
                }
            }
        }
        best.map(|(point, _)| point)
    }
}

/// A box of water the renderer reasons about: optics, rain and the camera's
/// "am I submerged" test. The box is the cluster's bounding rectangle, so a
/// surface with a hole (an island ring) additionally carries its outline slot;
/// without it the hole would count as water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterVolume {
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
    /// Index into [`OceanMasks`], only for surfaces that really have an outline.
    pub mask_slot: Option<u8>,
}

impl WaterVolume {
    /// GPU encoding of `mask_slot` for a spare `w` lane: 0 is "no mask", and
    /// slot `n` is `n + 1`, so a zero-filled uniform stays unmasked.
    pub fn mask_lane(&self) -> f32 {
        self.mask_slot.map_or(0.0, |slot| f32::from(slot) + 1.0)
    }

    /// Whether the render-space point is inside this water, not merely its box.
    pub fn contains(&self, p: [f32; 3], masks: &OceanMasks) -> bool {
        (0..3).all(|axis| p[axis] >= self.minimum[axis] && p[axis] <= self.maximum[axis])
            && self.mask_slot.map_or(true, |slot| masks.contains(usize::from(slot), [p[0], p[2]]))
    }

    /// Waves displace only the upper surface. The authored floor stays fixed.
    pub fn contains_displaced(&self, p: [f32; 3], masks: &OceanMasks, surface_offset: f32) -> bool {
        let mut displaced = *self;
        displaced.maximum[1] += surface_offset;
        displaced.contains(p, masks)
    }
}

pub use jka_assets::bsp::bathymetry::{
    build_water_footprints, WaterFace, WaterFootprint,
};
#[cfg(test)]
use jka_assets::bsp::bathymetry::cluster_water_faces;

/// The sea state shared by the waters that size their waves from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaWaves {
    /// Significant wave height, metres.
    pub height: f32,
    /// Heading in degrees from +X toward world +Z.
    pub direction: f32,
    /// Horizontal displacement strength.
    pub choppiness: f32,
}

impl Default for SeaWaves {
    fn default() -> Self {
        // A crest cusps at Stokes' limit, H/wavelength = 0.1412.
        Self { height: 1.8, direction: 35.0, choppiness: (1.0 / (std::f64::consts::PI * 0.1412)) as f32 }
    }
}

impl SeaWaves {
    pub fn sanitize(self) -> Self {
        let defaults = Self::default();
        let bounded = |v: f32, fallback: f32, low: f32, high: f32| if v.is_finite() { v.clamp(low, high) } else { fallback };
        Self {
            height: bounded(self.height, defaults.height, 0.0, 60.0),
            direction: bounded(self.direction, defaults.direction, -180.0, 180.0),
            choppiness: bounded(self.choppiness, defaults.choppiness, 0.0, 4.0),
        }
    }
}

/// r_hybridWaterColor's default (sRGB).
pub const DEFAULT_WATER_COLOR: [f32; 3] = [73.0 / 255.0, 87.0 / 255.0, 94.0 / 255.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OceanSettings {
    pub reef: reef::Settings,
    /// r_seabed: 0 off, else sand, seagrass and rubble on the ocean's bed and this many times the rocks and pebbles.
    pub seabed: f32,
    /// 2 the Ninja ocean, 3 lakes/ponds, 4 Tidewater for the sea and lakes for the rest (`lake_pools`). Off is represented by the existing r_ocean enable state.
    pub backend: u8,
    pub lake: LakeSettings,
    /// r_rivers and its settings.
    pub river: source_river::RiverSettings,
    pub tidewater: TidewaterSettings,
    /// Authored wildlife in BSP water, independent of the water renderer.
    /// 0 off, else the persistent school population multiplier (1 = original).
    pub marine_fish: f32,
    /// r_marineFishShadows: the fish shade the surfaces under water, and Tidewater's light shafts.
    pub marine_fish_shadows: bool,
    /// r_reefShadows: the corals shade the surfaces under water, and Tidewater's light shafts.
    pub reef_shadows: bool,
    /// Sunlight mirrored by BSP water onto the geometry and models above it
    /// (r_waterReflectedLight). 0 off, 2 = water's physical reflectance.
    pub reflected_light: f32,
    /// r_waterReflectedLightReach: farthest reflected-light travel, in metres.
    pub reflected_light_reach: f32,
    /// r_waterCaustics: moving sunlight on the bed, in every water. 0 off, 1 = Tidewater's.
    pub caustics: f32,
    /// r_waterCausticsNoise: the caustics are cell noise instead of light refracted by waves.
    pub caustics_noise: bool,
    /// r_waterGlow: glowing plankton in lakes and the Tidewater ocean at night. 0 off, 1 = normal.
    pub night_glow: f32,
    /// r_seaHaze: atmospheric haze over water, independent of the skybox and water renderer.
    pub sea_haze: bool,
    /// Runtime only: first published map/server ocean; never archived.
    pub tidewater_authored: Option<OceanAuthoring>,
    /// Runtime only: the pools of this map that the lakes draw beside Tidewater's sea (`Renderer::sync_water_kinds`).
    pub lake_pools: OceanSlotMask,
    /// Diagnostic A/B: off submits no ocean color/depth fragments; the simulation still runs.
    pub surface_pixels: bool,
    /// The shared sea state (r_blueWaterHeight, r_blueWaterDirection, r_blueWaterChoppiness): Tidewater's waves.
    pub waves: SeaWaves,
    /// `water_medium::VANILLA` or `TIDEWATER`: the view under every water, stock water included.
    pub underwater_effects: u8,
    pub reflections: WaterReflections,
    /// `r_ninjaOceanPreset`: the Fluid Ninja ocean scene, 0 Ocean2 (`Water_Sparse_Sea_Ship`), 1 Coast
    /// (`Water_Dense_Sea`, a 100 m simulated shore).
    pub ninja_preset: u8,
    /// `r_ninjaOceanOptimized`: the Coast solver at 1024 instead of the scene's 2048. Same material.
    pub ninja_optimized: bool,
    /// Coast simulation debug view (r_ninjaCoastDebug): 0 off, 1 density/wet, 2 velocity,
    /// 3 pressure/divergence, 4 landscape gradient/peaks, 5 bed height; lit components:
    /// 6 SLW volume, 7 opaque surface layer, 8 water path / refraction validity / opacity.
    pub ninja_coast_debug: u8,
    /// `r_ninjaCoastDump`: a change to a nonzero value writes one f32 readback of the
    /// Coast targets to `<DinurdoJK>/debug/ninja_coast` (startup value never dumps).
    pub ninja_coast_dump: u32,
    /// `r_ninjaVortex`: draw the map's jaPRO whirlpools as Fluid Ninja funnels on the Ninja oceans.
    pub ninja_vortex: bool,
    /// r_hybridTransparency: the shared water clarity, 1 = each water's own.
    pub hybrid_transparency: f32,
    /// r_hybridWaterColor: the rivers' and stock water's color.
    pub hybrid_water_color: [f32; 3],
    pub interaction: bool,
    pub interaction_strength: f32,
    pub optics: optics::Settings,
    pub wind: AtmosphericWind,
    pub foam_gain: f32,
    /// Off stops the sea's simulation while no ocean surface has been visible recently. It holds its last
    /// state, and `elapsed` stops with it, so the waves resume where they left off.
    pub simulate_when_hidden: bool,
}

impl Default for OceanSettings {
    fn default() -> Self {
        Self {
            reef: reef::Settings::default(),
            seabed: 1.0,
            backend: 3,
            lake: LakeSettings::default(),
            river: source_river::RiverSettings::default(),
            tidewater: TidewaterSettings::default(),
            marine_fish: 0.0,
            marine_fish_shadows: true,
            reef_shadows: true,
            reflected_light: 1.0,
            reflected_light_reach: 8.0,
            caustics: 1.0,
            caustics_noise: false,
            night_glow: 0.0,
            sea_haze: false,
            tidewater_authored: None,
            lake_pools: 0,
            surface_pixels: true,
            waves: SeaWaves::default(),
            underwater_effects: water_medium::TIDEWATER,
            reflections: WaterReflections::default(),
            ninja_preset: 1,
            ninja_optimized: false,
            ninja_coast_debug: 0,
            ninja_vortex: true,
            ninja_coast_dump: 0,
            hybrid_transparency: 1.0,
            hybrid_water_color: DEFAULT_WATER_COLOR,
            interaction: false,
            interaction_strength: 1.0,
            optics: optics::Settings::default(),
            wind: AtmosphericWind::default(),
            foam_gain: 1.0,
            simulate_when_hidden: false,
        }
    }
}

/// Above-water depth cut of the Tidewater ocean for its least extinction per metre.
fn tidewater_cull_depth(extinction: f32, crest: f32) -> f32 {
    ((2.0f32 / 0.002).ln() / extinction + crest) * OCEAN_UNITS_PER_METER
}

impl OceanSettings {
    /// Absorption-matched world/clipmap culling distance for the active water
    /// backend.
    pub fn underwater_cull_distance(self) -> f32 {
        self.underwater_cull_distance_for_medium(true)
    }

    pub fn underwater_cull_distance_for_medium(self, tidewater_ready: bool) -> f32 {
        match self.backend {
            // The vanilla tint hides nothing. (Not 0: that would leave the above-water depth cut.)
            2..=4 if self.underwater_effects == water_medium::VANILLA => f32::INFINITY,
            // Single underwater view path, unlike the doubled surface path below.
            // Same conservative 2x scene brightness and 0.2% cutoff as surface_cull_depth.
            4 if tidewater_ready =>
                (2.0f32 / 0.002).ln() / tidewater::min_extinction(&self) * OCEAN_UNITS_PER_METER,
            2 | 3 => (2.0f32 / 0.002).ln() / tidewater::min_extinction(&self) * OCEAN_UNITS_PER_METER,
            _ => self.surface_cull_depth(),
        }
    }

    /// Water clarity factor for LOD: 1 when the water's visibility reaches
    /// `WATER_LOD_REFERENCE_METRES` (about Tidewater clarity 1 and clearer), down to
    /// `WATER_LOD_MIN` for murky water. A metre of water along the view then counts as
    /// `1 / factor` metres of LOD distance (see `water_lod_extra`); air counts as 1. Follows
    /// the active backend's own absorption cull distance; 1 when that is disabled.
    pub fn water_lod_scale(self, tidewater_ready: bool) -> f32 {
        const WATER_LOD_REFERENCE_METRES: f32 = 150.0;
        const WATER_LOD_MIN: f32 = 0.2;
        let metres = self.underwater_cull_distance_for_medium(tidewater_ready) / OCEAN_UNITS_PER_METER;
        if metres.is_finite() && metres > 0.0 {
            (metres / WATER_LOD_REFERENCE_METRES).clamp(WATER_LOD_MIN, 1.0)
        } else { 1.0 }
    }

    /// Extra LOD distance per unit of water crossed (`1 / water_lod_scale - 1`), so an
    /// object's LOD distance is its distance plus its water path times this.
    pub fn water_lod_extra(self, tidewater_ready: bool) -> f32 {
        1.0 / self.water_lod_scale(tidewater_ready) - 1.0
    }

    /// Above-water depth cut (JKA units below the water plane): submerged geometry
    /// seen through the surface is hidden by the surface material's own
    /// transmission, not by the underwater post effect, so this ignores the
    /// underwater mode. Call on settings resolved for GPU.
    pub fn surface_cull_depth(self) -> f32 {
        match self.backend {
            // The lake shader attenuates the bed as Tidewater does (lake.slang); the
            // trough adds the ripple height.
            3 => ((2.0f32 / 0.002).ln() / tidewater::min_extinction(&self)
                + self.lake_amplitude() * lakes::SEA_SWELL * 0.0254)
                * OCEAN_UNITS_PER_METER,
            // Tidewater: the water shader attenuates the bed once, along the
            // refracted view ray (WaterMaterial `Tview`, path >= the vertical
            // depth); the light reaching the bed is not attenuated there. Cut at
            // 0.2% of a doubled scene over the vertical depth, plus the crest.
            4 => tidewater_cull_depth(tidewater::min_extinction(&self), tidewater::crest_metres(&self)),
            2 => self.ninja_surface_cull_depth().unwrap_or_else(|| self.optics.cull_distance()),
            _ => self.optics.cull_distance(),
        }
    }

    /// Ninja surface (Coast / Ocean2): the bed reaches the eye through the Single
    /// Layer Water path, at least twice its vertical depth (down the view ray and
    /// up `to_top`, jka-water river/slw.wgsl). Cut where the least-extinguished
    /// channel keeps 0.2% of a doubled (ColorScale headroom) scene.
    fn ninja_surface_cull_depth(self) -> Option<f32> {
        const MIN_TRANSMISSION: f32 = 0.002;
        const SCALE_HEADROOM: f32 = 2.0;
        let (scattering, absorption) = jka_ninja::ocean_surface_volume(self.ninja_preset != 0)?;
        let extinction = (0..3).map(|i| scattering[i] + absorption[i]).fold(f32::INFINITY, f32::min);
        if !(extinction > 0.0) || !extinction.is_finite() {
            return None;
        }
        let depth_cm = (SCALE_HEADROOM / MIN_TRANSMISSION).ln() / (2.0 * extinction);
        Some(depth_cm / 2.5)
    }

    /// Render units the animated surface of an opaque, depth-writing water (the
    /// Source lakes, the Ninja ocean) can rise above its plane, plus a
    /// unit of slack. `None` for the other waters, whose blended surfaces stay
    /// in the post-water queue. Call on settings resolved for GPU.
    pub fn submerged_blend_crest(self) -> Option<f32> {
        match self.backend {
            3 => Some(self.lake_amplitude() * lakes::SEA_SWELL * 0.0254 * OCEAN_UNITS_PER_METER + 1.0),
            4 => Some(tidewater::crest_metres(&self) * OCEAN_UNITS_PER_METER + 1.0),
            2 => Some(1.0),
            _ => None,
        }
    }

    /// The settings as the selected water reads them. Call at the render boundary.
    pub fn resolved_for_gpu(mut self) -> Self {
        match self.backend {
            3 => self.optics.transparency = optics::Settings::default().transparency * 0.5,
            4 => if self.underwater_effects == water_medium::VANILLA {
                // No waterline or medium below it, no marine snow, no wet lens.
                self.tidewater.ab |= tidewater::AB_NO_WATERLINE | tidewater::AB_NO_SNOW | tidewater::AB_NO_LENS;
            },
            _ => {
                self.optics.transparency = (optics::Settings::default().transparency
                    * self.hybrid_transparency).clamp(1.0, 65536.0);
                self.optics.fog_color = self.hybrid_water_color;
            }
        }
        self
    }

    /// Whether the lakes draw pool `slot`, alone or beside Tidewater's sea.
    pub fn lake_pool(&self, slot: usize) -> bool {
        self.backend == 3 || self.lake_pools.checked_shr(slot as u32).is_some_and(|pools| pools & 1 != 0)
    }

    pub fn ninja_requested(&self) -> bool { self.backend == 2 }

    /// The Ninja ocean traces the screen for its reflections, as its Unreal scenes do. Off, and in the
    /// modes that name one image of the surroundings, it reflects the sky alone.
    pub fn ninja_ssr(&self) -> bool {
        self.reflections.on() && !matches!(self.reflections.mode, WaterReflections::MAP | WaterReflections::CUBEMAP)
    }

    /// Any promoted water that consumes the shared Fluid Ninja actor wake:
    /// the Ninja ocean, or the Ninja wake window of the Source lakes or Tidewater.
    pub fn ninja_wake_requested(&self) -> bool {
        self.ninja_requested() || self.backend == 3
            || (self.backend == 4 && self.tidewater.ninja_wake_on())
    }

    pub fn sanitize(mut self) -> Self {
        self.reef = self.reef.sanitize();
        self.seabed = if self.seabed.is_finite() { self.seabed.clamp(0.0, 3.0) } else { Self::default().seabed };
        if !matches!(self.backend, 2..=4) { self.backend = Self::default().backend; }
        self.ninja_preset = self.ninja_preset.min(1);
        self.ninja_coast_debug = self.ninja_coast_debug.min(11);
        self.reflected_light = if self.reflected_light.is_finite() { self.reflected_light.clamp(0.0, 8.0) } else { 1.0 };
        self.reflected_light_reach = if self.reflected_light_reach.is_finite() { self.reflected_light_reach.clamp(2.0, 60.0) } else { 8.0 };
        self.caustics = if self.caustics.is_finite() { self.caustics.clamp(0.0, 2.0) } else { 1.0 };
        self.night_glow = if self.night_glow.is_finite() { self.night_glow.clamp(0.0, 2.0) } else { 0.0 };
        self.lake = self.lake.sanitize();
        self.river = self.river.sanitize();
        self.tidewater = self.tidewater.sanitize();
        self.tidewater_authored = self.tidewater_authored.map(OceanAuthoring::sanitize);
        self.waves = self.waves.sanitize();
        self.underwater_effects = self.underwater_effects.min(water_medium::TIDEWATER);
        fn bounded(v: f32, fallback: f32, min: f32, max: f32) -> f32 {
            if v.is_finite() { v.clamp(min, max) } else { fallback }
        }
        self.hybrid_transparency = bounded(self.hybrid_transparency, 1.0, 0.1, 10.0);
        for (value, default) in self.hybrid_water_color.iter_mut().zip(DEFAULT_WATER_COLOR) {
            *value = bounded(*value, default, 0.0, 1.0);
        }
        self.interaction_strength = if self.interaction_strength.is_finite() { self.interaction_strength.max(0.0) } else { 1.0 };
        self.optics = self.optics.sanitize();
        self.wind = self.wind.sanitize();
        if self.tidewater.auto_sea { TidewaterSettings::follow_wind(&mut self); }
        self.reflections = self.reflections.sanitize();
        self.foam_gain = if self.foam_gain.is_finite() { self.foam_gain.clamp(0.0, 16.0) } else { 1.0 };
        self
    }
}

/// What the promoted waters reflect of the scene, shared by all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterReflections {
    /// `SKY`, `SSR`, `PLANAR`, `MAP`, `OFF` or `CUBEMAP`.
    pub mode: u8,
    /// Source and Tidewater: 0 full, 1 half, 2 quarter resolution. Below full, SSR is traced once off
    /// the flat plane (`blue_water_gpu::under_mirror`) and looked up per wave; from below always.
    pub resolution: u8,
    /// Source and Tidewater: how much of the scene replaces the sky's reflection, or the water's own
    /// color from below.
    pub strength: f32,
    /// The same reflections on the surface seen from below, fully past Snell's window. Rivers too.
    pub underwater: bool,
}
impl WaterReflections {
    pub const SKY: u8 = 0;
    pub const SSR: u8 = 1;
    pub const PLANAR: u8 = 2;
    /// The image of the map shader's own `tcGen environment` stage; the sky where it has none.
    pub const MAP: u8 = 3;
    /// Nothing is reflected, the sky included. Sun glints stay.
    pub const OFF: u8 = 4;
    /// A capture of the world around each pool, drawn once; the sky where it holds none. From below the
    /// water is traced as with SSR.
    pub const CUBEMAP: u8 = 5;

    pub fn off(&self) -> bool { self.mode == Self::OFF }
    /// Something of the scene is reflected over the sky.
    pub fn on(&self) -> bool { !matches!(self.mode, Self::SKY | Self::OFF) && self.strength > 0.0 }
    /// The surface reflects on its underside.
    pub fn underside(&self) -> bool { self.on() && self.underwater }
    /// SSR through the trace off the flat plane.
    pub fn half_res_ssr(&self) -> bool { self.on() && self.mode == Self::SSR && self.resolution > 0 }
    /// Screen pixels per pixel of the trace or planar capture, along each axis.
    pub fn divisor(&self) -> u32 { 1 << self.resolution.min(2) }

    fn sanitize(mut self) -> Self {
        self.mode = self.mode.min(Self::CUBEMAP);
        self.resolution = self.resolution.min(2);
        self.strength = if self.strength.is_finite() { self.strength.clamp(0.0, 1.0) } else { 1.0 };
        self
    }
}
impl Default for WaterReflections {
    fn default() -> Self { Self { mode: Self::SSR, resolution: 1, strength: 1.0, underwater: true } }
}

/// A cubemap probe over a pool and the box its reflected rays end on, in renderer units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubemapProbe {
    pub probe: [f32; 3],
    pub minimum: [f32; 3],
    pub maximum: [f32; 3],
}

/// A pool's cubemaps (`WaterReflections::CUBEMAP`) in the map's axes, color * coverage and coverage: a cube array
/// with one cube per probe.
#[derive(Clone, Debug, PartialEq)]
pub struct PoolCubemap {
    pub view: wgpu::TextureView,
    pub probes: Vec<CubemapProbe>,
}
impl PoolCubemap {
    pub const MAX_PROBES: usize = blue_water_gpu::lakes::MAX_CUBEMAP_PROBES;

    /// Probe, minimum and maximum of each in metres, height over the pool's plane. The first w is their number.
    fn shader_boxes(&self, plane_height: f32) -> [[f32; 4]; 3 * Self::MAX_PROBES] {
        let mut boxes = [[0.0; 4]; 3 * Self::MAX_PROBES];
        for (out, at) in boxes.chunks_exact_mut(3).zip(&self.probes) {
            for (out, [x, y, z]) in out.iter_mut().zip([at.probe, at.minimum, at.maximum]) {
                *out = [x / OCEAN_UNITS_PER_METER, (y - plane_height) / OCEAN_UNITS_PER_METER, z / OCEAN_UNITS_PER_METER, 0.0];
            }
        }
        boxes[0][3] = self.probes.len().min(Self::MAX_PROBES) as f32;
        boxes
    }
}

/// The renderer's planar captures: the color array, its sampler, the plane of each layer, and the depth
/// of the ocean's own capture.
pub type PlanarCaptures<'a> = (&'a wgpu::TextureView, &'a wgpu::Sampler, &'a [Option<[f32; 4]>; 4], &'a wgpu::TextureView);

/// The capture of a plane for the underside of its water; none unless the eye (metres above it) is below.
fn planar_underside<'a>(planar: Option<PlanarCaptures<'a>>, plane_height: f32, eye_height: f32) -> Option<blue_water_gpu::under_mirror::PlanarCapture<'a>> {
    let (color, _, planes, depth) = planar.filter(|_| eye_height < -0.01)?;
    Some(blue_water_gpu::under_mirror::PlanarCapture { color, depth, layer: planar_slot(planes, plane_height)? as u32 })
}

/// The planar capture of a pool's plane (`Renderer::planar_slot_history`), if it has one this frame.
fn planar_slot(planes: &[Option<[f32; 4]>; 4], plane_height: f32) -> Option<usize> {
    planes.iter().position(|plane| {
        plane.is_some_and(|p| p[1].abs() > 0.99 && (p[1] * plane_height + p[3]).abs() < 0.5)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OceanSurface {
    pub plane_height: f32,
    pub minimum: [f32; 2],
    pub maximum: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OceanEnvironment {
    sun_direction_intensity: [f32; 4],
    sun_color: [f32; 4],
    sky_ambient: [f32; 4],
}

impl Default for OceanEnvironment {
    fn default() -> Self {
        Self {
            // Direction is light travel direction in renderer coordinates.
            sun_direction_intensity: [-0.3, -0.8, -0.2, 1.0],
            sun_color: [1.0, 1.0, 1.0, 1.0],
            // RGB is linear sky irradiance tint; W tells the shader that a real map skybox exists.
            sky_ambient: [0.28, 0.38, 0.52, 0.0],
        }
    }
}

/// `OceanEnvironment::sun_direction_intensity` of a sun in q3map units.
fn map_sun(direction: [f32; 3], intensity: f32) -> [f32; 4] {
    let direction = glam::Vec3::from_array(direction).try_normalize().unwrap_or(glam::Vec3::new(-0.3, -0.8, -0.2));
    direction.extend((intensity / 250.0).clamp(0.0, 4.0)).to_array()
}

/// The sky over the water: the atlas it reflects and the key light it stands in. Every sky fills this, so no
/// water, haze or storm asks which sky is drawn (renderer environment/scene_sky.rs).
#[derive(Clone, Copy)]
pub struct SkyInput<'a> {
    pub environment: &'a EnvironmentMap,
    /// In the atlas's units, about 5 by day; intensity 0 without a sun or moon.
    pub light: CelestialLight,
    /// The atlas shows a sky; else it is a plain stand-in, for a map that has none.
    pub shown: bool,
}

/// A map sun (q3map units; `direction`: its light's travel) in the units of `SkyInput::light`.
pub fn map_sun_light(direction: [f32; 3], color: [f32; 3], intensity: f32) -> CelestialLight {
    let [x, y, z, relative] = map_sun(direction, intensity);
    CelestialLight { direction: -glam::Vec3::new(x, y, z), color: glam::Vec3::from_array(color).max(glam::Vec3::ZERO),
        intensity: relative * 5.0, night: false }
}

/// Matches `OceanRenderSettings` in ocean_optics.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OceanRenderUniform {
    map_scales: [[f32; 4]; OCEAN_CASCADES],
    ocean_info: [f32; 4], // z: JKA units per metre
    sun_direction_intensity: [f32; 4], // xyz light-travel direction, w relative intensity (250 q3map units = 1)
    authored_bounds: [f32; 4],
    authored_plane: [f32; 4], // bounds enabled, height
    mask_ranges: [[f32; 4]; OCEAN_MAX_SURFACES], // first triangle, triangle count
    mask_bounds: [[f32; 4]; OCEAN_MAX_SURFACES], // min xz, max xz for tile lookup
    mask_tiles: [[u32; 4]; OCEAN_MAX_SURFACES], // 2-bit 8x8 classification
    mask_triangles: [[f32; 4]; OCEAN_MASK_VEC4S], // per triangle: a.xy b.xy / c.xy
    /// `OceanMasks::prune_tiles`: the outline's 2-bit 32x32 classification, 16 vec4 per slot.
    mask_fine_tiles: [[u32; 4]; OCEAN_FINE_TILE_VEC4S * OCEAN_MAX_SURFACES],
}

const OCEAN_FINE_TILE_VEC4S: usize = OCEAN_PRUNE_TILE_WORDS / 4;

struct PromotedRenderSurface {
    descriptor: appearance::PromotedOcean,
    /// Height of the authored water volume's floor; the plane itself without one.
    bottom: f32,
}

/// Shared temporal mesh LOD policy; the simulation itself remains independent.
pub fn mesh_lod_update_hz(base_hz: f32, level: usize) -> f32 {
    if level == 0 { base_hz * (2.0 / 3.0) } else { base_hz * 0.5 }
}

/// Preserve the fractional 32/24 Hz deadlines instead of quantizing to FPS.
pub fn ocean_lod_deadline(next: &mut f32, now: f32, hz: f32) -> bool {
    if now + 1e-6 < *next { return false; }
    let period = 1.0 / hz;
    let skipped = ((now - *next) / period).max(0.0).floor() + 1.0;
    *next += skipped * period;
    true
}

/// Local fishing query, in renderer world units (Y up). Identity changes on
/// every cast, so a delayed readback from a previous cast/map is rejected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FishingWaveRequest {
    pub map: u64,
    pub cast: u32,
    pub point: [f32; 3],
    pub plane: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FishingWaveSample {
    pub request: FishingWaveRequest,
    pub xz: [f32; 2],
    pub offset: f32,
    pub normal: [f32; 3],
    pub time: f32,
}

pub struct OceanGpu {
    /// r_oceanType 3 (backend 2), live once its pipelines compile.
    ninja: Option<ninja_surface::NinjaSurface>,
    /// Configuration whose Ninja compile failed: authored water stays.
    ninja_failed: Option<ninja_surface::Config>,
    lakes: Option<lakes::LakeRenderer>,
    /// r_oceanType 5 (backend 4), live once its pipelines compile.
    tidewater: Option<tidewater::TidewaterRenderer>,
    /// `set_sailing_sea`: what `simulate_tidewater` draws.
    sailing_sea: Option<std::sync::Arc<jka_movement::SailingSea>>,
    /// Target (samples, format) whose Tidewater compile failed: authored water stays.
    tidewater_failed: Option<(u32, wgpu::TextureFormat)>,
    /// This frame's dive lamps for every receiver under Tidewater water; set before the prepare.
    pub tidewater_lamps: DiveLampParams,
    /// This frame's runtime dynamic lights for the corals and the fish; none with dynamic lights off.
    pub tidewater_lights: ReefLightParams,
    /// Dynamic lights are off: the underwater composite brightens the picture with the lamps instead
    /// and no receiver shades them.
    pub tidewater_lamp_overlay: bool,
    /// Ponlai's low-sun sky lift for the Ponlai sea's reflection band (1 for none).
    pub tidewater_sky_lift: f32,
    /// r_waterGlow times how dark this frame is (`Renderer::night_darkness`); 0 by day, and no shader has it then.
    pub water_glow: f32,
    /// Beside a sea, the water over or under the eye is a lake: Tidewater's view from in the water stays off.
    pub lake_over_eye: bool,
    /// A pool of Tidewater's sea was in view when the water was last prepared.
    sea_in_view: bool,
    /// The Ponlai sea's haze volumes and composite parameters (renderer ponlai_relight SEA_HAZE_PARAMS).
    pub tidewater_haze: Option<(wgpu::TextureView, [f32; 108])>,
    /// Ponlai's grade on the water's own light, off unless `set_water_grade` turns it on.
    water_grade: blue_water_gpu::water_grade::WaterGrade,
    lake_normal: wgpu::TextureView,
    /// Static HL2 open-water normal, loaded on first use.
    source_water_normal: Option<wgpu::TextureView>,
    lake_actors: std::sync::Arc<Vec<interaction::ActorSample>>,
    /// The vehicles of this frame, for r_tidewaterVehicleWake.
    vehicle_fx: Option<std::sync::Arc<crate::vehicle_fx::VehicleFrame>>,
    /// The Ninja surface's height over the eye; created on first use.
    eye_wave: Option<eye_wave::EyeWaveProbe>,
    fishing_wave: Option<eye_wave::EyeWaveProbe>,
    fishing_ninja_params: Option<wgpu::Buffer>,
    fishing_wave_request: Option<(FishingWaveRequest, usize)>,
    sky_extend: sky_extend::SkyExtend,
    /// r_oceanSkyFill. The pools' regions above are already filled to match.
    sky_fill: bool,
    promoted_centres: [Option<[f32; 2]>; OCEAN_MAX_SURFACES],
    promoted_far_radii: [Option<f32>; OCEAN_MAX_SURFACES],
    enabled: bool,
    settings: OceanSettings,
    environment: OceanEnvironment,
    /// The pools' light on a map without a sun.
    room_lights: room_light::RoomLights,
    masks: std::sync::Arc<OceanMasks>,
    elapsed: f32,
    render_buffer: wgpu::Buffer,
    pub render_bind_group: wgpu::BindGroup,
    promoted_surfaces: Vec<PromotedRenderSurface>,
    /// The pools' `PromotedOcean::environment` images, while the water shows them.
    pool_environments: [Option<wgpu::TextureView>; OCEAN_MAX_SURFACES],
    pool_cubemaps: [Option<PoolCubemap>; OCEAN_MAX_SURFACES],
    /// The renderer's revision of `pool_cubemaps`.
    cubemap_revision: u64,
    /// Shared map-wide weather roof field and its world-space UV transform.
    /// Keep one reference; no additional water mask bake or texture allocation.
    sky_admission: Option<(wgpu::TextureView, [f32; 4])>,
    sky_share: Option<wgpu::TextureView>,
}

impl OceanGpu {
    pub fn set_source_water_normal(&mut self, view: Option<wgpu::TextureView>) {
        self.source_water_normal = view;
    }
    /// What the optics pass reads of the ocean: `OceanRenderSettings`.
    pub fn create_render_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ocean render layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    fn create_render_bind_group(
        device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ocean render bind group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 3, resource: buffer.as_entire_binding() },
            ],
        })
    }

    fn create_render_buffer(device: &wgpu::Device, uniform: &OceanRenderUniform) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ocean render uniform"),
            contents: bytemuck::bytes_of(uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }

    pub fn create_inert_render_bind_group(
        device: &wgpu::Device,
        render_layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        Self::create_render_bind_group(device, render_layout,
            &Self::create_render_buffer(device, &make_render_uniform(false)))
    }

    pub fn new(
        device: &wgpu::Device, render_layout: &wgpu::BindGroupLayout,
        requested_settings: OceanSettings, lake_normal: &wgpu::TextureView,
    ) -> Self {
        let settings = requested_settings.sanitize();
        let render_buffer = Self::create_render_buffer(device, &make_render_uniform(false));
        let render_bind_group = Self::create_render_bind_group(
            device, render_layout, &render_buffer);
        Self {
            ninja: None, ninja_failed: None, lakes: None, tidewater: None, sailing_sea: None, tidewater_failed: None, tidewater_lamps: bytemuck::Zeroable::zeroed(), tidewater_lights: bytemuck::Zeroable::zeroed(), tidewater_lamp_overlay: false, vehicle_fx: None,
            tidewater_sky_lift: 1.0, water_glow: 0.0, lake_over_eye: false, sea_in_view: true, tidewater_haze: None,
            water_grade: blue_water_gpu::water_grade::WaterGrade::new(device),
            lake_normal: lake_normal.clone(), source_water_normal: None,
            lake_actors: std::sync::Arc::new(Vec::new()),
            eye_wave: None, fishing_wave: None, fishing_ninja_params: None, fishing_wave_request: None,
            sky_extend: Default::default(),
            sky_fill: true,
            promoted_centres: [None; OCEAN_MAX_SURFACES],
            promoted_far_radii: [None; OCEAN_MAX_SURFACES],
            enabled: false, settings, environment: OceanEnvironment::default(),
            room_lights: Default::default(),
            masks: std::sync::Arc::new(OceanMasks::default()), elapsed: 0.0,
            render_buffer, render_bind_group,
            promoted_surfaces: Vec::new(), pool_environments: std::array::from_fn(|_| None),
            pool_cubemaps: std::array::from_fn(|_| None), cubemap_revision: 0, sky_admission: None, sky_share: None,
        }
    }

    pub fn backend(&self) -> u8 { self.settings.backend }
    /// Each frame before the water is prepared: Ponlai's grade columns with the output mode and
    /// the exposure into the sky's domain (None: the water stays as shaded), and its LUT.
    pub fn set_water_grade(&mut self, queue: &wgpu::Queue, lut: &wgpu::TextureView,
        grade: Option<([[f32; 4]; 14], f32, f32)>) {
        if self.water_grade.lut != *lut { self.water_grade.lut = lut.clone(); }
        let mut values = [[0.0f32; 4]; 15];
        if let Some((columns, mode, exposure)) = grade {
            values[0] = [mode, exposure, 0.0, 0.0];
            values[1..].copy_from_slice(&columns);
        }
        self.water_grade.write(queue, &values);
    }
    /// The map ocean's physics waves, drawn by Tidewater.
    pub fn set_sailing_sea(&mut self, sea: Option<&std::sync::Arc<jka_movement::SailingSea>>) {
        self.sailing_sea = sea.cloned();
    }

    /// The map's BSP bed source for the Fluid Ninja Coast preset.
    pub fn set_ninja_terrain_source(&mut self, source: Option<&std::sync::Arc<coast_bed::Source>>) {
        if let Some(ninja) = self.ninja.as_mut() { ninja.set_terrain_source(source, &self.settings); }
    }

    /// Capture the actual simulation clock, including map/server time sync.
    pub fn capture_time(&self) -> f32 { self.elapsed }

    pub fn set_time(&mut self, seconds: f32) {
        // Screenshot A/Bs already freeze the render clock with this variable.
        // The render-thread scene clock must not advance the ocean behind it.
        static FIXED_TIME: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        let seconds = FIXED_TIME.get_or_init(|| std::env::var("JKA_FIXED_SHADER_TIME")
            .ok()?.parse::<f32>().ok().filter(|v| v.is_finite())).unwrap_or(seconds);
        if !seconds.is_finite() { return; }
        if (seconds - self.elapsed).abs() > 0.05 {
            self.eye_wave = None;
            self.fishing_wave = None;
            self.elapsed = seconds;
        }
    }

    pub fn set_enabled(&mut self, queue:&wgpu::Queue, enabled:bool) {
        self.enabled=enabled;
        self.write_render_uniform(queue);
    }

    fn write_render_uniform(&self, queue:&wgpu::Queue) {
        let mut uniform=make_render_uniform(self.enabled);
        uniform.sun_direction_intensity = self.environment.sun_direction_intensity;
        uniform.mask_ranges = self.masks.ranges;
        uniform.mask_bounds = self.masks.bounds;
        uniform.mask_tiles = self.masks.tiles;
        for (slot, words) in self.masks.prune_tiles.iter().enumerate() {
            for (index, chunk) in words.chunks_exact(4).enumerate() {
                uniform.mask_fine_tiles[slot * OCEAN_FINE_TILE_VEC4S + index].copy_from_slice(chunk);
            }
        }
        uniform.mask_triangles[..self.masks.triangles.len()].copy_from_slice(&self.masks.triangles);
        queue.write_buffer(&self.render_buffer,0,bytemuck::bytes_of(&uniform));
    }

    /// Runtime A/B switch; never mutates the simulation.
    pub fn set_sky_extension(&mut self, enabled: bool,
        infinite: bool, fill: bool, regions: &[Option<sky_extend::SkyExtension>]) {
        self.sky_fill = fill;
        let mut selected = [None; OCEAN_MAX_SURFACES];
        for (index, region) in regions.iter().enumerate().take(OCEAN_MAX_SURFACES) {
            selected[index] = *region;
        }
        self.sky_extend = sky_extend::SkyExtend { enabled, infinite, regions: selected };
    }

    /// Per pool: the snapped centre and reach of the camera-following sea area.
    pub fn set_promoted_clipmap_centres(&mut self,
        centres:[Option<[f32;2]>;OCEAN_MAX_SURFACES],
        radii:[Option<f32>;OCEAN_MAX_SURFACES]) {
        self.promoted_centres=centres;
        self.promoted_far_radii=radii;
    }

    /// Centre and square half-extent the geometric clipmap currently covers for
    /// a promoted pool (post-process fog needs it for no-receiver water pixels).
    pub fn promoted_coverage(&self, slot: usize) -> Option<([f32; 2], f32)> {
        Some(((*self.promoted_centres.get(slot)?)?, (*self.promoted_far_radii.get(slot)?)?))
    }

    /// Rebind only when the shared roof field changes (map load/reset). `share`: `RainSystem::sky_share`.
    pub fn set_sky_admission(&mut self, field: (wgpu::TextureView, [f32; 4]), share: wgpu::TextureView) {
        if self.sky_admission.as_ref() != Some(&field) || self.sky_share.as_ref() != Some(&share) {
            if let Some(lakes) = self.lakes.as_mut() { lakes.bound = false; }
            self.sky_admission = Some(field);
            self.sky_share = Some(share);
        }
    }

    pub fn set_promoted_surfaces<'a>(
        &mut self,
        descriptors: impl Iterator<Item = &'a appearance::PromotedOcean> + Clone,
        bottoms: &[f32],
    ) {
        let bottom = |p: &appearance::PromotedOcean| bottoms.get(p.index).copied().unwrap_or(p.surface.plane_height);
        if self.promoted_surfaces.len() == descriptors.clone().count()
            && self.promoted_surfaces.iter().zip(descriptors.clone()).all(|(s, p)| s.descriptor == *p && s.bottom == bottom(p))
        {
            return;
        }
        self.promoted_surfaces = descriptors.map(|p| PromotedRenderSurface { descriptor: p.clone(), bottom: bottom(p) }).collect();
    }

    /// The box of the lakes' water in map units, when they are drawn.
    pub fn lake_bounds(&self) -> Option<[glam::Vec3; 2]> {
        if self.lit_by_rooms() { return None; }
        self.promoted_surfaces.iter().filter(|promoted| self.settings.lake_pool(promoted.descriptor.index)).map(|promoted| {
            let OceanSurface { plane_height, minimum, maximum } = promoted.descriptor.surface;
            [glam::vec3(minimum[0], plane_height, minimum[1]), glam::vec3(maximum[0], plane_height, maximum[1])]
        }).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    }

    /// What keeps the sun off the lakes. Each frame, before they are prepared.
    pub fn set_lake_sun_shadow(&mut self, queue: &wgpu::Queue, shadow: Option<&blue_water_gpu::lakes::SunShadow>) {
        if let Some(lakes) = self.lakes.as_mut() { lakes.set_sun_shadow(queue, shadow); }
    }

    /// `texture`: the view of a world texture. After `set_promoted_surfaces`.
    pub fn set_pool_environments<'a>(&mut self, texture: impl Fn(usize) -> Option<&'a wgpu::TextureView>) {
        let mut views = std::array::from_fn(|_| None);
        if self.settings.reflections.on() && self.settings.reflections.mode == WaterReflections::MAP {
            for descriptor in self.promoted_surfaces.iter().map(|promoted| &promoted.descriptor) {
                if let (Some(slot), Some(image)) = (views.get_mut(descriptor.index), descriptor.environment) {
                    *slot = texture(image.texture).cloned();
                }
            }
        }
        if self.pool_environments != views {
            self.pool_environments = views;
            if let Some(lakes) = self.lakes.as_mut() { lakes.bound = false; }
            if let Some(tidewater) = self.tidewater.as_mut() { tidewater.rebind_pools(); }
        }
    }

    /// The finished cubemaps by pool. `revision` changes with them.
    pub fn set_pool_cubemaps<'a>(&mut self, revision: u64, cubemaps: impl Iterator<Item = (usize, &'a PoolCubemap)>) {
        if self.cubemap_revision == revision { return; }
        self.cubemap_revision = revision;
        self.pool_cubemaps = std::array::from_fn(|_| None);
        for (index, cubemap) in cubemaps {
            if let Some(slot) = self.pool_cubemaps.get_mut(index) { *slot = Some(cubemap.clone()); }
        }
        if let Some(lakes) = self.lakes.as_mut() { lakes.bound = false; }
        if let Some(tidewater) = self.tidewater.as_mut() { tidewater.rebind_pools(); }
    }

    /// Hands the ocean the outlines of the world's promoted surfaces. They are
    /// indexed by the slot baked into each clipmap, which is not the order of
    /// `set_surfaces` (that list drops surfaces an authored ocean covers).
    pub fn set_masks(&mut self, queue: &wgpu::Queue, masks: &std::sync::Arc<OceanMasks>) {
        if std::sync::Arc::ptr_eq(&self.masks, masks) { return; }
        self.masks = std::sync::Arc::clone(masks);
        self.write_render_uniform(queue);
    }

    /// Feeds the water the same authored sun/sky context used by the rest of the map.
    /// `sun_direction` is the renderer-space direction the light travels.
    pub fn set_environment(
        &mut self,
        queue: &wgpu::Queue,
        sun_direction: [f32; 3],
        sun_color: [f32; 3],
        sun_intensity: f32,
        sky_average: [f32; 3],
        has_skybox: bool,
    ) {
        let environment = OceanEnvironment {
            sun_direction_intensity: map_sun(sun_direction, sun_intensity),
            sun_color: [sun_color[0].max(0.0), sun_color[1].max(0.0), sun_color[2].max(0.0), 1.0],
            sky_ambient: [sky_average[0].max(0.0), sky_average[1].max(0.0), sky_average[2].max(0.0), if has_skybox { 1.0 } else { 0.0 }],
        };
        if environment == self.environment { return; }
        self.environment = environment;
        self.write_render_uniform(queue);
    }

    pub fn set_settings(&mut self, queue:&wgpu::Queue, requested:OceanSettings) {
        let settings=requested.sanitize();
        if settings == self.settings { return; }
        if (self.settings.backend, self.settings.ninja_preset, self.settings.ninja_optimized)
            != (settings.backend, settings.ninja_preset, settings.ninja_optimized) { self.eye_wave = None; }
        self.fishing_wave=None;
        self.settings=settings;
        self.trim_tidewater_effects();
        self.write_render_uniform(queue);
    }

    /// Dispatches the one-thread solve for the rasterized surface height over `eye`
    /// (render space) in promoted pool `slot`. `None` clears the stored sample.
    pub fn encode_eye_wave_probe(
        &mut self, device:&wgpu::Device, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder,
        eye:[f32;3], slot:Option<usize>,
    ) {
        self.encode_point_wave_probe(device,queue,encoder,eye,slot,false);
    }

    /// Match the confirmed collision-water plane to its actual promoted pool.
    /// Do not sample another pool or an unrelated vanilla water brush.
    pub fn set_fishing_wave_request(&mut self, request: Option<FishingWaveRequest>) {
        let next=request.filter(|q|self.enabled && q.point.iter().all(|v|v.is_finite()) && q.plane.is_finite()).and_then(|q|{
            let xz=[q.point[0],q.point[2]];
            self.promoted_surfaces.iter().filter(|s|{
                let p=s.descriptor.surface;
                (p.plane_height-q.plane).abs()<=2.0 && xz[0]>=p.minimum[0] && xz[0]<=p.maximum[0]
                    && xz[1]>=p.minimum[1] && xz[1]<=p.maximum[1] && self.masks.contains(s.descriptor.index,xz)
            }).min_by(|a,b|(a.descriptor.surface.plane_height-q.plane).abs().total_cmp(&(b.descriptor.surface.plane_height-q.plane).abs()))
            .map(|s|(q,s.descriptor.index))
        });
        let identity=|v:Option<(FishingWaveRequest,usize)>|v.map(|(q,slot)|(q.map,q.cast,slot));
        if identity(next)!=identity(self.fishing_wave_request) {
            // Discard old results, retaining the scratch buffers.
            if let Some(probe)=self.fishing_wave.as_mut(){probe.clear();}
        }
        self.fishing_wave_request=next;
    }

    pub fn encode_fishing_wave_probe(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder) {
        if let Some((q,slot))=self.fishing_wave_request {
            self.encode_point_wave_probe(device,queue,encoder,q.point,Some(slot),true);
        }
    }

    pub fn fishing_wave_sample(&self)->Option<FishingWaveSample>{
        let (q,slot)=self.fishing_wave_request?;
        if !self.enabled{return None;}
        if self.settings.lake_pool(slot){return None;}
        if self.backend()==4{return self.tidewater_fishing_sample(q,slot);}
        let sample=self.fishing_wave.as_ref()?.latest(slot,self.ninja.as_ref()?.eye_source(slot)?)?;
        let age=self.elapsed-sample.time;
        if !(0.0..=0.3).contains(&age){return None;}
        Some(FishingWaveSample{request:q,xz:sample.eye_xz,offset:sample.height,normal:[0.0,1.0,0.0],time:sample.time})
    }

    fn encode_point_wave_probe(
        &mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        eye:[f32;3],slot:Option<usize>,fishing:bool,
    ) {
        // Tidewater and the lakes know their height on the CPU.
        let probe=if fishing{&mut self.fishing_wave}else{&mut self.eye_wave};
        let target=self.ninja.as_ref().zip(slot).and_then(|(ninja,slot)|Some((ninja,slot,ninja.eye_source(slot)?)));
        let Some((ninja,slot,source))=target else {
            if let Some(probe)=probe.as_mut(){probe.clear();}
            return;
        };
        // Queue writes are visible to all dispatches in this submission.
        // The second solve must not overwrite the camera's query uniform.
        let params=if fishing{
            Some(&*self.fishing_ninja_params.get_or_insert_with(||device.create_buffer(&wgpu::BufferDescriptor{
                label:Some("Fishing Ninja point params"),size:80,
                usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false,
            })))
        }else{None};
        let time=self.elapsed;
        probe.get_or_insert_with(||eye_wave::EyeWaveProbe::new(device))
            .encode(encoder,slot,source,[eye[0],eye[2]],time,
                |encoder,result|ninja.encode_eye(device,queue,encoder,slot,eye,time,result,params));
    }

    /// Latest rasterized-surface height above pool `slot`'s flat plane at the eye, in
    /// JKA units, a few frames old.
    pub fn eye_wave_sample(&self, slot: usize) -> Option<eye_wave::EyeWaveSample> {
        if self.settings.lake_pool(slot) { return self.lake_eye_sample(slot); }
        if self.backend() == 4 { return self.tidewater_eye_sample(slot); }
        self.eye_wave.as_ref()?.latest(slot, self.ninja.as_ref()?.eye_source(slot)?)
    }

    pub fn encode_frame(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder, delta:f32, scheduler:&mut jka_render_core::frame_scheduler::FrameScheduler) {
        if !self.enabled { return; }
        self.elapsed += delta.max(0.0);
        // The Ninja ocean and the lakes step in `prepare_native_surface`, from the clock.
        // Where only lakes are in view beside a sea, the sea rests as it does out of sight.
        if self.settings.backend == 4 && (self.settings.lake_pools == 0 || self.sea_in_view) { self.simulate_tidewater(device, queue, encoder, delta, scheduler); }
    }

    /// Offline screenshots never advance the simulation clock.
    pub fn encode_capture_frame(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder, scheduler:&mut jka_render_core::frame_scheduler::FrameScheduler) {
        self.encode_frame(device, queue, encoder, 0.0, scheduler);
    }
}

fn make_render_uniform(enabled: bool) -> OceanRenderUniform {
    OceanRenderUniform {
        map_scales: [[0.0; 4]; OCEAN_CASCADES],
        ocean_info: [if enabled { 1.0 } else { 0.0 }, 256.0, OCEAN_UNITS_PER_METER, 0.0],
        sun_direction_intensity: [-0.3, -0.8, -0.2, 1.0],
        authored_bounds: [0.0; 4],
        authored_plane: [0.0; 4],
        mask_ranges: [[0.0; 4]; OCEAN_MAX_SURFACES],
        mask_bounds: [[0.0; 4]; OCEAN_MAX_SURFACES],
        mask_tiles: [[0; 4]; OCEAN_MAX_SURFACES],
        mask_triangles: [[0.0; 4]; OCEAN_MASK_VEC4S],
        mask_fine_tiles: [[0; 4]; OCEAN_FINE_TILE_VEC4S * OCEAN_MAX_SURFACES],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_tiles_follow_the_outline_not_single_triangles() {
        // A rectangle split along its diagonal, as BSP water faces are. No tile
        // across the diagonal fits in one triangle, yet all lie inside the water.
        let square: [MaskTriangle; 2] = [
            [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
            [[0.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        ];
        let tiles = build_mask_tiles::<8, 4>(&square, [-50.0, -50.0], [150.0, 150.0]);
        let code = |x: usize, y: usize| packed_tile_code(&tiles, y * 8 + x);
        // Tiles are 25 units: 2..=5 lie inside the square, clear of its outline.
        for y in 3..5 { for x in 3..5 { assert_eq!(code(x, y), MASK_TILE_INSIDE, "({x},{y})"); } }
        assert_eq!(code(0, 0), MASK_TILE_OUTSIDE);
        assert_eq!(code(7, 3), MASK_TILE_OUTSIDE);
        // The outline itself (x = 0 and x = 100) keeps the exact triangle test.
        assert_eq!(code(2, 4), MASK_TILE_BOUNDARY);
        assert_eq!(code(5, 4), MASK_TILE_BOUNDARY);
        // An exact duplicate face must not hide the outline.
        let doubled = [square[0], square[1], square[0]];
        assert_eq!(build_mask_tiles::<8, 4>(&doubled, [-50.0, -50.0], [150.0, 150.0]), tiles);
    }

    #[test]
    fn ocean_foam_gain_sanitizes_invalid_values() {
        let s = OceanSettings { foam_gain: f32::NAN, ..Default::default() }.sanitize();
        assert_eq!(s.foam_gain, 1.0);
    }

    /// Water ringing a dry island: four slabs around a 40x40 hole in a 100x100 box.
    fn donut_masks() -> OceanMasks {
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
            [[[x0, y0], [x1, y0], [x1, y1]], [[x0, y0], [x1, y1], [x0, y1]]]
        };
        let triangles: Vec<MaskTriangle> = [
            quad(0.0, 0.0, 100.0, 30.0),
            quad(0.0, 70.0, 100.0, 100.0),
            quad(0.0, 30.0, 30.0, 70.0),
            quad(70.0, 30.0, 100.0, 70.0),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut masks = OceanMasks::default();
        assert!(masks.push_surface(2, &triangles));
        masks
    }

    #[test]
    fn water_volume_excludes_the_hollow_of_a_masked_surface() {
        let masks = donut_masks();
        let ring = WaterVolume {
            minimum: [0.0, -65536.0, 0.0],
            maximum: [100.0, 50.0, 100.0],
            mask_slot: Some(2),
        };
        assert_eq!(ring.mask_lane(), 3.0);
        // In the ring, below the surface: submerged.
        assert!(ring.contains([10.0, 0.0, 50.0], &masks));
        assert!(ring.contains([50.0, 0.0, 10.0], &masks));
        // Dead centre of the hollow is inside the box but not in the water.
        assert!(!ring.contains([50.0, 0.0, 50.0], &masks));
        // Above the surface and outside the box are dry whatever the mask says.
        assert!(!ring.contains([10.0, 60.0, 50.0], &masks));
        assert!(!ring.contains([150.0, 0.0, 50.0], &masks));
        // Without an outline slot the box is the water, and a zeroed lane is unmasked.
        let plain = WaterVolume { mask_slot: None, ..ring };
        assert_eq!(plain.mask_lane(), 0.0);
        assert!(plain.contains([50.0, 0.0, 50.0], &masks));
        // A slot that was never pushed contains everything.
        assert!(masks.contains(5, [50.0, 50.0]));
        assert!(!masks.is_masked(5));
    }

    #[test]
    fn outline_rect_containment_respects_the_hollow() {
        let masks = donut_masks();
        // Rects: inside one slab, across the hollow rim, wholly in the hollow.
        assert!(masks.rect_inside(2, [5.0, 5.0], [95.0, 25.0]));
        assert!(!masks.rect_inside(2, [5.0, 5.0], [95.0, 45.0]));
        assert!(!masks.rect_inside(2, [45.0, 45.0], [55.0, 55.0]));
        // A rect enclosing the whole hollow has all corners wet but the rim inside it.
        assert!(!masks.rect_inside(2, [10.0, 10.0], [90.0, 90.0]));
        assert!(masks.rect_inside(7, [0.0, 0.0], [1.0, 1.0]));
    }

    #[test]
    fn outline_tiles_are_exact_and_accelerate_interior_and_exterior() {
        let masks = donut_masks();
        let exact = |p: [f32; 2]| {
            let first = masks.ranges[2][0] as usize;
            let count = masks.ranges[2][1] as usize;
            (first..first + count).any(|i| {
                let a = masks.triangles[i * 2];
                let b = masks.triangles[i * 2 + 1];
                mask_triangle_contains(
                    [[a[0], a[1]], [a[2], a[3]], [b[0], b[1]]],
                    p,
                )
            })
        };
        let mut outside = 0;
        let mut inside = 0;
        for y in 0..OCEAN_MASK_TILE_AXIS {
            for x in 0..OCEAN_MASK_TILE_AXIS {
                let p = [(x as f32 + 0.5) * 12.5, (y as f32 + 0.5) * 12.5];
                match mask_tile_code(masks.bounds[2], masks.tiles[2], p) {
                    MASK_TILE_OUTSIDE => outside += 1,
                    MASK_TILE_INSIDE => inside += 1,
                    _ => {}
                }
                assert_eq!(masks.contains(2, p), exact(p), "tile sample {x},{y}");
            }
        }
        for y in 0..=200 {
            for x in 0..=200 {
                let p = [x as f32 * 0.5, y as f32 * 0.5];
                assert_eq!(masks.contains(2, p), exact(p), "dense sample {x},{y}");
            }
        }
        assert!(outside > 0, "the island hollow should have fast dry tiles");
        assert!(inside > 0, "the water slabs should have fast wet tiles");
        assert!(!masks.rect_may_contain(2, [45.0, 45.0], [55.0, 55.0]));
        assert!(masks.rect_may_contain(2, [5.0, 45.0], [15.0, 55.0]));
    }

    #[test]
    fn promoted_clipmap_centres_on_real_l_shaped_water() {
        let rectangle = |lo: [f32; 2], hi: [f32; 2]| {
            vec![
                [lo, [hi[0], lo[1]], [lo[0], hi[1]]],
                [[hi[0], lo[1]], hi, [lo[0], hi[1]]],
            ]
        };
        let faces = [
            WaterFace { plane: 0.0, minimum: [0.0, 0.0], maximum: [100.0, 20.0], authored_ocean: None, material: 1 },
            WaterFace { plane: 0.0, minimum: [0.0, 20.0], maximum: [20.0, 100.0], authored_ocean: None, material: 1 },
        ];
        let triangles = [rectangle([0.0, 0.0], [100.0, 20.0]), rectangle([0.0, 20.0], [20.0, 100.0])];
        let footprint = build_water_footprints(&faces, &triangles, 32.0).remove(0);
        let mut masks = OceanMasks::default();
        assert!(masks.push_footprint(0, &footprint));
        let surface = OceanSurface { plane_height: 0.0, minimum: footprint.minimum, maximum: footprint.maximum };
        let camera = [80.0, 0.0, 80.0];
        assert_eq!(promoted_surface_distance(camera, surface), 0.0);
        assert!(promoted_footprint_distance(camera, surface, &masks, 0) > 59.0);
        let centre = promoted_footprint_clipmap_centre(camera, surface, 1.0, 1.0, &masks, 0);
        assert!(centre[0] <= 21.0 || centre[1] <= 21.0, "centre {centre:?} must lie on an L arm");
    }

    #[test]
    fn promoted_clipmap_prunes_to_the_current_full_pvs_pieces() {
        let surface = OceanSurface {
            plane_height: 0.0,
            minimum: [0.0, 0.0],
            maximum: [100.0, 100.0],
        };
        let rectangle = |lo: [f32; 2], hi: [f32; 2]| {
            vec![
                [lo, [hi[0], lo[1]], [lo[0], hi[1]]],
                [[hi[0], lo[1]], hi, [lo[0], hi[1]]],
            ]
        };
        let mut pvs = OceanPvsFootprints::with_batch_count(2);
        pvs.add_piece(0, 0, surface, rectangle([0.0, 0.0], [40.0, 100.0]));
        pvs.add_piece(1, 0, surface, rectangle([60.0, 0.0], [100.0, 100.0]));

        let left_only = pvs.visible_tiles(&[0]);
        let left = left_only[0].as_ref().expect("surface has exact PVS pieces");
        assert!(rect_intersects_pvs_tiles(surface, left, [5.0, 45.0], [15.0, 55.0]));
        assert!(!rect_intersects_pvs_tiles(surface, left, [85.0, 45.0], [95.0, 55.0]));
        let both = pvs.visible_tiles(&[0, 1]);
        assert!(rect_intersects_pvs_tiles(
            surface,
            both[0].as_ref().unwrap(),
            [85.0, 45.0],
            [95.0, 55.0],
        ));
        let neither = pvs.visible_tiles(&[]);
        assert!(!rect_intersects_pvs_tiles(
            surface,
            neither[0].as_ref().unwrap(),
            [5.0, 45.0],
            [15.0, 55.0],
        ));
    }

    #[test]
    fn calm_promoted_water_uses_narrower_rings() {
        assert_eq!(promoted_clipmap_half_cells(appearance::MIN_PROMOTED_AMPLITUDE), 32);
        assert_eq!(promoted_clipmap_half_cells(PROMOTED_CLIPMAP_FULL_DETAIL_AMPLITUDE), 128);
        assert!(promoted_clipmap_half_cells(16.0) > 32);
        assert!(promoted_clipmap_half_cells(16.0) < 128);
    }

    #[test]
    fn promoted_lod_uses_true_3d_distance_and_live_amplitude() {
        let surface = OceanSurface { plane_height: 0.0, minimum: [-20_000.0; 2], maximum: [20_000.0; 2] };
        let layout = PromotedClipmapLayout::new(40_000.0);
        let calm_half = promoted_clipmap_half_cells(appearance::MIN_PROMOTED_AMPLITUDE);
        assert_eq!(promoted_surface_distance([0.0, 0.0, 0.0], surface), 0.0);

        // Renderer Y is JKA Z: a camera one thousand units straight above the
        // water has crossed the first two calm-water LOD radii even though its
        // horizontal coordinates are unchanged.
        let sky_distance = promoted_surface_distance([0.0, 1000.0, 0.0], surface);
        assert_eq!(sky_distance, 1000.0);
        assert_eq!(layout.minimum_level_for_distance(calm_half, sky_distance), 2);

        // The same camera distance stays in a finer level when amplitude grows.
        let rough_half = promoted_clipmap_half_cells(16.0);
        assert!(rough_half > calm_half);
        assert!(layout.minimum_level_for_distance(calm_half, 500.0)
            > layout.minimum_level_for_distance(rough_half, 500.0));

        // Horizontal separation uses the same shortest 3D distance metric.
        assert_eq!(promoted_surface_distance([30_000.0, 0.0, 0.0], surface), 10_000.0);
    }

    #[test]
    fn level_limit_covers_only_the_radius() {
        let half = promoted_clipmap_half_cells(appearance::MIN_PROMOTED_AMPLITUDE);
        let layout = PromotedClipmapLayout::new(40_000.0);
        assert!(layout.levels_within(half, 0.0, f32::INFINITY) > 2);
        // A tiny radius needs only the finest level; each level end is a threshold.
        assert_eq!(layout.levels_within(half, 0.0, 1.0), 1);
        let reach0 = layout.base_spacing * promoted_level_half_cells(0, half) as f32;
        assert_eq!(layout.levels_within(half, 0.0, reach0 + 1.0), 2);
        // A viewer off the centre can see further rings.
        assert!(layout.levels_within(half, reach0, reach0 + 1.0) >= 2);
    }

    #[test]
    fn contiguous_water_merges_and_biggest_comes_first() {
        let face = |plane: f32, x: [f32; 2], z: [f32; 2]| WaterFace {
            plane, minimum: [x[0], z[0]], maximum: [x[1], z[1]], authored_ocean: None, material: 0,
        };
        let faces = [
            face(0.0, [0.0, 100.0], [0.0, 100.0]),       // small pool
            face(500.0, [0.0, 4000.0], [0.0, 4000.0]),   // sea, piece 1
            face(500.0, [4000.0, 9000.0], [0.0, 4000.0]),// sea, piece 2 (shares an edge)
            face(500.0, [0.0, 100.0], [9000.0, 9100.0]), // same plane, apart
            face(0.0, [90.0, 300.0], [0.0, 100.0]),      // overlaps the small pool
            face(0.4, [300.0, 400.0], [0.0, 100.0]),     // same plane within tolerance, touching
        ];
        let clusters = cluster_water_faces(&faces);
        assert_eq!(clusters.len(), 3);
        assert_eq!(clusters[0].members, vec![1, 2]);
        assert_eq!(clusters[0].minimum, [0.0, 0.0]);
        assert_eq!(clusters[0].maximum, [9000.0, 4000.0]);
        assert_eq!(clusters[1].members, vec![0, 4, 5]);
        assert_eq!(clusters[2].members, vec![3]);
        assert!(clusters.windows(2).all(|w| w[0].area() >= w[1].area()));

        // Different authored oceans, or different planes, never merge.
        let mut other = faces[2];
        other.material = 1;
        assert_eq!(cluster_water_faces(&[faces[1], other]).len(), 2);
        other.material = 0;
        other.authored_ocean = Some(0);
        assert_eq!(cluster_water_faces(&[faces[1], other]).len(), 2);
        assert_eq!(cluster_water_faces(&[faces[1], face(900.0, [0.0, 4000.0], [0.0, 4000.0])]).len(), 2);
    }

    #[test]
    fn rectangular_promoted_water_needs_no_fragment_mask() {
        let triangles: [MaskTriangle; 2] = [
            [[0.0,0.0],[100.0,0.0],[0.0,50.0]],
            [[100.0,0.0],[100.0,50.0],[0.0,50.0]],
        ];
        assert!(!promoted_outline_needs_mask([0.0,0.0],[100.0,50.0],&triangles));
    }

    #[test]
    fn irregular_promoted_water_keeps_fragment_mask() {
        // One quarter of the 100x100 footprint is deliberately missing.
        let triangles: [MaskTriangle; 4] = [
            [[0.0,0.0],[100.0,0.0],[0.0,50.0]],
            [[100.0,0.0],[100.0,50.0],[0.0,50.0]],
            [[0.0,50.0],[50.0,50.0],[0.0,100.0]],
            [[50.0,50.0],[50.0,100.0],[0.0,100.0]],
        ];
        assert!(promoted_outline_needs_mask([0.0,0.0],[100.0,100.0],&triangles));
    }

    #[test]
    fn mask_store_indexes_by_slot_and_refuses_overflow() {
        let tri: MaskTriangle = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let mut masks = OceanMasks::default();
        assert!(masks.push_surface(3, &[tri, tri]));
        assert!(masks.push_surface(0, &[tri]));
        assert_eq!(masks.ranges[3][..2], [0.0, 2.0]);
        assert_eq!(masks.ranges[0][..2], [2.0, 1.0]);
        assert_eq!(masks.triangles.len(), 6);
        assert!(!masks.push_surface(1, &[]), "empty outline means unmasked");
        assert!(!masks.push_surface(OCEAN_MAX_SURFACES, &[tri]));
        let too_many = vec![tri; OCEAN_MASK_VEC4S / 2];
        assert!(!masks.push_surface(2, &too_many), "overflow leaves the slot unmasked");
        assert_eq!(masks.ranges[2], [0.0; 4]);
        assert_eq!(masks.bounds[2], [0.0; 4]);
        assert_eq!(masks.tiles[2], [0; 4]);
        assert_eq!(masks.prune_tiles[2], [0; OCEAN_PRUNE_TILE_WORDS]);
    }

}

#[cfg(test)]
mod ocean_backend_selection_tests {
    use super::OceanSettings;

    #[test]
    fn water_appearance_resolves_without_mutating_the_saved_settings() {
        let mut settings = OceanSettings { backend: 2, ..Default::default() };
        settings.hybrid_transparency = 2.0;
        settings.hybrid_water_color = [0.8, 0.3, 0.1];
        let saved = settings;
        let resolved = settings.resolved_for_gpu().sanitize();
        assert_eq!(resolved.optics.fog_color, [0.8, 0.3, 0.1]);
        assert_eq!(resolved.optics.transparency, super::optics::Settings::default().transparency * 2.0);
        assert_eq!(settings, saved);
    }
}
