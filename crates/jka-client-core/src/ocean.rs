//! WGPU port/adaptation of 2Retr0/GodotOceanWaves.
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

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

pub mod authoring;
pub mod optics;
pub mod appearance;
pub mod interaction;
pub mod surfaces;
pub mod reef;
pub mod bathymetry;
pub mod blue_water;
pub use blue_water::{set_update_spread, update_spread};

pub mod blue_wake;
pub use blue_wake::{ShipClass, StrikeKind, WakeCommand};
pub mod eye_wave;
pub mod native_waves;
pub mod native_optics;
pub use native_optics::BlueWaterOptics;
pub use native_waves::BlueWaterWaves;
pub mod original_surface;
pub use original_surface::near_plane_reach;
pub mod ninja_ocean;
pub mod ninja_coast;
pub mod ninja_coast_adaptive;
pub mod ninja_coast_wave_clipmap;
pub mod ninja_coast_whitewater;
pub mod ninja_coast_dump;
pub mod ninja_vortex;
pub mod water_medium;
pub mod lens_drain;
pub use ninja_ocean::{Assets as NinjaOceanAssets, Authority as NinjaOceanAuthority};
pub use ninja_vortex::Assets as NinjaVortexAssets;
pub mod upstream_coast;
pub mod lake_noise;
mod room_light;
pub mod lakes;
pub mod tidewater;
pub use tidewater::{DiveLampParams, ReefLightParams, TidewaterLighting, TidewaterHookParams, AB_NO_HAZE, AB_NO_LENS, AB_NO_WATERLINE, AB_SHORE_NO_RIBBON, AB_SHORE_NO_SPRAY};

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
pub use lakes::LakeSettings;
pub use tidewater::TidewaterSettings;
pub use tidewater::{AirHaze, HazeInput, OpenWater};
pub use tidewater::fish_shadow::{sun_slope, DecalMaps, FishShadowWindow, DECAL_FORMAT};
pub use tidewater::fish_shadow::{CORAL_SPAN_M, FORMAT as FISH_SHADOW_FORMAT};
pub mod sky_extend;
pub mod volume;
pub mod footprint_index;
pub use authoring::{AtmosphericWind, OceanAuthoring, OceanWind};
pub const OCEAN_CASCADES: usize = 3;
/// Promoted water bodies per map; the rest, by area, keep their authored faces. Repeated by
/// passes/ocean_optics.slang, sky_weather/rain_sim.slang, and blue-water-gpu's ReceiverParams
/// with caustics_receiver.wgsl.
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

/// Capture-only CPU timings for native ocean mesh preparation.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeMeshCpuStats {
    /// Entire native surface preparation, inclusive of mesh build/upload.
    pub prepare_ms: f64,
    /// CPU geometry generation and admission queries; excludes buffer uploads.
    pub build_ms: f64,
    /// CPU buffer growth and write_buffer calls, not GPU transfer completion.
    pub upload_ms: f64,
    pub rebuilds: u32,
    pub vertices: u64,
    pub indices: u64,
    pub upload_bytes: u64,
}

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
    pub native_cpu: NativeMeshCpuStats,
    /// CPU footprint queries/index regeneration, including work before acquire.
    pub topology_ms: f64,
    /// Promoted surfaces the loaded world carries, visible or not.
    pub promoted_surfaces: u32,
    /// Batches carrying a clipmap that survived area + frustum culling.
    pub clipmap_batches: u32,
    /// Clipmap draws actually encoded (one per surface id per pass).
    pub clipmaps_drawn: u32,
    /// Draws using Blue Water's original surface shader and upstream geometry.
    pub original_surfaces: u32,
    /// Mesh-free fullscreen triangles drawn for qualifying ocean pools.
    pub analytic_draws: u32,
    pub rejected_area: u32,
    pub rejected_frustum: u32,
    /// Collapsed by `claim_ocean_clipmap` because the surface was already drawn.
    pub rejected_duplicate: u32,
    /// Triangles submitted by those clipmap draws.
    pub triangles: u64,
    /// Debug: full-detail triangles for the same native PVS mask.
    pub adaptive_mesh_baseline_triangles: u64,
    /// Debug: actual native indexed triangles submitted.
    pub adaptive_mesh_selected_triangles: u64,
    /// Debug: native draws included in the comparison.
    pub adaptive_mesh_counted_slots: u32,
    /// Debug: native slots without a measured full-detail baseline.
    pub adaptive_mesh_uncounted_slots: u32,
    /// Underwater optics capture/composite ran this frame.
    pub optics_active: bool,
    pub submerged: bool,
    /// Pixels the optics capture actually shaded. Compare against the viewport:
    /// this is the number the scissor is meant to shrink, and 0 means the whole
    /// pass was skipped because nothing could observe it.
    pub optics_pixels: u64,
    /// The FFT/wind-foam encode was skipped: no water seen recently.
    pub sim_hidden: bool,
    /// The capture scissor the frame computed, as x/y/w/h, before clamping.
    pub optics_rect: [i32; 4],
    /// A visible surface's bounds crossed the eye, so no screen rectangle
    /// bounds it and the capture had to stay full-screen.
    pub optics_unbounded: bool,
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

/// Shared Godot/Blue Water conservative cell admission. Only cells proved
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
    // Godot clamps its unmasked mesh to these bounds; Blue Water doesn't.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OceanSettings {
    pub reef: reef::Settings,
    /// r_seabed: 0 off, else sand, seagrass and rubble on the ocean's bed and this many times the rocks and pebbles.
    pub seabed: f32,
    /// 2 Hybrid, 3 lakes/ponds, 4 Tidewater. Off is represented by the existing r_ocean enable state.
    pub backend: u8,
    pub lake: LakeSettings,
    pub tidewater: TidewaterSettings,
    /// Authored wildlife in BSP water, independent of the water renderer.
    /// 0 off, else the persistent school population multiplier (1 = original).
    pub marine_fish: f32,
    /// r_marineFishShadows: the fish shade the surfaces under water, and Tidewater's light shafts.
    pub marine_fish_shadows: bool,
    /// r_reefShadows: the corals shade the surfaces under water, and Tidewater's light shafts.
    pub reef_shadows: bool,
    /// Sunlight mirrored by BSP water onto the geometry and models above it
    /// (r_waterReflectedLight). 0 off, 1 = water's physical reflectance.
    pub reflected_light: f32,
    /// r_waterReflectedLightReach: farthest reflected-light travel, in metres.
    pub reflected_light_reach: f32,
    /// r_waterCaustics: moving sunlight on the bed, in every water but Hybrid's. 0 off, 1 = Tidewater's.
    pub caustics: f32,
    /// r_waterCausticsNoise: the caustics are cell noise instead of light refracted by waves.
    pub caustics_noise: bool,
    /// r_seaHaze: Tidewater's air haze over lakes and stock water too. The Tidewater ocean has its own switch
    /// (r_tidewaterAB 128).
    pub sea_haze: bool,
    /// Runtime only: first published map/server ocean; never archived.
    pub tidewater_authored: Option<OceanAuthoring>,
    /// Original Blue Water depth/fetch/surf model.
    pub blue_water_coast: bool,
    pub blue_water_coast_shelter: bool,
    /// Diagnostic A/B: enable ocean surface raster draws (Hybrid,
    /// including infinite horizon). Turning this off preserves FFT, foam, and
    /// mesh/topology updates but submits no ocean color/depth fragments.
    pub surface_pixels: bool,
    /// Optional conservative native-clipmap screen-space LOD threshold in
    /// projected pixels per cell. 0 = preserve native mesh selection.
    /// Uses existing watertight full rings, not unsafe per-cell decimation.
    pub screen_lod_pixels: f32,
    /// A/B: simplify the centre and rings according to estimated wave
    /// curvature/projected geometry error. Does not change FFT resolution.
    pub adaptive_mesh: u8,
    /// Mode 2 only: larger values allow coarser local tessellation (1 = original).
    pub adaptive_mesh_tolerance: f32,
    /// Debug-only native LOD counters, computed against identical PVS-pruned full mesh.
    pub adaptive_mesh_debug: bool,
    /// Diagnostic native/Hybrid expensive pixel shading rate:
    /// 0 full; 1=2x2; 2=4x4; 3=distance-aware 2x2; 4=distance-aware 4x4;
    /// 5=adaptive 2x2: full shading only on blocks the 2x2 shading cannot reconstruct
    /// (all preserve full-res depth).
    pub pixel_detail_mode: u8,
    /// `r_oceanCostProbe`: Blue Water surface feature stubs (`shader_composer::COST_PROBE_*`) for per-feature GPU
    /// cost A/B. Not archived; 0 is the real shader.
    pub surface_cost_probe: u32,
    /// `r_oceanSkipFadedCascades`: lossless A/B, a pixel skips the field reads of a cascade that has fully faded.
    pub skip_faded_cascades: bool,
    /// `r_oceanWaveStatistics`: lossy A/B. 1: where a pixel's long side has averaged a wave cascade, its slopes are
    /// drawn as their spectral statistics and its derivative reads skipped (Bruneton 2010); 2: also its foam spread.
    pub wave_statistics: u8,
    /// `r_blueWaterSSRTiles`: upstream's reflection tile table, so rays whose screen box holds only sky skip the march
    /// (lossless). Off binds the zeroed table that traces every ray.
    pub blue_water_ssr_tiles: bool,
    /// `r_oceanOpticsReceiverOnly`: with receiver caustics the only capture reader, write just the receiver
    /// output (image-identical). Off runs the full capture (A/B).
    pub optics_receiver_only: bool,
    /// `r_oceanFarShader`: 0 off; 1 the default far-water stubs (`FAR_SHADER_DEFAULT`); above 1 an explicit
    /// `shader_composer` stub mask. Water past the sky walls is drawn with that slimmer shader (A/B, lossy).
    pub far_shader: u32,
    /// Distance in metres where the distance-aware sparse experiment starts.
    pub pixel_detail_distance: f32,
    /// `r_oceanPixelContrast`: mode 5's luminance-curvature share above which a 2x2 block gets full shading.
    pub pixel_detail_contrast: f32,
    /// `r_oceanPixelDebug`: mode 5 tints its full-shaded blocks by reason (not archived).
    pub pixel_detail_debug: bool,
    pub blue_water_waves: BlueWaterWaves,
    /// Hybrid-only: 1 = original Blue Water FFT, 0 = authored Gerstner swell.
    pub hybrid_fft_blend: f32,
    /// A/B: 0 original; 1 compression limit; 2 bounded spilling crests; 3 conservative spill.
    pub hybrid_breaker: u8,
    /// Authored swell for Hybrid; never changes Blue Water's simulation parameters.
    pub hybrid_swell: OceanAuthoring,
    /// Map-authored (jaPRO) ocean: `hybrid_swell.amplitude` is absolute, not
    /// relative to the Blue Water height slider (the map already sets that
    /// height from the same amplitude, which would count it twice).
    pub hybrid_swell_absolute: bool,
    /// `r_oceanLongWaves`: rebuild the Blue Water FFT's largest tile (its long
    /// waves) from this many stronger waves with the same total energy and
    /// spread, instead of thousands of weak ones. 0 = original spectrum.
    pub long_waves: u32,
    /// `r_oceanMediumWaves`: the same for the FFT's medium tile. 0 = original.
    pub medium_waves: u32,
    /// `r_oceanSmallWaveDetail`: height gain on the FFT's fine-chop tile
    /// (visual only; physics never sums it). 1 = Blue Water's own spectrum.
    pub small_wave_detail: f32,
    /// `r_oceanMediumWaveDetail`: height gain on the FFT's medium tile. These
    /// waves are physics waves, so the server must use the same gain.
    pub medium_wave_detail: f32,
    pub blue_water_optics: BlueWaterOptics,
    /// Blue Water scene-bending refraction; independent of legacy optics.
    pub blue_water_refraction: f32,
    /// 0 off, 1 inexpensive screen offset, 2 physical scene ray trace.
    pub blue_water_refraction_mode: u8,
    /// Native geometry density.
    pub blue_water_mesh_segments: u32, // 64/128/256; default 64
    pub blue_water_mesh_levels: u8, // 6..9; default 6
    /// 0 exact JKA footprint/PVS/sky, 1 ignore interior triangles/tiles (keep PVS),
    /// 2 disable all Blue Water admission tests (DIAGNOSTIC, draws through land),
    /// 3 exact footprint/PVS with per-tile triangle candidates.
    pub blue_water_boundary_mode: u8,
    /// 0 full native caustics each frame, 1 update only on native FFT steps,
    /// 2 off, 3 wave-curvature receiver (no native caustics generation).
    pub blue_water_caustics_mode: u8,
    /// 0 full native, 1 native without motes, 2 no composite,
    /// 3 native only when submerged.
    pub blue_water_underwater_mode: u8,
    /// Blue Water-to-JKA displacement/normal compute bridge (other water consumers).
    /// Disable for A/B only; downstream legacy effects may sample frozen data.
    pub blue_water_adapter: bool,
    /// Gate native screen-space reflection ray tracing (sky reflection remains).
    pub blue_water_ssr: bool,
    /// Hybrid-only choices.
    pub hybrid_refraction_mode: u8,
    /// 0 native, 1 native FFT, 2 off, 3 wave curvature, 4 procedural animated.
    pub hybrid_caustics_mode: u8,
    pub hybrid_underwater_mode: u8,
    /// `water_medium::VANILLA` or `TIDEWATER`: the view under every water but Hybrid, stock water included.
    pub underwater_effects: u8,
    pub reflections: WaterReflections,
    /// Hybrid quality: 0 original; 1 optimized honoring SSR; 2 optimized sky-only.
    /// 0 original; 1 compact; 2 compact without SSR; 3 adaptive compact with fine ripples and cheap glints.
    pub hybrid_material: u8,
    /// Private Fluid Ninja preset for r_hybridMaterial 4: 0 Ocean2 (sparse sea ship), 1 Coast (dense sea, 100 m).
    pub ninja_preset: u8,
    /// Coast simulation debug view (r_ninjaCoastDebug): 0 off, 1 density/wet, 2 velocity,
    /// 3 pressure/divergence, 4 landscape gradient/peaks, 5 bed height; lit components:
    /// 6 SLW volume, 7 opaque surface layer, 8 water path / refraction validity / opacity.
    pub ninja_coast_debug: u8,
    /// `r_ninjaCoastDump`: a change to a nonzero value writes one f32 readback of the
    /// Coast targets to `<DinurdoJK>/debug/ninja_coast` (startup value never dumps).
    pub ninja_coast_dump: u32,
    /// `r_ninjaCoastWhitewater`: whitewater spawn-rate scale (UE's 300k/s x this; 0 off).
    pub ninja_coast_whitewater: f32,
    /// `r_ninjaCoastWhitewaterOpacity`: host scale on the whitewater sprites' displayed alpha (1 = calibrated).
    pub ninja_coast_whitewater_opacity: f32,
    /// `r_ninjaCoastWaveGain`: multiplier on the bed-calibrated wave-drive gain (1 = auto).
    pub ninja_coast_wave_gain: f32,
    /// `r_ninjaCoastTileMap`: the Coast material's passive tile map (density streaks, foam boost
    /// and its mesh distortion). Off reads no tile map.
    pub ninja_coast_tile_map: bool,
    /// `r_ninjaCoastTileNormals`: the Coast tile height normals (the honeycomb ripple pattern).
    pub ninja_coast_tile_normals: bool,
    /// `r_ninjaCoastWakeFoam`: add the FNL Lake textured velocity-foam lane to
    /// shore and deep water. False = the original Coastline MI.
    pub ninja_coast_wake_foam: bool,
    /// `r_ninjaCoastSimDistance` (m, 0 = always): hold the Coast solver and whitewater while the
    /// eye is farther than this (3D) from the nearest water in the sim window.
    pub ninja_coast_sim_distance: f32,
    /// `r_ninjaCoastFarMeshLevels`: Coast clipmap levels dropped while the eye is past the sim's reach.
    pub ninja_coast_far_mesh_levels: u8,
    /// `r_ninjaCoastShoreDepth` (m, 0 = everywhere): Coast sim detail and whitewater only over
    /// a captured bed shallower than this (open sea has none).
    pub ninja_coast_shore_depth: f32,
    /// `r_ninjaCoastOpenFoam`: Coast foam strength on the FFT wave crests over open sea (0 off).
    pub ninja_coast_open_foam: f32,
    /// `r_ninjaCoastFollowSwell`: the Coast sim's wave drive follows the Blue Water swell
    /// direction (shore exposure), wavelength (speed) and height (strength).
    pub ninja_coast_follow_swell: bool,
    /// `r_ninjaCoastFarLod` (m, 0 off): Coast pixels past 1.5x this eye distance use the far
    /// material (`r_ninjaCoastFarDetail` 0 flat, 1 tile density, 2 + tile normals); lossy A/B.
    pub ninja_coast_far_lod: f32,
    pub ninja_coast_far_detail: u8,
    /// `r_ninjaCoastSSRDistance` (m, 0 unlimited): Coast SSR fades out by this eye distance.
    pub ninja_coast_ssr_distance: f32,
    /// `r_ninjaCoastFftDistance` (m, 0 unlimited): the Coast FFT slope fades out by this eye distance.
    pub ninja_coast_fft_distance: f32,
    /// `r_ninjaCoastFftLite`: slope past `ninja_coast_fft_distance`: 0 none, 1 4:1 anisotropy,
    /// 2 4:1 without strain reads, 3 2:1 without strain reads.
    pub ninja_coast_fft_lite: u8,
    /// `r_ninjaCoastDeepWater` (> 0 on): water past the shore band is drawn by a separate
    /// compact adaptive Hybrid pipeline; Coast shades and blends only the shore band.
    pub ninja_coast_deep_water: f32,
    /// `r_ninjaCoastDeepFoam`: gain on the split pass's persistent foam.
    pub ninja_coast_deep_foam: f32,
    pub ninja_coast_wave_clipmap: bool,
    pub ninja_coast_shore_clipmap: bool,
    /// `r_ninjaVortex`: draw the map's jaPRO whirlpools as Fluid Ninja funnels on the Ninja oceans.
    pub ninja_vortex: bool,
    pub ninja_coast_adaptive: bool,
    pub ninja_coast_shore_blend: f32,
    pub ninja_coast_fft_detail: f32,
    // Mode 5 offshore shading experiments, uniforms only.
    pub ninja_ocean_heavy_shading: u8,
    pub ninja_ocean_medium_shading: u8,
    pub ninja_ocean_fine_shading: u8,
    pub ninja_ocean_noise_strength: f32,
    /// `r_ninjaCoastSimQuality`: 3 = 2048 solver + 2048 velocity export, 2 = 2048 + UE 512 export,
    /// 1 = 1024 solver, 0 = 512 solver (both with the 512 export).
    pub ninja_coast_sim_quality: u8,
    pub ninja_coast_foam_lace: bool,
    pub ninja_coast_deep_red: f32,
    pub ninja_coast_fft_late: bool,
    /// `r_ninjaCoastCostProbe`: diagnostic bits removing Coast shader features (cost bisection).
    pub ninja_coast_cost_probe: u32,
    /// `r_ninjaCoastCostProbe2`: finer per-operation ablation bits (diagnostic).
    pub ninja_coast_cost_probe2: u32,
    pub hybrid_fast_foam: f32,
    pub hybrid_fast_foam_detail: bool,
    /// Hybrid owns its appearance; editing it must not overwrite native Blue Water.
    /// 1x uses the native Blue Water calibration.
    pub hybrid_transparency: f32,
    pub hybrid_water_color: [f32; 3],
    /// Blue Water's mid-cascade spans 181 m. Rescale the wave-curvature
    /// receiver's sampling to recover a finer pattern.
    pub hybrid_caustics_scale: f32,
    pub hybrid_caustics_gain: f32,
    /// Procedural pattern size and deformation speed; Hybrid only.
    pub hybrid_procedural_scale: f32,
    pub hybrid_procedural_speed: f32,
    /// Optional forward-difference receiver: 3 taps rather than 4.
    pub hybrid_caustics_fast: bool,
    /// Fixed specialization parameter for native Blue Water screen-space traces.
    /// Only the surface pipeline rebuilds when this changes.
    pub blue_water_ssr_steps: u32,
    /// 0: JKA's own water interaction only; 1: Blue Water's ship wake field, trails, bow waves and impact rings bound
    /// to the native / Hybrid surface (A/B against 0).
    pub blue_wake: u8,
    /// Native / Hybrid spindrift: wisps torn off breaking crests from a gale's wind (13 m/s), 1 on.
    pub spindrift: u8,
    pub interaction: bool,
    pub interaction_strength: f32,
    /// 0 off, 1 entry droplets, 2 wake spray, 3 droplets + wake,
    /// 4 entry jets, 5 droplets + jets + wake.
    pub interaction_splash_mode: u8,
    pub interaction_debug: bool,
    pub interaction_lifetime: f32,
    pub interaction_fade: f32,
    pub interaction_damping: f32,
    pub interaction_edge_fade: f32,
    pub optics: optics::Settings,
    pub wind: AtmosphericWind,
    pub updates_per_second: f32,
    pub foam_color: [f32; 3],
    pub foam_gain: f32,
    /// Stop encoding FFT cascades while no ocean
    /// surface has been visible recently. The field simply holds its last
    /// state: a frozen wave field nobody can see is indistinguishable from an
    /// animated one nobody can see, and because `elapsed` stops advancing with
    /// it, the waves resume from where they left off instead of jumping.
    pub simulate_when_hidden: bool,
}

impl Default for OceanSettings {
    fn default() -> Self {
        Self {
            reef: reef::Settings::default(),
            seabed: 1.0,
            backend: 3,
            lake: LakeSettings::default(),
            tidewater: TidewaterSettings::default(),
            marine_fish: 0.0,
            marine_fish_shadows: true,
            reef_shadows: true,
            reflected_light: 1.0,
            reflected_light_reach: 20.0,
            caustics: 1.0,
            caustics_noise: false,
            sea_haze: false,
            tidewater_authored: None,
            blue_water_coast: false,
            blue_water_coast_shelter: false,
            surface_pixels: true,
            screen_lod_pixels: 0.0,
            adaptive_mesh: 0,
            adaptive_mesh_tolerance: 1.0,
            adaptive_mesh_debug: false,
            pixel_detail_mode: 0,
            surface_cost_probe: 0,
            skip_faded_cascades: false,
            wave_statistics: 0,
            blue_water_ssr_tiles: true,
            optics_receiver_only: true,
            far_shader: 0,
            pixel_detail_distance: 100.0,
            pixel_detail_contrast: 0.1,
            pixel_detail_debug: false,
            blue_water_waves: BlueWaterWaves::default(),
            hybrid_fft_blend: 1.0,
            hybrid_breaker: 0,
            hybrid_swell: OceanAuthoring::default(),
            hybrid_swell_absolute: false,
            long_waves: 0,
            medium_waves: 0,
            small_wave_detail: 1.0,
            medium_wave_detail: 1.0,
            blue_water_optics: BlueWaterOptics::default(),
            blue_water_refraction: 0.1,
            blue_water_refraction_mode: 2,
            blue_water_mesh_segments: 64,
            blue_water_mesh_levels: 6,
            blue_water_boundary_mode: 3,
            blue_water_caustics_mode: 0,
            blue_water_underwater_mode: 0,
            blue_water_adapter: true,
            blue_water_ssr: true,
            hybrid_refraction_mode: 1,
            hybrid_caustics_mode: 3,
            hybrid_procedural_scale: 1.0,
            hybrid_procedural_speed: 1.0,
            hybrid_underwater_mode: 0,
            underwater_effects: water_medium::TIDEWATER,
            reflections: WaterReflections::default(),
            hybrid_material: 1,
            ninja_preset: 1,
            ninja_coast_debug: 0,
            ninja_coast_whitewater: 0.3,
            ninja_coast_whitewater_opacity: 0.2,
            ninja_coast_wave_gain: 1.0,
            ninja_coast_tile_map: true,
            ninja_coast_tile_normals: true,
            ninja_coast_wake_foam: true,
            ninja_coast_sim_distance: 0.0,
            ninja_coast_far_mesh_levels: 2,
            ninja_coast_shore_depth: 8.0,
            ninja_coast_open_foam: 4.0,
            ninja_coast_follow_swell: true,
            ninja_coast_far_lod: 0.0,
            ninja_coast_far_detail: 1,
            ninja_coast_ssr_distance: 0.0,
            ninja_coast_fft_distance: 0.0,
            ninja_coast_fft_lite: 2,
            ninja_coast_deep_water: 1.0,
            ninja_coast_deep_foam: 1.0,
            ninja_coast_wave_clipmap: false,
            ninja_coast_shore_clipmap: false,
            ninja_vortex: true,
            ninja_coast_adaptive: false,
            ninja_coast_shore_blend: 1.5,
            ninja_coast_fft_detail: 1.0,
            ninja_ocean_heavy_shading: 1,
            ninja_ocean_medium_shading: 1,
            ninja_ocean_fine_shading: 1,
            ninja_ocean_noise_strength: 1.0,
            ninja_coast_sim_quality: 3,
            ninja_coast_foam_lace: false,
            ninja_coast_deep_red: 0.0,
            ninja_coast_fft_late: false,
            ninja_coast_cost_probe: 0,
            ninja_coast_cost_probe2: 0,
            ninja_coast_dump: 0,
            hybrid_fast_foam: 1.0,
            hybrid_fast_foam_detail: true,
            hybrid_transparency: 1.0,
            hybrid_water_color: BlueWaterOptics::default().water_color,
            hybrid_caustics_scale: 3.0,
            hybrid_caustics_gain: 1.5,
            hybrid_caustics_fast: false,
            blue_water_ssr_steps: 16,
            blue_wake: 0,
            spindrift: 0,
            interaction: false,
            interaction_strength: 1.0,
            interaction_splash_mode: 3,
            interaction_debug: false,
            interaction_lifetime: 2.5,
            interaction_fade: 1.0,
            interaction_damping: 2.0,
            interaction_edge_fade: 81.92,
            optics: optics::Settings::default(),
            wind: AtmosphericWind::default(),
            updates_per_second: 48.0,
            foam_color: [0.73, 0.67, 0.62],
            foam_gain: 1.0,
            simulate_when_hidden: false,
        }
    }
}

/// Above-water depth cut of the Tidewater ocean for its least extinction per metre.
fn tidewater_cull_depth(extinction: f32) -> f32 {
    ((2.0f32 / 0.002).ln() / extinction + tidewater::CREST_METRES) * OCEAN_UNITS_PER_METER
}

impl OceanSettings {
    /// Absorption-matched world/clipmap culling distance for the active water
    /// backend. Blue Water derives this from its native RGB extinction.
    pub fn underwater_cull_distance(self) -> f32 {
        self.underwater_cull_distance_for_medium(true)
    }

    pub fn underwater_cull_distance_for_medium(self, tidewater_ready: bool) -> f32 {
        match self.backend {
            // The vanilla tint hides nothing. (Not 0: that would leave the above-water depth cut.)
            3 | 4 if self.underwater_effects == water_medium::VANILLA => f32::INFINITY,
            // Single underwater view path, unlike the doubled surface path below.
            // Same conservative 2x scene brightness and 0.2% cutoff as surface_cull_depth.
            4 if tidewater_ready =>
                (2.0f32 / 0.002).ln() / tidewater::min_extinction(&self) * OCEAN_UNITS_PER_METER,
            3 => (2.0f32 / 0.002).ln() / tidewater::min_extinction(&self) * OCEAN_UNITS_PER_METER,
            // Blue Water's medium also below a Ninja surface, not that surface's
            // above-water transmission depth.
            2 => self.blue_water_optics.absorption_cull_distance_units(),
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
                + self.lake_amplitude() * 0.0254)
                * OCEAN_UNITS_PER_METER,
            // Tidewater: the water shader attenuates the bed once, along the
            // refracted view ray (WaterMaterial `Tview`, path >= the vertical
            // depth); the light reaching the bed is not attenuated there. Cut at
            // 0.2% of a doubled scene over the vertical depth, plus the crest.
            4 => tidewater_cull_depth(tidewater::min_extinction(&self)),
            2 if self.ninja_requested() => self.ninja_surface_cull_depth().unwrap_or_else(|| self.optics.cull_distance()),
            // Native and Hybrid keep the Blue Water surface above water in every underwater mode.
            2 => self.blue_water_optics.absorption_cull_distance_units(),
            _ => self.optics.cull_distance(),
        }
    }

    /// Ninja surface (Coast / Ocean2): the bed reaches the eye through the Single
    /// Layer Water path, at least twice its vertical depth (down the view ray and
    /// up `to_top`, jka-water river/slw.wgsl), with the Coast's Hybrid
    /// water color / transparency applied as in ninja_coast_surface.wgsl. Cut
    /// where the least-extinguished channel keeps 0.2% of a doubled
    /// (ColorScale / caustics headroom) scene, plus the FFT trough.
    fn ninja_surface_cull_depth(self) -> Option<f32> {
        const MIN_TRANSMISSION: f32 = 0.002;
        const SCALE_HEADROOM: f32 = 2.0;
        let coast = self.ninja_preset != 0;
        let (scattering, absorption) = jka_ninja::ocean_surface_volume(coast)?;
        let (tint, clarity) = if coast {
            let base = native_optics::BlueWaterOptics::default().water_color;
            (std::array::from_fn::<f32, 3, _>(|i| self.hybrid_water_color[i] / base[i].max(1e-3)),
                self.hybrid_transparency.clamp(0.1, 10.0))
        } else {
            ([1.0; 3], 1.0)
        };
        let extinction = (0..3).map(|i| (scattering[i] * tint[i] + absorption[i]) / clarity)
            .fold(f32::INFINITY, f32::min);
        if !(extinction > 0.0) || !extinction.is_finite() {
            return None;
        }
        let depth_cm = (SCALE_HEADROOM / MIN_TRANSMISSION).ln() / (2.0 * extinction);
        let trough = if self.ninja_fft() { self.blue_water_waves.height.max(0.0) * 0.5 } else { 0.0 };
        Some(depth_cm / 2.5 + trough * OCEAN_UNITS_PER_METER)
    }

    /// Render units the animated surface of an opaque, depth-writing water (the
    /// Source lakes, the Ninja FFT surface) can rise above its plane, plus a
    /// unit of slack. `None` for the other waters, whose blended surfaces stay
    /// in the post-water queue. Call on settings resolved for GPU.
    pub fn submerged_blend_crest(self) -> Option<f32> {
        match self.backend {
            3 => Some(self.lake_amplitude() * 0.0254 * OCEAN_UNITS_PER_METER + 1.0),
            4 => Some(tidewater::CREST_METRES * OCEAN_UNITS_PER_METER + 1.0),
            2 if self.ninja_requested() => {
                let crest = if self.ninja_fft() { self.blue_water_waves.height.max(0.0) * 0.5 } else { 0.0 };
                Some(crest * OCEAN_UNITS_PER_METER + 1.0)
            }
            _ => None,
        }
    }

    /// Receiver-capture caustics only belong to Hybrid's modes 3 and 4.
    /// The native receiver gets the unchanged master strength separately.
    /// Call on settings resolved for GPU, not on the archived UI values.
    pub fn receiver_caustics_strength(self) -> f32 {
        match self.backend {
            2 if matches!(self.blue_water_caustics_mode, 3 | 4) => self.optics.caustics,
            _ => 0.0,
        }
    }

    /// Resolve experimental Hybrid optics into the existing Blue Water GPU
    /// fields at the render boundary.
    pub fn resolved_for_gpu(mut self) -> Self {
        if self.backend == 3 {
            // Lakes retain flat-plane classification; `water_medium` draws the view below them.
            self.blue_water_caustics_mode = 2;
            self.blue_water_underwater_mode = 2;
            self.blue_water_adapter = false;
            self.blue_water_ssr = false;
            self.blue_wake = 0;
            self.spindrift = 0;
            self.interaction = false;
            self.optics.caustics = 0.0;
            self.optics.transparency = optics::Settings::default().transparency * 0.5;
        } else if self.backend == 4 {
            // Tidewater: its own FFT, foam and query drive the surface, and its
            // own medium the view below it.
            self.blue_water_caustics_mode = 2;
            self.blue_water_underwater_mode = 2;
            self.blue_water_adapter = false;
            self.blue_water_ssr = false;
            self.blue_wake = 0;
            self.spindrift = 0;
            self.interaction = false;
            self.optics.caustics = 0.0;
            if self.underwater_effects == water_medium::VANILLA {
                // No waterline or medium below it, no marine snow, no wet lens.
                self.tidewater.ab |= tidewater::AB_NO_WATERLINE | tidewater::AB_NO_SNOW | tidewater::AB_NO_LENS;
            }
        } else if self.backend == 2 {
            self.blue_water_refraction_mode = self.hybrid_refraction_mode;
            self.blue_water_caustics_mode = self.hybrid_caustics_mode;
            self.blue_water_underwater_mode = self.hybrid_underwater_mode;
            // Hybrid has no planar or map image lookup: it traces the screen for the first, the second is its sky, as is Cubemaps.
            self.blue_water_ssr = self.reflections.on()
                && !matches!(self.reflections.mode, WaterReflections::MAP | WaterReflections::CUBEMAP);
            if self.ninja_requested() && !jka_ninja::INCLUDED {
                static WARN: std::sync::Once = std::sync::Once::new();
                WARN.call_once(|| eprintln!("[OCEAN NINJA] private provider absent; using compact Hybrid"));
                self.hybrid_material = 1;
            }
            if self.hybrid_material == 5 {
                // Mode 5 is the Coast offshore A/B, not the Ocean2 preset.
                self.ninja_preset = 1;
                self.ninja_coast_deep_water = 1.0;
                // The separate existing cache/reduced experiments remain available in mode 4.
                self.ninja_coast_wave_clipmap = false;
                self.ninja_coast_adaptive = false;
                self.ninja_coast_fft_late = false;
            }
            if self.ninja_requested() {
                // Ninja owns surface presentation above water.
                self.hybrid_breaker = if self.ninja_fft() { 3 } else { 0 };
                self.hybrid_fft_blend = if self.ninja_fft() { 1.0 } else { 0.0 };
                self.blue_water_caustics_mode = 2;
                self.blue_water_refraction_mode = 0;
                self.blue_wake = 0;
                self.interaction = false;
                self.spindrift = 0;
            }
            if self.hybrid_material > 0 {
                self.pixel_detail_mode = 0;
                if self.hybrid_material == 2 { self.blue_water_ssr = false; }
            }
            self.blue_water_optics.transparency = self.hybrid_transparency;
            // One Hybrid color: the water color is also the underwater fog.
            self.blue_water_optics.fog_color = self.hybrid_water_color;
            self.blue_water_optics.water_color = self.hybrid_water_color;
            // Hybrid's receiver caustics fade over its own clarity and fog color.
            self.optics.transparency = (optics::Settings::default().transparency
                * self.hybrid_transparency).clamp(1.0, 65536.0);
            self.optics.fog_color = self.hybrid_water_color;
        }
        self
    }

    pub fn ninja_requested(&self) -> bool {
        self.backend == 2 && matches!(self.hybrid_material, 4 | 5)
    }

    /// Any promoted water that consumes the shared Fluid Ninja actor wake:
    /// the Ninja ocean material, or the Ninja wake window of the Source lakes or Tidewater.
    pub fn ninja_wake_requested(&self) -> bool {
        self.ninja_requested() || self.backend == 3
            || (self.backend == 4 && self.tidewater.ninja_wake_on())
    }

    /// r_hybridMaterial 4 with a nonzero FFT wave height. At height 0 mode 4
    /// draws exactly mode 5, so it runs as mode 5: no FFT update, crest
    /// limits or FFT-sampling surface pipeline.
    pub fn ninja_fft(&self) -> bool {
        self.ninja_requested() && self.blue_water_waves.height > 0.0
    }

    /// Effective Fluid Ninja surface mode: 0 none, 4 with FFT, 5 Ninja only
    /// (r_hybridMaterial 4 at FFT wave height 0; not a user setting).
    pub fn ninja_mode(&self) -> u8 {
        if !self.ninja_requested() { 0 } else if self.ninja_fft() { 4 } else { 5 }
    }

    pub fn sanitize(mut self) -> Self {
        self.reef = self.reef.sanitize();
        self.seabed = if self.seabed.is_finite() { self.seabed.clamp(0.0, 3.0) } else { Self::default().seabed };
        if !matches!(self.backend, 2..=4) { self.backend = Self::default().backend; }
        self.hybrid_breaker = self.hybrid_breaker.min(3);
        self.hybrid_material = self.hybrid_material.min(5);
        self.ninja_ocean_heavy_shading = self.ninja_ocean_heavy_shading.min(1);
        self.ninja_ocean_medium_shading = self.ninja_ocean_medium_shading.min(1);
        self.ninja_ocean_fine_shading = self.ninja_ocean_fine_shading.min(2);
        self.ninja_ocean_noise_strength = if self.ninja_ocean_noise_strength.is_finite() { self.ninja_ocean_noise_strength.clamp(0.0, 2.0) } else { 1.0 };
        self.ninja_preset = self.ninja_preset.min(1);
        self.ninja_coast_debug = self.ninja_coast_debug.min(11);
        self.ninja_coast_whitewater = if self.ninja_coast_whitewater.is_finite() { self.ninja_coast_whitewater.clamp(0.0, 1.0) } else { 0.3 };
        self.ninja_coast_whitewater_opacity = if self.ninja_coast_whitewater_opacity.is_finite() { self.ninja_coast_whitewater_opacity.clamp(0.0, 1.0) } else { 0.2 };
        self.ninja_coast_wave_gain = if self.ninja_coast_wave_gain.is_finite() { self.ninja_coast_wave_gain.clamp(0.0, 4.0) } else { 1.0 };
        self.ninja_coast_far_lod = if self.ninja_coast_far_lod.is_finite() { self.ninja_coast_far_lod.clamp(0.0, 10000.0) } else { 0.0 };
        self.ninja_coast_far_detail = self.ninja_coast_far_detail.min(2);
        self.ninja_coast_ssr_distance = if self.ninja_coast_ssr_distance.is_finite() { self.ninja_coast_ssr_distance.clamp(0.0, 100000.0) } else { 0.0 };
        self.ninja_coast_fft_distance = if self.ninja_coast_fft_distance.is_finite() { self.ninja_coast_fft_distance.clamp(0.0, 100000.0) } else { 0.0 };
        self.ninja_coast_fft_lite = self.ninja_coast_fft_lite.min(4);
        self.ninja_coast_open_foam = if self.ninja_coast_open_foam.is_finite() { self.ninja_coast_open_foam.clamp(0.0, 10.0) } else { 4.0 };
        self.ninja_coast_sim_distance = if self.ninja_coast_sim_distance.is_finite() { self.ninja_coast_sim_distance.clamp(0.0, 10000.0) } else { 0.0 };
        self.ninja_coast_far_mesh_levels = self.ninja_coast_far_mesh_levels.min(3);
        self.ninja_coast_sim_quality = self.ninja_coast_sim_quality.min(3);
        self.ninja_coast_shore_depth = if self.ninja_coast_shore_depth.is_finite() { self.ninja_coast_shore_depth.clamp(0.0, 1000.0) } else { 8.0 };
        self.ninja_coast_deep_water = if self.ninja_coast_deep_water > 0.0 { 1.0 } else { 0.0 };
        self.ninja_coast_cost_probe = self.ninja_coast_cost_probe.min(65535);
        self.ninja_coast_cost_probe2 = self.ninja_coast_cost_probe2.min(524287);
        self.hybrid_fast_foam = if self.hybrid_fast_foam.is_finite() {
            self.hybrid_fast_foam.clamp(0.0, 3.0)
        } else { 1.0 };
        self.reflected_light = if self.reflected_light.is_finite() { self.reflected_light.clamp(0.0, 8.0) } else { 1.0 };
        self.reflected_light_reach = if self.reflected_light_reach.is_finite() { self.reflected_light_reach.clamp(2.0, 60.0) } else { 20.0 };
        self.caustics = if self.caustics.is_finite() { self.caustics.clamp(0.0, 2.0) } else { 1.0 };
        self.lake = self.lake.sanitize();
        self.tidewater = self.tidewater.sanitize();
        self.tidewater_authored = self.tidewater_authored.map(OceanAuthoring::sanitize);
        self.blue_water_waves = self.blue_water_waves.sanitize();
        self.hybrid_fft_blend = if self.hybrid_fft_blend.is_finite() {
            self.hybrid_fft_blend.clamp(0.0, 1.0)
        } else { 1.0 };
        self.hybrid_swell = self.hybrid_swell.sanitize();
        self.blue_water_optics = self.blue_water_optics.sanitize();
        self.blue_water_refraction = if self.blue_water_refraction.is_finite() {
            self.blue_water_refraction.clamp(0.0, 0.15)
        } else { 0.0 };
        self.blue_water_refraction_mode = self.blue_water_refraction_mode.min(2);
        self.blue_water_mesh_segments = match self.blue_water_mesh_segments { 64 | 128 | 256 => self.blue_water_mesh_segments, _ => 128 };
        self.blue_water_mesh_levels = self.blue_water_mesh_levels.clamp(6, 9);
        self.blue_water_boundary_mode = self.blue_water_boundary_mode.min(3);
        self.blue_water_caustics_mode = self.blue_water_caustics_mode.min(4);
        self.blue_water_underwater_mode = self.blue_water_underwater_mode.min(3);
        self.hybrid_underwater_mode = self.hybrid_underwater_mode.min(3);
        self.underwater_effects = self.underwater_effects.min(water_medium::TIDEWATER);
        self.hybrid_caustics_mode = self.hybrid_caustics_mode.min(4);
        self.hybrid_refraction_mode = self.hybrid_refraction_mode.min(2);
        fn bounded(v: f32, fallback: f32, min: f32, max: f32) -> f32 {
            if v.is_finite() { v.clamp(min, max) } else { fallback }
        }
        self.hybrid_transparency = bounded(self.hybrid_transparency, 1.0, 0.1, 10.0);
        self.hybrid_caustics_scale = bounded(self.hybrid_caustics_scale, 3.0, 1.0, 6.0);
        self.hybrid_caustics_gain = bounded(self.hybrid_caustics_gain, 1.5, 0.0, 4.0);
        self.hybrid_procedural_scale = bounded(self.hybrid_procedural_scale, 1.0, 0.25, 4.0);
        self.hybrid_procedural_speed = bounded(self.hybrid_procedural_speed, 1.0, 0.0, 3.0);
        for (color, fallback) in [
            (&mut self.hybrid_water_color, BlueWaterOptics::default().water_color),
        ] {
            for (value, default) in color.iter_mut().zip(fallback) {
                *value = bounded(*value, default, 0.0, 1.0);
            }
        }
        self.blue_water_ssr_steps = self.blue_water_ssr_steps.clamp(4, 32);
        self.blue_wake = self.blue_wake.min(1);
        self.spindrift = self.spindrift.min(1);
        self.interaction_strength = if self.interaction_strength.is_finite() { self.interaction_strength.max(0.0) } else { 1.0 };
        self.interaction_splash_mode = self.interaction_splash_mode.min(5);
        self.interaction_lifetime = if self.interaction_lifetime.is_finite() { self.interaction_lifetime.clamp(0.1,60.0) } else { 2.5 };
        self.interaction_fade = if self.interaction_fade.is_finite() { self.interaction_fade.clamp(0.0,self.interaction_lifetime) } else { 1.0 };
        self.interaction_damping = if self.interaction_damping.is_finite() { self.interaction_damping.max(0.0) } else { 2.0 };
        self.interaction_edge_fade = if self.interaction_edge_fade.is_finite() { self.interaction_edge_fade.clamp(0.0,256.0) } else { 81.92 };
        self.optics = self.optics.sanitize();
        self.wind = self.wind.sanitize();
        self.reflections = self.reflections.sanitize();
        self.updates_per_second = if self.updates_per_second.is_finite() {
            self.updates_per_second.clamp(0.0, 60.0)
        } else { 48.0 };
        for value in &mut self.foam_color {
            *value = value.clamp(0.0, 1.0);
        }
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

impl OceanEnvironment {
    /// The map sun in Blue Water's sea units (about 6 by day) when no Blue Water
    /// sky supplies the light: the Hybrid surface and the lakes take the same.
    fn map_sun_intensity(&self) -> f32 {
        self.sun_direction_intensity[3] * 5.0
    }

    fn sun_light(&self) -> ::blue_water_sky::CelestialLight {
        let ([x, y, z, _], [r, g, b, _]) = (self.sun_direction_intensity, self.sun_color);
        ::blue_water_sky::CelestialLight { direction: -glam::Vec3::new(x, y, z), color: glam::Vec3::new(r, g, b),
            intensity: self.map_sun_intensity(), night: false }
    }
}

/// `OceanEnvironment::sun_direction_intensity` of a sun in q3map units.
fn map_sun(direction: [f32; 3], intensity: f32) -> [f32; 4] {
    let direction = glam::Vec3::from_array(direction).try_normalize().unwrap_or(glam::Vec3::new(-0.3, -0.8, -0.2));
    direction.extend((intensity / 250.0).clamp(0.0, 4.0)).to_array()
}

/// The map's own sun as the waters light themselves with it. `direction`: the light's travel.
pub fn map_sun_light(direction: [f32; 3], color: [f32; 3], intensity: f32) -> ::blue_water_sky::CelestialLight {
    OceanEnvironment { sun_direction_intensity: map_sun(direction, intensity),
        sun_color: [color[0].max(0.0), color[1].max(0.0), color[2].max(0.0), 1.0], ..Default::default() }.sun_light()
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
    blue_water: Option<blue_water::BlueWaterOcean>,
    lakes: Option<lakes::LakeRenderer>,
    /// r_oceanType 5 (backend 4), live once its pipelines compile.
    tidewater: Option<tidewater::TidewaterRenderer>,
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
    /// The Ponlai sea's haze volumes and composite parameters (renderer ponlai_relight SEA_HAZE_PARAMS).
    pub tidewater_haze: Option<(wgpu::TextureView, [f32; 108])>,
    /// Ponlai's grade on the water's own light, off unless `set_water_grade` turns it on.
    water_grade: blue_water_gpu::water_grade::WaterGrade,
    lake_normal: wgpu::TextureView,
    /// Static HL2 open-water normal, loaded on first use.
    source_water_normal: Option<wgpu::TextureView>,
    lake_actors: std::sync::Arc<Vec<interaction::ActorSample>>,
    /// Lazily created: only Hybrid classification asks for the real eye-wave height.
    eye_wave: Option<eye_wave::EyeWaveProbe>,
    fishing_wave: Option<eye_wave::EyeWaveProbe>,
    fishing_ninja_params: Option<wgpu::Buffer>,
    fishing_wave_request: Option<(FishingWaveRequest, usize)>,
    sky_extend: sky_extend::SkyExtend,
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
    render_sampler: wgpu::Sampler,
    promoted_surfaces: Vec<PromotedRenderSurface>,
    /// The pools' `PromotedOcean::environment` images, while the water shows them.
    pool_environments: [Option<wgpu::TextureView>; OCEAN_MAX_SURFACES],
    pool_cubemaps: [Option<PoolCubemap>; OCEAN_MAX_SURFACES],
    /// The renderer's revision of `pool_cubemaps`.
    cubemap_revision: u64,
    /// Shared map-wide weather roof field and its world-space UV transform.
    /// Keep one reference; no additional water mask bake or texture allocation.
    sky_admission: Option<(wgpu::TextureView, [f32; 4])>,
}

impl OceanGpu {
    pub fn set_source_water_normal(&mut self, view: Option<wgpu::TextureView>) {
        self.source_water_normal = view;
    }
    /// What the underwater optics pass reads of the ocean: the adapter's wave
    /// normals, their sampler and `OceanRenderSettings`.
    pub fn create_render_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ocean render layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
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
        device: &wgpu::Device, layout: &wgpu::BindGroupLayout,
        normal: &wgpu::TextureView, sampler: &wgpu::Sampler, buffer: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ocean render bind group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(normal) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: buffer.as_entire_binding() },
            ],
        })
    }

    /// 1x1 zero wave normals: every ocean without the Blue Water field, and the inert group.
    fn flat_normal_view(device: &wgpu::Device) -> wgpu::TextureView {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ocean flat wave normal"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: OCEAN_CASCADES as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }).create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    fn repeat_sampler(device: &wgpu::Device) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ocean repeat sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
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
        Self::create_render_bind_group(device, render_layout, &Self::flat_normal_view(device),
            &Self::repeat_sampler(device),
            &Self::create_render_buffer(device, &make_render_uniform(false, &OceanSettings::default())))
    }

    pub fn new(
        device: &wgpu::Device, render_layout: &wgpu::BindGroupLayout,
        requested_settings: OceanSettings, lake_normal: &wgpu::TextureView,
    ) -> Self {
        Self::with_blue_water(device, render_layout, requested_settings, lake_normal,
            || blue_water::BlueWaterOcean::new(device))
    }

    /// `new` with the Blue Water simulation from `blue_water`, called only when the
    /// settings use it.
    pub fn with_blue_water(
        device: &wgpu::Device, render_layout: &wgpu::BindGroupLayout,
        requested_settings: OceanSettings, lake_normal: &wgpu::TextureView,
        blue_water: impl FnOnce() -> blue_water::BlueWaterOcean,
    ) -> Self {
        let settings = requested_settings.sanitize();
        let blue_water = (settings.backend == 2).then(blue_water);
        let normal_view = blue_water.as_ref()
            .map_or_else(|| Self::flat_normal_view(device), |blue| blue.normal_view.clone());
        let render_sampler = Self::repeat_sampler(device);
        let render_buffer = Self::create_render_buffer(device, &make_render_uniform(false, &settings));
        let render_bind_group = Self::create_render_bind_group(
            device, render_layout, &normal_view, &render_sampler, &render_buffer);
        Self {
            blue_water, lakes: None, tidewater: None, tidewater_failed: None, tidewater_lamps: bytemuck::Zeroable::zeroed(), tidewater_lights: bytemuck::Zeroable::zeroed(), tidewater_lamp_overlay: false,
            tidewater_sky_lift: 1.0, tidewater_haze: None,
            water_grade: blue_water_gpu::water_grade::WaterGrade::new(device),
            lake_normal: lake_normal.clone(), source_water_normal: None,
            lake_actors: std::sync::Arc::new(Vec::new()),
            eye_wave: None, fishing_wave: None, fishing_ninja_params: None, fishing_wave_request: None,
            sky_extend: Default::default(),
            promoted_centres: [None; OCEAN_MAX_SURFACES],
            promoted_far_radii: [None; OCEAN_MAX_SURFACES],
            enabled: false, settings, environment: OceanEnvironment::default(),
            room_lights: Default::default(),
            masks: std::sync::Arc::new(OceanMasks::default()), elapsed: 0.0,
            render_buffer, render_bind_group, render_sampler,
            promoted_surfaces: Vec::new(), pool_environments: std::array::from_fn(|_| None),
            pool_cubemaps: std::array::from_fn(|_| None), cubemap_revision: 0, sky_admission: None,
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
    /// The map ocean's physics waves for the shared Blue Water/Hybrid FFT.
    pub fn set_sailing_sea(&mut self, sea: Option<&jka_movement::SailingSea>) {
        if let Some(blue) = self.blue_water.as_mut() { blue.set_sailing_sea(sea); }
    }

    /// The map's BSP bed source for the Fluid Ninja Coast preset.
    pub fn set_ninja_terrain_source(&mut self, source: Option<&std::sync::Arc<upstream_coast::Source>>) {
        if let Some(ninja) = self.blue_water.as_mut().and_then(|blue| blue.original_surface.as_mut()).and_then(|surface| surface.ninja.as_mut()) {
            // Hybrid "Water color" tints the Coast water body relative to the default color (default =
            // UE's coefficients); "Transparency" divides its extinction.
            let base = native_optics::BlueWaterOptics::default().water_color;
            let color = self.settings.hybrid_water_color;
            let tint = std::array::from_fn(|i| color[i] / base[i].max(1e-3));
            // r_ninjaCoastFollowSwell: Coast wave-drive speed follows deep-water phase speed
            // (sqrt of the peak wavelength) and its strength the wave height, both relative
            // to Blue Water's default sea.
            let default_waves = native_waves::BlueWaterWaves::default();
            let waves = self.settings.blue_water_waves;
            let follow_speed = (waves.wavelength.max(1.0) / default_waves.wavelength.max(1.0)).sqrt().clamp(0.25, 4.0);
            let follow_height = if default_waves.height > 1e-3 { (waves.height / default_waves.height).clamp(0.0, 3.0) } else { 1.0 };
            ninja.set_terrain_source(source, self.settings.ninja_coast_debug, self.settings.ninja_coast_dump,
                self.settings.blue_water_waves.direction, tint, self.settings.hybrid_transparency,
                [self.settings.ninja_coast_whitewater, self.settings.ninja_coast_whitewater_opacity,
                    self.settings.ninja_coast_wave_gain,
                    f32::from(u8::from(!self.settings.ninja_coast_tile_map) | u8::from(!self.settings.ninja_coast_tile_normals) << 1
                        | u8::from(self.settings.ninja_coast_wake_foam) << 2),
                    self.settings.ninja_coast_sim_distance, f32::from(self.settings.ninja_coast_far_mesh_levels),
                    self.settings.ninja_coast_shore_depth, self.settings.ninja_coast_open_foam,
                    if self.settings.ninja_coast_follow_swell { 1.0 } else { 0.0 }, follow_speed, follow_height,
                    f32::from(self.settings.ninja_coast_sim_quality)],
                [[self.settings.ninja_coast_far_lod, f32::from(self.settings.ninja_coast_far_detail),
                    self.settings.ninja_coast_ssr_distance, self.settings.ninja_coast_cost_probe as f32],
                    [self.settings.ninja_coast_fft_distance, f32::from(self.settings.ninja_coast_fft_lite),
                        self.settings.ninja_coast_deep_water, self.settings.ninja_coast_cost_probe2 as f32]],
                [self.settings.ninja_coast_shore_blend, self.settings.ninja_coast_fft_detail,
                    f32::from(u8::from(self.settings.ninja_coast_foam_lace)), self.settings.ninja_coast_deep_red],
                [f32::from(self.settings.ninja_ocean_heavy_shading
                    | (self.settings.ninja_ocean_medium_shading << 1)
                    | (self.settings.ninja_ocean_fine_shading << 2)),
                    self.settings.ninja_ocean_noise_strength]);
        }
    }

    pub fn set_blue_water_shore(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,maps:Option<std::sync::Arc<upstream_coast::Maps>>) {
        if let Some(blue)=self.blue_water.as_mut() {blue.set_shore(device,queue,maps,self.settings.blue_water_coast_shelter);}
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
            if self.settings.ninja_requested(){self.eye_wave=None;}
            self.fishing_wave=None;
            self.elapsed = seconds;
            if let Some(blue) = &mut self.blue_water { blue.set_time(seconds); }
        }
    }

    pub fn set_enabled(&mut self, queue:&wgpu::Queue, enabled:bool) {
        self.enabled=enabled;
        self.write_render_uniform(queue);
    }

    fn write_render_uniform(&self, queue:&wgpu::Queue) {
        let mut uniform=make_render_uniform(self.enabled,&self.settings);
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

    /// Runtime A/B switch; never mutates the FFT simulation.
    pub fn set_sky_extension(&mut self, enabled: bool,
        infinite: bool, regions: &[Option<sky_extend::SkyExtension>]) {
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

    /// Rebind only when the shared roof field changes (map load/reset).
    pub fn set_sky_admission(&mut self, field: (wgpu::TextureView, [f32; 4])) {
        if self.sky_admission.as_ref() != Some(&field) {
            if let Some(lakes) = self.lakes.as_mut() { lakes.resources = None; }
            self.sky_admission = Some(field);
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
            if let Some(lakes) = self.lakes.as_mut() { lakes.resources = None; }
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
        if let Some(lakes) = self.lakes.as_mut() { lakes.resources = None; }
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

    /// Feeds the FFT water the same authored sun/sky context used by the rest of the map.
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

    /// Queue a command for Blue Water's ship wake; applied in the next native surface prepare (no-op without the
    /// native backend). Commands only accumulate while the wake is switched on.
    pub fn blue_wake_command(&mut self, command: WakeCommand) {
        if self.settings.blue_wake == 0 { return; }
        if let Some(blue) = self.blue_water.as_mut() {
            if blue.wake_pending.len() < 256 { blue.wake_pending.push(command); }
        }
    }

    pub fn set_settings(&mut self, queue:&wgpu::Queue, requested:OceanSettings) {
        let settings=requested.sanitize();
        if settings == self.settings { return; }
        if (self.settings.ninja_requested() || settings.ninja_requested()) && (self.settings.ninja_mode()!=settings.ninja_mode() || self.settings.ninja_preset!=settings.ninja_preset) {self.eye_wave=None;}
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
            // Discard old results, retaining the scratch buffers/pipelines.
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
        if self.backend()==4{return self.tidewater_fishing_sample(q,slot);}
        let ninja_source=if self.settings.ninja_requested(){
            Some(self.blue_water.as_ref()?.original_surface.as_ref()?.ninja_eye_source(slot)?)
        }else{None};
        let sample=self.fishing_wave.as_ref()?.latest(slot,ninja_source)?;
        let age=self.elapsed-sample.time;
        if !(0.0..=0.3).contains(&age){return None;}
        Some(FishingWaveSample{request:q,xz:sample.eye_xz,offset:sample.offset(),normal:[0.0,1.0,0.0],time:sample.time})
    }

    fn encode_point_wave_probe(
        &mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        eye:[f32;3],slot:Option<usize>,fishing:bool,
    ) {
        // Tidewater uses its existing multi-point WaterQuery instead.
        if self.backend() == 4 { return; }
        let point_probe=if fishing{&mut self.fishing_wave}else{&mut self.eye_wave};
        let (Some(blue), Some(slot)) = (self.blue_water.as_ref(), slot) else {
            if let Some(probe) = point_probe.as_mut() { probe.clear(); }
            return;
        };
        let ninja = if self.settings.ninja_requested() {
            let Some(surface) = blue.original_surface.as_ref() else {
                if let Some(probe) = point_probe.as_mut() { probe.clear(); }
                return;
            };
            let Some(source) = surface.ninja_eye_source(slot) else {
                if let Some(probe) = point_probe.as_mut() { probe.clear(); }
                return;
            };
            Some((surface, source))
        } else {
            None
        };
        let (map_scales, swell, mut swell_motion) = adapter_waves(&self.settings);
        swell_motion[3] = self.elapsed;
        let params = eye_wave::EyeWaveParams {
            map_scales,
            ocean_info: [f32::from(u8::from(self.enabled)), 256.0, OCEAN_UNITS_PER_METER, 0.0],
            swell,
            swell_motion,
            eye: [eye[0], eye[2], 0.0, 0.0],
        };
        let sampler = &self.render_sampler;
        let probe = point_probe.get_or_insert_with(|| {
            eye_wave::EyeWaveProbe::new(device, &blue.displacement_view, sampler, blue.surface_waves.layout())
        });
        // The mesh's finest ring; the probe reads the waves at that detail.
        const NATIVE_PROBE_SPACING_METRES: f32 = 0.5;
        let native = (ninja.is_none() && probe.has_native()).then(|| eye_wave::NativeProbeInput {
            swell: hybrid_swell_uniform(&self.settings, self.elapsed),
            breaker_mode: if self.settings.backend == 2 { self.settings.hybrid_breaker } else { 0 },
            waves_group: blue.waves(slot).group(&blue.field),
            eye_xz_metres: [eye[0] / OCEAN_UNITS_PER_METER, eye[2] / OCEAN_UNITS_PER_METER],
            spacing_metres: NATIVE_PROBE_SPACING_METRES,
        });
        // Queue writes are visible to all dispatches in this submission.
        // The second solve must not overwrite the camera's query uniform.
        let ninja_params=if fishing && ninja.is_some(){
            Some(&*self.fishing_ninja_params.get_or_insert_with(||device.create_buffer(&wgpu::BufferDescriptor{
                label:Some("Fishing Ninja point params"),size:80,
                usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false,
            })))
        }else{None};
        let time = self.elapsed;
        probe.encode(queue, encoder, &params, native, slot, ninja.map(|(_, source)| source), |encoder, result| {
            ninja.and_then(|(surface, _)| surface.ninja.as_ref()).is_some_and(|renderer| {
                renderer.encode_eye(device, queue, encoder, slot, blue.waves(slot).group(&blue.field),
                    eye.map(|v| v / OCEAN_UNITS_PER_METER), time, NATIVE_PROBE_SPACING_METRES, result,ninja_params)
            })
        });
    }

    /// Latest rasterized-surface height above pool `slot`'s flat plane at the eye, in
    /// JKA units, a few frames old.
    /// Blue Water's significant height 4σ (m) per FFT tile (big, medium, small)
    /// of the spectrum currently built, or None without Blue Water.
    pub fn blue_tile_heights(&self) -> Option<[f32; 3]> {
        self.blue_water.as_ref().map(|blue| {
            let h = blue.field.surface_stats().heights();
            [h[0], h[1], h[2]]
        })
    }

    /// Metres the surface over the eye may have risen since `sample` was solved: a floor for Coast surges and
    /// readback jitter, plus the swell's peak vertical speed (about 2 ω_p Hs) over the sample's age. None when
    /// the sample is too old, from before a timeline reset, or the sea has no wavelength.
    pub fn eye_wave_rise_m(&self, sample: &eye_wave::EyeWaveSample) -> Option<f32> {
        // No bound yet for Tidewater's sea state or a lake's relief: callers treat the camera as unclassified.
        if matches!(self.backend(), 3 | 4) { return None; }
        let age = self.elapsed - sample.time;
        if !(0.0..=eye_wave::MAX_SAMPLE_AGE_S).contains(&age) {
            return None;
        }
        let field = &self.blue_water.as_ref()?.field;
        let peak = field.sea().peak_wavelength;
        if !(peak > 0.0) {
            return None;
        }
        let omega = (std::f64::consts::TAU * 9.81 / peak).sqrt();
        let height = field.input_parameters().significant_height.max(0.0);
        Some(eye_wave::RISE_FLOOR_M + (2.0 * omega * height) as f32 * age)
    }

    pub fn eye_wave_sample(&self, slot: usize) -> Option<eye_wave::EyeWaveSample> {
        if self.backend() == 4 { return self.tidewater_eye_sample(slot); }
        if self.backend() == 3 { return self.lake_eye_sample(slot); }
        let ninja_source = if self.settings.ninja_requested() {
            Some(self.blue_water.as_ref()?.original_surface.as_ref()?.ninja_eye_source(slot)?)
        } else {
            None
        };
        self.eye_wave.as_ref()?.latest(slot, ninja_source)
    }

    pub fn encode_frame(&mut self, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder, delta:f32) {
        self.encode_frame_at_rate(queue, encoder, delta, self.settings.updates_per_second);
    }

    /// Offline screenshots never advance the simulation clock. Execute a whole
    /// FFT update at the captured time using the existing 0-UPS path. Do not
    /// change the live UPS cvar or the process-wide Blue Water spread switch.
    pub fn encode_capture_frame(&mut self, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder) {
        if !self.enabled { return; }
        // Blue Water's WaveField skips repeated zero-delta updates at an
        // unchanged phase. That also allows a newly dirty spectrum to publish.
        self.encode_frame_at_rate(queue, encoder, 0.0, 0.0);
    }

    fn encode_frame_at_rate(&mut self, queue:&wgpu::Queue, encoder:&mut wgpu::CommandEncoder, delta:f32, updates:f32) {
        if !self.enabled { return; }
        if self.settings.backend == 3 {
            self.elapsed += delta.max(0.0);
            return;
        }
        if self.settings.backend == 4 {
            self.elapsed += delta.max(0.0);
            self.simulate_tidewater(queue, encoder, delta);
            return;
        }
        if self.settings.ninja_requested() && !self.settings.ninja_fft() {
            self.elapsed+=delta.max(0.0);
            if let Some(blue)=&mut self.blue_water {blue.set_time(self.elapsed);blue.updated_this_frame=false;}
            self.write_render_uniform(queue);return;
        }
        if let Some(blue) = &mut self.blue_water {
            blue.adapter_enabled = self.settings.blue_water_adapter;
            blue.encode(queue, encoder, delta, updates, self.settings.blue_water_waves,
                hybrid_swell_uniform(&self.settings,self.elapsed+delta.max(0.0)),
                if self.settings.backend == 2 { self.settings.hybrid_breaker } else { 0 },
                [self.settings.long_waves, self.settings.medium_waves],
                [self.settings.medium_wave_detail, self.settings.small_wave_detail]);
            self.elapsed += delta.max(0.0);
            self.write_render_uniform(queue);
        }
    }
}

/// Number of phases that should have been issued by `now`. The first phase
/// starts immediately; remaining phases are paced across one simulation tick.
/// Slower render FPS can require multiple passes in one frame to keep up.
fn ocean_phases_due(now:f32, start:f32, period:f32, count:usize) -> usize {
    if period <= 0.0 { return count; } // 0 UPS means unthrottled simulation
    let fraction=((now-start).max(0.0)/period).min(1.0);
    (1+(fraction*count as f32).floor() as usize).min(count)
}

fn srgb_channel_to_linear(c:f32)->f32 { if c<=0.04045 { c/12.92 } else { ((c+0.055)/1.055).powf(2.4) } }
fn linear_color(rgb:[f32;3])->[f32;4] { [srgb_channel_to_linear(rgb[0]),srgb_channel_to_linear(rgb[1]),srgb_channel_to_linear(rgb[2]),1.0] }
/// Compact Hybrid material's existing night-time sky-lobe calibration. The
/// atlas itself now carries the night-sky brightness, including moonlight and
/// the unscaled stars/Milky Way; never apply the user's slider a second time.
pub fn night_sky_reflection_gains(sun_travel_y: f32, blue_sky_active: bool) -> [f32; 2] {
    if !blue_sky_active { return [1.0; 2]; }
    let t = ((sun_travel_y + 0.04) / 0.14).clamp(0.0, 1.0);
    let night = t * t * (3.0 - 2.0 * t);
    [1.0, 1.0 - 0.65 * night]
}

#[cfg(test)]
mod night_sky_reflection_tests {
    use super::night_sky_reflection_gains;
    #[test]
    fn only_compact_material_calibration_remains() {
        assert_eq!(night_sky_reflection_gains(-0.7, true), [1.0, 1.0]);
        let night = night_sky_reflection_gains(0.5, true);
        assert_eq!(night[0], 1.0);
        assert!((night[1] - 0.35).abs() < 1e-6);
        assert_eq!(night_sky_reflection_gains(0.5, false), [1.0, 1.0]);
        let mid = night_sky_reflection_gains(0.03, true);
        assert_eq!(mid[0], 1.0);
        assert!(mid[1] > night[1] && mid[1] < 1.0);
    }
}

/// Identical analytic wave parameters for the Hybrid native mesh and eye probe.
/// xy: travel direction, z: radians/metre, w: amplitude in metres.
/// xyzw motion: radians/s, horizontal displacement ratio, FFT weight, seconds.
pub fn hybrid_swell_uniform(settings: &OceanSettings, seconds: f32) -> [[f32; 4]; 2] {
    let mix = if settings.ninja_requested() && !settings.ninja_fft() { 0.0 }
        else if settings.ninja_requested() { 1.0 }
        else if settings.backend == 2 { settings.hybrid_fft_blend.clamp(0.0, 1.0) } else { 1.0 };
    let authored = settings.hybrid_swell;
    // Travel direction follows the FFT swell direction (same angle convention).
    let angle = settings.blue_water_waves.direction.to_radians();
    let frequency = std::f32::consts::TAU * OCEAN_UNITS_PER_METER / authored.wavelength;
    // The Godot ocean used authored.amplitude as the master height for both its FFT
    // and Gerstner swell. Hybrid uses Blue Water's significant wave height
    // for the FFT, so link the analytic swell to that same master slider.
    // Keep the Gerstner amplitude knob as a relative calibration: at the
    // Blue Water default height its pre-existing strength is unchanged.
    // Cache the reference sea state: building it every draw/pool would add
    // unnecessary CPU work to the hot per-frame uniform path.
    static REFERENCE_WAVE_HEIGHT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let reference_height = *REFERENCE_WAVE_HEIGHT
        .get_or_init(|| BlueWaterWaves::default().height.max(0.001));
    let wave_height_scale = if settings.hybrid_swell_absolute { 1.0 } else {
        settings.blue_water_waves.height.max(0.0) / reference_height
    };
    let amplitude = if settings.ninja_requested() { 0.0 } else {
        authored.amplitude / OCEAN_UNITS_PER_METER * (1.0 - mix) * wave_height_scale
    };
    let horizontal = 0.9 * authored.steepness
        / (authored.amplitude * std::f32::consts::TAU / authored.wavelength).max(0.00001);
    [
        [angle.cos(), -angle.sin(), frequency, amplitude],
        [std::f32::consts::TAU * authored.speed / authored.wavelength, horizontal, mix, seconds],
    ]
}

/// Scales, swell and swell motion of the Blue Water wave textures as the JKA
/// optics pass and the eye probe read them: Blue Water's own 1,024/181/31 m
/// tiles for Hybrid, no waves for lakes and Tidewater (which has its own FFT).
fn adapter_waves(settings: &OceanSettings) -> ([[f32; 4]; OCEAN_CASCADES], [f32; 4], [f32; 4]) {
    let cascades = blue_water_core::QualityTier::High.cascades();
    let mut scales: [[f32; 4]; OCEAN_CASCADES] = std::array::from_fn(|i| {
        let size = cascades[i].size as f32;
        [1.0 / size, -1.0 / size, 0.0, 0.0]
    });
    if settings.backend != 2 {
        return (scales, [0.0; 4], [0.0; 4]);
    }
    let [swell, mut motion] = hybrid_swell_uniform(settings, 0.0);
    let fft_weight = motion[2];
    for scale in &mut scales { scale[2] = fft_weight; scale[3] = fft_weight; }
    motion[2] = 1.0; // Blue Water FFT already encodes its own horizontal chop.
    // With no FFT reads there is no adapter scale tag to sample. The
    // analytic-only budget is known exactly on the CPU.
    if settings.hybrid_breaker > 0 && fft_weight <= 0.0 {
        let compression = (swell[3] * swell[2] * motion[1]).abs();
        let budget = if settings.hybrid_breaker == 2 { 1.15 } else { 0.9 };
        motion[1] *= (budget / compression.max(1e-5)).min(1.0);
    }
    (scales, swell, motion)
}

fn make_render_uniform(enabled: bool, settings: &OceanSettings) -> OceanRenderUniform {
    OceanRenderUniform {
        map_scales: adapter_waves(settings).0,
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

fn storage_entry(binding:u32,read_only:bool)->wgpu::BindGroupLayoutEntry { wgpu::BindGroupLayoutEntry { binding,visibility:wgpu::ShaderStages::COMPUTE,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only},has_dynamic_offset:false,min_binding_size:None},count:None } }
fn uniform_entry(binding:u32)->wgpu::BindGroupLayoutEntry { uniform_layout_entry(binding,wgpu::ShaderStages::COMPUTE) }
fn uniform_layout_entry(binding:u32,visibility:wgpu::ShaderStages)->wgpu::BindGroupLayoutEntry { wgpu::BindGroupLayoutEntry { binding,visibility,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None } }
fn bg_buffer<'a>(binding:u32,buffer:&'a wgpu::Buffer)->wgpu::BindGroupEntry<'a> { wgpu::BindGroupEntry{binding,resource:buffer.as_entire_binding()} }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lake_settings_resolve_without_fft_or_saved_setting_changes() {
        let mut settings = OceanSettings::default();
        settings.backend = 3;
        let saved = settings;
        let resolved = settings.resolved_for_gpu().sanitize();
        assert!(!resolved.blue_water_adapter && !resolved.interaction);
        assert_eq!(resolved.optics.caustics, 0.0);
        let uniform = make_render_uniform(true, &resolved);
        assert!(uniform.map_scales.iter().all(|s| s[2] == 0.0 && s[3] == 0.0));
        assert_eq!(uniform.swell, [0.0; 4]);
        assert_eq!(uniform.swell_motion, [0.0; 4]);
        assert_eq!(uniform.foam_color[3], 0.0);
        assert_eq!(uniform.appearance_b[0], 1.0);
        assert_eq!(settings, saved);
    }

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
    fn hybrid_gerstner_default_is_identical_to_fft_only() {
        let mut settings = OceanSettings::default();
        settings.backend = 2;
        let data = hybrid_swell_uniform(&settings, 5.0);
        assert_eq!(data[0][3], 0.0, "default Gerstner must add no displacement");
        assert_eq!(data[1][2], 1.0, "default FFT contribution must be untouched");
        let (scales, swell, _) = adapter_waves(&settings);
        assert_eq!(swell[3], 0.0);
        for scale in scales { assert_eq!(scale[2], 1.0); }
    }

    #[test]
    fn hybrid_gerstner_mix_scales_both_wave_systems() {
        let mut settings = OceanSettings::default();
        settings.backend = 2;
        settings.hybrid_fft_blend = 0.5;
        let data = hybrid_swell_uniform(&settings, 10.0);
        assert_eq!(data[1][2], 0.5);
        assert!((data[0][3] - 1.6).abs() < 0.0001);
        assert_eq!(data[1][3], 10.0);
        let (scales, swell, _) = adapter_waves(&settings);
        assert_eq!(swell[3], data[0][3]);
        for scale in scales { assert_eq!(scale[2], 0.5); }
        settings.hybrid_fft_blend = 0.0;
        let gerstner = hybrid_swell_uniform(&settings, 10.0);
        assert_eq!(gerstner[1][2], 0.0);
        assert!((gerstner[0][3] - 3.2).abs() < 0.0001);
    }

    #[test]
    fn hybrid_master_wave_height_scales_gerstner_and_preserves_mix() {
        let mut settings = OceanSettings::default();
        settings.backend = 2;
        settings.hybrid_fft_blend = 0.5;
        let reference_height = settings.blue_water_waves.height;
        assert!(reference_height > 0.0);
        let baseline = hybrid_swell_uniform(&settings, 5.0);
        assert!((baseline[0][3] - 1.6).abs() < 0.0001);
        assert_eq!(baseline[1][2], 0.5);

        settings.blue_water_waves.height = reference_height * 2.0;
        let doubled = hybrid_swell_uniform(&settings, 5.0);
        assert!((doubled[0][3] - baseline[0][3] * 2.0).abs() < 0.0001);
        assert_eq!(doubled[1][2], baseline[1][2]);
        // The eye-height probe sources the same parameters.
        assert_eq!(adapter_waves(&settings).1[3], doubled[0][3]);

        settings.blue_water_waves.height = 0.0;
        let flat = hybrid_swell_uniform(&settings, 5.0);
        assert_eq!(flat[0][3], 0.0, "zero master height must remove Gerstner");
        assert_eq!(flat[1][2], 0.5, "the cross-sea mix must not change");
        assert_eq!(adapter_waves(&settings).1[3], 0.0);

        // The separate authored Gerstner height still behaves as a multiplier.
        settings.blue_water_waves.height = reference_height;
        settings.hybrid_swell.amplitude *= 1.5;
        let adjusted = hybrid_swell_uniform(&settings, 5.0);
        assert!((adjusted[0][3] - baseline[0][3] * 1.5).abs() < 0.0001);
    }

    #[test]
    fn hybrid_breaker_analytic_only_adapter_keeps_native_budget() {
        let mut settings = OceanSettings::default();
        settings.backend = 2;
        settings.hybrid_fft_blend = 0.0;
        settings.blue_water_waves.height = 55.8;
        settings.hybrid_swell.steepness = 0.8;
        let raw = hybrid_swell_uniform(&settings, 0.0);
        let (_, original, motion) = adapter_waves(&settings);
        assert_eq!(motion[1], raw[1][1]);
        for (mode, budget) in [(1, 0.9), (2, 1.15), (3, 0.9)] {
            settings.hybrid_breaker = mode;
            let (_, swell, motion) = adapter_waves(&settings);
            let compression = (swell[3] * swell[2] * motion[1]).abs();
            assert!((compression - budget).abs() < 1e-5);
            assert_eq!(swell[3], original[3], "limiting must preserve vertical height");
            assert_eq!(hybrid_swell_uniform(&settings, 0.0), raw,
                "native mesh/probe must receive the raw swell and apply their shared GPU limiter once");
        }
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
mod ocean_phase_scheduler_tests {
    use super::*;

    #[test]
    fn spreads_fifteen_passes_over_one_tick() {
        assert_eq!(ocean_phases_due(0.0, 0.0, 1.0/24.0, 15), 1);
        assert_eq!(ocean_phases_due(1.0/48.0, 0.0, 1.0/24.0, 15), 8);
        assert_eq!(ocean_phases_due(1.0/24.0, 0.0, 1.0/24.0, 15), 15);
        assert_eq!(ocean_phases_due(0.005, 0.0, 1.0/24.0, 15), 2);
    }

    #[test]
    fn mesh_lod_deadlines_keep_32_and_24_hz_without_frame_quantization() {
        for fps in [60,120,240,1000] {
            let mut next = [0.0f32;2];
            let mut delivered = [0usize;2];
            for frame in 0..fps*5 {
                let now = frame as f32/fps as f32;
                for (i,hz) in [32.0,24.0].iter().enumerate() {
                    if ocean_lod_deadline(&mut next[i],now,*hz) { delivered[i]+=1; }
                }
            }
            for (i,hz) in [32.0,24.0].iter().enumerate() {
                assert!((delivered[i] as f32/5.0 - hz).abs() < 1.0,
                    "{fps} fps mesh region {i}: expected {hz}, delivered {:?}",delivered);
            }
        }
    }

    #[test]
    fn handles_zero_rate_and_clamps_overdue_phases() {
        assert_eq!(ocean_phases_due(0.0, 0.0, 0.0, 15), 15);
        assert_eq!(ocean_phases_due(10.0, 0.0, 1.0/60.0, 16), 16);
        assert_eq!(ocean_phases_due(-1.0, 0.0, 1.0/60.0, 16), 1);
    }
}

#[cfg(test)]
mod ocean_capture_tests {
    use super::*;
    use futures_lite::future::block_on;

    /// A screenshot must publish waves on the first render even when its
    /// configured gameplay UPS is nonzero and the clock never advances.
    #[test]
    #[ignore = "requires a Vulkan GPU"]
    fn frozen_capture_publishes_fft_once() {
        block_on(async {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::VULKAN,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            let adapter = instance.request_adapter(&Default::default()).await.unwrap();
            let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor {
                required_limits: adapter.limits(), ..Default::default()
            }).await.unwrap();
            let layout = OceanGpu::create_render_layout(&device);
            let lake_normal = blue_water_gpu::lakes::LakePipeline::normal_map(&device, &queue, &[128, 128, 255, 255], 1, 1);
            let settings = OceanSettings { backend: 2, updates_per_second: 48.0, ..Default::default() };
            let mut ocean = OceanGpu::new(&device, &layout, settings, &lake_normal);
            ocean.set_enabled(&queue, true);
            ocean.set_time(37.25);
            let clock = ocean.capture_time();
            for face in 0..6 {
                let mut encoder = device.create_command_encoder(&Default::default());
                ocean.encode_capture_frame(&queue, &mut encoder);
                let submission = queue.submit([encoder.finish()]);
                device.poll(wgpu::PollType::Wait { submission_index: Some(submission),
                    timeout: Some(std::time::Duration::from_secs(60)) }).unwrap();
                assert_eq!(ocean.capture_time(), clock);
                assert_eq!(ocean.settings.updates_per_second, 48.0);
                let blue = ocean.blue_water.as_ref().unwrap();
                assert_eq!(blue.wave_revision, 1, "face {face}");
                assert_eq!(blue.updated_this_frame, face == 0);
            }
        });
    }
}

#[cfg(test)]
mod ocean_backend_selection_tests {
    use super::{BlueWaterOptics, OceanSettings};

    #[test]
    fn hybrid_appearance_controls_both_media_without_mutating_native_settings() {
        let mut settings = OceanSettings::default();
        settings.backend = 2;
        settings.hybrid_transparency = 2.0;
        settings.hybrid_water_color = [0.8, 0.3, 0.1];
        let resolved = settings.resolved_for_gpu().sanitize();
        assert_eq!(resolved.optics.fog_color, [0.8, 0.3, 0.1]);
        assert_eq!(resolved.blue_water_optics.fog_color, [0.8, 0.3, 0.1]);
        assert_eq!(resolved.optics.transparency, super::optics::Settings::default().transparency * 2.0);
        assert_eq!(resolved.blue_water_optics.transparency, 2.0);
        assert_eq!(settings.blue_water_optics, BlueWaterOptics::default());
    }

    #[test]
    fn hybrid_caustic_modes_are_exclusive() {
        let mut hybrid = OceanSettings::default();
        hybrid.backend = 2;
        hybrid.optics.caustics = 3.0;
        for mode in [0, 1, 2] {
            hybrid.hybrid_caustics_mode = mode;
            let resolved = hybrid.resolved_for_gpu();
            assert_eq!(resolved.receiver_caustics_strength(), 0.0);
            assert_eq!(resolved.blue_water_caustics_mode, mode);
            // Do not zero the master value: native modes still need it.
            assert_eq!(resolved.optics.caustics, 3.0);
        }
        for mode in [3, 4] {
            hybrid.hybrid_caustics_mode = mode;
            let resolved = hybrid.resolved_for_gpu();
            assert_eq!(resolved.blue_water_caustics_mode, mode);
            assert_eq!(resolved.receiver_caustics_strength(), 3.0);
            assert_eq!(resolved.sanitize().blue_water_caustics_mode, mode);
        }
    }
}
