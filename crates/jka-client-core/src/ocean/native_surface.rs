//! The promoted water's surface: one renderer per `r_oceanType` (Ninja ocean, Source lakes, Tidewater)
//! behind the same calls, with the lakes beside Tidewater on a map that has both (`OceanSettings::lake_pools`), and the JKA camera in ocean metres they share.
use super::{OceanGpu, OceanPvsTileMask, OceanSlotMask, OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};
use blue_water_gpu::surface_inputs::SurfaceCamera;
use glam::{Mat4, Vec3};

/// Translate the water plane to upstream y=0 and convert map units to metres.
/// This preserves exactly the host's projection, including reversed depth and
/// temporal jitter, while keeping the upstream wave and optical scales intact.
pub(super) fn surface_camera(
    camera: &crate::camera::Camera,
    plane: f32,
    width: u32,
    height: u32,
    jitter: [f32; 2],
    time: f32,
    dt: f32,
    frame: u32,
) -> SurfaceCamera {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let aspect = width / height;
    let fov = camera.fov_y_for_viewport(width as u32, height as u32);
    let position = (camera.position - Vec3::Y * plane) / OCEAN_UNITS_PER_METER;
    let view = if camera.has_photo_tile() { camera.view_at(position) } else { glam::camera::rh::view::look_to_mat4(position, camera.forward(), Vec3::Y) };
    let near = camera.near_distance() / OCEAN_UNITS_PER_METER;
    let far = camera.far_distance() / OCEAN_UNITS_PER_METER;
    let projection = Mat4::from_translation(Vec3::new(
        2.0 * jitter[0] / width,
        -2.0 * jitter[1] / height,
        0.0,
    )) * camera.projection_for_viewport(width as u32, height as u32, near, far);
    let view_projection = projection * view;
    SurfaceCamera {
        view: view.to_cols_array_2d(),
        projection: projection.to_cols_array_2d(),
        view_projection: view_projection.to_cols_array_2d(),
        inverse_view: view.inverse().to_cols_array_2d(),
        inverse_projection: projection.inverse().to_cols_array_2d(),
        inverse_view_projection: view_projection.inverse().to_cols_array_2d(),
        position_time: [position.x, position.y, position.z, time],
        viewport: [width, height, width.recip(), height.recip()],
        near,
        far,
        tan_half_fov_y: (fov * 0.5).tan(),
        aspect,
        dt,
        frame,
        curvature: 0.0,
        padding: 0,
    }
}

/// First screen row a horizontal water plane can cover from an eye above it: the sea
/// horizon (roll-free, as `surface_camera`), less 3% of the height for crests and lens
/// jitter. 0 when the view looks steeply down or the horizon is off the top.
pub(super) fn water_copy_top_row(camera: &crate::camera::Camera, width: u32, height: u32) -> u32 {
    if camera.has_photo_tile() { return 0; }
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let forward = camera.forward();
    let level = Vec3::new(forward.x, 0.0, forward.z);
    if level.length() < 1e-3 { return 0; }
    let level = level.normalize();
    let fov = camera.fov_y_for_viewport(width.max(1), height.max(1));
    let view = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, forward, Vec3::Y);
    let projection = glam::camera::rh::proj::directx::perspective(fov, w / h, 1000.0, 1.0);
    let half = ((fov * 0.5).tan() * w / h).atan() + 0.1;
    let mut top = -1.0f32;
    for yaw in [-half, 0.0, half] {
        let d = glam::Quat::from_rotation_y(yaw) * level;
        let clip = projection * view * d.extend(0.0);
        if clip.w <= 1e-4 { return 0; }
        top = top.max(clip.y / clip.w);
    }
    ((1.0 - top) * 0.5 * h - 0.03 * h).floor().clamp(0.0, h) as u32
}

/// How far (JKA units) the near plane's corners reach from the eye.
pub fn near_plane_reach(camera: &crate::camera::Camera, width: u32, height: u32) -> f32 {
    if camera.has_photo_tile() {
        let near = camera.near_distance();
        return camera.frustum_corners(width, height, near, near).iter()
            .map(|p| p.distance(camera.position)).fold(near, f32::max) + near;
    }
    let (width, height) = (width.max(1), height.max(1));
    let aspect = width as f32 / height as f32;
    let tan_half_fov_y = (camera.fov_y_for_viewport(width, height) * 0.5).tan();
    camera.near_distance() * (1.0 + tan_half_fov_y * (1.0 + aspect * aspect).sqrt())
}

impl OceanGpu {
    /// Prepare the selected water surface. Until this returns true, the host must draw the authored
    /// water and its optics.
    pub fn ensure_native_surface(
        &mut self,
        jobs: &mut crate::pipeline_jobs::PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: (u32, u32, u32, wgpu::TextureFormat),
    ) -> bool {
        if self.settings.backend != 4 && (self.tidewater.is_some() || self.tidewater_failed.is_some()) {
            self.cancel_tidewater(jobs);
            self.tidewater_failed = None;
        }
        if self.settings.backend != 2 { self.cancel_ninja(jobs); }
        let lakes_beside = self.settings.lake_pools != 0;
        if self.settings.backend == 4 && !lakes_beside { self.lakes = None; }
        match self.settings.backend {
            2 => self.ensure_ninja(jobs, device, queue, target),
            4 => {
                let lakes = !lakes_beside || self.ensure_lakes(jobs, device, queue, target);
                self.ensure_tidewater(jobs, device, queue, target) && lakes
            }
            _ => self.ensure_lakes(jobs, device, queue, target),
        }
    }

    /// Drops the water with every pipeline still compiling for it.
    pub fn release(mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager) {
        self.cancel_ninja(jobs);
        self.cancel_tidewater(jobs);
    }

    pub fn native_surface_ready(&self, target: (u32, u32, u32, wgpu::TextureFormat)) -> bool {
        match self.settings.backend {
            2 => self.ninja_ready(target),
            4 => self.tidewater_ready((target.2, target.3))
                && (self.settings.lake_pools == 0 || self.lakes_ready((target.2, target.3))),
            _ => self.lakes_ready((target.2, target.3)),
        }
    }

    /// The selected water could not be built: the authored water stays.
    pub fn native_surface_unavailable(&self) -> bool {
        self.tidewater_unavailable() || self.ninja_unavailable()
    }

    /// Missing visibility data keeps a pool; known data without one visible water tile rejects it. The sea
    /// continued under the sky is admitted on its own.
    pub(super) fn native_pool_visible(pvs: Option<OceanPvsTileMask>, sky_extension: bool) -> bool {
        sky_extension || pvs.is_none_or(|tiles| tiles.iter().any(|word| *word != 0))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_native_surface(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &crate::camera::Camera,
        key: (u32, u32, u32, wgpu::TextureFormat),
        jitter: [f32; 2],
        dt: f32,
        frame: u32,
        wireframe: bool,
        pvs: &[Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES],
        sky_pvs_mask: OceanSlotMask,
        camera_water_surface: f32,
        sky: super::SkyInput<'_>,
        // What the lakes reflect, where Tidewater's sea has a sky of its own.
        lake_sky: super::SkyInput<'_>,
        volumes: &super::optics::Uniform,
        fog: Option<([f32; 4], [f32; 4])>,
        seconds: f32,
        planar: Option<super::PlanarCaptures<'_>>,
        rain: Option<blue_water_gpu::lake_rain::Rain<'_>>,
        ninja_actors: &[jka_river::river_ninja::ActorSample],
        ninja_load: impl Fn(bool) -> Result<super::NinjaOceanAssets, String>,
        vortices: &[jka_movement::SailingVortex],
        vortex_load: impl FnOnce() -> Result<super::NinjaVortexAssets, String>,
        shore_timer: &mut dyn super::ShoreTimer,
    ) {
        match self.settings.backend {
            2 => self.prepare_ninja(device, queue, encoder, super::ninja_surface::Frame {
                camera, jitter, dt, index: frame, wireframe, pvs, sky_pvs: sky_pvs_mask, camera_water_surface, sky,
                volumes, fog, actors: ninja_actors, vortices,
            }, ninja_load, vortex_load),
            4 => {
                // Each renderer sees the other's pools as out of view.
                let lakes = self.settings.lake_pools;
                let hide = |pools: OceanSlotMask| -> [Option<OceanPvsTileMask>; OCEAN_MAX_SURFACES] {
                    std::array::from_fn(|slot| if pools >> slot & 1 != 0 { Some([0; super::OCEAN_PRUNE_TILE_AXIS]) } else { pvs[slot] })
                };
                let under = |here: bool| if here { camera_water_surface } else { crate::renderer::NO_WATER_SURFACE };
                if lakes != 0 {
                    self.prepare_lakes(device, queue, encoder, camera, key, jitter, dt, frame, &hide(!lakes), sky_pvs_mask & lakes,
                        lake_sky, seconds, planar, under(self.lake_over_eye), rain, ninja_actors, &ninja_load);
                }
                self.prepare_tidewater(device, queue, encoder, camera, key, jitter, dt, frame, &hide(lakes), sky_pvs_mask & !lakes,
                    sky, seconds, planar, under(!self.lake_over_eye), rain, ninja_actors, &ninja_load, shore_timer);
                self.sea_in_view = self.tidewater.as_ref().is_none_or(|sea| sea.in_view());
            }
            _ => self.prepare_lakes(device, queue, encoder, camera, key, jitter, dt, frame, pvs, sky_pvs_mask,
                sky, seconds, planar, camera_water_surface, rain, ninja_actors, ninja_load),
        }
    }

    /// The selected surface renderer exists. A Ninja pool may still lack its field (`ninja_surface_owners`).
    pub fn native_surface_prepared(&self) -> bool {
        self.lakes.is_some() || self.tidewater.is_some() || self.ninja.is_some()
    }

    /// Ninja pools whose field exists, whatever the current camera sees: a pool becoming ready
    /// invalidates a face sweep.
    pub fn capture_ninja_ready_mask(&self) -> OceanSlotMask {
        self.ninja.as_ref().map_or(0, |ninja| ninja.field_mask())
    }

    /// Pools the Ninja ocean draws in place of their authored water.
    pub fn ninja_surface_owners(&self) -> OceanSlotMask {
        self.ninja.as_ref().map_or(0, |ninja| ninja.owners())
    }

    pub fn native_surface_triangles(&self, index: usize) -> Option<u64> {
        match self.settings.backend {
            2 => self.ninja.as_ref()?.triangles(index),
            4 if !self.settings.lake_pool(index) => self.tidewater.as_ref()?.triangles(index),
            _ => self.lakes.as_ref()?.triangles(index),
        }
    }

    /// `draw_native_receivers` samples and reblends the opaque scene. Used by the presentation planner to
    /// avoid binding a non-sampleable swapchain image.
    pub fn native_receivers_active(&self) -> bool {
        self.ninja.as_ref().is_some_and(|ninja| ninja.wet_receivers_active())
    }

    /// What the water leaves on the opaque scene, before `capture_native_scene` copies it: the Ninja
    /// Coast's wet sand.
    pub fn draw_native_receivers(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        if let Some(ninja) = &self.ninja { ninja.draw_wet_receivers(device, encoder, color, depth); }
    }

    /// The opaque depth copy `capture_native_scene` writes (single-sample Depth32Float, reversed Z, taken before
    /// the water surface), from the same backend it picks.
    pub fn opaque_scene_depth(&self) -> Option<&wgpu::TextureView> {
        if let Some(tidewater) = &self.tidewater { return Some(&tidewater.scene.depth); }
        if let Some(lakes) = &self.lakes { return Some(&lakes.scene.depth); }
        self.ninja.as_ref().map(|ninja| &ninja.scene.depth)
    }

    /// The scene copy `water_medium` may reuse for the view from below this water.
    pub fn medium_scene(&self) -> Option<&blue_water_gpu::scene_copy::SceneCopy> {
        match self.settings.backend {
            2 => self.ninja.as_ref().map(|ninja| &ninja.scene),
            3 => self.lakes.as_ref().map(|lakes| &lakes.scene),
            4 if self.lake_over_eye => self.lakes.as_ref().map(|lakes| &lakes.scene),
            _ => None,
        }
    }

    /// Copy the lit opaque scene the water refracts and reflects.
    pub fn capture_native_scene(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        // Beside a sea the lakes take their own copy only while one is in view. Tidewater's is always there, as others
        // read its depth (`opaque_scene_depth`).
        let lakes = self.lakes.as_ref().filter(|lakes| self.tidewater.is_none() || self.lake_over_eye || lakes.in_view());
        let scenes = [self.tidewater.as_ref().map(|sea| &sea.scene), lakes.map(|lakes| &lakes.scene)];
        for scene in scenes.into_iter().flatten() {
            scene.capture(device, encoder, color, depth);
            if let Some(mirror) = &scene.mirror { mirror.encode(encoder); }
        }
        if let Some(ninja) = &self.ninja { ninja.capture_scene(device, encoder, color, depth); }
    }

    /// r_showtris OCEAN: the same admitted pools and mesh the surface draws.
    pub fn draw_native_wireframe<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: OceanSlotMask) {
        if let Some(lakes) = &self.lakes { lakes.draw_wireframe(pass, admitted); }
        if let Some(tidewater) = &self.tidewater { tidewater.draw_wireframe(pass, admitted); }
        if let Some(ninja) = &self.ninja { ninja.draw_wireframe(pass, admitted); }
    }

    /// Returns the pools drawn, those drawn only for their horizon, and the latter's triangles.
    pub fn draw_native_surfaces<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: OceanSlotMask) -> (u32, u32, u64) {
        // Each draws only the pools it was prepared for. The sea last: its surf follows in this pass.
        let mut sum = (0, 0, 0);
        let mut add = |drawn: (u32, u32, u64)| sum = (sum.0 + drawn.0, sum.1 + drawn.1, sum.2 + drawn.2);
        if let Some(lakes) = &self.lakes { add(lakes.draw(pass, admitted)); }
        if let Some(tidewater) = &self.tidewater { add(tidewater.draw(pass, admitted)); }
        if let Some(ninja) = &self.ninja { add(ninja.draw(pass, admitted)); }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_pool_visibility_matches_godot_pvs_semantics() {
        // PVS absent (or source without indexed water faces) conservatively
        // admits a pool. A compiled PVS with no visible water tiles does not.
        assert!(OceanGpu::native_pool_visible(None, false));
        assert!(!OceanGpu::native_pool_visible(Some([0; crate::ocean::OCEAN_PRUNE_TILE_AXIS]), false));
        let mut partial = [0; crate::ocean::OCEAN_PRUNE_TILE_AXIS];
        partial[12] = 1 << 8;
        assert!(OceanGpu::native_pool_visible(Some(partial), false));
        assert!(OceanGpu::native_pool_visible(Some([0; crate::ocean::OCEAN_PRUNE_TILE_AXIS]), true));
    }

    #[test]
    fn metre_camera_matches_jka_projection_at_each_water_plane() {
        let mut camera = crate::camera::Camera::new([1200.0, 900.0, -600.0], 0.7);
        camera.pitch = -0.2;
        let jitter = [0.375, -0.25];
        let host = camera.view_projection_jittered(1280, 720, jitter);
        for plane in [-1024.0, 0.0, 800.0] {
            let uniform = surface_camera(&camera, plane, 1280, 720, jitter, 0.0, 0.016, 3);
            let projection = Mat4::from_cols_array_2d(&uniform.view_projection);
            for point in [
                Vec3::new(900.0, plane, -1600.0),
                Vec3::new(2000.0, plane + 16.0, 0.0),
            ] {
                let a = host * point.extend(1.0);
                let b =
                    projection * ((point - Vec3::Y * plane) / OCEAN_UNITS_PER_METER).extend(1.0);
                let a = a.truncate() / a.w;
                let b = b.truncate() / b.w;
                assert!(
                    (a - b).abs().max_element() < 2e-5,
                    "plane {plane}: {a:?} != {b:?}"
                );
            }
        }
    }
}
