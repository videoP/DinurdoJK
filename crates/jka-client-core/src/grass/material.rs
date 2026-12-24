use super::{GrassPopulation, GrassPreparedDraw, GrassRenderer};
use crate::pipeline_jobs::PipelineJobManager;

impl GrassRenderer {
    pub fn clear_ninja_material(&mut self, jobs: &mut PipelineJobManager) {
        if self.clumps.take().is_some() {
            for name in ["grass-clump-color", "grass-clump-shadow", "grass-clump-wire", "grass-hybrid-color", "grass-hybrid-shadow",
                "grass-hybrid-wire", "grass-debris-sim", "grass-debris-draw",
                "grass-clump-burn", "grass-clump-burn-shadow", "grass-hybrid-burn", "grass-hybrid-burn-shadow"] {
                jobs.cancel_slot(name, 0);
            }
        }
        self.clumps_load_attempted = false;
    }

    /// `r_grassStyle 3` and `1`: the clumps, and their material on the Godot blades.
    pub(super) fn set_clump_style(&mut self, clumps: bool, hybrid: bool) {
        if (self.clumps_requested, self.hybrid_requested) == (clumps, hybrid) { return; }
        (self.clumps_requested, self.hybrid_requested) = (clumps, hybrid);
        jka_river::river_ninja::set_grass_requested(clumps && jka_ninja::INCLUDED);
        self.clumps_load_attempted = false;
        // Nothing advanced while another style was drawn.
        if let Some(clumps) = &mut self.clumps { clumps.clear(); }
    }

    /// Weather wind for the clumps: UE heading and strength.
    pub fn set_clump_wind(&mut self, wind: ([f32; 2], f32)) { self.wind = wind; }

    /// Load the Fluid Ninja clumps and material on first use. Style 0 is drawn without them.
    pub fn ensure_ninja_clumps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        shadow_receiver_layout: &wgpu::BindGroupLayout,
        shadow_caster_layout: &wgpu::BindGroupLayout,
        load: impl FnOnce(&jka_ninja::GrassClumpAssets) -> Result<super::ClumpMedia, String>,
    ) {
        if !(self.clumps_requested || self.hybrid_requested) || self.clumps.is_some() || self.clumps_load_attempted { return; }
        self.clumps_load_attempted = true;
        let Some(assets) = jka_ninja::grass_clump_assets() else {
            eprintln!("Fluid Ninja grass unavailable in this build. Using style 0.");
            return;
        };
        let clumps = load(&assets).and_then(|media| super::ninja_clumps::NinjaClumps::new(
            device, queue, &assets, media, &self.globals_buffer, camera_layout, shadow_receiver_layout,
            shadow_caster_layout, &self.map_layout, &self.prepared_layout, &self.burn.view,
        ));
        match clumps {
            Ok(clumps) => self.clumps = Some(Box::new(clumps)),
            Err(error) => eprintln!("Fluid Ninja grass unavailable. Using style 0. {error}"),
        }
    }

    /// Flames over burning grass, of every style: made ready while the map is young.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_fire(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout, receiver_layout: &wgpu::BindGroupLayout,
        load: impl FnOnce() -> Result<super::fire::FireMedia, String> + Send + 'static,
    ) {
        if !self.burn.enabled() { return; }
        if self.fire.is_none() {
            let Some(assets) = jka_ninja::grass_clump_assets() else { return };
            self.fire = Some(Box::new(super::fire::GrassFire::new(device, [assets.fire, assets.flames], &self.globals_buffer, &self.burn.view, camera_layout, receiver_layout)));
        }
        let target = (self.pipeline_format, self.pipeline_samples, self.legacy_fog_compiled);
        let burning = !self.burn.flames().0.is_empty();
        if let Some(fire) = &mut self.fire { fire.ensure(jobs, device, target, burning, load); }
    }

    pub(super) fn prepare_fire(&mut self, queue: &wgpu::Queue, eye: glam::Vec3, view_proj: glam::Mat4, window: [f32; 4]) {
        let Some(fire) = &mut self.fire else { return };
        let ([x, y], strength) = self.wind;
        let speed = strength.max(0.0) * crate::ocean::AtmosphericWind::default().speed;
        let (flames, now) = self.burn.flames();
        fire.front.hz = self.physics_hz.clamp(15, 240) as f32;
        fire.prepare(queue, flames, now, eye, view_proj, [x * speed, -y * speed], window);
        fire.prepare_ground(queue, self.burn.take_scorched());
    }

    pub fn encode_fire(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        if let Some(fire) = self.fire.as_mut().filter(|_| self.burn.enabled()) { fire.front.encode(queue, encoder); }
    }

    /// Whether burning is on here, and whether flames are to be drawn into the Fire Smoke layer.
    pub fn flames_wanted(&self) -> [bool; 2] {
        let fire = self.fire.as_ref().filter(|_| self.burn.enabled());
        [fire.is_some(), fire.is_some_and(|fire| fire.front.active())]
    }

    /// `depth`: this frame's radial scene depth, or (true) its depth buffer.
    pub fn prepare_flames(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, depth: (&wgpu::TextureView, bool), view_proj: glam::Mat4, eye: glam::Vec3) {
        if let Some(fire) = &mut self.fire { fire.front.prepare_draw(device, queue, depth, view_proj, eye); }
    }

    /// Into the Fire Smoke flame layer. True if anything was drawn.
    pub fn draw_flames(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        self.fire.as_ref().is_some_and(|fire| fire.front.draw(pass))
    }

    /// The scorched ground. True if anything was drawn: the caller restores its bindings.
    pub fn draw_burnt_ground(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup) -> bool {
        self.fire.as_ref().is_some_and(|fire| fire.draw_ground(pass, camera, receiver))
    }

    /// Light of last frame's flames.
    pub fn append_fire_lights(&self, lights: &mut Vec<crate::renderer::TransientLight>) {
        let (flames, now) = self.burn.flames();
        super::fire::lights(flames, now, lights);
    }

    /// The Hybrid draws this map: its blades, in a material that can be built here.
    pub(super) fn hybrid_active(&self, population: GrassPopulation) -> bool {
        self.hybrid_requested && population == GrassPopulation::Blades
            && self.clumps.as_ref().is_some_and(|clumps| !clumps.blades_failed())
    }

    /// The prepared Godot blades, near detail first.
    pub(super) fn draw_blade_lods(&self, pass: &mut wgpu::RenderPass<'_>, prepared: &GrassPreparedDraw) {
        let (low, mid) = (prepared.low_total, prepared.low_total + prepared.mid_total);
        for (vertices, indices, count, instances) in [
            (&self.high_vertex_buffer, &self.high_index_buffer, self.high_index_count, mid..mid + prepared.high_total),
            (&self.mid_vertex_buffer, &self.mid_index_buffer, self.mid_index_count, low..mid),
            (&self.low_vertex_buffer, &self.low_index_buffer, self.low_index_count, 0..low),
        ] {
            if instances.is_empty() { continue; }
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..count, 0, instances);
        }
    }
}
