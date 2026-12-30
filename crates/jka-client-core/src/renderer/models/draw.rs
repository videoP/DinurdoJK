//! Models draw.
use crate::renderer::{
    dynamic_model_writes_depth, rt_models, scene, Arc, DynamicModelAlphaMode, DynamicModelRenderer,
    DynamicModelSurface, DynamicPreparedDraw, EntityAmbientLightingMode, EntityLightMemo, Entry, FxGpuSpritePreparedDraw, Ghoul2BatchMode,
    Ghoul2GpuMesh, Ghoul2PendingDraw, Ghoul2PreparedDraw, GpuPass,
    GpuProfiler, PipelineJobManager, Vec3,
    DYNAMIC_MODEL_ALPHA_ORDER,
};
use wgpu::util::DeviceExt;
use super::types::SaberPipeline;
use super::submission::{fx_runs, model_runs, model_phase_runs, compositing_requires_order, ModelPhaseCalls};
use super::prepare::{pack_jobs, translate_vertices, CpuPackJob, PreparePerf};
use std::time::Instant;

/// The resident bind-pose buffers of a Ghoul2 surface, uploaded on first use.
pub(super) fn ghoul2_mesh<'a>(
    meshes: &'a mut super::slots::SlotMap<Ghoul2GpuMesh>,
    device: &wgpu::Device,
    skin: &crate::renderer::Ghoul2GpuSkinning,
) -> (super::slots::SlotKey, &'a mut Ghoul2GpuMesh) {
    let key = meshes.find_mesh(&skin.mesh_key).unwrap_or_else(|| {
        let mesh_key = &skin.mesh_key;
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("JKA Ghoul2 bind-pose vertices {mesh_key}")),
            contents: bytemuck::cast_slice(skin.vertices.as_slice()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("JKA Ghoul2 bind-pose indices {mesh_key}")),
            contents: bytemuck::cast_slice(skin.indices.as_slice()),
            usage: wgpu::BufferUsages::INDEX,
        });
        meshes.insert(Arc::clone(mesh_key.name()), Ghoul2GpuMesh {
            bind_radius: skin.vertices.iter().map(|v| Vec3::from_array(v.position).length()).fold(0.0, f32::max),
            vertex_buffer,
            index_buffer,
            index_count: u32::try_from(skin.indices.len()).unwrap_or(u32::MAX),
            batch_keys: Default::default(),
            last_used: 0,
        })
    });
    let mesh = meshes.get_mut(&key).expect("mesh was just found or added");
    (key, mesh)
}

impl DynamicModelRenderer {
    pub(in crate::renderer) fn init_lightning_gpu(
        &mut self, device: &wgpu::Device, source: &crate::renderer::StaticAoWorldSource,
    ) {
        self.lightning_gpu = super::lightning_gpu::LightningGpu::new(device, &self.camera_layout, source);
    }

    pub(in crate::renderer) fn encode_lightning(
        &self, encoder: &mut wgpu::CommandEncoder, camera: &wgpu::BindGroup,
    ) {
        if let Some(gpu) = self.lightning_gpu.as_ref() {
            gpu.encode(encoder, camera);
        }
    }

    /// Preserve the same packed FX and clipped blob streams in raster and RT preparation.
    pub(in crate::renderer) fn prepare_fx_surface(
        &mut self,
        surface: &DynamicModelSurface,
        texture_key: &Option<super::slots::SlotKey>,
        vertices: &mut Vec<crate::renderer::DynamicModelVertex>,
        indices: &mut Vec<u32>,
        fx_sprite_instances: &mut Vec<crate::renderer::FxGpuSpriteInstance>,
    ) -> bool {
        let Some(sprites) = surface.fx_gpu_sprites.as_ref() else {
            return false;
        };

        if sprites.blob_shadow {
            // Requests were clipped onto the rendered floor by the renderer
            // and arrive as an ordinary mesh drawn through the CPU path.
            let (mut mark_vertices, mut mark_indices) = if sprites.ground_marker {
                (std::mem::take(&mut self.ground_marker_mesh_vertices),
                 std::mem::take(&mut self.ground_marker_mesh_indices))
            } else {
                (std::mem::take(&mut self.blob_mesh_vertices),
                 std::mem::take(&mut self.blob_mesh_indices))
            };
            if !mark_indices.is_empty() {
                self.record_cpu_geometry(crate::renderer::ModelGeometrySource::BlobShadow,
                    mark_vertices.len(), mark_indices.len());
                let base_vertex = vertices.len() as u32;
                let first_index = indices.len() as u32;
                vertices.extend_from_slice(mark_vertices.as_slice());
                indices.extend(
                    mark_indices
                        .iter()
                        .map(|index| base_vertex.saturating_add(*index)),
                );
                self.draws.push(DynamicPreparedDraw {
                    entity_num: surface.entity_num, portal_only: surface.portal_only,
                    first_index,
                    index_count: mark_indices.len() as u32,
                    base_vertex: 0,
                    texture_key: texture_key.clone(),
                    alpha_mode: surface.alpha_mode,
                    wireframe_class: surface.wireframe_class,
                    authored_glow: surface.authored_glow,
                });
            }
            mark_vertices.clear();
            mark_indices.clear();
            if sprites.ground_marker {
                self.ground_marker_mesh_vertices = mark_vertices;
                self.ground_marker_mesh_indices = mark_indices;
            } else {
                self.blob_mesh_vertices = mark_vertices;
                self.blob_mesh_indices = mark_indices;
            }
            return true;
        }
        if let Some(resident) = &sprites.resident {
            // Carry GPU birth commands even when all eligible effects are
            // temporarily hidden. No empty frame may lose a slot upload.
            self.resident_fx_frame = Some(Arc::clone(&resident.frame));
            if !resident.slots.is_empty() {
                self.resident_fx_requested_modes |= 1u16 << surface.alpha_mode.index();
                // Never drop FX while a lazy GPU shader/PSO is compiling.
                // The packed ordinary instances are the visual fallback.
                if self.resident_fx.as_ref().is_some_and(|backend| backend.ready(surface.alpha_mode)) {
                    let first_instance = self.resident_fx_slots.len() as u32;
                    self.resident_fx_slots.extend(resident.slots.iter().copied());
                    self.resident_fx_draws.push(super::resident_fx::PreparedResidentFxDraw {
                        entity_num: surface.entity_num,
                        first_instance,
                        instance_count: resident.slots.len() as u32,
                        texture_key: texture_key.clone(),
                        alpha_mode: surface.alpha_mode,
                        authored_glow: surface.authored_glow,
                    });
                    return true;
                }
            }
        }
        if sprites.instances.is_empty() {
            return true;
        }
        self.fx_shapes_mixed |= sprites.rope || sprites.saber;
        let instances = sprites.instances.as_slice();
        let first_instance = u32::try_from(fx_sprite_instances.len()).unwrap_or(u32::MAX);
        fx_sprite_instances.extend_from_slice(instances);
        // Billboard extent: centre +/- both half-extent vectors, per axis.
        let bounds = (!sprites.lightning && !sprites.rope).then(|| {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for instance in instances {
                for axis in 0..3 {
                    let reach = instance.left[axis].abs() + instance.up[axis].abs();
                    min[axis] = min[axis].min(instance.origin[axis] - reach);
                    max[axis] = max[axis].max(instance.origin[axis] + reach);
                }
            }
            (min, max)
        });
        self.fx_sprite_draws.push(FxGpuSpritePreparedDraw {
            entity_num: surface.entity_num,
            first_instance,
            instance_count: u32::try_from(instances.len()).unwrap_or(u32::MAX),
            texture_key: texture_key.clone(),
            alpha_mode: surface.alpha_mode,
            wireframe_class: surface.wireframe_class,
            authored_glow: surface.authored_glow,
            lightning: sprites.lightning,
            rope: sprites.rope,
            saber: sprites.saber,
            bounds,
            submerged: false,
        });
        return true;
    }

    /// Marks the translucent billboard draws lying wholly under an opaque
    /// water surface (`under_water_plane`). Returns whether any do, so the
    /// caller can skip the pre-water phase otherwise.
    pub(in crate::renderer) fn classify_submerged_fx(
        &mut self, volumes: &[crate::ocean::WaterVolume], crest: f32,
        saber_blades: &[(crate::renderer::CloudForegroundBlade, bool)],
    ) -> bool {
        let mut any = false;
        let mut draw_index = 0;
        while draw_index < self.fx_sprite_draws.len() {
            let draw = &mut self.fx_sprite_draws[draw_index];
            let old = !dynamic_model_writes_depth(draw.alpha_mode)
                && draw.bounds.is_some_and(|(min, max)|
                    crate::ocean::optics::under_water_plane(volumes, min, max, crest));
            draw.submerged = old;
            // FX are batched by material, not by blade. Assign each actual
            // saber instance to its nearest blade centreline, then split only
            // mixed wet/dry ranges. Do not split lightning, ropes or other FX.
            let saber_texture = draw.saber || draw.texture_key.as_ref().is_some_and(|key| {
                // Identity begins with the authored image label.
                key.contains("gfx/effects/sabers/")
            });
            if saber_blades.is_empty() || !saber_texture || draw.bounds.is_none()
                || dynamic_model_writes_depth(draw.alpha_mode) {
                any |= old;
                draw_index += 1;
                continue;
            }
            let first = draw.first_instance as usize;
            let end = first.saturating_add(draw.instance_count as usize);
            let Some(instances) = self.scratch_fx_sprite_instances.get(first..end) else {
                any |= old;
                draw_index += 1;
                continue;
            };
            let classify = |instance: &crate::renderer::FxGpuSpriteInstance| {
                let p = Vec3::from_slice(&instance.origin[..3]);
                saber_blades.iter().filter_map(|(blade, wet)| {
                    let a = Vec3::from_array(blade.start);
                    let d = Vec3::from_array(blade.end) - a;
                    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let distance = (p - a - d * t).length_squared();
                    // The actual legacy beads and modern line/caps are centred
                    // on the blade; nearby unrelated material users are not.
                    (distance <= 4.0).then_some((distance, *wet))
                }).min_by(|a,b| a.0.total_cmp(&b.0)).map_or(old, |(_, wet)| wet)
            };
            let Some(first_instance) = instances.first() else { draw_index += 1; continue; };
            let mut wet = classify(first_instance);
            let mut run_start = 0;
            let mut runs = Vec::new();
            for (i, instance) in instances.iter().enumerate().skip(1) {
                let next = classify(instance);
                if next != wet {
                    runs.push((run_start, i, wet));
                    run_start = i;
                    wet = next;
                }
            }
            if runs.is_empty() {
                draw.submerged = wet;
                any |= wet;
                draw_index += 1;
                continue;
            }
            runs.push((run_start, instances.len(), wet));
            let template = draw.clone();
            let count = runs.len();
            let replacements = runs.into_iter().map(|(a,b,wet)| {
                any |= wet;
                FxGpuSpritePreparedDraw { first_instance: template.first_instance + a as u32,
                    instance_count: (b-a) as u32, submerged: wet, ..template.clone() }
            });
            self.fx_sprite_draws.splice(draw_index..draw_index + 1, replacements);
            draw_index += count;
        }
        any
    }

    fn fx_admitted(&self, draw: &FxGpuSpritePreparedDraw) -> bool {
        match self.fx_water_split.get() {
            super::types::FxWaterSplit::Off => true,
            super::types::FxWaterSplit::SubmergedOnly => draw.submerged,
            super::types::FxWaterSplit::DryOnly => !draw.submerged,
        }
    }

    pub(in crate::renderer) fn upload_prepared_fx_sprites(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fx_sprite_instances: &[crate::renderer::FxGpuSpriteInstance],
        prepare_authored_glow: bool,
    ) {
        // Request only modes actually referenced by this FX frame. Other
        // unrelated renderer shaders remain cold; no startup compile cost.
        if self.resident_fx_frame.is_some() {
            let camera_layout = self.camera_layout.clone();
            let texture_layout = self.texture_layout.clone();
            let resident = self.resident_fx.get_or_insert_with(|| {
                super::resident_fx::ResidentFxBackend::new(
                    device, &camera_layout, &texture_layout,
                )
            });
            for alpha_mode in DYNAMIC_MODEL_ALPHA_ORDER {
                if u32::from(self.resident_fx_requested_modes) & (1u32 << alpha_mode.index()) != 0 {
                    resident.ensure_pipeline(jobs, device, alpha_mode,
                        self.fx_sprite_surface_format, self.fx_sprite_samples,
                        self.legacy_fog_compiled, self.fx_zero_alpha_discard);
                }
            }
            if let Some(frame) = self.resident_fx_frame.as_ref() {
                resident.upload(device, queue, frame, &self.resident_fx_slots);
            }
        }
        if !self.fx_sprite_draws.is_empty() {
            for alpha_mode in DYNAMIC_MODEL_ALPHA_ORDER {
                if self
                    .fx_sprite_draws
                    .iter()
                    .any(|draw| draw.alpha_mode == alpha_mode)
                {
                    if self.fx_sprite_draws.iter().any(|draw| draw.alpha_mode == alpha_mode && draw.shader() == super::pipelines::FxShader::Sprite) {
                        self.ensure_fx_sprite_pipeline(jobs, device, alpha_mode);
                    }
                    if self.fx_sprite_draws.iter().any(|draw| draw.alpha_mode == alpha_mode && draw.rope) {
                        self.ensure_fx_rope_pipeline(jobs, device);
                    }
                    if self.fx_sprite_draws.iter().any(|draw| draw.alpha_mode == alpha_mode && draw.saber) {
                        let (format, samples) = (self.fx_sprite_surface_format, self.fx_sprite_samples);
                        self.ensure_fx_saber_pipeline(jobs, device, SaberPipeline::Scene, format, samples);
                        if prepare_authored_glow {
                            self.ensure_fx_saber_pipeline(jobs, device, SaberPipeline::Glow, format, samples);
                        }
                    }
                    if prepare_authored_glow
                        && self
                            .fx_sprite_draws
                            .iter()
                            .any(|draw| draw.alpha_mode == alpha_mode && draw.authored_glow && !draw.saber)
                    {
                        self.ensure_fx_sprite_glow_pipeline(jobs, device, alpha_mode);
                    }
                }
            }
        }
        let total_instances = if let Some(gpu) = self.lightning_gpu.as_mut() {
            gpu.collect(&mut self.fx_sprite_draws, fx_sprite_instances)
        } else {
            fx_sprite_instances.len()
        };
        let fx_sprite_bytes = bytemuck::cast_slice(fx_sprite_instances);
        self.ensure_fx_sprite_instance_capacity(device,
            (total_instances * std::mem::size_of::<crate::renderer::FxGpuSpriteInstance>()) as u64);
        if !fx_sprite_bytes.is_empty() {
            queue.write_buffer(&self.fx_sprite_instance_buffer, 0, fx_sprite_bytes);
        }
        if let Some(gpu) = self.lightning_gpu.as_mut() {
            gpu.upload(device, queue, &self.fx_sprite_instance_buffer);
        }
    }
    pub(in crate::renderer) fn prepare(
        &mut self,
        brightness: &mut crate::renderer::brightness::BakedBrightness,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surfaces: &[DynamicModelSurface],
        camera_position: Vec3,
        classic_grid: Option<&scene::ClassicEntityLightGrid>,
        reflection_probes: Option<&crate::renderer::ReflectionProbeGpuSet>,
        separate_wireframe_classes: bool,
        ray_traced_shadows: bool,
        rt_receivers: bool,
        prepare_authored_glow: bool,
    ) {
        self.rt_prepared = false;
        self.fx_water_split.set(super::types::FxWaterSplit::Off);
        self.cloth_gpu.begin_frame();
        self.speed_smear.begin_frame();
        self.perf_phase_calls.set(ModelPhaseCalls::default());
        self.perf_phase_cpu_ms.set(0.0);
        self.capture_prepare = crate::renderer::diagnostics::perf_capture::enabled();
        self.perf_prepare = PreparePerf::default();
        self.ghoul2_prepare_serial = self.ghoul2_prepare_serial.wrapping_add(1);
        if self.ghoul2_prepare_serial % 120 == 0 {
            self.texture_keys.prune();
            let now = self.ghoul2_prepare_serial;
            self.ghoul2_meshes.retain(|key, mesh| !super::types::transient_mesh_expired(key, mesh.last_used, now));
            if let Some(rt) = self.rt_skinning.as_mut() {
                rt.meshes.retain(|key, mesh| !super::types::transient_mesh_expired(key, mesh.last_used, now));
            }
        }
        if ray_traced_shadows {
            // RT preparation uses different buffers and may repack the scratch
            // streams. Re-enter raster through a cold, explicitly valid cache.
            self.md3_stream_cache.clear();
        }
        let static_prop_frame = self.static_prop_frame.clone();
        // The RT pass builds its own streams from one plain list.
        let rt_surfaces = static_prop_frame.as_ref().filter(|_| ray_traced_shadows).map(|frame| frame.expand(surfaces));
        if ray_traced_shadows
            && self.prepare_rt_skinned(
                brightness,
                jobs,
                device,
                queue,
                rt_surfaces.as_deref().unwrap_or(surfaces),
                camera_position,
                classic_grid,
                rt_receivers,
                prepare_authored_glow,
            )
        {
            return;
        }
        self.draws.clear();
        self.fx_sprite_draws.clear();
        self.fx_shapes_mixed = false;
        self.resident_fx_draws.clear();
        self.resident_fx_slots.clear();
        self.resident_fx_frame = None;
        self.resident_fx_requested_modes = 0;
        self.skin_draws.clear();
        self.skin_instance_entities.clear();
        if let Some(gore) = self.skin_gore_gpu.as_mut() { gore.begin_frame(); }
        if self.rebuild_texture_keys { self.texture_keys.clear(); }
        self.ghoul2_input_instances = 0;
        self.ghoul2_encoded_draws = 0;
        // Resident props own the front of both shared streams; everything below is packed after them.
        let resident_before = (self.static_props.vertex_base(), self.static_props.index_base());
        self.static_props.sync(static_prop_frame.as_ref(), self.dynamic_batch_draws);
        let (resident_vertices, resident_indices) = (self.static_props.vertex_base(), self.static_props.index_base());
        let streams_moved = resident_before != (resident_vertices, resident_indices);
        if streams_moved { self.index_upload_cache.clear(); }
        self.cloth_gpu.vertex_base = resident_vertices;
        if surfaces.is_empty() && static_prop_frame.is_none() {
            self.md3_stream_cache.clear();
            return;
        }
        // Only replace additive surfaces when the entire list is present and can be
        // reordered. Legacy filters require the original interleaved submission order.
        let buffered_additive = static_prop_frame.as_ref().is_some_and(|frame| {
            let count = frame.visible.len() - frame.opaque_count;
            if count == 0 || !self.dynamic_batch_draws { return false; }
            let mut matched = 0;
            for surface in surfaces {
                if compositing_requires_order(surface.alpha_mode) { return false; }
                if surface.geometry_source == crate::renderer::ModelGeometrySource::BufferedMd3Additive {
                    if !surface.raster_visible || surface.portal_only
                        || surface.alpha_mode != crate::renderer::DynamicModelAlphaMode::AdditiveOne {
                        return false;
                    }
                    matched += 1;
                }
            }
            matched == count
        });
        if let Some(frame) = static_prop_frame.as_ref() {
            for run in self.static_props.runs().to_vec() {
                let surface = &frame.set.surfaces[run.surface as usize].surface;
                if !buffered_additive && surface.alpha_mode == crate::renderer::DynamicModelAlphaMode::AdditiveOne {
                    continue;
                }
                let texture_key = self.ensure_texture(brightness, device, queue, surface.texture.as_ref(), None, None);
                self.draws.push(DynamicPreparedDraw {
                    entity_num: surface.entity_num, portal_only: false,
                    first_index: run.first_index,
                    index_count: run.index_count,
                    base_vertex: 0,
                    texture_key,
                    alpha_mode: surface.alpha_mode,
                    wireframe_class: surface.wireframe_class,
                    authored_glow: surface.authored_glow,
                });
            }
        }
        let resident_draws = self.draws.len();
        if self.md3_geometry_cache { self.md3_stream_cache.begin_frame(); }

        let gather_started = self.capture_prepare.then(Instant::now);
        let total_vertices = surfaces
            .iter()
            .filter(|surface| surface.ghoul2_gpu.is_none() && surface.fx_gpu_sprites.is_none())
            .map(|surface| surface.vertices.len())
            .sum();
        let total_indices = surfaces
            .iter()
            .filter(|surface| surface.ghoul2_gpu.is_none() && surface.fx_gpu_sprites.is_none())
            .map(|surface| surface.indices.len())
            .sum();
        let mut vertices = std::mem::take(&mut self.scratch_vertices);
        vertices.clear();
        vertices.reserve(total_vertices);
        let mut indices = std::mem::take(&mut self.scratch_indices);
        indices.clear();
        indices.reserve(total_indices);
        let mut fx_sprite_instances = std::mem::take(&mut self.scratch_fx_sprite_instances);
        fx_sprite_instances.clear();
        let mut bones = std::mem::take(&mut self.scratch_bones);
        bones.clear();
        let mut gpu_draw_data = std::mem::take(&mut self.scratch_draw_data);
        gpu_draw_data.clear();
        gpu_draw_data.reserve(surfaces.len());
        let mut bone_offsets = std::mem::take(&mut self.scratch_bone_offsets);
        bone_offsets.clear();
        bone_offsets.reserve(surfaces.len());
        let mut skin_pending = std::mem::take(&mut self.scratch_skin_pending);
        skin_pending.clear();
        skin_pending.reserve(surfaces.len());
        let mut skin_uniforms = std::mem::take(&mut self.scratch_skin_uniforms);
        let mut light_memo = EntityLightMemo::new(self.entity_weather_light.clone(), self.entity_map_grade);
        let mut gore_probe_memo: Option<([u32; 3], Option<&wgpu::TextureView>)> = None;
        let mut cpu_jobs = std::mem::take(&mut self.scratch_cpu_pack_jobs);
        cpu_jobs.clear();
        if self.model_prepare_threads != 0 { cpu_jobs.reserve(surfaces.len()); }

        for surface in surfaces {
            if buffered_additive && surface.geometry_source == crate::renderer::ModelGeometrySource::BufferedMd3Additive {
                continue;
            }
            let mut gore_has_probe = false;
            let skin_gore = surface.ghoul2_gpu.as_ref().and_then(|skin| skin.skin_gore.as_ref().map(|gore| (skin, gore)));
            if let Some((skin, gore)) = skin_gore {
                if self.skin_gore_gpu.is_none() {
                    self.skin_gore_gpu = super::skin_gore::SkinGoreGpu::new(device, queue,
                        &self.camera_layout, &self.texture_layout, &self.skin_layout, &self.lighting_layout);
                }
                if let Some(gpu) = self.skin_gore_gpu.as_mut() {
                    if gpu.pipeline.is_none() {
                        gpu.pipeline = Some(super::pipelines::create_ghoul2_skin_gore_pipeline(
                            device, &gpu.pipeline_layout, &self.skin_shader,
                            self.fx_sprite_surface_format, self.fx_sprite_samples,
                            self.legacy_fog_compiled, self.model_wet_compiled,
                        ));
                    }
                    let origin_key = skin.origin.map(f32::to_bits);
                    let probe = if let Some((_, probe)) = gore_probe_memo.filter(|(key, _)| *key == origin_key) {
                        probe
                    } else {
                        let probe = reflection_probes.filter(|probes| probes.source_count != 0)
                            .and_then(|probes| {
                                let origin = Vec3::from_array(scene::render_position(skin.origin));
                                let distance = |position| origin.distance_squared(Vec3::from_array(position));
                                probes.probes.iter()
                                    .filter(|probe| !probes.capture_pending || probe.capture_position.is_none())
                                    .min_by(|a, b| distance(a.position).total_cmp(&distance(b.position)))
                            })
                            .map(|probe| &probe.view);
                        gore_probe_memo = Some((origin_key, probe));
                        probe
                    };
                    gore_has_probe = probe.is_some();
                    gpu.update(device, queue, gore, probe);
                }
            }
            let source_material = surface
                .ghoul2_gpu
                .as_ref()
                .and_then(|skin| skin.source_material.as_ref());
            let (texture_key, texture_binding_id) = self.ensure_texture_binding(
                brightness,
                device,
                queue,
                surface.texture.as_ref(),
                if skin_gore.is_some() {
                    crate::skin_gore_assets::assets().map(|a| &a.normal)
                } else {
                    source_material.and_then(|material| material.normal_map.as_ref())
                },
                source_material.and_then(|material| material.pbr.as_ref()).and_then(|pbr| pbr.rmo_map.as_ref()),
            ).unzip();
            if self.prepare_fx_surface(surface, &texture_key, &mut vertices, &mut indices,
                &mut fx_sprite_instances) {
                continue;
            }
            let mut classic_light = if (skin_gore.is_some() || self.entity_ambient_lighting
                == EntityAmbientLightingMode::BspLightgridClassic
                || (surface.authored_lighting && self.entity_ambient_lighting == EntityAmbientLightingMode::Off))
                && super::prepare::classic_light_alpha_allowed(surface.alpha_mode) {
                match (surface.lighting_origin, classic_grid) {
                    (Some(origin), Some(grid)) => light_memo.light(
                        grid,
                        origin,
                        self.entity_sun_relight,
                        &self.entity_dlights[self.entity_dlights_fold_start.min(self.entity_dlights.len())..],
                    ),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(light) = classic_light.as_mut() {
                light.byte_modulate = !self.classic_light_linear && super::prepare::uses_byte_light(surface);
            }
            if let (true, Some(light), Some(grid)) = (surface.min_light, classic_light.as_mut(), classic_grid) {
                grid.add_min_light(light);
            }
            if let Some(cloth) = surface.cloth_gpu.as_ref() {
                // GPU cloth: reserve this surface's range; the cloth output
                // pass writes its finished vertices before any consumer runs.
                let count = cloth.vertex_count();
                if count == 0 || surface.indices.is_empty() {
                    continue;
                }
                let base_vertex = vertices.len() as u32;
                let first_index = indices.len() as u32;
                vertices.resize(
                    vertices.len() + count,
                    <crate::renderer::DynamicModelVertex as bytemuck::Zeroable>::zeroed(),
                );
                indices.extend(surface.indices.iter().map(|index| base_vertex.saturating_add(*index)));
                let water = (surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player)
                    .then(|| self.entity_water.get(&surface.entity_num).copied())
                    .flatten();
                self.cloth_gpu.record(cloth, base_vertex, classic_light, water);
                self.draws.push(DynamicPreparedDraw {
                    entity_num: surface.entity_num, portal_only: surface.portal_only,
                    first_index,
                    index_count: surface.indices.len() as u32,
                    base_vertex: 0,
                    texture_key,
                    alpha_mode: surface.alpha_mode,
                    wireframe_class: surface.wireframe_class,
                    authored_glow: surface.authored_glow,
                });
                continue;
            }
            if self.record_speed_smear(device, surface, texture_key.as_ref(), classic_light,
                &mut bones, &mut bone_offsets, &mut gpu_draw_data)
            {
                // Not an instance of the body, whose motion vectors go by entity.
                self.skin_instance_entities.resize(gpu_draw_data.len(), u16::MAX);
                continue;
            }
            if let Some(skin) = surface.ghoul2_gpu.as_ref() {
                if skin.vertices.is_empty() || skin.indices.is_empty() || skin.bones.is_empty() {
                    continue;
                }
                let (mesh_key, mesh) = ghoul2_mesh(&mut self.ghoul2_meshes, device, skin);
                mesh.last_used = self.ghoul2_prepare_serial;

                let pose_key = Arc::as_ptr(&skin.bones) as usize;
                let bone_base = match bone_offsets.entry(pose_key) {
                    Entry::Occupied(entry) => *entry.get(),
                    Entry::Vacant(entry) => {
                        let base = u32::try_from(bones.len()).unwrap_or(u32::MAX);
                        bones.extend_from_slice(skin.bones.as_slice());
                        entry.insert(base);
                        base
                    }
                };
                let sequence = skin_pending.len();
                if sequence == skin_uniforms.len() { skin_uniforms.push(bytemuck::Zeroable::zeroed()); }
                super::prepare::pack_ghoul2_uniform(
                    &mut skin_uniforms[sequence], skin, classic_light, bone_base, 0, gore_has_probe, source_material,
                    self.entity_water.get(&surface.entity_num), self.deform_seconds,
                );
                let texture_binding_id = if self.ghoul2_batch_draws == Ghoul2BatchMode::Off {
                    0
                } else if self.rebuild_texture_keys {
                    texture_key.as_ref()
                        .and_then(|key| self.textures.get_by_name(key))
                        .map_or(0, |texture| texture.binding_id)
                } else {
                    texture_binding_id.unwrap_or(0)
                };
                let mut pending = Ghoul2PendingDraw {
                    skin_gore: skin.skin_gore.as_ref().map(|g| Arc::clone(&g.key)),
                    entity_num: surface.entity_num, portal_only: surface.portal_only,
                    mesh_key,
                    texture_key,
                    alpha_mode: surface.alpha_mode,
                    wireframe_class: surface.wireframe_class,
                    authored_glow: surface.authored_glow,
                    source_material: source_material.is_some(),
                    texture_binding_id,
                    sequence: sequence as u32,
                    batch_hash: None,
                    batch_group_id: None,
                };
                if self.ghoul2_batch_key_cache && self.ghoul2_batch_draws != Ghoul2BatchMode::Off
                    && pending.skin_gore.is_none()
                    && matches!(pending.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask)
                    && Some(pending.entity_num) != self.companion_excluded_entity
                {
                    let (id, hit) = mesh.batch_keys.resolve_group_id(
                        &pending, texture_binding_id, prepare_authored_glow,
                        &mut self.next_ghoul2_group_id,
                    );
                    pending.batch_group_id = Some(id);
                    if self.capture_prepare {
                        if hit { self.perf_prepare.batch_key_hits += 1; }
                        else { self.perf_prepare.batch_key_misses += 1; }
                    }
                }
                skin_pending.push(pending);
                continue;
            }

            if surface.vertices.is_empty() || surface.indices.is_empty() {
                continue;
            }
            let base_vertex = vertices.len() as u32;
            let first_index = indices.len() as u32;
            self.record_cpu_geometry(surface.geometry_source, surface.vertices.len(), surface.indices.len());
            let cached_md3 = self.md3_geometry_cache
                && !super::prepare::is_fishing_tackle(surface)
                && matches!(surface.geometry_source, crate::renderer::ModelGeometrySource::Md3
                    | crate::renderer::ModelGeometrySource::BufferedMd3Additive)
                // A reused dry MD3 vertex stream must not mask live player wetness.
                && !(surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player
                    && self.entity_water.contains_key(&surface.entity_num))
                && self.md3_stream_cache.append(surface, classic_light, &mut vertices, &mut indices);
            if super::prepare::is_fishing_tackle(surface) {
                super::prepare::append_fishing_tackle_vertices(&mut vertices,surface.vertices.as_slice(),classic_light,camera_position,super::prepare::is_fishing_textured_rod(surface));
                indices.extend(surface.indices.iter().map(|index|base_vertex.saturating_add(*index)));
            } else if cached_md3 {
                // Already lit and rebased with these exact source allocations,
                // sampled lights and stream offsets. Preserve the original draw.
            } else if self.model_prepare_threads != 0 {
                vertices.extend_from_slice(surface.vertices.as_slice());
                indices.extend_from_slice(surface.indices.as_slice());
                cpu_jobs.push(CpuPackJob {
                    vertices: base_vertex as usize..vertices.len(),
                    indices: first_index as usize..indices.len(),
                    light: classic_light,
                    translation: surface.vertex_translation(),
                    water: self.entity_water.get(&surface.entity_num).copied()
                        .filter(|_| surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player),
                });
            } else {
                super::prepare::append_classic_lit_vertices(
                    &mut vertices, surface.vertices.as_slice(), classic_light,
                );
                if let Some(offset) = surface.vertex_translation() {
                    translate_vertices(&mut vertices[base_vertex as usize..], offset);
                }
                indices.extend(
                    surface
                        .indices
                        .iter()
                        .map(|index| base_vertex.saturating_add(*index)),
                );
            }
            if self.model_prepare_threads == 0
                && surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player
            {
                if let Some(water) = self.entity_water.get(&surface.entity_num) {
                    for vertex in &mut vertices[base_vertex as usize..] {
                        vertex.water_wetness = water.wetness_at_z(vertex.position[1]);
                    }
                }
            }
            self.draws.push(DynamicPreparedDraw {
                entity_num: surface.entity_num, portal_only: surface.portal_only,
                first_index,
                index_count: surface.indices.len() as u32,
                base_vertex: 0,
                texture_key,
                alpha_mode: surface.alpha_mode,
                wireframe_class: surface.wireframe_class,
                authored_glow: surface.authored_glow,
            });
        }

        if resident_vertices != 0 {
            for draw in &mut self.draws[resident_draws..] {
                draw.first_index += resident_indices;
                draw.base_vertex += resident_vertices as i32;
            }
        }
        if let Some(started) = gather_started { self.perf_prepare.gather_ms = started.elapsed().as_secs_f64() * 1000.0; }
        let pack_started = self.capture_prepare.then(Instant::now);
        if !cpu_jobs.is_empty() {
            let parallel = self.cpu_pack_pool.is_some()
                && (vertices.len() >= 4096 || indices.len() >= 8192) && cpu_jobs.len() >= 2;
            if parallel {
                let splits = if self.model_prepare_threads == 4 { 3 } else { 2 };
                self.cpu_pack_pool.as_ref().unwrap().install(||
                    pack_jobs(&cpu_jobs, &mut vertices, &mut indices, 0, 0, splits));
            } else {
                pack_jobs(&cpu_jobs, &mut vertices, &mut indices, 0, 0, 0);
            }
            self.perf_prepare.parallel_used = parallel;
        }
        self.scratch_cpu_pack_jobs = cpu_jobs;
        if self.md3_geometry_cache {
            self.md3_stream_cache.finish_frame(&vertices, &indices);
            self.perf_prepare.md3_cache_hits = self.md3_stream_cache.hits;
            self.perf_prepare.md3_cache_misses = self.md3_stream_cache.misses;
            self.perf_prepare.md3_reused_vertices = self.md3_stream_cache.vertex_hits.iter()
                .map(|range| range.len() as u64).sum();
        }
        if let Some(started) = pack_started { self.perf_prepare.cpu_pack_ms = started.elapsed().as_secs_f64() * 1000.0; }
        let group_started = self.capture_prepare.then(Instant::now);
        self.ghoul2_input_instances = u32::try_from(skin_pending.len()).unwrap_or(u32::MAX);
        // Fast path: per-mesh cached group IDs, one visible-instance bucket
        // pass, and sorting only *unique* groups. All scratch allocations are
        // retained. The older full-frame hash+sort remains an A/B fallback.
        let mut group_lookup = std::mem::take(&mut self.scratch_group_lookup);
        let mut frame_groups = std::mem::take(&mut self.scratch_frame_groups);
        let mut group_sort = std::mem::take(&mut self.scratch_group_sort);
        let mut group_order = std::mem::take(&mut self.scratch_group_order);
        let cached_grouping = self.ghoul2_batch_key_cache
            && self.ghoul2_batch_draws != Ghoul2BatchMode::Off;
        let batching_active = if cached_grouping {
            Self::prepare_cached_ghoul2_order(
                &skin_pending, separate_wireframe_classes,
                self.companion_excluded_entity, self.ghoul2_batch_draws,
                &mut group_lookup, &mut frame_groups, &mut group_sort, &mut group_order,
            )
        } else {
            match self.ghoul2_batch_draws {
                Ghoul2BatchMode::Off => false,
                Ghoul2BatchMode::Adaptive => {
                    Self::should_adaptively_batch(
                        &mut skin_pending, prepare_authored_glow,
                        separate_wireframe_classes, self.companion_excluded_entity,
                        &mut self.scratch_batch_counts,
                    )
                }
                Ghoul2BatchMode::Force => true,
            }
        };
        if batching_active && !cached_grouping {
            for draw in &mut skin_pending {
                if matches!(draw.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask)
                    && Some(draw.entity_num) != self.companion_excluded_entity
                    && draw.batch_hash.is_none()
                {
                    draw.batch_hash = Some(Self::ghoul2_batch_hash(draw, prepare_authored_glow));
                }
            }
            Self::sort_ghoul2_pending(&mut skin_pending, prepare_authored_glow,
                separate_wireframe_classes, self.companion_excluded_entity);
        }
        if let Some(gore) = self.skin_gore_gpu.as_mut() { gore.finish_frame(); }
        // For an inactive adaptive frame, keep exact original submission order.
        let ordered_index = |index: usize| -> usize {
            if batching_active && cached_grouping { group_order[index] } else { index }
        };

        let mut pending_index = 0usize;
        while pending_index < skin_pending.len() {
            let pending = &skin_pending[ordered_index(pending_index)];
            let candidate = batching_active && !pending.portal_only
                && matches!(
                    pending.alpha_mode,
                    DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
                )
                && pending.skin_gore.is_none()
                && Some(pending.entity_num) != self.companion_excluded_entity;
            let mut group_end = pending_index + 1;
            if candidate {
                while group_end < skin_pending.len() {
                    let next = &skin_pending[ordered_index(group_end)];
                    if next.portal_only || Some(next.entity_num) == self.companion_excluded_entity
                        || next.alpha_mode != pending.alpha_mode
                        // One instanced draw call is one pipeline, and a Source
                        // material takes a different one.
                        || next.source_material != pending.source_material
                        || (separate_wireframe_classes
                            && next.wireframe_class != pending.wireframe_class)
                        || next.mesh_key != pending.mesh_key
                        || next.texture_key != pending.texture_key
                        || (prepare_authored_glow
                            && next.authored_glow != pending.authored_glow)
                    {
                        break;
                    }
                    group_end += 1;
                }
            }

            let group_len = group_end - pending_index;
            let instance_group = candidate
                && match self.ghoul2_batch_draws {
                    Ghoul2BatchMode::Off => false,
                    Ghoul2BatchMode::Adaptive => group_len >= 2,
                    Ghoul2BatchMode::Force => group_len >= 2,
                };

            if self.capture_prepare {
                if instance_group {
                    self.perf_prepare.ghoul2_instanced_groups += 1;
                    self.perf_prepare.ghoul2_largest_group = self.perf_prepare.ghoul2_largest_group.max(group_len as u32);
                } else if Some(pending.entity_num) == self.companion_excluded_entity {
                    self.perf_prepare.ghoul2_excluded_instances += group_len as u32;
                } else if !matches!(pending.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask) {
                    self.perf_prepare.ghoul2_ordered_instances += group_len as u32;
                } else {
                    self.perf_prepare.ghoul2_singleton_groups += group_len as u32;
                }
            }

            if instance_group {
                let first_instance = u32::try_from(gpu_draw_data.len()).unwrap_or(u32::MAX);
                for index in pending_index..group_end {
                    let item = &skin_pending[ordered_index(index)];
                    gpu_draw_data.push(skin_uniforms[item.sequence as usize]);
                    self.skin_instance_entities.push(item.entity_num);
                }
                self.skin_draws.push(Ghoul2PreparedDraw {
                    skin_gore: pending.skin_gore.as_ref().map(Arc::clone),
                    entity_num: pending.entity_num, portal_only: pending.portal_only,
                    mesh_key: pending.mesh_key.clone(),
                    texture_key: pending.texture_key.clone(),
                    alpha_mode: pending.alpha_mode,
                    wireframe_class: pending.wireframe_class,
                    authored_glow: pending.authored_glow,
                    source_material: pending.source_material,
                    first_instance,
                    instance_count: u32::try_from(group_len).unwrap_or(u32::MAX),
                });
            } else {
                for index in pending_index..group_end {
                    let item = &skin_pending[ordered_index(index)];
                    let first_instance = u32::try_from(gpu_draw_data.len()).unwrap_or(u32::MAX);
                    gpu_draw_data.push(skin_uniforms[item.sequence as usize]);
                    self.skin_instance_entities.push(item.entity_num);
                    self.skin_draws.push(Ghoul2PreparedDraw {
                        skin_gore: item.skin_gore.as_ref().map(Arc::clone),
                        entity_num: item.entity_num, portal_only: item.portal_only,
                        mesh_key: item.mesh_key.clone(),
                        texture_key: item.texture_key.clone(),
                        alpha_mode: item.alpha_mode,
                        wireframe_class: item.wireframe_class,
                        authored_glow: item.authored_glow,
                        source_material: item.source_material,
                        first_instance,
                        instance_count: 1,
                    });
                }
            }
            pending_index = group_end;
        }
        self.scratch_group_lookup = group_lookup;
        self.scratch_frame_groups = frame_groups;
        self.scratch_group_sort = group_sort;
        self.scratch_group_order = group_order;
        self.ghoul2_encoded_draws = u32::try_from(self.skin_draws.len()).unwrap_or(u32::MAX);
        if let Some(started) = group_started { self.perf_prepare.ghoul2_group_ms = started.elapsed().as_secs_f64() * 1000.0; }
        let upload_started = self.capture_prepare.then(Instant::now);

        self.cloth_gpu.prepare(jobs, device, queue, &mut vertices);
        let cloth_storage = self.cloth_gpu.has_dispatches();
        let vertex_bytes = bytemuck::cast_slice(vertices.as_slice());
        let index_bytes = bytemuck::cast_slice(indices.as_slice());
        let vertex_offset = u64::from(resident_vertices) * std::mem::size_of::<crate::renderer::DynamicModelVertex>() as u64;
        let index_offset = u64::from(resident_indices) * 4;
        // A buffer recreated for STORAGE starts empty: re-upload everything.
        let vertices_grew = streams_moved || vertex_offset + vertex_bytes.len() as u64 > self.vertex_capacity
            || (cloth_storage && !self.vertex_buffer.usage().contains(wgpu::BufferUsages::STORAGE));
        let indices_grew = streams_moved || index_offset + index_bytes.len() as u64 > self.index_capacity;
        self.ensure_vertex_capacity(device, vertex_offset + vertex_bytes.len() as u64, cloth_storage);
        if cloth_storage {
            self.cloth_gpu.bind_output(device, &self.vertex_buffer);
        }
        self.ensure_index_capacity(device, index_offset + index_bytes.len() as u64);
        let (resident_vertex_bytes, resident_index_bytes) = self.static_props.upload(
            queue, &self.vertex_buffer, &self.index_buffer,
            &super::static_props::StaticPropLight {
                grid: classic_grid,
                mode: self.entity_ambient_lighting,
                linear: self.classic_light_linear,
                relight: self.entity_sun_relight,
                weather: self.entity_weather_light.as_ref(),
                map_grade: self.entity_map_grade,
                dlights: &self.entity_dlights[self.entity_dlights_fold_start.min(self.entity_dlights.len())..],
            },
        );
        if self.md3_geometry_cache {
            self.perf_prepare.vertex_upload_bytes = super::md3_cache::upload_stream(
                queue, &self.vertex_buffer, vertex_offset, &vertices,
                &self.md3_stream_cache.vertex_hits, vertices_grew);
            self.perf_prepare.md3_vertex_skipped_bytes = vertex_bytes.len() as u64
                - self.perf_prepare.vertex_upload_bytes;
        } else if !vertex_bytes.is_empty() {
            queue.write_buffer(&self.vertex_buffer, vertex_offset, vertex_bytes);
            self.perf_prepare.vertex_upload_bytes = vertex_bytes.len() as u64;
        }
        if self.model_index_upload_cache {
            let changed = self.index_upload_cache.update(&indices);
            if let Some(span) = changed.as_ref() {
                let bytes = bytemuck::cast_slice(&indices[span.clone()]);
                queue.write_buffer(&self.index_buffer, index_offset + span.start as u64 * 4, bytes);
                self.perf_prepare.index_upload_bytes = bytes.len() as u64;
            }
            self.perf_prepare.index_skipped_bytes = index_bytes.len() as u64 - self.perf_prepare.index_upload_bytes;
            if self.md3_geometry_cache {
                self.perf_prepare.md3_index_skipped_bytes = self.md3_stream_cache.index_hits.iter().map(|hit| {
                    let overlap = changed.as_ref().map_or(0, |span|
                        hit.end.min(span.end).saturating_sub(hit.start.max(span.start)));
                    (hit.len() - overlap) as u64 * 4
                }).sum();
            }
        } else if self.md3_geometry_cache {
            self.perf_prepare.index_upload_bytes = super::md3_cache::upload_stream(
                queue, &self.index_buffer, index_offset, &indices,
                &self.md3_stream_cache.index_hits, indices_grew);
            self.perf_prepare.md3_index_skipped_bytes = index_bytes.len() as u64
                - self.perf_prepare.index_upload_bytes;
            self.perf_prepare.index_skipped_bytes = self.perf_prepare.md3_index_skipped_bytes;
        } else if !index_bytes.is_empty() {
            queue.write_buffer(&self.index_buffer, index_offset, index_bytes);
            self.perf_prepare.index_upload_bytes = index_bytes.len() as u64;
        }
        self.perf_prepare.vertex_upload_bytes += resident_vertex_bytes;
        self.perf_prepare.index_upload_bytes += resident_index_bytes;

        self.ensure_model_pipelines(jobs, device, prepare_authored_glow);
        self.upload_prepared_fx_sprites(jobs, device, queue, &fx_sprite_instances, prepare_authored_glow);

        let bone_bytes = bytemuck::cast_slice(bones.as_slice());
        let draw_bytes = bytemuck::cast_slice(gpu_draw_data.as_slice());
        self.ensure_skin_capacity(device, bone_bytes.len() as u64, draw_bytes.len() as u64);
        if !bone_bytes.is_empty() {
            crate::renderer::igpu_ab_model_upload(queue, &self.skin_bone_buffer, bone_bytes, self.igpu_ab_mode);
        }
        if !draw_bytes.is_empty() {
            crate::renderer::igpu_ab_model_upload(queue, &self.skin_draw_buffer, draw_bytes, self.igpu_ab_mode);
        }
        self.update_object_motion(device, queue, &gpu_draw_data, &bones);

        self.scratch_vertices = vertices;
        self.scratch_indices = indices;
        self.scratch_fx_sprite_instances = fx_sprite_instances;
        self.scratch_bones = bones;
        self.scratch_draw_data = gpu_draw_data;
        self.scratch_bone_offsets = bone_offsets;
        self.scratch_skin_pending = skin_pending;
        self.scratch_skin_uniforms = skin_uniforms;
        if let Some(started) = upload_started { self.perf_prepare.upload_ms = started.elapsed().as_secs_f64() * 1000.0; }
    }

    pub(in crate::renderer) fn prepared_dynamic_buffers(&self) -> (&wgpu::Buffer, &wgpu::Buffer) {
        if self.rt_prepared {
            if let Some(rt) = self.rt_skinning.as_ref() {
                return (&rt.vertex_buffer, &rt.index_buffer);
            }
        }
        (&self.vertex_buffer, &self.index_buffer)
    }

    pub(in crate::renderer) fn draw_phase<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        depth_writing_phase: bool,
        rt_receivers: Option<(&'a rt_models::RtModelReceivers, &'a wgpu::BindGroup)>,
        gpu_profiler: Option<&mut GpuProfiler>,
        excluded_entity: Option<u16>,
        authored_glow_only: bool,
    ) {
        self.draw_phase_inner(pass,camera,depth_writing_phase,rt_receivers,gpu_profiler,
            excluded_entity,authored_glow_only,false,None);
    }

    /// Primary scene draws these legacy shells in a separate encoded pass.
    #[allow(clippy::too_many_arguments)]
    /// OpenJK/TaystJK portal view: ordinary world models plus RF_THIRD_PERSON
    /// (first-person camera suppressed) models. We reuse the exact packed
    /// vertices and skinned Ghoul2 pose from the ordinary frame; only the
    /// camera group and single-sample pipelines differ. Prepared saber/FX
    /// geometry also renders in the portal view rather than disappearing.
    pub(in crate::renderer) fn draw_planar_scene_phase<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        depth_writing_phase: bool,
        authored_portal: bool,
        mirror_winding: bool,
    ) {
        let (vertices, indices) = self.prepared_dynamic_buffers();
        pass.set_bind_group(0, camera, &[]);
        // Group 4 is bound once for the lit pipelines; the slim FX sprite
        // pipelines below leave it unbound, so it is set again afterwards.
        let mut lighting_bound = false;
        for alpha_mode in DYNAMIC_MODEL_ALPHA_ORDER {
            if alpha_mode == DynamicModelAlphaMode::Glass
                || dynamic_model_writes_depth(alpha_mode) != depth_writing_phase { continue; }
            let planar_models = if mirror_winding { &self.planar_model_pipelines }
                else { &self.camera_portal_model_pipelines };
            if let Some(pipeline) = &planar_models[alpha_mode.index()] {
                let mut bound = false;
                let mut prior = None;
                for draw in &self.draws {
                    if draw.alpha_mode != alpha_mode { continue; }
                    if !bound {
                        pass.set_pipeline(pipeline);
                        if !lighting_bound {
                            pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                            lighting_bound = true;
                        }
                        pass.set_vertex_buffer(0, vertices.slice(..));
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                        bound = true;
                    }
                    let texture = draw.texture_key.as_ref()
                        .and_then(|key| self.textures.get(key))
                        .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                    if !prior.is_some_and(|prev| std::ptr::eq(prev, texture)) {
                        pass.set_bind_group(1, texture, &[]);
                        prior = Some(texture);
                    }
                    pass.draw_indexed(draw.first_index..draw.first_index.saturating_add(draw.index_count),
                        draw.base_vertex, 0..1);
                }
            }
            // A saber's stationary blade and halo (and most other JKA FX)
            // are effect geometry, not part of the Ghoul2 hilt. The earlier
            // mirror port submitted only MD3/Ghoul2, so it reflected saber
            // swing trails but not the idle blade. Replay the *prepared* FX
            // sprites under the reflected view and their single-sample PSOs.
            // No extra effect simulation or tessellation occurs here.
            let mut current_fx_pipeline = None;
            let mut current_fx_texture = None;
            for draw in &self.fx_sprite_draws {
                if !authored_portal || draw.alpha_mode != alpha_mode { continue; }
                let pipeline = match draw.shader() {
                    super::pipelines::FxShader::Rope => self.planar_fx_rope_pipeline.as_ref(),
                    super::pipelines::FxShader::Saber => self.fx_saber_pipelines[SaberPipeline::Mirror as usize].as_ref(),
                    _ => self.planar_fx_sprite_pipelines[alpha_mode.index()].as_ref(),
                };
                let Some(pipeline) = pipeline else { continue; };
                if current_fx_pipeline != Some(draw.shader()) {
                    pass.set_pipeline(pipeline);
                    lighting_bound = false;
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_vertex_buffer(0, self.fx_sprite_instance_buffer.slice(..));
                    current_fx_pipeline = Some(draw.shader());
                    current_fx_texture = None;
                }
                let texture = draw.texture_key.as_ref()
                    .and_then(|key| self.textures.get(key))
                    .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                if !current_fx_texture.is_some_and(|prev| std::ptr::eq(prev, texture)) {
                    pass.set_bind_group(1, texture, &[]);
                    current_fx_texture = Some(texture);
                }
                pass.draw(0..draw.vertices(),
                    draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
            }
            let mut current_source = None;
            let mut current_mesh = None;
            let mut current_texture = None;
            for draw in &self.skin_draws {
                if draw.skin_gore.is_some() || draw.alpha_mode != alpha_mode { continue; }
                let pipeline = if draw.source_material {
                    if mirror_winding { self.planar_skin_source_pipelines[alpha_mode.index()].as_ref() }
                    else { self.camera_portal_skin_source_pipelines[alpha_mode.index()].as_ref() }
                } else {
                    if mirror_winding { self.planar_skin_pipelines[alpha_mode.index()].as_ref() }
                    else { self.camera_portal_skin_pipelines[alpha_mode.index()].as_ref() }
                };
                let Some(pipeline) = pipeline else { continue; };
                let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else { continue; };
                if current_source != Some(draw.source_material) {
                    pass.set_pipeline(pipeline);
                    if !lighting_bound {
                        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                        lighting_bound = true;
                    }
                    pass.set_bind_group(2, &self.skin_bind_group, &[]);
                    current_source = Some(draw.source_material);
                    current_mesh = None;
                    current_texture = None;
                }
                if !current_mesh.is_some_and(|prior| std::ptr::eq(prior, mesh)) {
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    current_mesh = Some(mesh);
                }
                let texture = draw.texture_key.as_ref()
                    .and_then(|key| self.textures.get(key))
                    .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                if !current_texture.is_some_and(|prev| std::ptr::eq(prev, texture)) {
                    pass.set_bind_group(1, texture, &[]);
                    current_texture = Some(texture);
                }
                pass.draw_indexed(0..mesh.index_count, 0,
                    draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
            }
        }
    }

    pub(in crate::renderer) fn draw_scene_phase<'a>(
        &'a self, pass:&mut wgpu::RenderPass<'a>, camera:&'a wgpu::BindGroup,
        depth_writing_phase:bool,
        rt_receivers:Option<(&'a rt_models::RtModelReceivers,&'a wgpu::BindGroup)>,
        profiler:Option<&mut GpuProfiler>, excluded:Option<u16>, glow:bool,
    ) {
        let split = !depth_writing_phase && !glow && self.legacy_blend_active();
        self.draw_phase_inner(pass,camera,depth_writing_phase,rt_receivers,profiler,excluded,glow,false,
            split.then_some(false));
    }

    pub(in crate::renderer) fn draw_encoded_legacy_models<'a>(&'a self,
        pass:&mut wgpu::RenderPass<'a>,camera:&'a wgpu::BindGroup) {
        self.draw_phase_inner(pass,camera,false,None,None,None,false,false,Some(true));
    }

    fn draw_phase_inner<'a>(
        &'a self, pass:&mut wgpu::RenderPass<'a>, camera:&'a wgpu::BindGroup,
        depth_writing_phase:bool,
        rt_receivers:Option<(&'a rt_models::RtModelReceivers,&'a wgpu::BindGroup)>,
        mut gpu_profiler:Option<&mut GpuProfiler>, excluded_entity:Option<u16>,
        authored_glow_only:bool,studio_capture:bool,legacy_effects:Option<bool>,
    ) {
        let capture_calls = crate::renderer::diagnostics::perf_capture::enabled();
        let phase_started = capture_calls.then(Instant::now);
        let mut calls = self.perf_phase_calls.get();
        // Match the renderer-wide opaque-before-blended contract across both
        // dynamic geometry backends. The phase split is also used by water:
        // opaque/masked entities establish depth before the pre-water scene
        // capture, while saber glow, smoke and every other non-depth-writing FX
        // draw after the ocean surface/spray so water cannot paint over them.
        // Only billboard FX sprites split around the water; the pre-water
        // phase draws nothing else.
        let sprites_only = self.fx_water_split.get() == super::types::FxWaterSplit::SubmergedOnly;
        // Group 4 (shared model lighting) is bound once per run of lit pipelines.
        // The slim FX sprite / resident pipelines have no group 4, so they clear
        // the flag and the next lit pipeline binds it again.
        let mut lighting_bound = false;
        if !self.draws.is_empty() && !sprites_only {
            let (vertex_buffer, index_buffer) = self.prepared_dynamic_buffers();
            let mut cpu_buffers_bound = false;

            let preserve_order = !depth_writing_phase && self.draws.iter().any(|draw| compositing_requires_order(draw.alpha_mode));
            for (alpha_mode, draw_range) in model_phase_runs(
                self.draws.iter().map(|draw| draw.alpha_mode), preserve_order, depth_writing_phase,
            ).filter(|(mode, _)| self.model_alpha_mask & (1 << mode.index()) != 0
                && legacy_effects.is_none_or(|encoded| super::legacy_blend::eligible(*mode) == encoded))
            {
                let pipeline = if legacy_effects == Some(true) {
                    self.legacy_blend_pipelines[self.legacy_blend_pipeline_bank_index()]
                        .model[alpha_mode.index()].as_ref()
                } else if studio_capture {
                    self.studio_capture_pipelines[alpha_mode.index()].as_ref()
                } else if authored_glow_only {
                    self.model_glow_pipelines[alpha_mode.index()].as_ref()
                } else {
                    self.model_pipelines[alpha_mode.index()].as_ref()
                };
                let Some(pipeline) = pipeline else {
                    continue;
                };
                if legacy_effects != Some(true) && !studio_capture && alpha_mode != DynamicModelAlphaMode::Glass && (self.model_render_bundles || self.igpu_ab_mode & 4 != 0) && !preserve_order
                    && super::bundles::eligible_pass(self.rt_prepared, excluded_entity, authored_glow_only)
                {
                    if let Some((bundle, represented_draws, last_texture)) = self.model_bundles.executable(
                        alpha_mode, camera, &self.lighting_bind_group, pipeline, vertex_buffer, index_buffer,
                    ) {
                        super::bundles::execute_and_restore_model_state(
                            pass, bundle, camera, &self.lighting_bind_group, pipeline, vertex_buffer, index_buffer, last_texture,
                        );
                        if capture_calls {
                            calls.bundle_executes += 1;
                            calls.bundle_draw_indexed += represented_draws;
                        }
                        // Restore the state left by the equivalent direct draws.
                        // execute_bundles clears pipeline, bind groups and buffers;
                        // callers and subsequent modes retain the old contract.
                        if capture_calls {
                            calls.set_pipeline += 1;
                            calls.set_vertex_buffer += 1;
                            calls.set_index_buffer += 1;
                            calls.set_bind_group += 3;
                        }
                        cpu_buffers_bound = true;
                        lighting_bound = true;
                        continue;
                    }
                }
                if !cpu_buffers_bound {
                    if capture_calls { calls.set_vertex_buffer += 1; }
                    pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                    if capture_calls { calls.set_index_buffer += 1; }
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    if capture_calls { calls.set_bind_group += 1; }
                    pass.set_bind_group(0, camera, &[]);
                    cpu_buffers_bound = true;
                }
                let pipeline =
                    if let Some((models, scene)) = rt_receivers.filter(|_| self.rt_prepared) {
                        let receiver_pipeline = match alpha_mode {
                            DynamicModelAlphaMode::Opaque => Some(&models.opaque),
                            DynamicModelAlphaMode::Mask => Some(&models.mask),
                            DynamicModelAlphaMode::Blend => Some(&models.blend),
                            DynamicModelAlphaMode::MaskBlend => Some(&models.mask_blend),
                            _ => None,
                        };
                        if let Some(receiver_pipeline) = receiver_pipeline {
                            if capture_calls { calls.set_vertex_buffer += 1; }
                            pass.set_vertex_buffer(
                                1,
                                self.rt_raw_color_buffer
                                    .as_ref()
                                    .expect("RT receiver colors prepared")
                                    .slice(..),
                            );
                            if capture_calls { calls.set_bind_group += 1; }
                            pass.set_bind_group(2, &models.lights, &[]);
                            if capture_calls { calls.set_bind_group += 1; }
                            pass.set_bind_group(3, scene, &[]);
                            receiver_pipeline
                        } else {
                            pipeline
                        }
                    } else {
                        pipeline
                    };
                if capture_calls { calls.set_pipeline += 1; }
                pass.set_pipeline(pipeline);
                if !lighting_bound {
                    if capture_calls { calls.set_bind_group += 1; }
                    pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                    lighting_bound = true;
                }
                if alpha_mode == DynamicModelAlphaMode::Glass {
                    let Some(glass) = self.glass_bind_group.as_ref() else { continue; };
                    pass.set_bind_group(2, glass, &[]);
                }
                // Track only this pipeline's bindings: subsequent pipelines,
                // draw_phase invocations and passes always start afresh.
                let mut current_texture = None;
                for (draw, indices) in model_runs(self.draws.iter().skip(draw_range.start).take(draw_range.end - draw_range.start).filter(|draw| {
                    draw.alpha_mode == alpha_mode
                        && Some(draw.entity_num) != excluded_entity
                        && (!authored_glow_only || draw.authored_glow)
                        && !draw.portal_only
                }), self.dynamic_batch_draws) {
                    let bind_group = draw
                        .texture_key
                        .as_ref()
                        .and_then(|key| self.textures.get(key))
                        .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                    if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                        || !current_texture.is_some_and(|current| std::ptr::eq(current, bind_group))
                    {
                        if capture_calls { calls.set_bind_group += 1; }
                        pass.set_bind_group(1, bind_group, &[]);
                        current_texture = Some(bind_group);
                    }
                    if capture_calls { calls.cpu_draw_indexed += 1; }
                    pass.draw_indexed(indices, draw.base_vertex, 0..1);
                }
            }
        }

        // misc_model_static billboards with the opaque/alpha-tested models (static_impostors.rs).
        if depth_writing_phase && !sprites_only && legacy_effects.is_none() && !studio_capture && !authored_glow_only {
            self.draw_static_impostors(pass, camera);
        }
        if legacy_effects != Some(true) {
            let has_fx_sprites_in_phase = self.fx_sprite_draws.iter().any(|draw| {
                dynamic_model_writes_depth(draw.alpha_mode) == depth_writing_phase
                    && self.fx_admitted(draw)
                    && Some(draw.entity_num) != excluded_entity
                    && (!authored_glow_only || draw.authored_glow)
            });
            if has_fx_sprites_in_phase {
                let timed_pass = if depth_writing_phase {
                    GpuPass::FxSpritesOpaque
                } else {
                    GpuPass::FxSpritesTranslucent
                };
                if let Some(profiler) = gpu_profiler.as_deref_mut() {
                    profiler.write_render_pass_timestamp(pass, timed_pass, false);
                }
                if capture_calls { calls.set_vertex_buffer += 1; }
                pass.set_vertex_buffer(0, self.fx_sprite_instance_buffer.slice(..));
                if capture_calls { calls.set_bind_group += 1; }
                pass.set_bind_group(0, camera, &[]);
                let preserve_order = !depth_writing_phase && self.fx_sprite_draws.iter().any(|draw| compositing_requires_order(draw.alpha_mode));
                for (alpha_mode, draw_range) in model_phase_runs(
                    self.fx_sprite_draws.iter().map(|draw| draw.alpha_mode), preserve_order, depth_writing_phase,
                )
                    // FX sprite pipelines are intentionally lazy.  Only visit alpha
                    // modes that actually have sprite draws this frame; otherwise a
                    // missing (correctly-unbuilt) pipeline would be mistaken for an
                    // error when GPU FX is enabled.
                    .filter(|(mode, _)| {
                        self.fx_sprite_draws.iter().any(|draw| {
                            draw.alpha_mode == *mode
                                && self.fx_admitted(draw)
                                && Some(draw.entity_num) != excluded_entity
                                && (!authored_glow_only || draw.authored_glow)
                        })
                    })
                {
                    if !self.fx_shapes_mixed {
                        let pipeline = if authored_glow_only {
                            self.fx_sprite_glow_pipelines[alpha_mode.index()].as_ref()
                        } else {
                            self.fx_sprite_pipeline(alpha_mode)
                        };
                        if let Some(pipeline) = pipeline {
                            if capture_calls { calls.set_pipeline += 1; }
                            pass.set_pipeline(pipeline);
                            lighting_bound = false;
                            let mut current_texture = None;
                            for (draw, instances) in fx_runs(self.fx_sprite_draws.iter().skip(draw_range.start).take(draw_range.end - draw_range.start).filter(|draw| {
                                draw.alpha_mode == alpha_mode
                                    && self.fx_admitted(draw)
                                    && Some(draw.entity_num) != excluded_entity
                                    && (!authored_glow_only || draw.authored_glow)
                            }), self.dynamic_batch_draws) {
                                let bind_group = draw.texture_key.as_ref()
                                    .and_then(|key| self.textures.get(key))
                                    .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                                if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                                    || !current_texture.is_some_and(|current| std::ptr::eq(current, bind_group))
                                {
                                    if capture_calls { calls.set_bind_group += 1; }
                                    pass.set_bind_group(1, bind_group, &[]);
                                    current_texture = Some(bind_group);
                                }
                                if capture_calls { calls.fx_draw += 1; }
                                pass.draw(0..if draw.lightning { 144 } else { 6 }, instances);
                            }
                        }
                    } else {
                        let mut current_shader = None;
                        let mut current_texture = None;
                        for (draw, instances) in fx_runs(self.fx_sprite_draws.iter().skip(draw_range.start).take(draw_range.end - draw_range.start).filter(|draw| {
                            draw.alpha_mode == alpha_mode
                                && self.fx_admitted(draw)
                                && Some(draw.entity_num) != excluded_entity
                                && (!authored_glow_only || draw.authored_glow)
                        }), self.dynamic_batch_draws) {
                            if current_shader != Some(draw.shader()) {
                                let pipeline = if draw.rope {
                                    self.fx_rope_pipeline.as_ref()
                                } else if draw.saber {
                                    self.fx_saber_pipelines[if authored_glow_only { SaberPipeline::Glow }
                                        else { SaberPipeline::Scene } as usize].as_ref()
                                } else if authored_glow_only {
                                    self.fx_sprite_glow_pipelines[alpha_mode.index()].as_ref()
                                } else {
                                    self.fx_sprite_pipeline(alpha_mode)
                                };
                                // Shader/PSO work is queued in the background only
                                // when there is a live rope or blade to draw.
                                let Some(pipeline) = pipeline else { continue; };
                                if capture_calls { calls.set_pipeline += 1; }
                                pass.set_pipeline(pipeline);
                                lighting_bound = false;
                                current_shader = Some(draw.shader());
                                current_texture = None;
                            }
                            let bind_group = draw
                                .texture_key
                                .as_ref()
                                .and_then(|key| self.textures.get(key))
                                .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                            if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                                || !current_texture.is_some_and(|current| std::ptr::eq(current, bind_group))
                            {
                                if capture_calls { calls.set_bind_group += 1; }
                                pass.set_bind_group(1, bind_group, &[]);
                                current_texture = Some(bind_group);
                            }
                            if capture_calls { calls.fx_draw += 1; }
                            pass.draw(0..draw.vertices(), instances);
                        }
                    }
                }
                if let Some(profiler) = gpu_profiler.as_deref_mut() {
                    profiler.write_render_pass_timestamp(pass, timed_pass, true);
                }
            }

            // GPU-resident effects use the SAME material group as FX sprites but
            // their independent group 2 binds persistent spawn data, draw slots and
            // the demo/FX clock. They never borrow Ghoul2's group 2 or weather's.
            if let Some(resident) = self.resident_fx.as_ref().filter(|_| !sprites_only) {
                let relevant = self.resident_fx_draws.iter().any(|draw| {
                    dynamic_model_writes_depth(draw.alpha_mode) == depth_writing_phase
                        && Some(draw.entity_num) != excluded_entity
                        && (!authored_glow_only || draw.authored_glow)
                });
                if relevant {
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_bind_group(2, resident.bind_group(), &[]);
                    if capture_calls { calls.set_bind_group += 2; }
                    let mut last_pipeline = None;
                    let mut last_texture = None;
                    for draw in &self.resident_fx_draws {
                        if dynamic_model_writes_depth(draw.alpha_mode) != depth_writing_phase
                            || Some(draw.entity_num) == excluded_entity
                            || (authored_glow_only && !draw.authored_glow)
                        { continue; }
                        // Stage `glow` replay is never promoted until it has an
                        // independently-specialized FORCE_FOG_BLACK pipeline.
                        if authored_glow_only || draw.authored_glow { continue; }
                        let Some(pipeline) = resident.pipeline(draw.alpha_mode) else { continue; };
                        if !last_pipeline.is_some_and(|mode| mode == draw.alpha_mode) {
                            pass.set_pipeline(pipeline);
                            lighting_bound = false;
                            last_pipeline = Some(draw.alpha_mode);
                            last_texture = None;
                            if capture_calls { calls.set_pipeline += 1; }
                        }
                        let bind_group = draw.texture_key.as_ref()
                            .and_then(|key| self.textures.get(key))
                            .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                        if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                            || !last_texture.is_some_and(|prior| std::ptr::eq(prior, bind_group))
                        {
                            pass.set_bind_group(1, bind_group, &[]);
                            last_texture = Some(bind_group);
                            if capture_calls { calls.set_bind_group += 1; }
                        }
                        pass.draw(0..6, draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
                        if capture_calls { calls.fx_draw += 1; }
                    }
                }
            }

        }

        if !self.skin_draws.is_empty() && !sprites_only {
            if capture_calls { calls.set_bind_group += 1; }
            pass.set_bind_group(0, camera, &[]);
            let preserve_order = !depth_writing_phase && self.skin_draws.iter().any(|draw| compositing_requires_order(draw.alpha_mode));
            for (alpha_mode, draw_range) in model_phase_runs(
                self.skin_draws.iter().map(|draw| draw.alpha_mode), preserve_order, depth_writing_phase,
            ).filter(|(mode, _)| self.skin_alpha_mask & (1 << mode.index()) != 0
                && legacy_effects.is_none_or(|encoded| super::legacy_blend::eligible(*mode) == encoded))
            {
                // Source 1 materials need their own pipeline, so this mode is
                // submitted twice when the frame has both kinds. A frame with no
                // Source character keeps a single pass over a single pipeline,
                // exactly as before.
                let source_variants: &[bool] = if authored_glow_only
                    || self.skin_source_mask & (1 << alpha_mode.index()) == 0
                {
                    &[false]
                } else {
                    &[false, true]
                };
                for &source_material in source_variants {
                    let pipeline = if legacy_effects == Some(true) {
                        self.legacy_blend_pipelines[self.legacy_blend_pipeline_bank_index()]
                            .skin[alpha_mode.index()].as_ref()
                    } else if authored_glow_only {
                        self.skin_glow_pipelines[alpha_mode.index()].as_ref()
                    } else if source_material {
                        self.skin_source_pipelines[alpha_mode.index()].as_ref()
                    } else {
                        self.skin_pipelines[alpha_mode.index()].as_ref()
                    };
                    let Some(pipeline) = pipeline else {
                        continue;
                    };
                    if capture_calls { calls.set_pipeline += 1; }
                    pass.set_pipeline(pipeline);
                    if !lighting_bound {
                        if capture_calls { calls.set_bind_group += 1; }
                        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                        lighting_bound = true;
                    }
                    if capture_calls { calls.set_bind_group += 1; }
                    pass.set_bind_group(2, &self.skin_bind_group, &[]);
                    if alpha_mode == DynamicModelAlphaMode::Glass {
                        let Some(glass) = self.glass_bind_group.as_ref() else { continue; };
                        pass.set_bind_group(3, glass, &[]);
                    }
                    let mut current_texture = None;
                    let mut current_mesh = None;
                    for draw in self.skin_draws.iter().skip(draw_range.start).take(draw_range.end - draw_range.start).filter(|draw| {
                        draw.alpha_mode == alpha_mode
                            && draw.skin_gore.is_none()
                            && draw.source_material == source_material
                            && Some(draw.entity_num) != excluded_entity
                            && (!authored_glow_only || draw.authored_glow)
                            && !draw.portal_only
                    }) {
                        let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else {
                            continue;
                        };
                        let bind_group = draw
                            .texture_key
                            .as_ref()
                            .and_then(|key| self.textures.get(key))
                            .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                        if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                            || !current_mesh.is_some_and(|current| std::ptr::eq(current, mesh))
                        {
                            if capture_calls { calls.set_vertex_buffer += 1; }
                            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                            if capture_calls { calls.set_index_buffer += 1; }
                            pass.set_index_buffer(
                                mesh.index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            current_mesh = Some(mesh);
                        }
                        if !(self.model_state_cache || self.igpu_ab_mode & 2 != 0)
                            || !current_texture.is_some_and(|current| std::ptr::eq(current, bind_group))
                        {
                            if capture_calls { calls.set_bind_group += 1; }
                            pass.set_bind_group(1, bind_group, &[]);
                            current_texture = Some(bind_group);
                        }
                        if capture_calls { calls.skin_draw_indexed += 1; }
                        pass.draw_indexed(
                            0..mesh.index_count,
                            0,
                            draw.first_instance
                                ..draw.first_instance.saturating_add(draw.instance_count),
                        );
                    }
                }
            }
        }
        // Draw the actual SkinGore UV-mask overlays only in the regular
        // depth-writing model phase. The shader discards undamaged fragments;
        // the stock JKA pipelines never see this additional material.
        if depth_writing_phase && !authored_glow_only && legacy_effects.is_none() {
            if let Some(gpu) = self.skin_gore_gpu.as_ref() {
                if let Some(pipeline) = gpu.pipeline.as_ref() {
                    let mut bound = false;
                    for draw in self.skin_draws.iter().filter(|d| d.skin_gore.is_some()
                        && !d.portal_only && Some(d.entity_num) != excluded_entity) {
                        let Some(group) = draw.skin_gore.as_ref().and_then(|key| gpu.bind_group(key)) else { continue; };
                        let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else { continue; };
                        if !bound {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, camera, &[]);
                            pass.set_bind_group(2, &self.skin_bind_group, &[]);
                            if capture_calls { calls.set_pipeline += 1; calls.set_bind_group += 2; }
                            if !lighting_bound {
                                pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                                lighting_bound = true;
                                if capture_calls { calls.set_bind_group += 1; }
                            }
                            bound = true;
                        }
                        let texture_group = draw.texture_key.as_ref()
                            .and_then(|key| self.textures.get(key))
                            .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                        pass.set_bind_group(1, texture_group, &[]);
                        pass.set_bind_group(3, group, &[]);
                        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..mesh.index_count, 0,
                            draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
                        if capture_calls { calls.set_bind_group += 2; calls.set_vertex_buffer += 1;
                            calls.set_index_buffer += 1; calls.skin_draw_indexed += 1; }
                    }
                }
            }
        }
        if !depth_writing_phase && !authored_glow_only && !studio_capture && !sprites_only
            && legacy_effects != Some(true)
        {
            self.draw_speed_smear(pass, camera, excluded_entity);
        }
        if capture_calls { self.perf_phase_calls.set(calls); }
        if let Some(started) = phase_started {
            self.perf_phase_cpu_ms.set(self.perf_phase_cpu_ms.get()
                + started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub(in crate::renderer) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
    ) {
        for depth_writing_phase in [true, false] {
            self.draw_phase(pass, camera, depth_writing_phase, None, None, None, false);
        }
    }

    pub(in crate::renderer) fn draw_studio_capture<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,camera:&'a wgpu::BindGroup) {
        for phase in [true,false] {
            self.draw_phase_inner(pass,camera,phase,None,None,None,false,true,None);
        }
    }

    pub(in crate::renderer) fn draw_excluding_entity<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        excluded_entity: u16,
    ) {
        for depth_writing_phase in [true, false] {
            self.draw_phase(
                pass,
                camera,
                depth_writing_phase,
                None,
                None,
                Some(excluded_entity),
                false,
            );
        }
    }

    /// Replay only exact JKA shader stages marked `glow` into the authored
    /// glow source. Geometry/material pipelines remain identical to the visible
    /// scene; submission alone is filtered.
    pub(in crate::renderer) fn draw_authored_glow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
    ) {
        for depth_writing_phase in [true, false] {
            self.draw_phase(
                pass,
                camera,
                depth_writing_phase,
                None,
                None,
                None,
                true,
            );
        }
    }

    pub(in crate::renderer) fn draw_wireframe<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        mask: u32,
    ) {
        // Dynamic classes (players, entities, effects) stay depth-tested: players
        // can spawn FX and models, so showing them through walls would be a wallhack.
        if mask & crate::renderer::DynamicWireframeClass::Entity.mask_bit() != 0 {
            self.draw_static_impostors_wire(pass, camera);
        }
        if let Some(pipeline) = &self.wireframe_pipeline {
            let mut bound = false;
            for draw in self
                .draws
                .iter()
                .filter(|draw| mask & draw.wireframe_class.mask_bit() != 0)
            {
                if !bound {
                    pass.set_pipeline(pipeline);
                    let (vertex_buffer, index_buffer) = self.prepared_dynamic_buffers();
                    pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                    pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.set_bind_group(0, camera, &[]);
                    // Keep slot 1 layout-compatible even though fs_wireframe does
                    // not sample it. Debug overlays share the normal model
                    // pipeline layout, so relying on whatever another overlay
                    // left bound here is invalid in WGPU.
                    pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                    bound = true;
                }
                pass.draw_indexed(
                    draw.first_index..draw.first_index.saturating_add(draw.index_count),
                    draw.base_vertex,
                    0..1,
                );
            }
        }

        if let Some(pipeline) = &self.fx_sprite_wireframe_pipeline {
            let mut bound = false;
            for draw in self
                .fx_sprite_draws
                .iter()
                .filter(|draw| mask & draw.wireframe_class.mask_bit() != 0 && draw.shader() == super::pipelines::FxShader::Sprite)
            {
                if !bound {
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, self.fx_sprite_instance_buffer.slice(..));
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                    bound = true;
                }
                pass.draw(
                    0..draw.vertices(),
                    draw.first_instance..draw.first_instance.saturating_add(draw.instance_count),
                );
            }
        }

        for (shape, pipeline) in [
            (super::pipelines::FxShader::Rope, &self.fx_rope_wireframe_pipeline),
            (super::pipelines::FxShader::Saber, &self.fx_saber_pipelines[SaberPipeline::Wireframe as usize]),
        ] {
            let Some(pipeline) = pipeline else { continue; };
            let mut bound = false;
            for draw in self.fx_sprite_draws.iter()
                .filter(|draw| draw.shader() == shape && mask & draw.wireframe_class.mask_bit() != 0)
            {
                if !bound {
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, self.fx_sprite_instance_buffer.slice(..));
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                    bound = true;
                }
                pass.draw(0..draw.vertices(),
                    draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
            }
        }

        if let Some(pipeline) = &self.skin_wireframe_pipeline {
            let mut bound = false;
            for draw in self
                .skin_draws
                .iter()
                .filter(|draw| draw.skin_gore.is_none() && mask & draw.wireframe_class.mask_bit() != 0)
            {
                let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else {
                    continue;
                };
                if !bound {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                    pass.set_bind_group(2, &self.skin_bind_group, &[]);
                    bound = true;
                }
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    0..mesh.index_count,
                    0,
                    draw.first_instance..draw.first_instance.saturating_add(draw.instance_count),
                );
            }
        }
    }

    /// Adds depth-writing entities to the scene depth prepass, making linear
    /// depth the authoritative nearest-opaque depth. Fog and the other post
    /// consumers then read each entity's own depth instead of the BSP behind it.
    /// Requires `prepare` to have run for this frame.
    pub(in crate::renderer) fn draw_prepass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
    ) {
        self.draw_static_impostors_prepass(pass, camera);
        // DLSS: entities write their own motion vectors instead of keeping
        // the world's. r_motionBlur needs them for skinned models (models/motion.rs).
        if let Some(skin_motion) = self.motion.skin_bind_group().filter(|_| self.object_motion || self.object_blur) {
            let dlss = self.motion.pipelines.as_ref().filter(|_| self.object_motion);
            let blur = self.motion.blur_pipelines.as_ref().filter(|_| self.object_blur);
            let skin = blur.map(|[opaque, mask]| (opaque, mask))
                .or_else(|| dlss.map(|dlss| (&dlss.skin, &dlss.skin_mask)));
            if let Some((skin, skin_mask)) = skin {
                let (md3, md3_mask) = dlss.map_or((&self.prepass_pipeline, &self.prepass_mask_pipeline),
                    |dlss| (&dlss.md3, &dlss.md3_mask));
                self.draw_depth_only_impl(pass, camera, [(md3, skin), (md3_mask, skin_mask)], None, Some(skin_motion));
                return;
            }
        }
        self.draw_depth_only(
            pass,
            camera,
            [
                (&self.prepass_pipeline, &self.skin_prepass_pipeline),
                (
                    &self.prepass_mask_pipeline,
                    &self.skin_prepass_mask_pipeline,
                ),
            ],
        );
    }

    /// Adds dynamic entities to the one-target rain lean-depth prepass.
    pub(in crate::renderer) fn draw_rain_prepass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
    ) {
        self.draw_depth_only(
            pass,
            camera,
            [
                (&self.rain_prepass_pipeline, &self.skin_rain_prepass_pipeline),
                (
                    &self.rain_prepass_mask_pipeline,
                    &self.skin_rain_prepass_mask_pipeline,
                ),
            ],
        );
    }

    /// Draws this frame's depth-writing entities into a shadow layer.
    /// `camera` is a camera-layout bind group holding the light's view-projection.
    /// Requires `prepare` and a matching `ensure_entity_shadow_pipelines`.
    pub(in crate::renderer) fn draw_entity_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        reverse_z: bool,
        entities: Option<&std::collections::HashSet<u16>>,
    ) {
        let Some([md3, md3_mask, skin, skin_mask]) =
            self.entity_shadow_pipelines[usize::from(reverse_z)].as_ref()
        else {
            return;
        };
        self.draw_depth_only_filtered(pass, camera, [(md3, skin), (md3_mask, skin_mask)], entities);
    }

    /// Shared opaque + alpha-tested entity draw loop for every depth-only pass.
    /// `pipelines` is [(md3, ghoul2 skin); opaque, then alpha-tested].
    pub(in crate::renderer) fn draw_depth_only<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera: &'a wgpu::BindGroup,
        pipelines: [(&'a wgpu::RenderPipeline, &'a wgpu::RenderPipeline); 2],
    ) {
        self.draw_depth_only_filtered(pass,camera,pipelines,None);
    }

    pub(in crate::renderer) fn draw_local_entity_shadow<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup,
        entities: &std::collections::HashSet<u16>,
    ) {
        let Some([md3,md3_mask,skin,skin_mask]) = self.entity_shadow_pipelines[0].as_ref() else { return; };
        self.draw_depth_only_filtered(pass,camera,[(md3,skin),(md3_mask,skin_mask)],Some(entities));
    }

    /// cg_shadows 3 atlas tiles: the Depth16Unorm slot of `ensure_character_map_pipelines`.
    pub(in crate::renderer) fn draw_character_map_shadow<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup,
        entities: &std::collections::HashSet<u16>,
    ) {
        let Some([md3,md3_mask,skin,skin_mask]) = self.entity_shadow_pipelines[2].as_ref() else { return; };
        self.draw_depth_only_filtered(pass,camera,[(md3,skin),(md3_mask,skin_mask)],Some(entities));
    }

    fn draw_depth_only_filtered<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup,
        pipelines: [(&'a wgpu::RenderPipeline, &'a wgpu::RenderPipeline); 2],
        entities: Option<&std::collections::HashSet<u16>>,
    ) {
        self.draw_depth_only_impl(pass, camera, pipelines, entities, None);
    }

    /// `skin_motion`: group 3 of the DLSS Ghoul2 motion prepass pipelines.
    fn draw_depth_only_impl<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup,
        pipelines: [(&'a wgpu::RenderPipeline, &'a wgpu::RenderPipeline); 2],
        entities: Option<&std::collections::HashSet<u16>>,
        skin_motion: Option<&'a wgpu::BindGroup>,
    ) {
        let prepass_modes = [
            (
                DynamicModelAlphaMode::Opaque,
                pipelines[0].0,
                pipelines[0].1,
            ),
            (DynamicModelAlphaMode::Mask, pipelines[1].0, pipelines[1].1),
        ];
        if !self.draws.is_empty() {
            let (vertex_buffer, index_buffer) = self.prepared_dynamic_buffers();
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_bind_group(0, camera, &[]);
            for (alpha_mode, pipeline, _) in prepass_modes {
                let mut bound = false;
                let masked = alpha_mode == DynamicModelAlphaMode::Mask;
                for (draw, indices) in super::submission::depth_runs(
                    self.draws.iter().filter(|draw| draw.alpha_mode == alpha_mode
                        && !draw.portal_only
                        && entities.is_none_or(|e| e.contains(&draw.entity_num))),
                    self.dynamic_batch_draws,
                    masked,
                ) {
                    if !bound {
                        pass.set_pipeline(pipeline);
                        // Opaque depth never samples the texture; one bind keeps
                        // the layout satisfied without per-draw state changes.
                        pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                        bound = true;
                    }
                    if masked {
                        let bind_group = draw
                            .texture_key
                            .as_ref()
                            .and_then(|key| self.textures.get(key))
                            .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                        pass.set_bind_group(1, bind_group, &[]);
                    }
                    pass.draw_indexed(indices, draw.base_vertex, 0..1);
                }
            }
        }

        if !self.skin_draws.is_empty() {
            pass.set_bind_group(0, camera, &[]);
            for (alpha_mode, _, pipeline) in prepass_modes {
                let mut bound = false;
                for draw in self
                    .skin_draws
                    .iter()
                    .filter(|draw| draw.skin_gore.is_none() && draw.alpha_mode == alpha_mode && !draw.portal_only)
                {
                    let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else {
                        continue;
                    };
                    if !bound {
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(1, &self.fallback_bind_group, &[]);
                        pass.set_bind_group(2, &self.skin_bind_group, &[]);
                        if let Some(group) = skin_motion {
                            pass.set_bind_group(3, group, &[]);
                        }
                        bound = true;
                    }
                    if alpha_mode == DynamicModelAlphaMode::Mask {
                        let bind_group = draw
                            .texture_key
                            .as_ref()
                            .and_then(|key| self.textures.get(key))
                            .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
                        pass.set_bind_group(1, bind_group, &[]);
                    }
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    let end = draw.first_instance.saturating_add(draw.instance_count);
                    if entities.is_none() {
                        pass.draw_indexed(0..mesh.index_count,0,draw.first_instance..end);
                        continue;
                    }
                    let mut start = draw.first_instance;
                    while start < end {
                        let eligible = |instance: u32| entities.is_none_or(|e|
                            self.skin_instance_entities.get(instance as usize).is_none_or(|id| e.contains(id)));
                        if !eligible(start) { start += 1; continue; }
                        let mut run_end = start + 1;
                        while run_end < end && eligible(run_end) { run_end += 1; }
                        pass.draw_indexed(0..mesh.index_count,0,start..run_end);
                        start = run_end;
                    }
                }
            }
        }
    }
}
