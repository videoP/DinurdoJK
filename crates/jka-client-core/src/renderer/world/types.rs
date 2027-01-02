//! World types.
use crate::renderer::{
    legacy_dlight_receives, legacy_fog_pass_jobs, material_specialization_jobs, scene, Arc, Auto4CollapseCache, BTreeMap,
    BTreeSet, CullMode, DirectionalSun, DrawBatch, GpuImage, GpuVertex, GrassMapGpu, Hash,
    InlineModelInstance, InspectorTextureMeta, LocalShadowResources, Mat4,
    MaterialFragmentKey, PipelineKey, PreparedPortalPlanBatchRef, PvsMode, RtAlphaMaskSource, SnowShellGpu,
    StaticAoWorldSource, SurfaceSpriteEffectGpu, TextureData, Vec3, WorldShaderVariantKey,
};

/// Map-load decision for a connected coplanar water footprint. The exact same
/// sorted footprints and keys drive both ocean ownership and Trace diagnostics.
/// Retaining only candidates avoids duplicating the BSP or water geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::renderer) struct OceanPromotionDecision {
    /// One-based rank after sorting all connected footprints by triangle area.
    pub(in crate::renderer) rank: usize,
    pub(in crate::renderer) total: usize,
    pub(in crate::renderer) area: f32,
    pub(in crate::renderer) faces: usize,
    /// A missing slot means this valid candidate lost the eight-slot selection.
    pub(in crate::renderer) slot: Option<u8>,
}

#[derive(Clone)]
pub(in crate::renderer) struct FacePlaneRun {
    /// Index offsets from the current batch's indexed_range.start, not absolute
    /// indices. AUTO-4 can relocate collapsed recipes while preserving this list.
    pub(in crate::renderer) offsets: std::ops::Range<u32>,
    /// Zero plane keeps this run, e.g. tri-soup, patch or unknown.
    pub(in crate::renderer) plane: [f32; 4],
    /// Render-space bounds of this run's geometry. Unknown bounds span all of
    /// space so no volume test can ever reject the run.
    pub(in crate::renderer) bounds_min: [f32; 3],
    pub(in crate::renderer) bounds_max: [f32; 3],
}

impl FacePlaneRun {
    pub(in crate::renderer) const UNKNOWN_BOUNDS: ([f32; 3], [f32; 3]) =
        ([f32::NEG_INFINITY; 3], [f32::INFINITY; 3]);
}

#[derive(Clone)]
pub(in crate::renderer) struct LegacyDlightRun {
    pub(in crate::renderer) surface_id: u32,
    pub(in crate::renderer) indexed_range: std::ops::Range<u32>,
}

/// A slice of a shared uniform buffer. Every world batch owns two small
/// uniform blocks; as separate buffers those are ~30,000 allocations on a big
/// map, and DX12 pads each to a 64 KiB resource (out of memory). Batches share
/// `UniformArena` chunks and bind their slice by offset instead.
#[derive(Clone)]
pub(in crate::renderer) struct UniformSlot {
    pub(in crate::renderer) buffer: wgpu::Buffer,
    pub(in crate::renderer) offset: u64,
    pub(in crate::renderer) size: u64,
}

impl UniformSlot {
    pub(in crate::renderer) fn binding(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buffer,
            offset: self.offset,
            size: wgpu::BufferSize::new(self.size),
        })
    }
}

/// Hands out fixed-size, offset-aligned `UniformSlot`s from chunked buffers.
///
/// Contents are staged in a CPU mirror of the current chunk and written with
/// ONE `write_buffer` per chunk (when it fills, on `flush`, or on drop). A
/// large map pushes tens of thousands of uniforms; one wgpu staging write per
/// uniform dominated world upload. Bind groups only need the buffer handle,
/// and queued writes land before the next submit, so deferral is invisible.
pub(in crate::renderer) struct UniformArena {
    pub(in crate::renderer) label: &'static str,
    pub(in crate::renderer) stride: u64,
    pub(in crate::renderer) chunk: Option<(wgpu::Buffer, u64)>,
    pub(in crate::renderer) chunk_bytes: u64,
    /// Bytes of the current chunk not yet written, from offset 0.
    pending: Vec<u8>,
    queue: Option<wgpu::Queue>,
    /// `deduplicated()` arenas hand out one shared slot per distinct content.
    /// World upload uses this: PVS pieces of one material have identical
    /// uniforms, and shared slots let their bind groups be shared too.
    dedup: Option<std::collections::HashMap<Vec<u8>, UniformSlot,
        std::hash::BuildHasherDefault<crate::scene::FoldHasher>>>,
}

impl UniformArena {
    pub(in crate::renderer) const CHUNK_BYTES: u64 = 4 * 1024 * 1024;

    pub(in crate::renderer) fn new(
        device: &wgpu::Device,
        label: &'static str,
        uniform_size: u64,
    ) -> Self {
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        Self {
            label,
            stride: uniform_size.div_ceil(alignment) * alignment,
            chunk: None,
            chunk_bytes: Self::CHUNK_BYTES.max(uniform_size.div_ceil(alignment) * alignment),
            pending: Vec::new(),
            queue: None,
            dedup: None,
        }
    }

    /// Return the existing slot for byte-identical contents. Only for arenas
    /// whose slots are never rewritten individually after upload.
    pub(in crate::renderer) fn deduplicated(mut self) -> Self {
        self.dedup = Some(Default::default());
        self
    }

    pub(in crate::renderer) fn push(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        contents: &[u8],
    ) -> UniformSlot {
        if let Some(slot) = self.dedup.as_ref().and_then(|dedup| dedup.get(contents)) {
            return slot.clone();
        }
        if self.queue.is_none() {
            self.queue = Some(queue.clone());
        }
        let needs_chunk = self
            .chunk
            .as_ref()
            .is_none_or(|(_, used)| used + self.stride > self.chunk_bytes);
        if needs_chunk {
            self.flush();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: self.chunk_bytes,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.chunk = Some((buffer, 0));
        }
        let (buffer, used) = self.chunk.as_mut().expect("chunk was just created");
        let offset = *used;
        *used += self.stride;
        // Alignment padding between slots stays zero, as in a fresh buffer.
        self.pending.resize(offset as usize, 0);
        self.pending.extend_from_slice(contents);
        let slot = UniformSlot {
            buffer: buffer.clone(),
            offset,
            size: contents.len() as u64,
        };
        if let Some(dedup) = self.dedup.as_mut() {
            dedup.insert(contents.to_vec(), slot.clone());
        }
        slot
    }

    /// Write the staged bytes of the current chunk. Idempotent.
    pub(in crate::renderer) fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        if let (Some((buffer, _)), Some(queue)) = (self.chunk.as_ref(), self.queue.as_ref()) {
            // COPY_BUFFER_ALIGNMENT: slot sizes are multiples of 16 bytes, but
            // never rely on it for the final partial write.
            let aligned = self.pending.len().next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT as usize);
            self.pending.resize(aligned, 0);
            queue.write_buffer(buffer, 0, &self.pending);
        }
        self.pending.clear();
    }
}

impl Drop for UniformArena {
    fn drop(&mut self) {
        self.flush();
    }
}

/// Prebuilt texture bindings for a TaystJK animMap stage. These are the same
/// pipeline/layout as an ordinary stage; only binding 0's image differs.
#[derive(Clone)]
pub(in crate::renderer) struct WorldAnimationFrame {
    pub(in crate::renderer) full: wgpu::BindGroup,
    pub(in crate::renderer) fast: wgpu::BindGroup,
    pub(in crate::renderer) glow: Option<wgpu::BindGroup>,
}

#[derive(Clone)]
pub(in crate::renderer) struct WorldBatchAnimation {
    pub(in crate::renderer) frames: Vec<WorldAnimationFrame>,
    pub(in crate::renderer) selected: usize,
}

impl WorldBatch {
    /// Authored stage replaced by a promotion this frame: a ready live river,
    /// r_lavaPromotion or a depth fade under Tidewater (r_tidewaterDepthDarkening). Colour passes skip it; depth prepasses keep the sheet.
    #[inline]
    pub(in crate::renderer) fn promotion_replaced(&self) -> bool {
        self.river_replaced || (self.lava_owned && crate::renderer::ninja_lava::replaces_authored())
            || (self.slime_owned && crate::renderer::ninja_lava::replaces_slime())
            || (self.under_sea && crate::renderer::world::draw::sea_fades_replaced() && self.source.height_fade())
    }
}

/// What picks a batch's pipelines and reflectors. Known before its bind groups
/// exist, so a map load starts compiling while it still creates them.
pub(in crate::renderer) trait WorldStage {
    fn source(&self) -> &DrawBatch;
    fn fragment_key(&self) -> MaterialFragmentKey;
    fn is_inline_entity(&self) -> bool;
    fn ocean_pool(&self) -> Option<u8>;
    fn bounds(&self) -> ([f32; 3], [f32; 3]);
}

impl WorldStage for WorldBatch {
    fn source(&self) -> &DrawBatch { &self.source }
    fn fragment_key(&self) -> MaterialFragmentKey { self.fragment_key }
    fn is_inline_entity(&self) -> bool { self.is_inline_entity }
    fn ocean_pool(&self) -> Option<u8> { self.ocean_pool }
    fn bounds(&self) -> ([f32; 3], [f32; 3]) { (self.bounds_min, self.bounds_max) }
}

#[derive(Clone)]
pub(in crate::renderer) struct WorldBatch {
    pub(in crate::renderer) full_indexed_range: std::ops::Range<u32>,
    pub(in crate::renderer) patch_geometry: Option<usize>,
    pub(in crate::renderer) patch_suppressed: bool,
    pub(in crate::renderer) source: DrawBatch,
    pub(in crate::renderer) indexed_range: std::ops::Range<u32>,
    /// Contiguous authored-BSP surface runs inside `indexed_range`. Legacy
    /// projected lights use these to redraw only triangles belonging to a
    /// surface whose OpenJK-style dlight mask is non-zero. Inline BSP models
    /// intentionally leave this empty and use their existing all-light fallback.
    /// Shared with the AUTO variants drawn with this batch's state.
    pub(in crate::renderer) legacy_dlight_runs: Arc<[LegacyDlightRun]>,
    /// Shared: AUTO variants of one geometry reference the same merged runs.
    pub(in crate::renderer) face_cull_runs: Arc<[FacePlaneRun]>,
    /// Only nonzero for a packed run of coincident, single-sided BSP planar faces.
    /// ZERO means mixed/unknown => never reject the batch on its face plane.
    pub(in crate::renderer) face_cull_plane: [f32; 4],
    /// True for a CG_Mover inline BSP model rather than static world geometry.
    /// Used by grouped mover submission and diagnostics.
    pub(in crate::renderer) is_inline_entity: bool,
    /// Any *N BSP model with an authored lightmap chart receives the cached bake,
    /// even if its instance subsequently moves (compiled-pose approximation).
    pub(in crate::renderer) inline_baked_lightmap: bool,
    /// Stable index in WorldGpu.inline_models, or u32::MAX for static geometry.
    /// Unlike model handles, this identifies each distinct render instance,
    /// including multiple movers sharing the same BSP model handle.
    pub(in crate::renderer) inline_model_slot: u32,
    /// Which promoted water surface this face belongs to. Every face merged into
    /// one surface shares it, so a pass draws the surface once, not per face.
    pub(in crate::renderer) ocean_pool: Option<u8>,
    /// Pools eligible to replace this authored stage, including siblings and overlays.
    pub(in crate::renderer) ocean_owners: crate::ocean::OceanSlotMask,
    /// Cold exact draw ownership; active only with a ready native river body.
    pub(in crate::renderer) river_owner: Option<u64>,
    pub(in crate::renderer) river_replaced: bool,
    /// Upward sheet of a world `surfaceparm lava` surface (any stage). Fixed at
    /// upload; skipped in colour passes while r_lavaPromotion draws the lava
    /// (`WorldBatch::promotion_replaced`).
    pub(in crate::renderer) lava_owned: bool,
    pub(in crate::renderer) slime_owned: bool,
    /// Reaches below a promoted water surface, inside its footprint. Fixed at upload.
    pub(in crate::renderer) under_sea: bool,
    pub(in crate::renderer) bind_group: wgpu::BindGroup,
    /// Fixed at upload from the material uniform (r_fragmentShaderMode 5).
    pub(in crate::renderer) fragment_key: MaterialFragmentKey,
    /// Index of this batch's `(source.pipeline, fragment_key)` in
    /// `WorldGpu::pso_slot_keys`, so `WorldPipelineVariant::pipeline` reads a Vec instead of
    /// searching maps per batch per frame. `u32::MAX` = unassigned; anything
    /// that changes either key must reset it (`WorldGpu::refresh_pso_slots`).
    pub(in crate::renderer) pso_slot: u32,
    pub(in crate::renderer) animation: Option<WorldBatchAnimation>,
    /// Same authored stage resources as `bind_group`, but with OpenJK's
    /// Dynamic Glow fog override: glow stages fog toward black during replay.
    /// Only allocated for exact `.shader` stages marked `glow`.
    pub(in crate::renderer) authored_glow_bind_group: Option<wgpu::BindGroup>,
    pub(in crate::renderer) fast_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) _material_buffer: UniformSlot,
    pub(in crate::renderer) additive_uniforms: [UniformSlot; 2],
    pub(in crate::renderer) _fog_buffer: UniformSlot,
    pub(in crate::renderer) _authored_glow_fog_buffer: Option<UniformSlot>,
    pub(in crate::renderer) cull_index: u32,
    pub(in crate::renderer) compact_group: Option<u32>,
    /// r_mergeTest group, see `build_merge_test_groups`.
    pub(in crate::renderer) merge_test_group: Option<u32>,
    /// Draw-state class shared by mover (inline model) batches, or `u32::MAX`.
    /// Movers change every frame, so instead of load-time compaction groups the
    /// visible members of one class are packed into a single multi-draw.
    pub(in crate::renderer) inline_group: u32,
    pub(in crate::renderer) bounds_min: [f32; 3],
    pub(in crate::renderer) bounds_max: [f32; 3],
    /// `indexed_range` points at an HMM copy of the draw (renderer/world/hmm.rs)
    /// whose layout differs from the authored face runs.
    pub(in crate::renderer) hmm_redirected: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::renderer) enum WorldBatchSet {
    Coarse,
    Full,
}

pub(in crate::renderer) struct WorldDrawGroup {
    pub(in crate::renderer) representative_set: WorldBatchSet,
    pub(in crate::renderer) representative_index: usize,
    pub(in crate::renderer) output_base: u32,
    pub(in crate::renderer) max_count: u32,
}

#[derive(Clone, Debug, Hash)]
pub(in crate::renderer) struct WorldPipelineCompilePlan {
    pub(in crate::renderer) base_keys: Vec<PipelineKey>,
    pub(in crate::renderer) legacy_dlight_keys: Vec<PipelineKey>,
    pub(in crate::renderer) fog_jobs: Vec<(PipelineKey, bool)>,
    /// Every eligible (pipeline, material key) pair; see `material_specialization_eligible`.
    pub(in crate::renderer) material_jobs: Vec<(PipelineKey, MaterialFragmentKey)>,
    /// The `material_jobs` that need no base-format PSO; see `legacy_blend::encoded_only_jobs`.
    pub(in crate::renderer) encoded_only_jobs: BTreeSet<(PipelineKey, MaterialFragmentKey)>,
    /// Every pair that can draw in display space; see `legacy_blend::encoded_jobs`.
    pub(in crate::renderer) encoded_jobs: BTreeSet<(PipelineKey, MaterialFragmentKey)>,
    pub(in crate::renderer) encoded_no_height_keys: Option<BTreeSet<PipelineKey>>,
    pub(in crate::renderer) has_planar_reflectors: bool,
    pub(in crate::renderer) has_camera_portals: bool,
}

impl WorldPipelineCompilePlan {
    pub(in crate::renderer) fn from_world(world: &WorldGpu, variant: WorldShaderVariantKey, encoded_specialization: bool) -> Self {
        let base_keys = world
            .coarse_batches
            .iter()
            .map(|batch| batch.source.pipeline)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let legacy_dlight_keys = world
            .coarse_batches
            .iter()
            .filter(|batch| legacy_dlight_receives(&batch.source))
            .map(|batch| batch.source.pipeline)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        Self {
            base_keys,
            legacy_dlight_keys,
            fog_jobs: legacy_fog_pass_jobs(&[&world.coarse_batches]),
            material_jobs: material_specialization_jobs(world.all_world_batches()),
            encoded_only_jobs: super::legacy_blend::encoded_only_jobs(world.all_world_batches(), variant),
            encoded_jobs: super::legacy_blend::encoded_jobs(world.all_world_batches()),
            encoded_no_height_keys: encoded_specialization
                .then(|| super::legacy_blend::no_height_keys(world.all_world_batches())),
            has_planar_reflectors: !world.planar_reflectors.is_empty(),
            has_camera_portals: world.planar_reflectors.iter().any(|r| r.portal_camera.is_some()),
        }
    }
}

#[derive(Clone)]
pub(in crate::renderer) struct WorldPipelineVariant {
    /// General encoded programs. With material specialization the blended
    /// stages are in `encoded_specialized_pipelines` instead.
    pub(super) encoded_world_pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    /// Blended stages in display space, keyed like `specialized_pipelines`.
    pub(super) encoded_specialized_pipelines: super::pipelines::SpecializedWorldPipelines,
    pub(super) encoded_no_height_keys: Option<BTreeSet<PipelineKey>>,
    pub(in crate::renderer) encoded_fog_pipelines: BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>,
    pub(in crate::renderer) pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    /// OpenJK-style projected-light redraw. The normal world material pipelines
    /// compile with Legacy dlights disabled; only touched BSP triangles enter
    /// these additive depth-equal pipelines.
    pub(in crate::renderer) legacy_dlight_pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    // OpenJK r_drawfog 1, and r_drawfog 2 local brush fog, redraw the final
    // material result with a dedicated SRC_ALPHA/ONE_MINUS_SRC_ALPHA fog pass.
    // Keyed by the authored material pipeline so the draw loop can switch to
    // the matching cull/depth state without rebuilding a key at runtime.
    pub(in crate::renderer) fog_pass_pipelines: BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>,
    pub(in crate::renderer) reflection_pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    /// Remote camera portals have positive winding; mirrors invert it.
    pub(in crate::renderer) camera_portal_pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    pub(in crate::renderer) camera_portal_fog_pass_pipelines:
        BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>,
    pub(in crate::renderer) reflection_fog_pass_pipelines:
        BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>,
    /// r_fragmentShaderMode 5: base-pass PSOs per material, keyed by the batch's
    /// full key; the value carries the narrowed key the PSO was built with, which
    /// identifies the program for redundant-bind checks. Empty in mode 0, and
    /// without the stages that only draw in display space.
    pub(in crate::renderer) specialized_pipelines: super::pipelines::SpecializedWorldPipelines,
    /// Each `WorldGpu::pso_slot_keys` entry resolved once.
    /// Empty until `WorldGpu::refresh_pso_slots` runs for this variant.
    pub(super) slots: Vec<WorldPipelineSlot>,
    /// The map load left out the reflected-view passes. `activate_world_pipeline_variant`
    /// compiles them in the background; until then no reflected view is drawn.
    pub(in crate::renderer) reflected_views_pending: bool,
    /// The general maps hold the ubershader, which draws each stage until its own
    /// program is in `specialized_pipelines`.
    pub(in crate::renderer) fallback: Option<std::sync::Arc<super::fallback::Fallback>>,
}

/// Which base-pass program is bound: the general one (`None`), a specialized one, or
/// the ubershader (`StageProgram::Ubershader`).
pub(in crate::renderer) type WorldPipelineBinding = (PipelineKey, Option<MaterialFragmentKey>);

#[derive(Clone)]
pub(super) struct WorldPipelineSlot {
    binding: WorldPipelineBinding,
    base: Option<wgpu::RenderPipeline>,
    encoded: Option<wgpu::RenderPipeline>,
}

#[cold]
fn report_missing_pipeline(key: PipelineKey, encoded: bool) {
    static REPORTED: std::sync::Once = std::sync::Once::new();
    REPORTED.call_once(|| eprintln!(
        "[WORLD PSO] no {} pipeline for {key:?}; its stages are not drawn",
        if encoded { "display-space" } else { "base-format" },
    ));
}

impl WorldPipelineVariant {
    /// The PSO a world batch binds in a display-space (`encoded`) or base-format
    /// pass: its specialized program when this variant has one, otherwise the
    /// general one. The binding identifies the program in both encodings. `None`
    /// (logged once) means the variant built no such PSO: skip the draw.
    pub(in crate::renderer) fn pipeline(
        &self,
        batch: &WorldBatch,
        encoded: bool,
    ) -> Option<(WorldPipelineBinding, &wgpu::RenderPipeline)> {
        let (key, fragment_key) = (batch.source.pipeline, batch.fragment_key);
        let (binding, pipeline) = if let Some(slot) = self.slots.get(batch.pso_slot as usize) {
            debug_assert_eq!(slot.binding.0, key, "stale world PSO slot");
            let pipeline = if encoded { &slot.encoded } else { &slot.base };
            (slot.binding, pipeline.as_ref())
        } else {
            (self.lookup_binding(key, fragment_key), self.lookup_pipeline(key, fragment_key, encoded))
        };
        if pipeline.is_none() {
            report_missing_pipeline(key, encoded);
        }
        Some((binding, pipeline?))
    }

    /// The program identity `pipeline` reports for this batch.
    pub(in crate::renderer) fn binding(&self, batch: &WorldBatch) -> WorldPipelineBinding {
        self.slots.get(batch.pso_slot as usize).map_or_else(
            || self.lookup_binding(batch.source.pipeline, batch.fragment_key), |slot| slot.binding)
    }

    /// Whether this batch has a display-space PSO. Without one it draws in the
    /// base format.
    pub(in crate::renderer) fn encodes(&self, batch: &WorldBatch) -> bool {
        match self.slots.get(batch.pso_slot as usize) {
            Some(slot) => slot.encoded.is_some(),
            None => self.lookup_pipeline(batch.source.pipeline, batch.fragment_key, true).is_some(),
        }
    }

    pub(in crate::renderer) fn has_encoded(&self) -> bool {
        !self.encoded_world_pipelines.is_empty() || !self.encoded_specialized_pipelines.is_empty()
    }

    fn lookup_binding(&self, key: PipelineKey, fragment_key: MaterialFragmentKey) -> WorldPipelineBinding {
        let job = (key, fragment_key);
        (key, self.specialized_pipelines.get(&job).or_else(|| self.encoded_specialized_pipelines.get(&job))
            .map(|&(narrowed, _)| narrowed)
            .or_else(|| self.fallback.is_some().then(|| MaterialFragmentKey {
                program: super::programs::StageProgram::Ubershader, ..Default::default()
            })))
    }

    fn lookup_pipeline(
        &self,
        key: PipelineKey,
        fragment_key: MaterialFragmentKey,
        encoded: bool,
    ) -> Option<&wgpu::RenderPipeline> {
        let (specialized, general) = if encoded {
            (&self.encoded_specialized_pipelines, &self.encoded_world_pipelines)
        } else {
            (&self.specialized_pipelines, &self.pipelines)
        };
        specialized.get(&(key, fragment_key)).map(|(_, pipeline)| pipeline).or_else(|| general.get(&key))
    }

    /// Resolve every slot key once.
    pub(in crate::renderer) fn build_slot_pipelines(&mut self, keys: &[(PipelineKey, MaterialFragmentKey)]) {
        self.slots = keys.iter()
            .map(|&(key, fragment_key)| WorldPipelineSlot {
                binding: self.lookup_binding(key, fragment_key),
                base: self.lookup_pipeline(key, fragment_key, false).cloned(),
                encoded: self.lookup_pipeline(key, fragment_key, true).cloned(),
            })
            .collect();
    }
}

pub(in crate::renderer) struct StaticLightGridGpu {
    pub(in crate::renderer) enabled: bool,
    pub(in crate::renderer) external_hdr: bool,
    pub(in crate::renderer) _direction_texture: wgpu::Texture,
    pub(in crate::renderer) direction_view: wgpu::TextureView,
    pub(in crate::renderer) _lighting_texture: wgpu::Texture,
    pub(in crate::renderer) lighting_view: wgpu::TextureView,
    pub(in crate::renderer) _irradiance_volume_texture: wgpu::Texture,
    pub(in crate::renderer) irradiance_volume_view: wgpu::TextureView,
    pub(in crate::renderer) sampler: wgpu::Sampler,
    pub(in crate::renderer) uniform_buffer: wgpu::Buffer,
    pub(in crate::renderer) irradiance_volume_uniform_buffer: wgpu::Buffer,
}

pub(in crate::renderer) struct VoxelProbeGiGpu {
    pub(in crate::renderer) _point_texture: wgpu::Texture,
    pub(in crate::renderer) point_view: wgpu::TextureView,
    pub(in crate::renderer) _area_texture: wgpu::Texture,
    pub(in crate::renderer) area_view: wgpu::TextureView,
    pub(in crate::renderer) uniform_buffer: wgpu::Buffer,
}

pub(in crate::renderer) struct GpuReflectionProbe {
    pub(in crate::renderer) _texture: wgpu::Texture,
    pub(in crate::renderer) view: wgpu::TextureView,
    pub(in crate::renderer) position: [f32; 3],
    pub(in crate::renderer) capture_position: Option<[f32; 3]>,
}

pub(in crate::renderer) struct ReflectionProbeGpuSet {
    pub(in crate::renderer) probes: Vec<GpuReflectionProbe>,
    pub(in crate::renderer) sampler: wgpu::Sampler,
    pub(in crate::renderer) source_count: usize,
    pub(in crate::renderer) capture_pending: bool,
    pub(in crate::renderer) refresh: crate::renderer::reflections::cubemap::ProbeRefresh,
    pub(in crate::renderer) brdf_view: wgpu::TextureView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) enum PlanarReflectorKind {
    Authored,
    Environment,
    Ocean,
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct PlanarReflector {
    pub(in crate::renderer) kind: PlanarReflectorKind,
    pub(in crate::renderer) plane: [f32; 4],
    pub(in crate::renderer) pvs_origin: [f32; 3],
    pub(in crate::renderer) portal_camera: Option<scene::PortalCamera>,
    pub(in crate::renderer) cull: CullMode,
    pub(in crate::renderer) bounds_min: [f32; 3],
    pub(in crate::renderer) bounds_max: [f32; 3],
    pub(in crate::renderer) area: f32,
    pub(in crate::renderer) coarse_batch_index: usize,
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct PlanarReflectionView {
    pub(in crate::renderer) kind: PlanarReflectorKind,
    pub(in crate::renderer) plane: [f32; 4],
    pub(in crate::renderer) view_proj: Mat4,
    pub(in crate::renderer) camera_position: Vec3,
    pub(in crate::renderer) camera_forward: Vec3,
    /// Remote camera uses proper (not reflected) winding and its own clip plane.
    pub(in crate::renderer) camera_portal: bool,
    pub(in crate::renderer) clip_plane: [f32; 4],
    pub(in crate::renderer) cluster: Option<usize>,
    pub(in crate::renderer) coarse_batch_index: usize,
    /// `view_proj` narrowed to the screen rectangle covered by the visible
    /// coplanar reflectors. The reflected camera shares the main camera's clip
    /// space, so geometry outside this rectangle can never be sampled.
    pub(in crate::renderer) cull_view_proj: Mat4,
    /// Unmargined NDC rectangle behind `cull_view_proj`; the mask A/B scissors to it.
    pub(in crate::renderer) ndc_rect: (glam::Vec2, glam::Vec2),
}

/// Visibility of a lake capture: the union of the PVS of every water cluster on
/// the lake's plane that the camera cluster can see.
pub(in crate::renderer) struct LakeReflectionPvs {
    pub(in crate::renderer) camera_cluster: usize,
    pub(in crate::renderer) plane: [f32; 4],
    /// Indices into `WorldGpu::full_batches`, in batch order.
    pub(in crate::renderer) full_batches: Vec<usize>,
    /// Bit per BSP cluster seen from that water.
    pub(in crate::renderer) clusters: Vec<u64>,
}

pub(in crate::renderer) struct PlanarReflectionResources {
    pub(in crate::renderer) _color: wgpu::Texture,
    pub(in crate::renderer) color_views: Vec<wgpu::TextureView>,
    pub(in crate::renderer) _color_array_view: wgpu::TextureView,
    pub(in crate::renderer) _fallback_color: wgpu::Texture,
    pub(in crate::renderer) _depth: wgpu::Texture,
    pub(in crate::renderer) depth_view: wgpu::TextureView,
    pub(in crate::renderer) _sampler: wgpu::Sampler,
    pub(in crate::renderer) uniform_buffer: wgpu::Buffer,
    pub(in crate::renderer) _reflection_pass_uniform_buffer: wgpu::Buffer,
    pub(in crate::renderer) bind_group: wgpu::BindGroup,
    pub(in crate::renderer) reflection_pass_bind_group: wgpu::BindGroup,
    /// `r_planarReflectionMask 2`: depth-only carve of the reflector's screen
    /// polygon. Built only while planar reflections are active.
    pub(in crate::renderer) mask_pipeline: Option<wgpu::RenderPipeline>,
    pub(in crate::renderer) mask_vertex_buffer: wgpu::Buffer,
    pub(in crate::renderer) _width: u32,
    pub(in crate::renderer) _height: u32,
    pub(in crate::renderer) active: bool,
}

/// Runtime state of one inline BSP model whose vertices live in a private
/// (never de-duplicated) region of the world vertex buffer.
pub(in crate::renderer) struct InlineModelGpu {
    /// Cached for the current view cluster/areamask; recompute for a changed pose.
    pub(in crate::renderer) pvs_visible: Option<bool>,
    pub(in crate::renderer) pvs_bounds_dirty: bool,
    pub(in crate::renderer) pvs_area_rejected: bool,
    pub(in crate::renderer) model: u32,
    pub(in crate::renderer) gpu_vertex_start: u32,
    /// Local receiver geometry before stage remaps and GPU index packing.
    pub(in crate::renderer) rain_ranges: Vec<std::ops::Range<usize>>,
    /// Compiled render-space vertices, in GPU order.
    pub(in crate::renderer) base: Vec<GpuVertex>,
    /// Local indices for opaque RT casting. Kept CPU-side only until the user
    /// selects RT Shadows, at which point an immutable mover BLAS is built.
    pub(in crate::renderer) rt_indices: Vec<u32>,
    /// Opaque compiled-pose triangles for this mover's cached AO field
    /// (`r_aoFields`); `None` when it has none or is too large for a field.
    pub(in crate::renderer) ao_field_triangles: Option<crate::renderer::TriangleList>,
    /// Authored alpha-tested stages that have no opaque depth-writing sibling.
    /// These are added to the same mover BLAS as non-opaque geometries.
    pub(in crate::renderer) rt_mask_sources: Vec<RtAlphaMaskSource>,
    pub(in crate::renderer) raster_glass_local: Vec<crate::renderer::lighting::glass_transmission::RasterGlassTriangle>,
    pub(in crate::renderer) coarse_batches: Vec<usize>,
    pub(in crate::renderer) full_batches: Vec<usize>,
    /// Last uploaded pose: `None` = never updated (buffer holds the compiled
    /// pose), `Some(None)` = hidden (not in the snapshot). Portal membership
    /// is carried in each submitted pose, never attached to a BSP model handle.
    pub(in crate::renderer) uploaded: Option<Option<InlineModelInstance>>,
    /// `WorldGpu::inline_pose_revision` when this model last moved, appeared or left.
    pub(in crate::renderer) pose_revision: u64,
}

#[derive(Default)]
pub(in crate::renderer) struct AnimatedBatches {
    /// (FULL set?, index) into coarse_batches / full_batches.
    pub(in crate::renderer) batches: Vec<(bool, usize)>,
    /// (auto4 index, FULL source index) for AUTO batches that mirror an animated FULL batch.
    pub(in crate::renderer) auto4: Vec<(usize, usize)>,
}

impl WorldGpu {
    /// `dynamic_lights[index]` with its lamp-shadow power at the strength the
    /// light is drawn with (see `lighting::glow_estimate::sync_glow_estimates`).
    pub(in crate::renderer) fn lamp_shadow_light(&self, index: usize) -> scene::DynamicLight {
        let mut light = self.dynamic_lights[index];
        if let Some(&gain) = self.lamp_shadow_gains.get(index) { light.shadow_power *= gain; }
        light
    }

    /// Number the distinct `(pipeline, fragment)` keys of every world batch and
    /// rebuild each variant's slot table. Call after batches are created or
    /// their keys change, and after a variant is inserted.
    pub(in crate::renderer) fn refresh_pso_slots(&mut self) {
        use rayon::prelude::*;
        type Key = (PipelineKey, MaterialFragmentKey);
        /// Keys numbered in first-seen order.
        #[derive(Default)]
        struct Numbering {
            slots: std::collections::HashMap<Key, u32, std::hash::BuildHasherDefault<crate::scene::FoldHasher>>,
            keys: Vec<Key>,
        }
        impl Numbering {
            fn slot(&mut self, key: Key) -> u32 {
                *self.slots.entry(key).or_insert_with(|| {
                    self.keys.push(key);
                    (self.keys.len() - 1) as u32
                })
            }
        }
        // AUTO recipes make this 100k+ large batches on big maps. Number each
        // chunk on the rayon pool, then renumber the chunks' keys in order.
        const CHUNK: usize = 1024;
        let mut all = Numbering::default();
        for batches in [&mut self.coarse_batches, &mut self.full_batches, &mut self.auto4_batches] {
            let chunks = batches.par_chunks_mut(CHUNK).map(|chunk| {
                let mut local = Numbering::default();
                for batch in chunk { batch.pso_slot = local.slot((batch.source.pipeline, batch.fragment_key)); }
                local.keys
            }).collect::<Vec<_>>();
            let numbers = chunks.into_iter()
                .map(|keys| keys.into_iter().map(|key| all.slot(key)).collect::<Vec<_>>())
                .collect::<Vec<_>>();
            batches.par_chunks_mut(CHUNK).zip(numbers).for_each(|(chunk, numbers)| {
                for batch in chunk { batch.pso_slot = numbers[batch.pso_slot as usize]; }
            });
        }
        let keys = all.keys;
        for variant in self.pipeline_variants.values_mut() {
            variant.build_slot_pipelines(&keys);
        }
        self.pso_slot_keys = keys;
        let covers_depth = [&self.coarse_batches, &self.full_batches, &self.auto4_batches].into_iter()
            .all(|batches| batches.par_iter().all(|batch| {
                let source = &batch.source;
                !source.pipeline.depth_write || source.pipeline.class == scene::DrawClass::Sky
                    || (source.fog_is_global && source.fog[3] > 0.001 && source.global_fog_post_eligible)
            }));
        self.global_fog_covers_depth = covers_depth;
    }

    /// Every uploaded world batch representation (MINIMAL, FULL and AUTO).
    pub(in crate::renderer) fn all_world_batches(&self) -> impl Iterator<Item = &WorldBatch> {
        self.coarse_batches.iter().chain(&self.full_batches).chain(&self.auto4_batches)
    }
}

pub(in crate::renderer) struct CachedGiReceiver {
    pub id: u64,
    pub view: wgpu::TextureView,
    pub layout: wgpu::Buffer,
}
impl CachedGiReceiver {
    pub(in crate::renderer) fn new(device: &wgpu::Device, neutral: &wgpu::TextureView,
        source: Option<(u64, &wgpu::TextureView, &wgpu::Buffer)>) -> Self {
        use wgpu::util::DeviceExt;
        if let Some((id,view,layout)) = source {
            return Self { id, view:view.clone(), layout:layout.clone() };
        }
        Self { id:0, view:neutral.clone(), layout: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cached World GI neutral layout"), contents: bytemuck::cast_slice(&[0u32;4]), usage: wgpu::BufferUsages::STORAGE,
        }) }
    }
}

pub(in crate::renderer) struct WorldGpu {
    pub(in crate::renderer) reef: Option<super::reef::ReefMap>,
    /// r_seabed's rocks and pebbles, on a map uploaded with an ocean.
    pub(in crate::renderer) seabed_rocks: Option<super::seabed_rocks::SeabedRocks>,
    /// The reef being built for this world after `r_reef` was switched on during play.
    pub(in crate::renderer) reef_live: Option<super::reef::LiveReef>,
    /// The water pools being built for this world after `r_ocean` was switched on during play.
    pub(in crate::renderer) ocean_live: Option<super::ocean_pools::LiveOcean>,
    /// Rend2 tr.hdrLighting is set only by authored HDR lightmaps, not by
    /// promoting an ordinary lightmap into an FP16 GPU texture.
    /// Bit 0: legacy baked color. Bit 1: LDR lightmap samples already UNORM.
    pub(in crate::renderer) pbr_baked_color_flags: u32,
    /// Cube worldsize analogue: power-of-two horizontal static BSP span.
    pub(in crate::renderer) collision_mesh: Option<crate::renderer::collision_world::CollisionGpuMesh>,
    /// Shitter reuses the native BSP geometry and its current PVS selection.
    /// Only this compact draw-argument stream is lazily allocated.
    pub(in crate::renderer) native_grid_draw: Option<crate::renderer::collision_world::NativeGridDraw>,
    pub(in crate::renderer) native_grid_draw_gray: Option<crate::renderer::collision_world::NativeGridDraw>,
    pub(in crate::renderer) shitter_inline_draw: [Option<crate::renderer::collision_world::NativeGridDraw>; 2],
    pub(in crate::renderer) shitter_precomputed_vertices: Option<wgpu::Buffer>,
    pub(in crate::renderer) shitter_precomputed_attempted: bool,
    pub(in crate::renderer) shitter_precomputed_active: bool,
    pub(in crate::renderer) shitter_slope_cache: Option<crate::renderer::collision_world::ShitterSlopeCache>,
    /// Prepared with `MapPrepareOptions::shitter_world`: every drawable batch
    /// is already one gray or orange stand-in, so no slope cache is needed.
    pub(in crate::renderer) shitter_prepared: bool,
    /// Immutable index source retained for material-only AUTO4 recipe rebinding.
    pub(in crate::renderer) remap_index_source: Arc<Vec<u32>>,
    /// Optional map-local RC material table built before decoded texels are released.
    pub(in crate::renderer) rc_static_scene: Option<Arc<crate::renderer::lighting::radiance_cascades::static_scene::StaticScene>>,
    /// True only if capture was skipped on supported hardware, not if it failed.
    pub(in crate::renderer) rc_hit_table_needs_upload: bool,
    /// RC lightmap bake (r_rcMethod 2) layer views per lightmap page, bound in
    /// slot 34 in place of the composed local-light pages while non-empty.
    pub(in crate::renderer) rnm_lightmaps: Vec<GpuImage>,
    /// The bake those views belong to; 0 when none is bound.
    pub(in crate::renderer) rnm_lightmaps_id: u64,
    pub(in crate::renderer) cached_gi: CachedGiReceiver,
    pub(in crate::renderer) cached_gi_neutral: wgpu::TextureView,
    /// Remap-only reuse key; never consulted by frame/draw code.
    pub(in crate::renderer) remap_asset_source: std::path::PathBuf,
    pub(in crate::renderer) remap_asset_hash: u64,
    pub(in crate::renderer) remap_texture_hashes: Vec<u64>,
    /// Count of pristine-map images before remap-only targets were appended.
    pub(in crate::renderer) remap_base_texture_count: usize,
    pub(in crate::renderer) remap_texture_usage: Vec<u8>,
    pub(in crate::renderer) remap_picmip: u32,
    pub(in crate::renderer) remap_compression: u8,
    pub(in crate::renderer) remap_pbr_compression: bool,
    pub(in crate::renderer) remap_scene_format: wgpu::TextureFormat,
    pub(in crate::renderer) remap_msaa_samples: u32,

    pub(in crate::renderer) bsp_model_lod: super::bsp_model_lod::BspModelLod,
    pub(in crate::renderer) patch_lod: super::patch_lod::WorldPatchLod,
    pub(in crate::renderer) vanilla_wakes: crate::ocean::lake_wakes::LakeWakes,
    /// Upward BSP water, grouped by height and the ocean slots that replace it.
    pub(in crate::renderer) vanilla_rain_planes: Vec<(crate::ocean::OceanSurface, crate::ocean::OceanSlotMask)>,
    /// Any batch carries a promoted glass primary stage. Fixed at upload so the
    /// frame path does not scan every batch to decide whether post is needed.
    pub(in crate::renderer) has_glass_primary: bool,
    /// Map-local fast guard for the Force Seeing surface visibility filter.
    pub(in crate::renderer) has_force_sight_surfaces: bool,
    /// Static compiled CONTENTS_WATER/LAVA volumes, for thermal camera medium.
    pub(in crate::renderer) thermal_liquids: Vec<scene::ThermalLiquidVolume>,
    /// Batches whose material has an animMap. Sources and batch sets never
    /// change after upload; filled on first use so the per-frame animation tick
    /// does not walk every batch.
    pub(in crate::renderer) animated_batches: Option<AnimatedBatches>,
    /// Drawn, markable world surfaces shared with saber marks (R_MarkFragments).
    pub(in crate::renderer) mark_surfaces: Option<Arc<jka_assets::bsp::MarkSurfaces>>,
    /// Direct source-.map worlds have no compiled BSP/PVS. They therefore use
    /// conservative per-batch frustum rejection on their 1024-unit spatial batches.
    pub(in crate::renderer) source_map: bool,
    /// Native BSP contents queries at the actual presentation eye.
    pub(in crate::renderer) view_contents_collision: Option<jka_movement::CollisionWorld>,
    pub(in crate::renderer) river_tint_plans: Arc<Vec<jka_river::river_promotion::Plan>>,
    pub(in crate::renderer) source_map_lighting: scene::SourceMapLighting,
    /// Linear average of this map's skybox faces. Cloud ambient is tinted with
    /// it so a desert, sunset or night sky does not leave the clouds lit by the
    /// reference's hardcoded blue.
    pub(in crate::renderer) sky_average: [f32; 3],
    /// The ground the skybox has painted (`skybox_ground_color`): Ponlai's colour under the horizon.
    pub(in crate::renderer) sky_ground: Option<[f32; 3]>,
    /// `misc_skyportal` camera; when present the sky is a second world view.
    pub(in crate::renderer) sky_portal: Option<scene::SkyPortal>,
    /// Representative authored map skybox used by non-sky surfaces that need environment sampling (ocean).
    pub(in crate::renderer) primary_skybox: Option<[usize; 6]>,
    /// Every sky shader draws an outer box (see `sky_outer_box_covers_background`).
    pub(in crate::renderer) sky_covers_background: bool,
    /// Any sky surface, movers included.
    pub(in crate::renderer) has_sky: bool,
    /// Which of the map's waters are sea and which are fresh.
    pub(in crate::renderer) water_bodies: std::sync::Arc<crate::ocean::water_kind::WaterBodies>,
    pub(in crate::renderer) fish_water: Option<std::sync::Arc<crate::ocean::bathymetry::FishWater>>,
    /// The cubemaps the promoted pools reflect (r_waterReflections 5).
    pub(in crate::renderer) water_cubemaps: crate::renderer::reflections::water_cubemaps::WaterCubemaps,
    /// Distinct promoted water planes/footprints; also drives Godot-style spray placement.
    pub(in crate::renderer) ocean_surfaces: Vec<crate::ocean::OceanSurface>,
    /// Conservative authored floor for each promoted surface, in slot order.
    pub(in crate::renderer) ocean_bottoms: Vec<f32>,
    /// Optional content this world was uploaded with.
    pub(in crate::renderer) built: crate::runtime::WorldBuiltFeatures,
    /// All eligible faces (including candidates rejected by the surface cap).
    /// Keys are the same face keys used by the actual promotion pass.
    pub(in crate::renderer) ocean_promotion_decisions: BTreeMap<[u32; 6], OceanPromotionDecision>,
    pub(in crate::renderer) promoted_oceans: Vec<crate::ocean::appearance::PromotedOcean>,
    /// Real outlines of `ocean_surfaces`, by the slot baked into each clipmap.
    pub(in crate::renderer) ocean_masks: Arc<crate::ocean::OceanMasks>,
    /// OFF and ON masks are independent; ON adds only sky-connected geometry.
    pub(in crate::renderer) ocean_base_masks: Arc<crate::ocean::OceanMasks>,
    pub(in crate::renderer) ocean_sky_regions: Vec<Option<crate::ocean::sky_extend::SkyExtension>>,
    /// Fine footprints for exact FULL water pieces, indexed in parallel with
    /// `full_batches`; unioned only when the camera changes BSP cluster.
    pub(in crate::renderer) ocean_pvs_footprints: crate::ocean::OceanPvsFootprints,
    pub(in crate::renderer) inline_models: Vec<InlineModelGpu>,
    pub(in crate::renderer) inline_transform: Option<super::inline_transform::InlineTransformGpu>,
    /// Bumped by every inline-model pose or presence change.
    pub(in crate::renderer) inline_pose_revision: u64,
    pub(in crate::renderer) vertex_buffer: wgpu::Buffer,
    /// Streamed Tesseract HMM relief (r_relief 2); None on a map loaded without it.
    pub(in crate::renderer) hmm: Option<super::hmm::HmmStream>,
    /// Separate, immutable lighting normals. Authored material/caster normals
    /// and CPU/GPU mover transforms never overwrite this static-world stream.
    pub(in crate::renderer) sky_normal_buffer: Option<wgpu::Buffer>,
    pub(in crate::renderer) index_buffer: wgpu::Buffer,
    /// Opaque, static-world index ranges eligible for the ray-query BLAS.
    pub(in crate::renderer) rt_shadow_ranges: Vec<std::ops::Range<u32>>,
    /// Alpha-tested static stages with no opaque depth-writing sibling. They are
    /// stored as compact CPU geometry only until RT Shadows is selected.
    pub(in crate::renderer) rt_shadow_masks: Vec<RtAlphaMaskSource>,
    pub(in crate::renderer) rt_vertex_count: u32,
    /// Coarsest clipmap cell size; the clipmap centre snaps to this lattice.
    pub(in crate::renderer) cull_records_buffer: wgpu::Buffer,
    pub(in crate::renderer) indirect_buffer: wgpu::Buffer,
    /// Hi-Z early-pass draw lists, a third of the buffer per culling side: last
    /// frame's visible occluders, rewritten each frame by `cs_early`.
    pub(in crate::renderer) early_indirect_buffer: wgpu::Buffer,
    pub(in crate::renderer) active_cull_indices_buffer: wgpu::Buffer,
    pub(in crate::renderer) compact_indirect_buffer: wgpu::Buffer,
    /// One count per compact group, then at the very end the three early Hi-Z counts.
    pub(in crate::renderer) compact_count_buffer: wgpu::Buffer,
    /// Planar reflection passes pack their visible compact-group members here
    /// (every slot of one frame, back to back) and draw each group with one
    /// CPU-counted multi-draw.
    pub(in crate::renderer) reflection_compact_indirect_buffer: wgpu::Buffer,
    pub(in crate::renderer) reflection_compact_capacity: u32,
    /// Mover multi-draw arguments: one `inline_indirect_capacity` region for
    /// the main pass, one per planar reflection slot, then the glow replay's.
    pub(in crate::renderer) inline_indirect_buffer: wgpu::Buffer,
    pub(in crate::renderer) inline_indirect_capacity: u32,
    pub(in crate::renderer) inline_group_count: usize,
    pub(in crate::renderer) cull_debug_reason_buffer: wgpu::Buffer,
    pub(in crate::renderer) cull_debug_count_buffer: wgpu::Buffer,
    pub(in crate::renderer) cull_debug_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) cull_record_count: usize,
    pub(in crate::renderer) cull_bind_group: Option<wgpu::BindGroup>,
    pub(in crate::renderer) active_cull_count: u32,
    pub(in crate::renderer) active_selection_key:
        Option<(PvsMode, Option<usize>, Option<[u8; 32]>)>,
    pub(in crate::renderer) compact_groups: Vec<WorldDrawGroup>,
    /// r_mergeTest groups; they share `compact_indirect_buffer`.
    pub(in crate::renderer) merge_test_groups: Vec<WorldDrawGroup>,
    pub(in crate::renderer) light_buffer: wgpu::Buffer,
    pub(in crate::renderer) _cluster_buffer: wgpu::Buffer,
    pub(in crate::renderer) legacy_dlight_surface_id_buffer: wgpu::Buffer,
    pub(in crate::renderer) legacy_dlight_surface_mask_buffer: wgpu::Buffer,
    /// Legacy dlight lit-surface lists: mask mirror and this frame's draws.
    pub(in crate::renderer) legacy_dlight:
        crate::renderer::lighting::legacy_dlight_lists::LegacyDlightLists,
    /// CPU copy used only by the Trace/surface-inspector diagnostic.
    pub(in crate::renderer) legacy_dlight_triangle_surfaces: Vec<u32>,
    pub(in crate::renderer) legacy_dlight_surfaces: Vec<scene::LegacyDlightSurface>,
    pub(in crate::renderer) dynamic_lights: Vec<scene::DynamicLight>,
    pub(in crate::renderer) runtime_light_count: usize,
    pub(in crate::renderer) static_bake_sources: Vec<(usize, scene::DynamicLight)>,
    /// Per-light shadow sources with authored emitters disabled / enabled.
    pub(in crate::renderer) shadow_source_masks: Vec<[u32; 2]>,
    /// Real-time emitter pieces of merged area fixtures, by `dynamic_lights`
    /// index: `[x, y, z, area fraction]` (scene::lighting::fixture_pieces).
    pub(in crate::renderer) lamp_pieces: std::collections::HashMap<usize, scene::LampShape>,
    /// r_glowLightEstimate 2 (lightgrid fit) gains by `dynamic_lights` index.
    pub(in crate::renderer) glow_grid_gains: std::collections::HashMap<usize, f32>,
    /// r_glowLightEstimate 3 (lightmap fit) background job and its gains.
    pub(in crate::renderer) glow_fit: crate::renderer::lighting::glow_estimate::GlowFit,
    /// Lamp-shadow power gain by `dynamic_lights` index (strength step times
    /// glow estimate), for shadow selection and capsule shadows; empty = 1.
    pub(in crate::renderer) lamp_shadow_gains: Vec<f32>,
    /// (sources, strengths, estimate mode, fit generation) of `lamp_shadow_gains`.
    pub(in crate::renderer) lamp_shadow_gains_key: Option<(u32, [u8; 4], u8, u32)>,
    /// BSP clusters each `dynamic_lights` entry's influence box touches
    /// (None = unknown, fail open). A light none of whose clusters is in the
    /// camera's PVS cannot reach a visible surface; upload_light_buffer
    /// removes it from the cluster lists.
    pub(in crate::renderer) light_clusters: Vec<Option<Vec<usize>>>,
    /// Camera cluster the light buffer was last uploaded for.
    pub(in crate::renderer) light_pvs_cluster: std::cell::Cell<Option<Option<usize>>>,
    /// Static physical-fixture identity for every source (32-unit grouping).
    /// Source lighting is still independent; at most one group member gets
    /// a local-shadow cubemap slot.
    pub(in crate::renderer) lamp_shadow_group_by_light: Vec<usize>,
    /// Count MST_FLARE surfaces even when malformed colors/positions prevent promotion.
    pub(in crate::renderer) compiled_world_flare_count: usize,
    pub(in crate::renderer) cluster_compute_bind_group: wgpu::BindGroup,
    pub(in crate::renderer) lighting_bind_group: wgpu::BindGroup,
    /// Static BSP AO atlas (group 2 bindings 18/19); neutral until baked.
    pub(in crate::renderer) static_ao_atlas: crate::renderer::static_ao::atlas_gpu::StaticAoAtlasGpu,
    pub(in crate::renderer) _static_light_grid: StaticLightGridGpu,
    /// CPU copy retained only for classic dynamic-entity lightgrid sampling.
    pub(in crate::renderer) entity_light_grid: Option<scene::ClassicEntityLightGrid>,
    /// The light volume's texels and intensity while the map's sun is unknown (`sync_detected_entity_sun`).
    pub(in crate::renderer) unsunned_irradiance: Option<(Vec<u8>, f32)>,
    pub(in crate::renderer) voxel_probe_gi: VoxelProbeGiGpu,
    pub(in crate::renderer) reflection_probes: ReflectionProbeGpuSet,
    pub(in crate::renderer) froxel_bind_group: Option<wgpu::BindGroup>,
    pub(in crate::renderer) light_count: u32,
    /// Some stage has a height map, so parallax has work to do.
    pub(in crate::renderer) has_height_maps: bool,
    pub(in crate::renderer) local_shadows: LocalShadowResources,
    pub(in crate::renderer) glass_texture_names: Vec<String>,
    pub(in crate::renderer) raster_glass_static: Vec<crate::renderer::lighting::glass_transmission::RasterGlassTriangle>,
    pub(in crate::renderer) raster_glass_dynamic: Vec<crate::renderer::lighting::glass_transmission::RasterGlassTriangle>,
    pub(in crate::renderer) sun: Option<DirectionalSun>,
    /// q3map2 sky surfacelight as uniform sky radiance (scene::authored_sky_light).
    pub(in crate::renderer) authored_sky_light: Option<[f32; 3]>,
    /// Non-sky q3map2 surfacelight radiance per BSP shader index (RC emission).
    pub(in crate::renderer) authored_surface_emission: Vec<Option<[f32; 3]>>,
    /// Direct irradiance measured from paired sunlit/shadowed BSP surfaces.
    pub(in crate::renderer) baked_sun_radiance: Option<[f32; 3]>,
    pub(in crate::renderer) sun_bake: crate::renderer::lighting::sun_bake::SunBake,
    pub(in crate::renderer) baked_sun_encoding: Option<scene::BakedSunEncoding>,
    pub(in crate::renderer) baked_sun_cache: Option<crate::renderer::lighting::baked_sun_cache::LightmapCache>,
    pub(in crate::renderer) static_sun: crate::renderer::lighting::lightmap_sun::StaticSun,
    pub(in crate::renderer) grass: Option<GrassMapGpu>,
    pub(in crate::renderer) surface_sprite_effects: Vec<SurfaceSpriteEffectGpu>,
    /// Map-load instances for vegetation surfaceSprites (r_surfaceSpritesGpu).
    pub(in crate::renderer) surface_sprite_resident: Option<crate::renderer::environment::surface_sprites::ResidentSurfaceSprites>,
    pub(in crate::renderer) active_pipeline_variant: WorldShaderVariantKey,
    pub(in crate::renderer) pipeline_variants:
        BTreeMap<WorldShaderVariantKey, WorldPipelineVariant>,
    /// Distinct `(pipeline, fragment)` keys; `WorldBatch::pso_slot` indexes it.
    pub(in crate::renderer) pso_slot_keys: Vec<(PipelineKey, MaterialFragmentKey)>,
    /// Every depth-writing world surface takes BSP global fog, so the scene depth
    /// alone says what to fog. Sky does not count: it is drawn at the far plane.
    pub(in crate::renderer) global_fog_covers_depth: bool,
    pub(in crate::renderer) fast_pipelines: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    pub(in crate::renderer) complexity_pipelines: BTreeMap<WorldShaderVariantKey, BTreeMap<PipelineKey, wgpu::RenderPipeline>>,
    pub(in crate::renderer) planar_reflectors: Vec<PlanarReflector>,
    /// Original material/lightmap-first batches. OFF draws all of these; MINIMAL
    /// applies conservative PVS visibility to them.
    pub(in crate::renderer) coarse_batches: Vec<WorldBatch>,
    /// Exact PVS-signature sub-batches referencing subranges of the same vertex buffer.
    pub(in crate::renderer) full_batches: Vec<WorldBatch>,
    pub(in crate::renderer) visibility: Option<jka_assets::bsp::Visibility>,
    pub(in crate::renderer) inline_pvs: crate::renderer::visibility::pvs::InlinePvsSelection,
    pub(in crate::renderer) coarse_visible_batches_by_cluster: Vec<Vec<usize>>,
    pub(in crate::renderer) full_visible_batches_by_cluster: Vec<Vec<usize>>,
    /// Exact BSP PVS sky admission; rebuilt on map upload and R_RemapShader.
    pub(in crate::renderer) sky_reachable_by_cluster: Vec<bool>,
    /// AUTO representation. `[0, auto4_variant_base)` is a shallow alias of
    /// `full_batches` (same indices, cull records and compaction groups, used
    /// as the exact cold fallback); `[auto4_variant_base, ..)` holds one batch
    /// per collapsed recipe (visible FULL pieces of one MINIMAL batch).
    pub(in crate::renderer) auto4_batches: Vec<WorldBatch>,
    pub(in crate::renderer) auto4_plan_refs: Vec<Vec<PreparedPortalPlanBatchRef>>,
    pub(in crate::renderer) auto4_plan_by_cluster: Vec<usize>,
    pub(in crate::renderer) auto4_variant_members: Vec<Vec<usize>>,
    pub(in crate::renderer) auto4_variant_geometry: Vec<usize>,
    pub(in crate::renderer) auto4_variant_area_mixed: Vec<bool>,
    pub(in crate::renderer) auto4_geometry_members: Vec<Vec<usize>>,
    pub(in crate::renderer) auto4_geometry_variants: Vec<Vec<usize>>,
    pub(in crate::renderer) auto4_variant_base: usize,
    /// FULL pieces drawn in every cluster: pieces appended after the plan was
    /// built (no PVS) followed by the inline mover tail.
    pub(in crate::renderer) auto4_always_start: usize,
    pub(in crate::renderer) auto4_active_plan: Vec<usize>,
    pub(in crate::renderer) auto4_inline_start: usize,
    pub(in crate::renderer) auto4_inline_full_start: usize,
    pub(in crate::renderer) auto4_collapse_cache: Auto4CollapseCache,
    pub(in crate::renderer) coarse_all_batches: Vec<usize>,
    /// OFF/invalid-cluster fallback for the sky-portal camera. Its draw path
    /// must use FULL geometry rather than reintroducing whole-map sky unions.
    pub(in crate::renderer) full_all_batches: Vec<usize>,
    pub(in crate::renderer) last_cluster: Option<Option<usize>>,
    /// (camera cluster, bit per ocean slot whose original water faces that
    /// cluster can see). Gates the sky-extension ocean; see
    /// `Renderer::refresh_ocean_extension_gate`.
    pub(in crate::renderer) ocean_gate_cache: Option<(usize, crate::ocean::OceanSlotMask)>,
    /// What the lake's planar capture draws from the current camera cluster; see
    /// `refresh_lake_reflection_pvs`. One entry, dropped when batches are rebuilt.
    pub(in crate::renderer) lake_reflection_pvs: Option<LakeReflectionPvs>,
    pub(in crate::renderer) textures: Vec<GpuImage>,
    pub(in crate::renderer) footprint_mark_textures: [Option<usize>; 2],
    pub(in crate::renderer) lightmaps: Vec<GpuImage>,
    pub(in crate::renderer) deluxemaps: Vec<GpuImage>,
    pub(in crate::renderer) lightmap_base_data: Arc<Vec<TextureData>>,
    /// Only the main BSP's pages participate in static sun reconstruction.
    pub(in crate::renderer) baked_sun_lightmap_count: usize,
    pub(in crate::renderer) static_ao_source: Option<StaticAoWorldSource>,
    pub(in crate::renderer) static_ao_source_to_gpu: Vec<u32>,
    pub(in crate::renderer) static_ao_gpu_vertices: Vec<GpuVertex>,
    pub(in crate::renderer) texture_clamp: Vec<bool>,
    /// AUTO detail image index keyed by the already-bound base texture index.
    /// This keeps detail selection packing-neutral: batches that can share a draw
    /// already require the same base texture, so they necessarily resolve the
    /// same detail image. Conflicting MATERIAL_* uses collapse to generic.
    pub(in crate::renderer) detail_texture_by_base: Vec<u8>,
    pub(in crate::renderer) material_debug: scene::MaterialDebugInfo,
    pub(in crate::renderer) inspector_vertices: crate::renderer::diagnostics::inspector::InspectorVertices,
    pub(in crate::renderer) inspector_textures: Vec<InspectorTextureMeta>,
    pub(in crate::renderer) inspector_lightmaps: Vec<InspectorTextureMeta>,
    /// Dense replacement geometry is generated only near the latest verified
    /// snow contact. The source list retains the original (coarse) BSP snow
    /// triangles so the rest of the map never becomes a high-density mesh.
    pub(in crate::renderer) snow_shell: SnowShellGpu,
    /// The raised snow's triangles, for the grid that stands for them near the player.
    pub(in crate::renderer) deep_snow_ground: Arc<crate::renderer::deep_snow::MapGround>,
    /// Ground that only has deep snow while it snows: its vertices with and without.
    pub(in crate::renderer) deep_snow_weather: Vec<crate::renderer::deep_snow::WeatherVertices>,
    /// r_lavaPromotion source sheets (empty on maps without lava).
    pub(in crate::renderer) lava_faces: Arc<[crate::renderer::ninja_lava::LavaFace]>,
    /// Open-air mask over `lava_faces` (empty on maps without lava).
    pub(in crate::renderer) lava_exposure: Arc<crate::renderer::ninja_lava::exposure::LavaExposure>,
    pub(in crate::renderer) slime_faces: Arc<[crate::renderer::ninja_lava::LavaFace]>,
    pub(in crate::renderer) slime_exposure: Arc<crate::renderer::ninja_lava::exposure::LavaExposure>,
}

// Lightmap-space AO should emphasize true contact/corner occlusion. A small
// render-triangle bias keeps the bake close enough to catch wall/ceiling seams
// without the broad "dirty room" look of the earlier 512u-heavy blend.
pub(in crate::renderer) const STATIC_AO_LIGHTMAP_BIAS: f32 = 0.75;

pub(in crate::renderer) const STATIC_AO_VERTEX_BIAS: f32 = 2.0;

/// Occlusion radius of the baked AO: the fraction of the hemisphere's solid
/// angle blocked by geometry within this distance (uniformly weighted GT-VBAO
/// quantity). Not the live pass's nominal 96: ssao_temporal clamps its radius
/// to 96 *pixels*, about view distance / 10 world units at 1440p, so at play
/// distances it is a contact-scale AO. 24 matched its crease depth on mp/ffa3
/// (2026-12-08); 96 darkened whole walls the live pass leaves untouched.
pub(in crate::renderer) const STATIC_AO_RADIUS: f32 = 24.0;

pub(in crate::renderer) const STATIC_AO_BVH_LEAF_TRIANGLES: usize = 8;

pub(in crate::renderer) const STATIC_AO_ADAPTIVE_MAX_VISIBILITY_RANGE: u8 = 12;

pub(in crate::renderer) const STATIC_AO_ADAPTIVE_MAX_CENTER_ERROR: u8 = 8;

pub(in crate::renderer) const STATIC_AO_ADAPTIVE_MIN_NORMAL_DOT: f32 = 0.995;
