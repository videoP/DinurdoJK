//! Promoted water pools of a world: which authored faces each pool replaces, and how it looks.
//! `upload.rs` builds them with the world. [`LiveOcean`] builds them in the background when `r_ocean` is switched on
//! for a world uploaded without them, and installs them in one step.
use crate::ocean::{appearance, sky_extend, surfaces, OceanMasks, OceanPvsFootprints, OceanSlotMask, OceanSurface};
use crate::renderer::{
    collect_planar_reflectors, material_uniform, BTreeMap, DrawBatch, DrawClass, GpuVertex, HashMap, Instant,
    MaterialUniform, OceanPromotionDecision, PreparedMap, Renderer, TextureData, UniformArena, WorldBatch,
    WorldBatchSet, WorldGpu, AUTO_DETAIL_ENABLED_BIT,
};
use crate::material_flags::{MATERIAL_FLAG_BAKED_ADDITIVE, MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION};
use std::sync::{atomic::{AtomicU32, Ordering}, mpsc, Arc};

/// `surfaces::ocean_surface_key` of an authored face.
type FaceKey = [u32; 6];

pub(in crate::renderer) struct OceanPools {
    slots: BTreeMap<FaceKey, u8>,
    appearances: BTreeMap<FaceKey, appearance::Appearance>,
    /// Contiguous water on one plane is one surface; slot order, biggest first.
    pub(in crate::renderer) surfaces: Vec<OceanSurface>,
    pub(in crate::renderer) bottoms: Vec<f32>,
    pub(in crate::renderer) decisions: BTreeMap<FaceKey, OceanPromotionDecision>,
    pub(in crate::renderer) masks: OceanMasks,
    /// Sky contacts are directions, NOT geometry; the finite clipmap follows
    /// the camera at runtime. Do not feed this data to coastal/bathymetry.
    pub(in crate::renderer) sky_regions: Vec<Option<sky_extend::SkyExtension>>,
    pub(in crate::renderer) promoted: Vec<appearance::PromotedOcean>,
}

impl Default for OceanPools {
    fn default() -> Self {
        Self {
            slots: BTreeMap::new(), appearances: BTreeMap::new(), surfaces: Vec::new(), bottoms: Vec::new(),
            decisions: BTreeMap::new(), masks: OceanMasks::default(),
            sky_regions: vec![None; crate::ocean::OCEAN_MAX_SURFACES], promoted: Vec::new(),
        }
    }
}

/// How the pools take over one batch.
pub(in crate::renderer) struct WaterClaim {
    /// Height and extent of an upward water face. A water brush contributes its
    /// underside and its sides too; those are not the surface to promote.
    pub(in crate::renderer) plane: Option<(f32, [f32; 2], [f32; 2])>,
    pub(in crate::renderer) pool: Option<u8>,
    pub(in crate::renderer) owners: OceanSlotMask,
    key: Option<FaceKey>,
}

impl OceanPools {
    /// `shelf_mean`: mean colour of a sea bed texture, asked for only where water touches the sky.
    pub(in crate::renderer) fn build(
        vertices: &[GpuVertex], coarse_sources: &[DrawBatch], full_sources: &[DrawBatch],
        texture_data: &[TextureData], shelf_mean: &mut dyn FnMut(usize) -> [f32; 4], lightmap_data: &[TextureData],
        water_brush_bounds: &[crate::ocean::WaterVolume],
    ) -> Self {
        let started = Instant::now();
        let mut pools = Self::default();
        let mut diffuse_stages = HashMap::new();
        let mut environment_stages = HashMap::new();
        for source in coarse_sources.iter().chain(full_sources.iter()) {
            if source.water {
                if let Some(image) = appearance::EnvironmentImage::of(source) {
                    environment_stages.entry((source.vertices.start,source.vertices.end)).or_insert(image);
                }
            }
            if source.water && !source.texture_is_lightmap
                && !matches!(source.tc_gen,jka_assets::shader::TcGen::Environment) {
                let stage = diffuse_stages.entry((source.vertices.start,source.vertices.end))
                    .or_insert_with(|| source.clone());
                if stage.texture.is_none() && source.texture.is_some() { *stage = source.clone(); }
            }
        }
        let mut water_faces = Vec::<crate::ocean::WaterFace>::new();
        let mut water_face_keys = Vec::<FaceKey>::new();
        let mut water_face_appearances = Vec::new();
        let mut water_face_sources = Vec::new();
        let mut water_face_triangles = Vec::<Vec<crate::ocean::MaskTriangle>>::new();
        for entry in surfaces::collect(vertices, coarse_sources, full_sources) {
            let source = entry.source;
            water_face_triangles.push(entry.triangles);
            water_face_keys.push(entry.key);
            water_face_sources.push(source);
            water_face_appearances.push(if source.authored_ocean.is_none() {
                diffuse_stages.get(&(source.vertices.start, source.vertices.end))
                    .map(|stage| appearance::from_stage(stage, vertices, texture_data))
            } else { None });
            water_faces.push(entry.face);
        }
        let triangles = |wanted: &dyn Fn(&DrawBatch) -> bool| -> Vec<sky_extend::SkyTriangle> {
            coarse_sources.iter().filter(|source| wanted(source))
                .flat_map(|source| vertices[source.vertices.start as usize..source.vertices.end as usize]
                    .chunks_exact(3)
                    .map(|triangle| [triangle[0].position,triangle[1].position,triangle[2].position]))
                .collect()
        };
        let sky_triangles = triangles(&|s| s.pipeline.class == DrawClass::Sky);
        let sky_blockers = triangles(&|s| s.pipeline.class == DrawClass::Opaque && !s.water);
        let footprints = crate::ocean::build_water_footprints(
            &water_faces,
            &water_face_triangles,
            crate::ocean::WATER_FOOTPRINT_TILE_SIZE,
        );
        let promoted_count = surfaces::promoted_count(&footprints, &water_faces);
        if footprints.len() > promoted_count {
            rverbose!(
                1,
                "Ocean: {} promoted water surfaces from {} faces; the {} smallest stay on their authored faces",
                footprints.len(),
                water_faces.len(),
                footprints.len() - promoted_count,
            );
        }
        // Preserve the actual selection decision for every candidate.
        // Both chosen and over-cap faces use the same keys as `slots`,
        // so Trace never has to infer a rank from shader names or bounds.
        for (index, footprint) in footprints.iter().enumerate() {
            let decision = OceanPromotionDecision {
                rank: index + 1,
                total: footprints.len(),
                area: footprint.area(),
                faces: footprint.members.len(),
                slot: (index < promoted_count).then_some(index as u8),
            };
            for &member in &footprint.members {
                pools.decisions.insert(water_face_keys[member], decision);
            }
        }
        for (slot, footprint) in footprints.iter().take(promoted_count).enumerate() {
            let authored = water_faces[footprint.members[0]].authored_ocean.is_some();
            // Use one stable representative for every face sharing this clipmap.
            // Choosing its largest member avoids PVS pieces changing tint,
            // tcMod-derived swell direction, or calm-water LOD by submission order.
            let representative = footprint.members.iter().copied().max_by(|&a, &b| {
                let area = |i: usize| {
                    let f = water_faces[i];
                    (f.maximum[0]-f.minimum[0]) * (f.maximum[1]-f.minimum[1])
                };
                area(a).total_cmp(&area(b))
            }).unwrap_or(footprint.members[0]);
            let mut appearance = water_face_appearances[representative];
            let mut promoted_source = None;
            if !authored {
                let primary = water_face_sources[representative];
                let source = diffuse_stages
                    .get(&(primary.vertices.start, primary.vertices.end))
                    .unwrap_or(primary);
                appearance = Some(appearance.unwrap_or_else(||
                    appearance::from_stage(source, vertices, texture_data)));
                promoted_source = Some(source);
            }

            // Phase 1: extend only where real water triangles touch a vertical
            // BSP sky wall at the same height. Never derive this from coastal
            // banks, bathymetry or the shoreline solver.
            let sky_candidate = (!authored).then(||
                sky_extend::detect(footprint, &sky_triangles, &sky_blockers)
            ).flatten().map(|mut sky| {
                if let Some(shelf) = sky_extend::estimate_shelf(&sky, footprint.plane,
                    coarse_sources, vertices, &mut *shelf_mean, lightmap_data)
                {
                    sky.shelf = shelf;
                }
                sky
            });
            // Keep the original source-water outline, so r_oceanSkyExtend 0
            // restores it exactly without a map reload.
            let base_needs_mask = !authored && crate::ocean::promoted_outline_needs_mask(
                footprint.minimum, footprint.maximum, &footprint.triangles,
            );
            if base_needs_mask {
                pools.masks.push_footprint(slot, footprint);
            } else if !authored {
                pools.masks.set_footprint(slot, footprint);
            }
            // Source water outline/mask stays exactly as authored. Sky contact
            // intervals are passed separately to the ocean shader; no finite
            // synthetic mask or coastal footprint is ever generated.
            if let Some(sky) = sky_candidate {
                eprintln!("OCEAN SKY phase1: pool {} has {} sky contacts (camera-relative); shelf rgb {:.3} {:.3} {:.3} depth {:.2} m",
                    slot + 1, sky.count, sky.shelf[0], sky.shelf[1], sky.shelf[2], sky.shelf[3]);
                pools.sky_regions[slot] = Some(sky);
            }
            if let Some(source) = promoted_source {
                let appearance = appearance.expect("promoted water appearance");
                let name = source.texture.and_then(|i| texture_data.get(i))
                    .map(|t| t.label.clone()).unwrap_or_else(|| format!("water shader {}", source.bsp_shader_index));
                pools.promoted.push(appearance::PromotedOcean {
                    index: slot, name,
                    surface: OceanSurface { plane_height:footprint.plane, minimum:footprint.minimum, maximum:footprint.maximum },
                    heuristic:appearance.heuristic,
                    roughness:(appearance.material[3] >= 0.0).then_some(appearance.material[3]),
                    source_deformation:source.water_deformed.then_some(source.water_amplitude),
                    source_alpha:(appearance.waves[2] == 5.0 && appearance.waves[3] == 5.0)
                        .then_some(appearance.color[3].clamp(0.0, 1.0)),
                    water: {
                        // Every stage of that face, from the one list that draws it.
                        let face = &water_face_sources[representative].vertices;
                        let stages = |sources: &[DrawBatch]| appearance::source_water(
                            sources.iter().filter(|s| s.vertices == *face), vertices, texture_data);
                        let water = stages(coarse_sources).or_else(|| stages(full_sources));
                        if let Some(appearance::SourceWater { color: [r, g, b], through: [x, y, z] }) = water {
                            eprintln!("[OCEAN] pool {}: map water {r:.2} {g:.2} {b:.2}, lets through {x:.2} {y:.2} {z:.2}", slot + 1);
                        }
                        water
                    },
                    swell_direction:appearance::swell_direction_from_stage(source, vertices),
                    environment: {
                        let face = &water_face_sources[representative].vertices;
                        environment_stages.get(&(face.start, face.end)).copied()
                    },
                });
            }
            for &member in &footprint.members {
                if let Some(appearance) = appearance {
                    pools.appearances.insert(water_face_keys[member], appearance);
                }
                pools.slots.insert(water_face_keys[member], slot as u8);
            }
            pools.surfaces.push(OceanSurface {
                plane_height: footprint.plane,
                minimum: footprint.minimum,
                maximum: footprint.maximum,
            });
            pools.bottoms.push(crate::ocean::volume::promoted_bottom(footprint, water_brush_bounds));
        }
        let extended = pools.sky_regions.iter().filter(|region| region.is_some()).count();
        eprintln!("OCEAN SKY phase1: {} / {} pools have sky contacts; r_oceanSkyExtend 0 baseline, 1 camera-relative clipmap, coastal untouched",
            extended, pools.surfaces.len());
        rverbose!(2, "[MAP OCEAN GEOMETRY] CPU build {:.1} ms | {} pools",
            started.elapsed().as_secs_f64() * 1000.0, pools.surfaces.len());
        pools
    }

    pub(in crate::renderer) fn claim(&self, source: &DrawBatch, vertices: &[GpuVertex]) -> WaterClaim {
        let plane = (source.water_primary && surfaces::is_upward_water_face(source, vertices))
            .then(|| surfaces::water_surface_extent(source, vertices));
        // Ownership is independent of stage order or face orientation.
        // Coplanar undersides and all sibling stages share the replacement.
        let key = source.water.then(|| {
            let (plane, min, max) = surfaces::water_surface_extent(source, vertices);
            surfaces::ocean_surface_key(plane, min, max, source.bsp_shader_index)
        });
        // A demoted overlay sheet lying over a promoted ocean is a duplicate of
        // the surf and foam that ocean draws. Same suppression as a replaced
        // face, so it still returns when r_ocean is off.
        let overlay_slots = if source.water_overlay {
            surfaces::overlay_ocean_slots(
                &vertices[source.vertices.start as usize..source.vertices.end as usize], &self.surfaces)
        } else {
            0
        };
        let surface_slot = key.and_then(|key| self.slots.get(&key)).map_or(0, |slot| 1 << *slot);
        let pool = plane.and_then(|(plane, minimum, maximum)| {
            self.slots.get(&surfaces::ocean_surface_key(plane, minimum, maximum, source.bsp_shader_index)).copied()
        });
        WaterClaim { plane, pool, owners: overlay_slots | surface_slot, key }
    }

    /// How the claimed stage is drawn by its pool.
    pub(in crate::renderer) fn shading(
        &self, claim: &WaterClaim, source: &DrawBatch, vertices: &[GpuVertex], textures: &[TextureData],
    ) -> Option<OceanShading> {
        let shared = claim.key.and_then(|key| self.appearances.get(&key))?;
        let own = appearance::from_stage(source, vertices, textures);
        Some(OceanShading {
            color: shared.color, material: shared.material, waves: shared.waves, blend_color: own.blend_color,
        })
    }
}

/// Whether bounds reach below a promoted surface, inside its footprint.
pub(in crate::renderer) fn under_sea(surfaces: &[OceanSurface], bounds_min: [f32; 3], bounds_max: [f32; 3]) -> bool {
    surfaces.iter().any(|sea| bounds_min[1] < sea.plane_height
        && bounds_max[0] >= sea.minimum[0] && bounds_min[0] <= sea.maximum[0]
        && bounds_max[2] >= sea.minimum[1] && bounds_min[2] <= sea.maximum[1])
}

/// The ocean part of a water stage's material uniform.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct OceanShading {
    color: [f32; 4],
    material: [f32; 4],
    waves: [f32; 4],
    blend_color: [f32; 4],
}

impl OceanShading {
    pub(in crate::renderer) fn write(&self, uniform: &mut MaterialUniform) {
        uniform.ocean_color = self.color;
        uniform.ocean_material = self.material;
        uniform.ocean_waves = self.waves;
        uniform.ocean_blend_color = self.blend_color;
    }
}

/// Upward water per height and owner set. Both world variants may describe the
/// same plane, so it is kept once, independent of ocean mesh creation.
#[derive(Default)]
pub(in crate::renderer) struct RainPlanes(BTreeMap<(i32, OceanSlotMask), OceanSurface>);

impl RainPlanes {
    /// A flat sheet without a water brush is still a rain receiver.
    /// This does not promote it or change its authored planar reflection.
    pub(in crate::renderer) fn add(&mut self, source: &DrawBatch, vertices: &[GpuVertex], claim: &WaterClaim) {
        if claim.plane.is_none() && !source.water_overlay { return; }
        let plane = claim.plane.or_else(|| surfaces::is_upward_water_face(source, vertices)
            .then(|| surfaces::water_surface_extent(source, vertices)));
        let Some((plane, minimum, maximum)) = plane else { return };
        let surface = self.0.entry((plane.round() as i32, claim.owners))
            .or_insert(OceanSurface { plane_height: plane, minimum, maximum });
        for axis in 0..2 {
            surface.minimum[axis] = surface.minimum[axis].min(minimum[axis]);
            surface.maximum[axis] = surface.maximum[axis].max(maximum[axis]);
        }
    }

    pub(in crate::renderer) fn into_planes(self) -> Vec<(OceanSurface, OceanSlotMask)> {
        self.0.into_iter().map(|((_, owners), surface)| (surface, owners)).collect()
    }
}

/// One compact footprint per exact FULL/PVS water piece. At runtime only the
/// pieces already selected by the current cluster's PVS list are united;
/// no second visibility system or per-cluster ocean allocation is needed.
pub(in crate::renderer) fn pvs_footprints<'a>(
    surfaces: &[OceanSurface], vertices: &[GpuVertex], batch_count: usize,
    pieces: impl Iterator<Item = (usize, u8, &'a DrawBatch)>,
) -> OceanPvsFootprints {
    let mut footprints = OceanPvsFootprints::with_batch_count(batch_count);
    for (batch_index, slot, source) in pieces {
        let slot = usize::from(slot);
        let Some(surface) = surfaces.get(slot).copied() else { continue };
        let triangles = vertices[source.vertices.start as usize..source.vertices.end as usize].chunks_exact(3)
            .map(|triangle| [0, 1, 2].map(|vertex| [triangle[vertex].position[0], triangle[vertex].position[2]]));
        footprints.add_piece(batch_index, slot, surface, triangles);
    }
    footprints
}

/// Pools for a world in play that was uploaded without them.
pub(in crate::renderer) enum LiveOcean {
    Wanted(Arc<PreparedMap>),
    Building {
        map: Arc<PreparedMap>,
        stage: Arc<AtomicU32>,
        result: mpsc::Receiver<Result<Box<Built>, String>>,
    },
}

/// The resident world's stages, copied so the frame does not wait for the worker.
struct Target {
    /// False: the world has its pools, and only the map's shore bake is missing.
    pools: bool,
    /// The static world of `coarse_batches`, from index 0.
    coarse: Vec<DrawBatch>,
    /// Water of the static `full_batches`, and where it is there.
    full: Vec<DrawBatch>,
    full_index: Vec<usize>,
    full_count: usize,
    inline: Vec<(WorldBatchSet, usize, DrawBatch)>,
    base: std::path::PathBuf,
    game: Option<std::path::PathBuf>,
}

struct BatchClaim {
    set: WorldBatchSet,
    index: usize,
    pool: Option<u8>,
    owners: OceanSlotMask,
    shading: Option<OceanShading>,
}

pub(in crate::renderer) struct Built {
    coastal: Option<Arc<crate::ocean::bathymetry::Job>>,
    pools: Option<BuiltPools>,
}

struct BuiltPools {
    pools: OceanPools,
    claims: Vec<BatchClaim>,
    rain_planes: Vec<(OceanSurface, OceanSlotMask)>,
    pvs_footprints: OceanPvsFootprints,
}

fn is_water(source: &DrawBatch) -> bool {
    source.water || source.water_primary || source.water_overlay
}

impl Target {
    fn new(world: &WorldGpu, base: std::path::PathBuf, game: Option<std::path::PathBuf>) -> Self {
        let pools = !world.built.ocean;
        let mut target = Self {
            pools, coarse: Vec::new(), full: Vec::new(), full_index: Vec::new(), full_count: 0, inline: Vec::new(), base, game,
        };
        if !pools { return target; }
        for (set, batches) in [(WorldBatchSet::Coarse, &world.coarse_batches), (WorldBatchSet::Full, &world.full_batches)] {
            // Inline models follow the static world in both sets.
            let count = batches.iter().position(|batch| batch.is_inline_entity).unwrap_or(batches.len());
            match set {
                WorldBatchSet::Coarse => target.coarse = batches[..count].iter().map(|batch| batch.source.clone()).collect(),
                WorldBatchSet::Full => {
                    target.full_count = count;
                    for (index, batch) in batches[..count].iter().enumerate().filter(|(_, batch)| is_water(&batch.source)) {
                        target.full_index.push(index);
                        target.full.push(batch.source.clone());
                    }
                }
            }
            target.inline.extend(batches.iter().enumerate().skip(count).filter(|(_, batch)| is_water(&batch.source))
                .map(|(index, batch)| (set, index, batch.source.clone())));
        }
        target
    }

    fn build(mut self, map: &PreparedMap, stage: &AtomicU32) -> Result<Built, String> {
        let coastal = map.stock_fish_water.as_ref().and_then(|water| water.start_coastal(map, &self.base));
        if !self.pools { return Ok(Built { coastal, pools: None }); }

        stage.store(1, Ordering::Relaxed);
        let mut assets = None;
        let mut load = |index: usize| -> Result<TextureData, String> {
            // Images of a shader remap exist only on the GPU.
            let image = map.textures.get(index).ok_or("a shader replacement supplies its textures")?;
            if !map.pixels_released(index) { return Ok(image.clone()); }
            if assets.is_none() {
                assets = Some(jka_assets::pk3::AssetSearchPath::open_game(&self.base, self.game.as_deref())
                    .map_err(|error| error.to_string())?);
            }
            map.reload_released_texture(index, assets.as_mut().expect("opened above"))
        };
        let mut textures = map.textures.as_ref().clone();
        let water: std::collections::BTreeSet<usize> = self.coarse.iter().filter(|source| is_water(source))
            .chain(&self.full).chain(self.inline.iter().map(|(_, _, source)| source))
            .filter_map(|source| source.texture).collect();
        for index in water {
            let image = load(index)?;
            textures[index] = image;
        }

        stage.store(2, Ordering::Relaxed);
        let mut failed = None;
        let mut shelf_mean = |index: usize| match load(index) {
            Ok(image) => appearance::texture_mean(&image),
            Err(error) => { failed = Some(error); [1.0; 4] }
        };
        let pools = OceanPools::build(&map.vertices, &self.coarse, &self.full, &textures, &mut shelf_mean,
            &map.lightmaps, &map.water_brush_bounds);
        if let Some(error) = failed { return Err(error); }

        let mut claims = Vec::new();
        let mut rain = RainPlanes::default();
        let mut claim = |set, index, source: &DrawBatch, vertices: &[GpuVertex], rain: Option<&mut RainPlanes>| {
            let claim = pools.claim(source, vertices);
            if let Some(rain) = rain { rain.add(source, vertices, &claim); }
            let shading = pools.shading(&claim, source, vertices, &textures);
            if claim.owners != 0 || claim.pool.is_some() || shading.is_some() {
                claims.push(BatchClaim { set, index, pool: claim.pool, owners: claim.owners, shading });
            }
            claim.pool
        };
        for (index, source) in self.coarse.iter().enumerate().filter(|(_, source)| is_water(source)) {
            claim(WorldBatchSet::Coarse, index, source, &map.vertices, Some(&mut rain));
        }
        let mut pieces = Vec::new();
        for (&index, source) in self.full_index.iter().zip(&self.full) {
            if let Some(pool) = claim(WorldBatchSet::Full, index, source, &map.vertices, Some(&mut rain)) {
                pieces.push((index, pool, source));
            }
        }
        // The upload moved inline source ranges past the world's vertices.
        let shift = map.vertices.len() as u32;
        for (set, index, source) in &mut self.inline {
            source.vertices = source.vertices.start.saturating_sub(shift)..source.vertices.end.saturating_sub(shift);
            claim(*set, *index, source, &map.inline_vertices, None);
        }
        let pvs_footprints = pvs_footprints(&pools.surfaces, &map.vertices, self.full_count, pieces.into_iter());
        Ok(Built { coastal, pools: Some(BuiltPools { pools, claims, rain_planes: rain.into_planes(), pvs_footprints }) })
    }
}

impl LiveOcean {
    const STAGES: [&'static str; 3] = ["Finding shores", "Reading water textures", "Building water surfaces"];

    pub(in crate::renderer) fn hud_progress(&self) -> Option<(&'static str, u32, u32)> {
        let Self::Building { stage, .. } = self else { return None };
        let at = stage.load(Ordering::Relaxed);
        Some((Self::STAGES[at as usize], at, Self::STAGES.len() as u32))
    }

    /// The same request from the start, for a world whose batches were replaced.
    pub(in crate::renderer) fn restarted(self) -> Self {
        match self { Self::Wanted(map) | Self::Building { map, .. } => Self::Wanted(map) }
    }
}

impl WorldGpu {
    fn install_ocean_pools(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, built: BuiltPools, vertices: &[GpuVertex]) {
        let BuiltPools { pools, claims, rain_planes, pvs_footprints } = built;
        let mut arena = UniformArena::new(device, "JKA live ocean material uniforms",
            std::mem::size_of::<MaterialUniform>() as u64).deduplicated();
        for claim in claims {
            let batches = match claim.set {
                WorldBatchSet::Coarse => &mut self.coarse_batches,
                WorldBatchSet::Full => &mut self.full_batches,
            };
            let batch = &mut batches[claim.index];
            batch.ocean_pool = claim.pool;
            batch.ocean_owners = claim.owners;
            let Some(shading) = claim.shading else { continue };
            let detail = batch.source.texture.and_then(|index| self.detail_texture_by_base.get(index).copied()).unwrap_or(0);
            let mut uniform = material_uniform(&batch.source, (detail & AUTO_DETAIL_ENABLED_BIT) != 0);
            // The upload decided these from the whole map.
            uniform.header[3] |= batch.fragment_key.flags_w
                & (MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION);
            shading.write(&mut uniform);
            // Slots are shared by equal materials, so the claimed stage gets its own.
            let slot = arena.push(device, queue, bytemuck::bytes_of(&uniform));
            for (index, additive) in batch.additive_uniforms.iter_mut().enumerate() {
                if batch.source.additive_companions.get(index).is_none() { *additive = slot.clone(); }
            }
            batch._material_buffer = slot;
        }
        arena.flush();
        for batch in self.coarse_batches.iter_mut().chain(&mut self.full_batches) {
            batch.under_sea = under_sea(&pools.surfaces, batch.bounds_min, batch.bounds_max);
        }
        let full = &self.full_batches;
        for (index, batch) in self.auto4_batches.iter_mut().enumerate() {
            if index < self.auto4_variant_base {
                let Some(piece) = full.get(index) else { continue };
                batch.ocean_pool = piece.ocean_pool;
                batch.ocean_owners = piece.ocean_owners;
                batch.under_sea = piece.under_sea;
                batch._material_buffer = piece._material_buffer.clone();
                batch.additive_uniforms = piece.additive_uniforms.clone();
            } else {
                // Recipes own no water themselves, like after an upload.
                let geometry = self.auto4_variant_geometry.get(index - self.auto4_variant_base)
                    .and_then(|&geometry| self.auto4_geometry_members.get(geometry));
                batch.under_sea = geometry.is_some_and(|members| members.iter()
                    .any(|&member| full.get(member).is_some_and(|piece| piece.under_sea)));
            }
        }
        // Drifts are not built on sheets the ocean replaces.
        if self.coarse_batches.iter().any(|batch| batch.ocean_owners != 0
            && batch.source.pipeline.class == DrawClass::Opaque && batch.source.pipeline.depth_write) {
            self.snow_shell.rebuild_walls();
        }
        let static_count = self.coarse_batches.iter().position(|batch| batch.is_inline_entity)
            .unwrap_or(self.coarse_batches.len());
        self.planar_reflectors = collect_planar_reflectors(&self.coarse_batches[..static_count], vertices);
        self.vanilla_rain_planes = rain_planes;
        self.ocean_surfaces = pools.surfaces;
        self.ocean_bottoms = pools.bottoms;
        self.ocean_promotion_decisions = pools.decisions;
        self.promoted_oceans = pools.promoted;
        self.ocean_masks = Arc::new(pools.masks);
        self.ocean_base_masks = Arc::clone(&self.ocean_masks);
        self.ocean_sky_regions = pools.sky_regions;
        self.ocean_pvs_footprints = pvs_footprints;
        self.ocean_gate_cache = None;
        self.lake_reflection_pvs = None;
        self.built.ocean = true;
    }
}

impl Renderer {
    /// Starts requested pools and installs finished ones. Some: tell the app how it ended.
    pub(in crate::renderer) fn poll_live_ocean(&mut self) -> Option<(u64, Result<crate::runtime::OceanPrepared, String>)> {
        let world = self.world.as_mut()?;
        match world.ocean_live.take()? {
            LiveOcean::Wanted(map) => {
                let target = Target::new(world, self.base.clone(), self.detail_texture_game.clone());
                let stage = Arc::new(AtomicU32::new(0));
                let (tx, result) = mpsc::channel();
                let (worker_map, worker_stage) = (Arc::clone(&map), Arc::clone(&stage));
                let spawned = std::thread::Builder::new().name("ocean-live".into()).spawn(move || {
                    crate::renderer::lighting::sun_bake::lower_priority();
                    let started = Instant::now();
                    let built = target.build(&worker_map, &worker_stage);
                    // The app edits its cached map in place once nobody else holds it.
                    drop(worker_map);
                    eprintln!("[OCEAN] live build: {} in {:.0} ms", match &built {
                        Ok(built) => built.pools.as_ref().map_or("shore job".to_owned(),
                            |built| format!("{} pool(s)", built.pools.surfaces.len())),
                        Err(error) => format!("failed ({error})"),
                    }, started.elapsed().as_secs_f64() * 1000.0);
                    let _ = tx.send(built.map(Box::new));
                });
                if let Err(error) = spawned { return Some((map.map_hash, Err(error.to_string()))); }
                self.world.as_mut()?.ocean_live = Some(LiveOcean::Building { map, stage, result });
                None
            }
            LiveOcean::Building { map, stage, result } => {
                let built = match result.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => {
                        world.ocean_live = Some(LiveOcean::Building { map, stage, result });
                        return None;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => Err("its worker stopped".to_owned()),
                    Ok(built) => built,
                };
                Some((map.map_hash, built.map(|built| self.install_live_ocean(&map, *built))))
            }
        }
    }

    fn install_live_ocean(&mut self, map: &PreparedMap, built: Built) -> crate::runtime::OceanPrepared {
        let started = Instant::now();
        let Built { coastal, pools } = built;
        let pools_built = pools.is_some();
        if let (Some(mut world), Some(pools)) = (self.world.take(), pools) {
            world.install_ocean_pools(&self.device, &self.queue, pools, &map.vertices);
            self.rebuild_world_surface_bind_groups_for(&mut world, |batch: &WorldBatch| batch.source.water);
            world.stock_fish_water = None;
            self.world = Some(world);
        }
        self.set_shore_source(coastal.as_ref().map(|job| Arc::clone(&job.upstream_shore)));
        if pools_built {
            self.release_ocean_claimed_rivers();
            self.ocean_visibility.primed = false;
            self.ocean_hidden_time = 0.0;
            self.ensure_ocean();
            self.request_ocean_pipelines();
            self.rebuild_planar_reflection_resources();
            self.rebuild_frame_plan();
            self.activate_world_pipeline_variant();
            eprintln!("[OCEAN] live pools installed in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        }
        crate::runtime::OceanPrepared {
            promoted: self.world.as_ref().map(|world| world.promoted_oceans.clone()).unwrap_or_default(),
            coastal,
        }
    }
}
