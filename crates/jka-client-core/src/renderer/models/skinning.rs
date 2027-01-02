//! Models skinning.
use crate::renderer::{
    scene,
    storage_buffer_entry, Arc, DynamicModelAlphaMode, DynamicModelRenderer, DynamicModelSurface,
    DynamicModelVertex, DynamicPreparedDraw, EntityAmbientLightingMode, EntityLightMemo, Entry, Ghoul2RtComputeBatch,
    Ghoul2RtComputeMesh, Ghoul2RtInputVertex, Ghoul2RtSkinningResources, HashMap, PipelineJobKey,
    PipelineJobManager, RayTracedSkinnedMeshKey, RayTracedSkinnedPrepared,
    DYNAMIC_MODEL_VERTEX_WORDS,
};
use bytemuck::Zeroable;
use wgpu::util::DeviceExt;

#[cfg(test)]
#[path = "state_tests.rs"]
pub mod state_tests;

/// Publish raster-visible ranges and independent RT casters after geometry packing.
/// The indices remain local to each surface, and only opaque/masked stages cast.
#[inline]
#[allow(clippy::too_many_arguments)]
fn record_rt_surface_ranges(
    draws: &mut Vec<DynamicPreparedDraw>,
    rt_casters: &mut Vec<RayTracedSkinnedPrepared>,
    surface: &DynamicModelSurface,
    texture_key: Option<super::slots::SlotKey>,
    base_vertex: u32,
    first_index: u32,
    vertex_count: usize,
    index_count: usize,
) {
    if surface.raster_visible {
        draws.push(DynamicPreparedDraw {
            entity_num: surface.entity_num, portal_only: surface.portal_only,
            first_index,
            index_count: u32::try_from(index_count).unwrap_or(u32::MAX),
            base_vertex: i32::try_from(base_vertex).unwrap_or(i32::MAX),
            texture_key,
            alpha_mode: surface.alpha_mode,
            wireframe_class: surface.wireframe_class,
            authored_glow: surface.authored_glow,
        });
    }
    if matches!(
        surface.alpha_mode,
        DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
    ) {
        if let Some(mesh_key) = surface.rt_skinned_key.as_ref() {
            rt_casters.push(RayTracedSkinnedPrepared {
                key: RayTracedSkinnedMeshKey {
                    entity_num: surface.entity_num,
                    mesh_key: Arc::clone(mesh_key),
                    non_opaque: surface.alpha_mode == DynamicModelAlphaMode::Mask,
                },
                first_vertex: base_vertex,
                vertex_count: u32::try_from(vertex_count).unwrap_or(u32::MAX),
                first_index,
                index_count: u32::try_from(index_count).unwrap_or(u32::MAX),
                alpha_texture: surface.texture.clone(),
            });
        }
    }
}

impl DynamicModelRenderer {
    pub(in crate::renderer) fn ensure_rt_skinning_resources(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
    ) -> bool {
        if self.rt_skinning.is_some() {
            return true;
        }
        let job_key = PipelineJobKey::new("ghoul2-rt-skinning", 0, 0);
        if let Some(resources) = jobs.take_ready::<Ghoul2RtSkinningResources>(job_key) {
            self.rt_skinning = Some(resources);
            self.rebuild_rt_skinning_global_bind_group(device);
            rverbose!(1, "RT Shadows: Ghoul2 compute-skin path initialized (RT-only; normal GPU skinning unchanged when RT is off)");
            return true;
        }

        let device = device.clone();
        let skin_bone_buffer = self.skin_bone_buffer.clone();
        let skin_draw_buffer = self.skin_draw_buffer.clone();
        jobs.request(job_key, "Ghoul2 RT skinning compute pipeline", move || {
            let mesh_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA Ghoul2 RT compute mesh layout"),
                entries: &[
                    storage_buffer_entry(0, true, wgpu::ShaderStages::COMPUTE),
                    storage_buffer_entry(1, true, wgpu::ShaderStages::COMPUTE),
                ],
            });
            let global_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA Ghoul2 RT compute global layout"),
                entries: &[
                    storage_buffer_entry(0, true, wgpu::ShaderStages::COMPUTE),
                    storage_buffer_entry(1, true, wgpu::ShaderStages::COMPUTE),
                    storage_buffer_entry(2, false, wgpu::ShaderStages::COMPUTE),
                ],
            });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA Ghoul2 RT compute skinning pipeline layout"),
                bind_group_layouts: &[Some(&mesh_layout), Some(&global_layout)],
                immediate_size: 0,
            });
            // The compute shader writes DynamicModelVertex through a raw
            // array<u32>, so its stride is a literal. api.rs pins the struct to
            // DYNAMIC_MODEL_VERTEX_WORDS; this pins the shader to the same
            // number, because a silent desync writes every skinned vertex at the
            // wrong offset instead of failing.
            let source = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/models/ghoul2_skin_compute.slang"));
            assert!(
                source.contains(&format!("output_vertex * {DYNAMIC_MODEL_VERTEX_WORDS}u")),
                "ghoul2_skin_compute.slang write_vertex stride must be {DYNAMIC_MODEL_VERTEX_WORDS} words"
            );
            let shader = crate::renderer::slang_source::no_module(&device);
            let pipeline = super::native::compute(&device,source, &[&[0,1],&[0,1,2]],(64,1,1),&wgpu::ComputePipelineDescriptor {
                label: Some("JKA Ghoul2 RT compute skinning pipeline"),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
            let vertex_capacity = 4096;
            let index_capacity = 4096;
            let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA RT skinned dynamic vertex buffer"),
                size: vertex_capacity,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::BLAS_INPUT,
                mapped_at_creation: false,
            });
            let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA RT skinned dynamic index buffer"),
                size: index_capacity,
                usage: wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::BLAS_INPUT,
                mapped_at_creation: false,
            });
            let global_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("JKA Ghoul2 RT compute global bind group"),
                layout: &global_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: skin_bone_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: skin_draw_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: vertex_buffer.as_entire_binding(),
                    },
                ],
            });
            Ghoul2RtSkinningResources {
                mesh_layout,
                global_layout,
                pipeline,
                meshes: HashMap::new(),
                vertex_buffer,
                index_buffer,
                vertex_capacity,
                index_capacity,
                global_bind_group,
                batches: Vec::new(),
                casters: Vec::new(),
            }
        });
        false
    }

    pub(in crate::renderer) fn ensure_rt_skinning_capacity(
        &mut self,
        device: &wgpu::Device,
        vertex_required: u64,
        index_required: u64,
    ) {
        let Some(rt) = self.rt_skinning.as_mut() else {
            return;
        };
        let mut vertex_changed = false;
        if vertex_required > rt.vertex_capacity {
            rt.vertex_capacity = vertex_required.next_power_of_two().max(4096);
            rt.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA RT skinned dynamic vertex buffer"),
                size: rt.vertex_capacity,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::BLAS_INPUT,
                mapped_at_creation: false,
            });
            vertex_changed = true;
        }
        if index_required > rt.index_capacity {
            rt.index_capacity = index_required.next_power_of_two().max(4096);
            rt.index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA RT skinned dynamic index buffer"),
                size: rt.index_capacity,
                usage: wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::BLAS_INPUT,
                mapped_at_creation: false,
            });
        }
        if vertex_changed {
            self.rebuild_rt_skinning_global_bind_group(device);
        }
    }

    pub(in crate::renderer) fn rebuild_rt_skinning_global_bind_group(
        &mut self,
        device: &wgpu::Device,
    ) {
        let Some(rt) = self.rt_skinning.as_mut() else {
            return;
        };
        rt.global_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA Ghoul2 RT compute global bind group"),
            layout: &rt.global_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.skin_bone_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.skin_draw_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: rt.vertex_buffer.as_entire_binding(),
                },
            ],
        });
    }

    pub(in crate::renderer) fn encode_rt_skinning(&self, encoder: &mut wgpu::CommandEncoder) {
        if !self.rt_prepared {
            return;
        }
        let Some(rt) = self.rt_skinning.as_ref() else {
            return;
        };
        if rt.batches.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("JKA Ghoul2 RT compute skinning"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&rt.pipeline);
        pass.set_bind_group(1, &rt.global_bind_group, &[]);
        for batch in &rt.batches {
            let Some(mesh) = rt.meshes.get(&batch.mesh_key) else {
                continue;
            };
            if mesh.vertex_count == 0 || batch.instance_count == 0 {
                continue;
            }
            pass.set_bind_group(0, &mesh.bind_group, &[]);
            pass.dispatch_workgroups(mesh.vertex_count.div_ceil(64), batch.instance_count, 1);
        }
    }

    pub(in crate::renderer) fn rt_skinned_casters(&self) -> &[RayTracedSkinnedPrepared] {
        self.rt_skinning
            .as_ref()
            .filter(|_| self.rt_prepared)
            .map_or(&[], |rt| rt.casters.as_slice())
    }

    pub(in crate::renderer) fn rt_skinning_buffers(
        &self,
    ) -> Option<(&wgpu::Buffer, &wgpu::Buffer)> {
        let rt = self.rt_skinning.as_ref().filter(|_| self.rt_prepared)?;
        Some((&rt.vertex_buffer, &rt.index_buffer))
    }

    pub(in crate::renderer) fn prepare_rt_skinned(
        &mut self,
        brightness: &mut crate::renderer::brightness::BakedBrightness,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surfaces: &[DynamicModelSurface],
        camera_position: glam::Vec3,
        classic_grid: Option<&scene::ClassicEntityLightGrid>,
        rt_receivers: bool,
        prepare_authored_glow: bool,
    ) -> bool {
        if !self.ensure_rt_skinning_resources(jobs, device) {
            return false;
        }
        let mut raw_colors = std::mem::take(&mut self.scratch_raw_colors);
        raw_colors.clear();
        self.draws.clear();
        self.fx_sprite_draws.clear();
        self.fx_shapes_mixed = false;
        self.resident_fx_draws.clear();
        self.resident_fx_slots.clear();
        self.resident_fx_frame = None;
        self.resident_fx_requested_modes = 0;
        let mut fx_sprite_instances = std::mem::take(&mut self.scratch_fx_sprite_instances);
        fx_sprite_instances.clear();
        self.skin_draws.clear();
        self.skin_instance_entities.clear();
        self.ghoul2_input_instances = 0;
        self.ghoul2_encoded_draws = 0;

        let mut vertices = std::mem::take(&mut self.scratch_vertices);
        vertices.clear();
        let mut indices = std::mem::take(&mut self.scratch_indices);
        indices.clear();
        let mut bones = std::mem::take(&mut self.scratch_bones);
        bones.clear();
        let mut gpu_draw_data = std::mem::take(&mut self.scratch_draw_data);
        gpu_draw_data.clear();
        let mut bone_offsets = std::mem::take(&mut self.scratch_bone_offsets);
        bone_offsets.clear();
        let mut skin_pending = std::mem::take(&mut self.scratch_skin_pending);
        skin_pending.clear();

        let estimated_vertices = surfaces.iter().map(DynamicModelSurface::vertex_count).sum();
        let estimated_indices = surfaces.iter().map(DynamicModelSurface::index_count).sum();
        vertices.reserve(estimated_vertices);
        indices.reserve(estimated_indices);
        gpu_draw_data.reserve(surfaces.len());
        bone_offsets.reserve(surfaces.len());

        let mut mesh_draw_indices = HashMap::<Arc<str>, Vec<u32>>::new();
        let mut rt_casters = Vec::<RayTracedSkinnedPrepared>::new();
        let mut visible_gpu_draws = 0u32;
        let mut light_memo = EntityLightMemo::new(self.entity_weather_light.clone(), self.entity_map_grade);

        for surface in surfaces {
            // The RT compute-skinning path has no SkinGore material inputs.
            // Do not accidentally paint its entire albedo over the player.
            if surface.ghoul2_gpu.as_ref().is_some_and(|skin| skin.skin_gore.is_some()) {
                continue;
            }
            // Camera-culled RT-only surfaces should never leak into ordinary
            // entity rendering. Non-Ghoul2/non-RT transient surfaces have no
            // reason to survive the presentation cull.
            if !surface.raster_visible && surface.rt_skinned_key.is_none() {
                continue;
            }
            let texture_key = surface
                .raster_visible
                .then(|| {
                    self.ensure_texture(
                        brightness,
                        device,
                        queue,
                        surface.texture.as_ref(),
                        // RT Shadows draws Ghoul2 through compute skinning and
                        // the MD3 pipelines, which have no Source material path,
                        // so this surface only needs its colour map here.
                        None,
                        None,
                    )
                })
                .flatten();
            let first_vertex = vertices.len();
            if self.prepare_fx_surface(surface, &texture_key, &mut vertices, &mut indices,
                &mut fx_sprite_instances) {
                if rt_receivers {
                    raw_colors.extend(vertices[first_vertex..].iter().map(|vertex| vertex.color));
                }
                continue;
            }
            let mut classic_light = if surface.raster_visible
                && (self.entity_ambient_lighting == EntityAmbientLightingMode::BspLightgridClassic
                    || (surface.authored_lighting && self.entity_ambient_lighting == EntityAmbientLightingMode::Off))
                && super::prepare::classic_light_alpha_allowed(surface.alpha_mode) {
                match (surface.lighting_origin, classic_grid) {
                    (Some(origin), Some(grid)) => light_memo.light(
                        grid,
                        origin,
                        self.entity_sun_relight,
                        if self.entity_dlights_rt_per_pixel {
                            &[]
                        } else {
                            &self.entity_dlights[self.entity_dlights_fold_start.min(self.entity_dlights.len())..]
                        },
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
                // GPU cloth writes this reserved range from compute, before
                // raster and BLAS builds read the shared skinned buffer.
                let count = cloth.vertex_count();
                if count == 0 || surface.indices.is_empty() {
                    continue;
                }
                let base_vertex = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
                let first_index = u32::try_from(indices.len()).unwrap_or(u32::MAX);
                vertices.resize(vertices.len() + count, DynamicModelVertex::zeroed());
                if rt_receivers {
                    raw_colors.resize(vertices.len(), cloth.color);
                }
                indices.extend_from_slice(surface.indices.as_slice());
                let water = (surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player)
                    .then(|| self.entity_water.get(&surface.entity_num).copied())
                    .flatten();
                self.cloth_gpu.record(cloth, base_vertex, classic_light, water);
                record_rt_surface_ranges(
                    &mut self.draws, &mut rt_casters, surface, texture_key,
                    base_vertex, first_index, count, surface.indices.len(),
                );
                continue;
            }

            // Rasterized from the bind pose, not from the compute-skinned stream.
            if self.record_speed_smear(device, surface, texture_key.as_ref(), classic_light,
                &mut bones, &mut bone_offsets, &mut gpu_draw_data) {
                continue;
            }
            if let Some(skin) = surface.ghoul2_gpu.as_ref() {
                if skin.vertices.is_empty() || skin.indices.is_empty() || skin.bones.is_empty() {
                    continue;
                }
                let mesh_key = Arc::clone(skin.mesh_key.name());
                let needs_mesh = self
                    .rt_skinning
                    .as_ref()
                    .is_none_or(|rt| !rt.meshes.contains_key(&mesh_key));
                if needs_mesh {
                    let packed = skin
                        .vertices
                        .iter()
                        .map(Ghoul2RtInputVertex::from)
                        .collect::<Vec<_>>();
                    let input_buffer =
                        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some(&format!("JKA Ghoul2 RT compute input {mesh_key}")),
                            contents: bytemuck::cast_slice(packed.as_slice()),
                            usage: wgpu::BufferUsages::STORAGE,
                        });
                    let draw_indices_capacity = 4u64;
                    let draw_indices_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some(&format!("JKA Ghoul2 RT draw indices {mesh_key}")),
                        size: draw_indices_capacity,
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    let rt = self.rt_skinning.as_mut().expect("created above");
                    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("JKA Ghoul2 RT compute mesh bind group {mesh_key}")),
                        layout: &rt.mesh_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: input_buffer.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: draw_indices_buffer.as_entire_binding(),
                            },
                        ],
                    });
                    rt.meshes.insert(
                        Arc::clone(&mesh_key),
                        Ghoul2RtComputeMesh {
                            input_buffer,
                            draw_indices_buffer,
                            draw_indices_capacity,
                            bind_group,
                            vertex_count: u32::try_from(skin.vertices.len()).unwrap_or(u32::MAX),
                            last_used: 0,
                        },
                    );
                }

                let base_vertex = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
                let first_index = u32::try_from(indices.len()).unwrap_or(u32::MAX);
                vertices.resize(
                    vertices.len().saturating_add(skin.vertices.len()),
                    DynamicModelVertex::zeroed(),
                );
                if rt_receivers {
                    raw_colors.resize(vertices.len(), skin.color);
                }
                indices.extend_from_slice(skin.indices.as_slice());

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
                let draw_index = u32::try_from(gpu_draw_data.len()).unwrap_or(u32::MAX);
                // This path never selects a Source material pipeline (see ensure_texture above).
                let mut uniform = Zeroable::zeroed();
                super::prepare::pack_ghoul2_uniform(
                    &mut uniform,
                    skin, classic_light, bone_base, base_vertex, false, None,
                    self.entity_water.get(&surface.entity_num), self.deform_seconds,
                );
                uniform.params[3] |= super::prepare::volume_lit_bit(surface, self.entity_ambient_lighting);
                gpu_draw_data.push(uniform);
                mesh_draw_indices
                    .entry(Arc::clone(&mesh_key))
                    .or_default()
                    .push(draw_index);
                self.ghoul2_input_instances = self.ghoul2_input_instances.saturating_add(1);

                record_rt_surface_ranges(
                    &mut self.draws, &mut rt_casters, surface, texture_key,
                    base_vertex, first_index, skin.vertices.len(), skin.indices.len(),
                );
                if surface.raster_visible {
                    visible_gpu_draws = visible_gpu_draws.saturating_add(1);
                }
                continue;
            }

            if surface.vertices.is_empty() || surface.indices.is_empty() {
                continue;
            }
            self.record_cpu_geometry(surface.geometry_source, surface.vertices.len(), surface.indices.len());
            let base_vertex = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
            let first_index = u32::try_from(indices.len()).unwrap_or(u32::MAX);
            if rt_receivers {
                let textured_rod=super::prepare::is_fishing_textured_rod(surface);
                raw_colors.extend(surface.vertices.iter().map(|vertex| if textured_rod {[1.0;4]} else {vertex.color}));
            }
            if super::prepare::is_fishing_tackle(surface) {
                super::prepare::append_fishing_tackle_vertices(&mut vertices,surface.vertices.as_slice(),classic_light,camera_position,super::prepare::is_fishing_textured_rod(surface));
            } else {
                super::prepare::append_classic_lit_vertices(
                    &mut vertices, surface.vertices.as_slice(), classic_light,
                );
            }
            if let Some(offset) = surface.vertex_translation() {
                super::prepare::translate_vertices(&mut vertices[base_vertex as usize..], offset);
            }
            if surface.wireframe_class == crate::renderer::DynamicWireframeClass::Player {
                if let Some(water) = self.entity_water.get(&surface.entity_num) {
                    for vertex in &mut vertices[base_vertex as usize..] {
                        vertex.water_wetness = water.wetness_at_z(vertex.position[1]);
                    }
                }
            }
            // RT-on keeps each surface's original local index values and uses
            // base_vertex at raster time. The same ranges can therefore feed a
            // BLAS without repacking another index stream.
            indices.extend_from_slice(surface.indices.as_slice());
            record_rt_surface_ranges(
                &mut self.draws, &mut rt_casters, surface, texture_key,
                base_vertex, first_index, surface.vertices.len(), surface.indices.len(),
            );
        }

        // Material shell/custom clones can reference the same physical Ghoul2
        // geometry. Prefer an opaque occurrence over a masked shell because the
        // opaque surface already blocks the complete triangle in JKA's depth
        // semantics; otherwise retain one masked caster with its alpha material.
        let mut chosen = HashMap::<(u16, Arc<str>), usize>::new();
        let mut deduped = Vec::<RayTracedSkinnedPrepared>::with_capacity(rt_casters.len());
        for caster in rt_casters.drain(..) {
            let physical = (caster.key.entity_num, Arc::clone(&caster.key.mesh_key));
            if let Some(&index) = chosen.get(&physical) {
                if deduped[index].key.non_opaque && !caster.key.non_opaque {
                    deduped[index] = caster;
                }
                continue;
            }
            chosen.insert(physical, deduped.len());
            deduped.push(caster);
        }
        rt_casters = deduped;

        self.ghoul2_encoded_draws = visible_gpu_draws;
        if rt_receivers && !raw_colors.is_empty() {
            debug_assert_eq!(raw_colors.len(), vertices.len());
            let bytes = bytemuck::cast_slice(raw_colors.as_slice());
            let size = bytes.len() as u64;
            if self
                .rt_raw_color_buffer
                .as_ref()
                .is_none_or(|buffer| buffer.size() < size)
            {
                self.rt_raw_color_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("RT model original material colors"),
                    size: size.next_power_of_two().max(16),
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
            queue.write_buffer(self.rt_raw_color_buffer.as_ref().unwrap(), 0, bytes);
        }
        self.scratch_raw_colors = raw_colors;
        self.cloth_gpu.prepare(jobs, device, queue, &mut vertices);
        let vertex_bytes = bytemuck::cast_slice(vertices.as_slice());
        let index_bytes = bytemuck::cast_slice(indices.as_slice());
        let bone_bytes = bytemuck::cast_slice(bones.as_slice());
        let draw_bytes = bytemuck::cast_slice(gpu_draw_data.as_slice());

        self.ensure_skin_capacity(device, bone_bytes.len() as u64, draw_bytes.len() as u64);
        self.ensure_rt_skinning_capacity(
            device,
            vertex_bytes.len() as u64,
            index_bytes.len() as u64,
        );
        // RT-skinned instances have no entity list: camera-only motion.
        self.update_object_motion(device, queue, &gpu_draw_data, &bones);
        let rt = self.rt_skinning.as_mut().expect("created above");
        if !vertex_bytes.is_empty() {
            queue.write_buffer(&rt.vertex_buffer, 0, vertex_bytes);
            self.perf_prepare.vertex_upload_bytes = vertex_bytes.len() as u64;
        }
        if !index_bytes.is_empty() {
            queue.write_buffer(&rt.index_buffer, 0, index_bytes);
            self.perf_prepare.index_upload_bytes = index_bytes.len() as u64;
        }
        if !bone_bytes.is_empty() {
            crate::renderer::igpu_ab_model_upload(queue, &self.skin_bone_buffer, bone_bytes, self.igpu_ab_mode);
        }
        if !draw_bytes.is_empty() {
            crate::renderer::igpu_ab_model_upload(queue, &self.skin_draw_buffer, draw_bytes, self.igpu_ab_mode);
        }

        rt.batches.clear();
        for (mesh_key, draw_indices) in mesh_draw_indices {
            if draw_indices.is_empty() {
                continue;
            }
            let mesh = rt
                .meshes
                .get_mut(&mesh_key)
                .expect("created while preparing surface");
            mesh.last_used = self.ghoul2_prepare_serial;
            let bytes = bytemuck::cast_slice(draw_indices.as_slice());
            if bytes.len() as u64 > mesh.draw_indices_capacity {
                mesh.draw_indices_capacity = (bytes.len() as u64).next_power_of_two().max(4);
                mesh.draw_indices_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("JKA Ghoul2 RT draw indices {mesh_key}")),
                    size: mesh.draw_indices_capacity,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                mesh.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("JKA Ghoul2 RT compute mesh bind group {mesh_key}")),
                    layout: &rt.mesh_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: mesh.input_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: mesh.draw_indices_buffer.as_entire_binding(),
                        },
                    ],
                });
            }
            queue.write_buffer(&mesh.draw_indices_buffer, 0, bytes);
            rt.batches.push(Ghoul2RtComputeBatch {
                mesh_key,
                instance_count: u32::try_from(draw_indices.len()).unwrap_or(u32::MAX),
            });
        }
        rt.casters = rt_casters;
        self.rt_prepared = true;
        if self.cloth_gpu.has_dispatches() {
            if let Some(rt) = self.rt_skinning.as_ref() {
                self.cloth_gpu.bind_output(device, &rt.vertex_buffer);
            }
        }
        self.ensure_model_pipelines(jobs, device, prepare_authored_glow);
        self.upload_prepared_fx_sprites(jobs, device, queue, &fx_sprite_instances, prepare_authored_glow);
        self.scratch_fx_sprite_instances = fx_sprite_instances;

        self.scratch_vertices = vertices;
        self.scratch_indices = indices;
        self.scratch_bones = bones;
        self.scratch_draw_data = gpu_draw_data;
        self.scratch_bone_offsets = bone_offsets;
        self.scratch_skin_pending = skin_pending;
        true
    }
}
