//! Environment water.
use crate::renderer::{PvsMode, Renderer};

impl Renderer {
    pub(in crate::renderer) fn set_grass_enabled(&mut self, enabled: bool) {
        self.grass_enabled = enabled;
    }

    pub(in crate::renderer) fn set_grass_precompute(&mut self, enabled: bool) {
        self.grass_precompute_enabled = enabled;
    }

    pub(in crate::renderer) fn set_grass_mid_lod(&mut self, enabled: bool) {
        self.grass_mid_lod_enabled = enabled;
    }

    pub(in crate::renderer) fn set_grass_front_to_back(&mut self, enabled: bool) {
        self.grass_front_to_back_enabled = enabled;
    }

    /// r_ocean is on and this map has water it promotes. A dry map must not
    /// pay for the setting: nothing there draws or simulates an ocean.
    pub(in crate::renderer) fn ocean_in_world(&self) -> bool {
        self.ocean_enabled && self.world.as_ref().is_some_and(|world| !world.ocean_surfaces.is_empty())
    }

    /// Desired promotion becomes effective only with a loaded world and
    /// compatible surface resources. Presentation uniforms use the same decision.
    pub(in crate::renderer) fn ocean_render_ready(&self) -> bool {
        self.ocean_enabled && self.world.is_some()
            && self.ocean.as_ref().is_some_and(|ocean| ocean.native_surface_ready(
                (self.targets.render_size.0, self.targets.render_size.1, self.msaa_samples, self.scene_format())))
    }

    /// Why the selected water renderer is or is not on screen, for the menu.
    pub(in crate::renderer) fn water_surface_status(&self) -> crate::runtime::WaterSurfaceStatus {
        use crate::runtime::WaterSurfaceStatus as Status;
        let Some(world) = self.world.as_ref().filter(|_| self.ocean_enabled) else { return Status::Off; };
        if !world.built.ocean {
            return if world.ocean_live.is_some() { Status::Preparing } else { Status::Off };
        }
        if world.ocean_surfaces.is_empty() { return Status::NoWater; }
        if self.ocean.as_ref().is_some_and(|ocean| ocean.native_surface_unavailable()) { return Status::Failed; }
        if self.ocean_render_ready() { Status::Ready } else { Status::Compiling }
    }

    /// Lakes and the Tidewater ocean's shimmer sample the Source normal. Decoded only once one is
    /// selected; startup never reads it.
    fn assign_source_water_normal(&mut self) {
        if self.ocean.is_none() { return; }
        let view = if self.ocean_settings.backend == 3
            || (self.ocean_settings.backend == 4 && (self.ocean_settings.tidewater.shimmer > 0.0 || self.ocean_settings.lake_pools != 0)) {
            self.source_water_normal_view()
        } else {
            self.source_water_normal.clone().flatten()
        };
        if let Some(ocean) = &mut self.ocean { ocean.set_source_water_normal(view); }
    }

    /// Live A/B toggle. Source masks never change.
    pub(in crate::renderer) fn set_ocean_sky_extend(&mut self, mode: u8) {
        let enabled = mode > 0;
        let infinite = mode >= 2;
        if self.ocean_sky_extend == enabled && self.ocean_sky_infinite == infinite { return; }
        self.ocean_sky_extend = enabled;
        self.ocean_sky_infinite = infinite;
        // Reprime visibility so the first newly exposed ocean frame cannot
        // inherit the old no-water occlusion/capture decision.
        self.ocean_visibility.primed = false;
        self.ocean_hidden_time = 0.0;
        eprintln!("OCEAN SKY: mode {mode} (0 original, 1 geometric, 2 geometric + analytic far)");
    }

    pub(in crate::renderer) fn set_ocean_sky_fill(&mut self, everywhere: bool) {
        if self.ocean_sky_fill == everywhere { return; }
        self.ocean_sky_fill = everywhere;
        self.ocean_visibility.primed = false;
        self.ocean_hidden_time = 0.0;
    }

    /// A pool's continuation under the sky as r_oceanSkyFill fills it. One rule
    /// for every water type and everything that asks where the water is.
    pub(in crate::renderer) fn ocean_sky_region(
        &self, region: crate::ocean::sky_extend::SkyExtension,
    ) -> crate::ocean::sky_extend::SkyExtension {
        if self.ocean_sky_fill { region.filled() } else { region }
    }

    /// Whether the sky-extension ocean (mesh, analytic far plane, optics, fog,
    /// submerged classification) is active for `slot` from the current camera.
    pub(in crate::renderer) fn ocean_extension_active(&self, slot: usize) -> bool {
        self.ocean_sky_extend && slot < crate::ocean::OCEAN_MAX_SURFACES && self.ocean_extension_mask >> slot & 1 != 0
    }

    /// The extension only exists where the camera's PVS can see the pool's
    /// original water faces. Outside the map (no cluster), in a room that
    /// cannot see the water, or inside the skybox region it is off. With PVS
    /// off, or a map without compiled visibility, nothing can be gated.
    pub(in crate::renderer) fn refresh_ocean_extension_gate(&mut self, camera: [f32; 3], ocean_rendered: bool) {
        let pvs_off = matches!(self.pvs_mode, PvsMode::Off);
        let Some(world) = self.world.as_mut().filter(|_| ocean_rendered) else {
            self.ocean_extension_mask = 0;
            return;
        };
        let mut all: crate::ocean::OceanSlotMask = 0;
        for (slot, region) in world.ocean_sky_regions.iter().enumerate().take(crate::ocean::OCEAN_MAX_SURFACES) {
            if region.is_some() {
                all |= 1 << slot;
            }
        }
        let Some(visibility) = world.visibility.as_ref().filter(|_| !pvs_off && all != 0) else {
            self.ocean_extension_mask = all;
            return;
        };
        let Some(cluster) = visibility.cluster_at(crate::scene::jka_position(camera)) else {
            self.ocean_extension_mask = 0;
            return;
        };
        if let Some((cached, mask)) = world.ocean_gate_cache {
            if cached == cluster {
                self.ocean_extension_mask = mask;
                return;
            }
        }
        let batches = if world.full_batches.is_empty() { &world.coarse_batches } else { &world.full_batches };
        let (word, bit) = (cluster / 64, cluster % 64);
        let mut mask: crate::ocean::OceanSlotMask = 0;
        for batch in batches {
            let Some(pool) = batch.ocean_pool.filter(|pool| usize::from(*pool) < crate::ocean::OCEAN_MAX_SURFACES) else { continue; };
            let signature = &batch.source.pvs_signature;
            if signature.is_empty() || signature.get(word).is_none_or(|value| *value & (1_u64 << bit) != 0) {
                mask |= 1 << pool;
            }
        }
        let mask = mask & all;
        world.ocean_gate_cache = Some((cluster, mask));
        self.ocean_extension_mask = mask;
    }

    /// Keeps each promoted pool's camera-following centre and reach in step with
    /// its live amplitude, the camera distance and the sky continuation gate.
    pub(in crate::renderer) fn update_promoted_ocean_clipmap_lod(&mut self, camera: [f32; 3]) {
        if !self.ocean_enabled {
            return;
        }
        // The caller refreshes water classification first.
        let cull_radius = self.world.as_ref().and_then(|world| {
            crate::ocean::optics::submerged_cull_radius(
                camera,
                &self.water_boxes,
                world.ocean_masks.as_ref(),
                self.ocean_settings.underwater_cull_distance_for_medium(self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_medium_ready())),
                self.eye_wave_offset,
            )
        });
        let Some(world) = self.world.as_ref() else { return; };
        if world.promoted_oceans.is_empty() {
            return;
        }
        // Sky continuation never modifies the original outline or mask.
        let masks = &world.ocean_base_masks;
        let snap = crate::ocean::PROMOTED_CENTRE_SNAP_UNITS;
        let mut live_centres = [None; crate::ocean::OCEAN_MAX_SURFACES];
        let mut live_radii = [None; crate::ocean::OCEAN_MAX_SURFACES];
        for descriptor in &world.promoted_oceans {
            let slot = descriptor.index;
            if slot >= crate::ocean::OCEAN_MAX_SURFACES { continue; }
            let amplitude = descriptor.heuristic.amplitude.max(crate::ocean::appearance::MIN_PROMOTED_AMPLITUDE);
            let half_cells = crate::ocean::promoted_clipmap_half_cells(amplitude);
            let extension = self.ocean_sky_extend
                && self.ocean_extension_mask >> slot & 1 != 0
                && world.ocean_sky_regions[slot].is_some();
            let surface = descriptor.surface;
            let layout = crate::ocean::PromotedClipmapLayout::new(if extension { f32::INFINITY } else {
                (surface.maximum[0]-surface.minimum[0])
                    .max(surface.maximum[1]-surface.minimum[1])
            });
            // The sky-connected area follows the viewer horizontally;
            // only ALTITUDE determines the minimum visible wave-detail LOD.
            let distance = if extension { (camera[1]-surface.plane_height).abs() }
                else { crate::ocean::promoted_footprint_distance(camera, surface, masks, slot) };
            let minimum_level = layout.minimum_level_for_distance(half_cells, distance);
            let outer_spacing = layout.outer_spacing_for_half_cells(half_cells);
            let centre = if extension {
                let outer = outer_spacing.max(1.0);
                [0, 2].map(|axis| ((camera[axis] / snap).round() * snap / outer).round() * outer)
            } else {
                crate::ocean::promoted_footprint_clipmap_centre(
                    camera, surface, snap, outer_spacing, masks, slot)
            };
            // Outer rings that start beyond the submerged cull radius are invisible.
            let level_limit = cull_radius.map_or(u32::MAX, |radius| {
                let offset = (camera[0] - centre[0]).hypot(camera[2] - centre[1]);
                layout.levels_within(half_cells, offset, radius)
            });
            live_centres[slot] = centre.iter().all(|v| v.is_finite()).then_some(centre);
            live_radii[slot] = extension.then(|| {
                layout.coverage_radius_for_limit(half_cells, minimum_level, level_limit)
            });
        }
        if let Some(ocean) = self.ocean.as_mut() {
            ocean.set_promoted_clipmap_centres(live_centres, live_radii);
        }
    }

    pub(in crate::renderer) fn source_water_normal_view(&mut self) -> Option<wgpu::TextureView> {
        if self.source_water_normal.is_none() {
            self.source_water_normal = Some(load_source_water_normal(
                &self.device,
                &self.queue,
                &self.base,
                self.detail_texture_game.as_deref(),
            ));
        }
        self.source_water_normal.clone().flatten()
    }

    pub(in crate::renderer) fn set_ocean_settings(
        &mut self,
        settings: crate::ocean::OceanSettings,
    ) {
        let mut sanitized = settings.sanitize();
        self.ocean_backend_asked = sanitized.backend;
        (sanitized.backend, sanitized.lake_pools) = self.water_for_map();
        self.river_interaction = (sanitized.interaction, sanitized.interaction_strength);
        let mut settings = sanitized.resolved_for_gpu();
        let had_water_planar = self.water_planar().map(|on| on.then_some(self.ocean_settings.reflections.resolution));
        // Atmospheric wind is renderer-global. Ocean-specific settings may
        // arrive through their legacy API, but they cannot fork the wind field.
        settings.wind = self.weather_wind;
        // Tidewater uses the first real published map ocean. Never infer authorship from default values.
        settings.tidewater_authored = if settings.backend == 4 {
            self.authored_ocean_definitions.first().map(|o| o.waves.sanitize())
        } else { None };
        let recreate = self
            .ocean
            .as_ref()
            .is_some_and(|ocean| ocean.backend() != settings.backend);
        self.ocean_settings = settings;
        if self.ocean_enabled {
            if recreate {
                let mut ocean = crate::ocean::OceanGpu::new(
                    &self.device,
                    &self.ocean_layout,
                    self.ocean_settings,
                    &self.lake_normal,
                );
                ocean.set_enabled(&self.queue, true);
                ocean.set_sailing_sea(self.sailing_sea.as_ref());
                self.ocean = Some(ocean);
            } else if let Some(ocean) = &mut self.ocean {
                ocean.set_settings(&self.queue, self.ocean_settings);
            }
            self.assign_source_water_normal();
        }
        let descriptors = self.authored_ocean_definitions.clone();
        self.set_authored_oceans(descriptors);
        if had_water_planar != self.water_planar().map(|on| on.then_some(self.ocean_settings.reflections.resolution)) {
            self.rebuild_planar_reflection_resources();
            self.rebuild_frame_plan();
            self.activate_world_pipeline_variant();
        }
    }

    /// The renderer of this map's waters for the one asked for, and the pools that lakes draw beside Tidewater's sea.
    /// Tidewater draws only the sea: a map without one gets the lakes alone, and never runs the FFT.
    fn water_for_map(&self) -> (u8, crate::ocean::OceanSlotMask) {
        use crate::ocean::water_kind::WaterKind;
        let asked = self.ocean_backend_asked;
        let pools = self.world.as_ref().map_or(&[][..], |world| world.promoted_oceans.as_slice());
        if asked != 4 || pools.is_empty() { return (asked, 0); }
        let lakes = pools.iter().filter(|pool| pool.kind == WaterKind::Fresh && pool.index < crate::ocean::OCEAN_MAX_SURFACES)
            .fold(0, |mask, pool| mask | 1 << pool.index);
        if pools.iter().any(|pool| pool.kind == WaterKind::Salt) { (4, lakes) } else { (3, 0) }
    }

    /// The water settings as they were asked for, before this map's waters chose among the renderers.
    pub(in crate::renderer) fn asked_ocean_settings(&self) -> crate::ocean::OceanSettings {
        let mut settings = crate::ocean::OceanSettings { backend: self.ocean_backend_asked, ..self.ocean_settings };
        // `resolved_for_gpu` halves it for the lakes alone.
        settings.optics.transparency = crate::ocean::optics::Settings::default().transparency;
        settings
    }

    /// Call when the promoted pools change, before `ensure_ocean`.
    pub(in crate::renderer) fn sync_water_kinds(&mut self) {
        if self.water_for_map() != (self.ocean_settings.backend, self.ocean_settings.lake_pools) {
            self.set_ocean_settings(self.asked_ocean_settings());
        }
    }

    pub(in crate::renderer) fn set_sailing_sea(
        &mut self,
        sea: Option<std::sync::Arc<jka_movement::SailingSea>>,
    ) {
        self.sailing_sea = sea;
        if let Some(ocean) = &mut self.ocean {
            ocean.set_sailing_sea(self.sailing_sea.as_ref());
        }
    }

    pub(in crate::renderer) fn set_authored_oceans(
        &mut self,
        descriptors: Vec<crate::ocean::authoring::AuthoredOcean>,
    ) {
        self.authored_ocean_definitions = descriptors.clone();
        if self.ocean_settings.backend == 4 {
            // Map load/unload, network edits and preview changes all arrive
            // here, including when no SetOceanSettings command is sent.
            let authored = descriptors.first().map(|o| o.waves.sanitize());
            if self.ocean_settings.tidewater_authored != authored {
                self.ocean_settings.tidewater_authored = authored;
                if self.ocean_enabled {
                    if let Some(ocean) = &mut self.ocean {
                        ocean.set_settings(&self.queue, self.ocean_settings);
                    }
                }
            }
        }
    }

    /// Creates the ocean for a world with promoted water. Without such water nothing
    /// draws or simulates it, so a map without an ocean never compiles or allocates one.
    pub(in crate::renderer) fn ensure_ocean(&mut self) {
        if !self.ocean_enabled || self.ocean.is_some()
            || self.world.as_ref().is_none_or(|world| world.ocean_surfaces.is_empty())
        {
            return;
        }
        let mut ocean = crate::ocean::OceanGpu::new(
            &self.device,
            &self.ocean_layout,
            self.ocean_settings,
            &self.lake_normal,
        );
        ocean.set_enabled(&self.queue, true);
        ocean.set_sailing_sea(self.sailing_sea.as_ref());
        self.ocean = Some(ocean);
        // Settings arrived while there was no ocean to give them to.
        self.assign_source_water_normal();
    }

    /// Starts the promoted water's pipelines ahead of the frame that draws it.
    pub(in crate::renderer) fn request_ocean_pipelines(&mut self) {
        let water = self.world.as_ref().filter(|world| self.ocean_enabled && !world.ocean_surfaces.is_empty());
        if let (Some(ocean), Some(_)) = (self.ocean.as_ref(), water) {
            let ((format, samples), (width, height)) = (self.scene_target(), self.targets.render_size);
            ocean.request_pipelines(&mut self.pipeline_jobs, &self.device, &self.queue,
                (width.max(1), height.max(1), samples, format));
            self.scene_sky.request(&mut self.pipeline_jobs, &self.device);
        }
    }

    /// The loaded map's shore bed, for the coast effects.
    pub(in crate::renderer) fn set_shore_source(&mut self, source: Option<std::sync::Arc<crate::ocean::coast_bed::Source>>) {
        self.upstream_shore_source = source;
    }

    pub(in crate::renderer) fn set_ocean_enabled(&mut self, enabled: bool) {
        if self.ocean_enabled == enabled {
            return;
        }
        self.ocean_enabled = enabled;
        self.set_authored_oceans(self.authored_ocean_definitions.clone());
        if enabled {
            self.ensure_ocean();
        } else {
            // Release the simulation's textures and buffers when stock JKA water is selected.
            if let Some(ocean) = self.ocean.take() { ocean.release(&mut self.pipeline_jobs); }
            self.ocean_optics = crate::ocean::optics::Resources::new(
                &self.device,
                &self.ocean_optics_layout,
                &self.ocean_layout,
                (1, 1, self.msaa_samples, self.scene_format()),
            );
        }
        self.rebuild_planar_reflection_resources();
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
    }
}

pub(in crate::renderer) use crate::ocean::surfaces::{ocean_surface_key, is_upward_water_face};
#[cfg(test)]
pub(in crate::renderer) use crate::ocean::surfaces::water_surface_extent;

/// Ground-truth "is any ocean on screen" from the GPU.
///
/// Every CPU-side answer to that question was wrong on real maps: a promoted
/// surface's bounding box routinely surrounds the camera, so a frustum test
/// reports "visible" while the clipmap rasterizes almost nothing (measured:
/// `ocean_surface` at 0.04ms with `reject_frustum=0`). The shape mask and world
/// occluders only discard later, in the fragment stage, where no CPU test can
/// see them. An occlusion query counts the water samples that actually survived
/// depth, which is exactly the question, and it costs one query per frame.
///
/// The answer necessarily lags by a frame or two. Consumers must therefore be
/// things that tolerate stale visibility: freezing a simulation nobody is
/// looking at, and skipping a capture nobody is sampling.
pub(in crate::renderer) struct OceanVisibilitySlot {
    readback_buffer: wgpu::Buffer,
    pending: Option<crate::renderer::Receiver<Result<(), wgpu::BufferAsyncError>>>,
}

pub(in crate::renderer) struct OceanVisibility {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    slots: Vec<OceanVisibilitySlot>,
    current: Option<usize>,
    encoded: bool,
    /// Samples that passed depth in the most recently read-back ocean pass.
    pub(in crate::renderer) latest_samples: u64,
    /// No readback has completed yet. Until one does, callers must assume the
    /// ocean is visible, or the first frames on a map would skip work wrongly.
    pub(in crate::renderer) primed: bool,
}

const OCEAN_VISIBILITY_SLOTS: usize = 3;
const OCEAN_VISIBILITY_STRIDE: usize = 256;

impl OceanVisibility {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        Self {
            query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("JKA occlusion"),
                ty: wgpu::QueryType::Occlusion,
                count: OCEAN_VISIBILITY_SLOTS as u32,
            }),
            resolve_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA occlusion resolve"),
                // wgpu requires a 256-byte aligned destination offset for
                // resolve_query_set, so each slot gets its own aligned stride
                // even though a single occlusion result is 8 bytes.
                size: (OCEAN_VISIBILITY_SLOTS * OCEAN_VISIBILITY_STRIDE) as u64,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            slots: (0..OCEAN_VISIBILITY_SLOTS)
                .map(|_| OceanVisibilitySlot {
                    readback_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("JKA occlusion readback"),
                        size: 8,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    }),
                    pending: None,
                })
                .collect(),
            current: None,
            encoded: false,
            latest_samples: 0,
            primed: false,
        }
    }

    /// The last answer was that no sample passed depth. False until an answer exists.
    pub(in crate::renderer) fn hidden(&self) -> bool { self.primed && self.latest_samples == 0 }

    pub(in crate::renderer) fn begin_frame(&mut self, device: &wgpu::Device) {
        if self.slots.iter().any(|slot| slot.pending.is_some()) {
            let _ = device.poll(wgpu::PollType::Poll);
            for slot in &mut self.slots {
                let completed = {
                    let Some(pending) = slot.pending.as_ref() else {
                        continue;
                    };
                    match pending.try_recv() {
                        Ok(Ok(())) => {
                            let Ok(bytes) = slot.readback_buffer.slice(..).get_mapped_range() else {
                                slot.readback_buffer.unmap();
                                slot.pending = None;
                                continue;
                            };
                            let values: &[u64] = bytemuck::cast_slice(&bytes);
                            let samples = values.first().copied().unwrap_or(0);
                            drop(bytes);
                            slot.readback_buffer.unmap();
                            Some(samples)
                        }
                        Ok(Err(_)) | Err(crate::renderer::TryRecvError::Disconnected) => None,
                        Err(crate::renderer::TryRecvError::Empty) => continue,
                    }
                };
                slot.pending = None;
                if let Some(samples) = completed {
                    self.latest_samples = samples;
                    self.primed = true;
                }
            }
        }
        self.current = self.slots.iter().position(|slot| slot.pending.is_none());
        self.encoded = false;
    }

    /// Query index to wrap this frame's ocean draws in, if a slot is free.
    pub(in crate::renderer) fn query_index(&self) -> Option<u32> {
        self.current.map(|current| current as u32)
    }

    pub(in crate::renderer) fn query_set(&self) -> &wgpu::QuerySet {
        &self.query_set
    }

    pub(in crate::renderer) fn encode_resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(current) = self.current else {
            return;
        };
        let index = current as u32;
        let offset = (current * OCEAN_VISIBILITY_STRIDE) as u64;
        encoder.resolve_query_set(&self.query_set, index..index + 1, &self.resolve_buffer, offset);
        encoder.copy_buffer_to_buffer(
            &self.resolve_buffer,
            offset,
            &self.slots[current].readback_buffer,
            0,
            8,
        );
        self.encoded = true;
    }

    pub(in crate::renderer) fn submit(&mut self) {
        if !self.encoded {
            self.current = None;
            return;
        }
        let Some(current) = self.current.take() else {
            return;
        };
        let (sender, receiver) = crate::renderer::mpsc::channel();
        self.slots[current]
            .readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.slots[current].pending = Some(receiver);
        self.encoded = false;
    }
}

/// Static HL2 open-water normal, stored as one array layer to preserve the shader ABI.
fn load_source_water_normal(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    base: &std::path::Path,
    game: Option<&std::path::Path>,
) -> Option<wgpu::TextureView> {
    let mut assets = match crate::renderer::AssetSearchPath::open_game(base, game) {
        Ok(assets) => assets,
        Err(error) => {
            eprintln!("Source water normal: asset search: {error}");
            return None;
        }
    };
    let coast = crate::renderer::textures::try_load_texture_asset_from_search_path(
        &mut assets, "textures/japro/water_lake_normal", false, true, false, "Source water normal",
    )?;
    Some(blue_water_gpu::lakes::LakePipeline::normal_array(
        device, queue, &[coast.rgba.as_slice()], coast.width, coast.height, coast.mip_level_count,
    ))
}
