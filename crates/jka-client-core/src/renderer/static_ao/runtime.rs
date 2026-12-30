//! Static ao runtime.
use crate::renderer::{
    mpsc, run_static_ao_worker, thread, Arc, Renderer, StaticAoJobControl, StaticAoJobKey,
    StaticAoPendingJob, StaticAoWorkerUpdate, TryRecvError, WorldGpu,
};

impl Renderer {
    pub(in crate::renderer) fn desired_static_ao_key(&self) -> Option<StaticAoJobKey> {
        if !self.static_bsp_ao_enabled {
            return None;
        }
        let source = self.world.as_ref()?.static_ao_source.as_ref()?;
        Some(StaticAoJobKey {
            map_hash: source.cache.map_hash,
            samples: self.static_bsp_ao_samples,
            texel: self.static_bsp_ao_texel,
            range: self.static_bsp_ao_range,
            current_cell_only: self.static_bsp_ao_current_cell,
        })
    }

    /// Bake job or atlas tile fades still in progress.
    pub(in crate::renderer) fn static_ao_busy(&self) -> bool {
        self.static_ao_pending.is_some()
            || self.world.as_ref().is_some_and(|world| world.static_ao_atlas.busy())
    }

    /// Recreate the world group 2 bind group (after the AO atlas changed).
    pub(in crate::renderer) fn rebuild_world_lighting_bind_groups(&mut self) {
        let Some(world) = self.world.as_mut() else { return };
        world.lighting_bind_group = crate::renderer::world::upload::create_world_lighting_bind_group(
            &self.device, &self.lighting_layout,
            &world.light_buffer, &world._cluster_buffer,
            &self.lighting_settings_buffer, &self.pbr_settings_buffer, &world.local_shadows,
            &world._static_light_grid, &world.voxel_probe_gi, &world.legacy_dlight_surface_mask_buffer,
            &world.static_ao_atlas, &world.cached_gi,
        );
    }

    /// Free the AO atlas (AO off) and rebind neutral data.
    pub(in crate::renderer) fn release_static_ao_atlas(&mut self) {
        let Some(world) = self.world.as_mut() else { return };
        if world.static_ao_atlas.release(&self.device, &self.queue) {
            self.rebuild_world_lighting_bind_groups();
        }
    }

    /// Allocate the atlas for a job layout; source-vertex coordinates are
    /// remapped to the interned GPU vertex order the shaders index. Inline
    /// model vertices follow the world prefix and are addressed directly; the
    /// shaders bounds-check the buffer, so it only extends as far as needed.
    fn begin_static_ao_atlas(
        &mut self,
        key: StaticAoJobKey,
        width: u32,
        height: u32,
        texel: f32,
        vertex_uv: &[[f32; 2]],
        inline_uv: &[(u32, [f32; 2])],
    ) -> Result<(), String> {
        let Some(world) = self.world.as_mut() else {
            return Err("world changed before the AO atlas could be allocated".into());
        };
        if vertex_uv.len() != world.static_ao_source_to_gpu.len() {
            return Err("AO atlas layout does not match current world geometry".into());
        }
        let inline_end = world.inline_models.iter()
            .map(|model| model.gpu_vertex_start as usize + model.base.len())
            .max()
            .unwrap_or(0);
        let needed = inline_uv.iter().map(|&(gpu, _)| gpu as usize + 1).max().unwrap_or(0);
        if needed > inline_end.max(world.static_ao_gpu_vertices.len()) {
            return Err("AO atlas inline layout does not match current world geometry".into());
        }
        let mut gpu_uv = vec![[-1.0f32, -1.0]; world.static_ao_gpu_vertices.len().max(needed)];
        for (&gpu, &uv) in world.static_ao_source_to_gpu.iter().zip(vertex_uv) {
            if let Some(slot) = gpu_uv.get_mut(gpu as usize) {
                // Interned duplicates share one GPU vertex; keep the first mapped.
                if slot[0] < 0.0 {
                    *slot = uv;
                }
            }
        }
        for &(gpu, uv) in inline_uv {
            if (gpu as usize) >= world.static_ao_gpu_vertices.len() {
                gpu_uv[gpu as usize] = uv;
            }
        }
        if world.static_ao_atlas.init(&self.device, &self.queue, key, width, height, texel, &gpu_uv) {
            self.rebuild_world_lighting_bind_groups();
        }
        Ok(())
    }

    pub(in crate::renderer) fn request_static_ao(&mut self, force_rebuild: bool) {
        // Any request supersedes the running job (map load, enable toggle,
        // quality change). The worker saves its progress and exits;
        // poll_static_ao_worker then starts the replacement.
        if let Some(pending) = &self.static_ao_pending {
            pending.control.cancel();
            self.static_ao_deferred_force_rebuild |= force_rebuild;
            self.static_ao_restart = true;
            return;
        }
        let Some(key) = self.desired_static_ao_key() else {
            return;
        };
        let Some(source) = self
            .world
            .as_ref()
            .and_then(|world| world.static_ao_source.clone())
        else {
            println!("Static BSP AO: no BSP collision/cache source available for this map");
            return;
        };
        let (tx, rx) = mpsc::channel();
        let (progress_tx, progress_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let control = Arc::new(StaticAoJobControl::with_camera(self.previous_camera_position));
        let worker_control = Arc::clone(&control);
        println!(
            "Static BSP AO: starting atlas bake/cache lookup at {} samples / {} / {:.2}x range{}",
            key.samples,
            key.density_label(),
            key.range as f32 / 100.0,
            if force_rebuild { " (forced rebuild)" } else if key.current_cell_only { " (current cell only)" } else { "" }
        );
        match thread::Builder::new()
            .name("jka-static-ao".into())
            .spawn(move || {
                let result = run_static_ao_worker(
                    source,
                    key,
                    force_rebuild,
                    &progress_tx,
                    &update_tx,
                    &worker_control,
                );
                if result.is_err() {
                    let _ = progress_tx.send((100, 100));
                }
                let _ = tx.send(result);
            }) {
            Ok(_) => {
                self.static_ao_pending = Some(StaticAoPendingJob {
                    key,
                    rx,
                    progress_rx,
                    update_rx,
                    control,
                });
            }
            Err(error) => {
                eprintln!("Static BSP AO: could not start worker thread: {error}");
            }
        }
    }

    pub(in crate::renderer) fn poll_static_ao_progress(&mut self) -> Option<(u32, u32)> {
        let pending = self.static_ao_pending.as_mut()?;
        let mut latest = None;
        while let Ok(progress) = pending.progress_rx.try_recv() {
            latest = Some(progress);
        }
        latest
    }

    pub(in crate::renderer) fn rebuild_world_surface_bind_groups(&self, world: &mut WorldGpu) {
        self.rebuild_world_surface_bind_groups_for(world, |_| true);
    }

    /// Only the `wanted` batches, and the AUTO recipes that draw them.
    pub(in crate::renderer) fn rebuild_world_surface_bind_groups_for(
        &self, world: &mut WorldGpu, wanted: impl Fn(&crate::renderer::WorldBatch) -> bool,
    ) {
        crate::renderer::world::bindings::rebuild_world_bind_groups(
            &self.device,&self.surface_layout,&self.fast_surface_layout,&self.white,&self.missing,
            &self.flat_normal,&self.repeat_sampler,&self.clamp_sampler,&self.pbr_repeat_sampler,
            &self.pbr_clamp_sampler,&self.lightmap_sampler,&self.sky_sampler,&self.detail_texture,
            self.detail_texture_auto,&self.detail_auto_textures,&self.surface_deformation,
            world,wanted);
    }

    pub(in crate::renderer) fn apply_static_vertex_ao(
        &mut self,
        values: &[u8],
    ) -> Result<(), String> {
        let Some(world) = self.world.as_mut() else {
            return Err("world changed before AO result could be applied".into());
        };
        let Some(source) = world.static_ao_source.as_ref() else {
            return Err("map has no static AO source".into());
        };
        if values.len() != source.vertices.len()
            || world.static_ao_source_to_gpu.len() != source.vertices.len()
        {
            return Err("vertex AO cache does not match current world geometry".into());
        }
        for (source_index, &visibility) in values.iter().enumerate() {
            let gpu_index = world.static_ao_source_to_gpu[source_index];
            if gpu_index == u32::MAX {
                continue;
            }
            if let Some(vertex) = world.static_ao_gpu_vertices.get_mut(gpu_index as usize) {
                vertex.alpha_cutoff = f32::from(visibility) / 255.0;
            }
        }
        if self.debug_world_vertex_alpha_one {
            let mut gpu_vertices = world.static_ao_gpu_vertices.clone();
            for vertex in &mut gpu_vertices {
                vertex.color[3] = 1.0;
            }
            self.queue.write_buffer(&world.vertex_buffer, 0, bytemuck::cast_slice(&gpu_vertices));
        } else {
            self.queue.write_buffer(
                &world.vertex_buffer,
                0,
                bytemuck::cast_slice(&world.static_ao_gpu_vertices),
            );
        }
        crate::renderer::world::hmm::invalidate_vertices(world);
        self.reapply_baked_vertex_sky();
        Ok(())
    }

    pub(in crate::renderer) fn poll_static_ao_updates(&mut self) {
        let mut updates = Vec::new();
        if let Some(pending) = self.static_ao_pending.as_mut() {
            pending.control.set_camera(self.previous_camera_position);
            let superseded = pending.control.cancelled();
            while let Ok(update) = pending.update_rx.try_recv() {
                if !superseded {
                    updates.push(update);
                }
            }
        }
        let desired = self.desired_static_ao_key();
        for update in updates {
            let result = match update {
                StaticAoWorkerUpdate::VertexAo { key, values } if desired == Some(key) => {
                    self.apply_static_vertex_ao(&values)
                }
                StaticAoWorkerUpdate::AtlasInit { key, width, height, texel, vertex_uv, inline_uv } if desired == Some(key) => {
                    self.begin_static_ao_atlas(key, width, height, texel, &vertex_uv, &inline_uv)
                }
                StaticAoWorkerUpdate::AtlasTile { key, rect, occlusion, fade } if desired == Some(key) => {
                    match self.world.as_mut() {
                        Some(world) => world.static_ao_atlas.receive_tile(&self.queue, key, rect, occlusion, fade),
                        None => Ok(()),
                    }
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                eprintln!("Static BSP AO progressive update: {error}");
            }
        }
        if let Some(world) = self.world.as_mut() {
            if world.static_ao_atlas.key.is_some() {
                world.static_ao_atlas.step(&self.queue, desired);
            }
        }
    }

    pub(in crate::renderer) fn poll_static_ao_worker(&mut self) {
        let outcome =
            self.static_ao_pending
                .as_ref()
                .and_then(|pending| match pending.rx.try_recv() {
                    Ok(result) => Some(result),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => {
                        Some(Err("static AO worker disconnected".into()))
                    }
                });
        let Some(outcome) = outcome else {
            return;
        };
        // Every update was sent before the result: apply the last of them
        // before the job (and its channel) is dropped.
        self.poll_static_ao_updates();
        let finished_key = self.static_ao_pending.take().map(|job| job.key);
        let desired = self.desired_static_ao_key();
        let mut cancelled = false;
        match outcome {
            Ok(result) if result.cancelled => {
                cancelled = true;
                rverbose!(
                    1,
                    "Static BSP AO: superseded job stopped after {} new tile(s) ({} cached), progress saved",
                    result.baked_tiles,
                    result.resumed_tiles
                );
            }
            Ok(result) if desired == Some(result.key) => println!(
                "Static BSP AO: {} atlas at {} samples / {} / {:.2}x range: {} cached + {} baked tile(s) in {:.1} ms",
                if result.cache_hit { "cache hit" } else { "bake complete" },
                result.key.samples,
                result.key.density_label(),
                result.key.range as f32 / 100.0,
                result.resumed_tiles,
                result.baked_tiles,
                result.elapsed_ms
            ),
            Ok(result) => println!(
                "Static BSP AO: discarded stale atlas {}-sample {} / {:.2}x range result",
                result.key.samples,
                result.key.density_label(),
                result.key.range as f32 / 100.0
            ),
            Err(error) => eprintln!("Static BSP AO worker: {error}"),
        }

        let force = std::mem::take(&mut self.static_ao_deferred_force_rebuild);
        let restart = std::mem::take(&mut self.static_ao_restart);
        if desired.is_some() && (desired != finished_key || force || restart || cancelled) {
            self.request_static_ao(force);
        }
    }
}
