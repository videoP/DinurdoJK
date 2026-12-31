//! Lighting-only sky adapter. Native sky display resources never get recolored.
//! A relit map is lit by Ponlai's atmosphere whichever skybox is drawn
//! (`Renderer::atmosphere_lights_world`). Where that cannot be captured, the
//! map's own sky colour fills a small upper-hemisphere atlas with the same
//! ABI. Its geometry visibility remains in the existing independent
//! sky-openness bake.
use blue_water_gpu::sky_environment::{CelestialLight, CubeUvLayout, EnvironmentMap, EnvironmentUniforms};
use glam::Vec3;
use crate::{pipeline_jobs::hash_config, renderer::Renderer};

#[derive(Default)]
pub(in crate::renderer) struct Slot {
    map: Option<EnvironmentMap>,
    key: u64,
    /// The slot holds a changed atmosphere, not the map's own sky colour.
    atmosphere: bool,
    light: Option<CelestialLight>,
    direct_key: Option<[u32; 6]>,
    tint_pipeline: Option<wgpu::ComputePipeline>,
}

impl Slot {
    pub(in crate::renderer) fn environment(&self) -> Option<&EnvironmentMap> { self.map.as_ref().filter(|_| self.key != 0) }
    pub(in crate::renderer) fn light(&self) -> Option<CelestialLight> { self.light.filter(|_| self.key != 0) }
    pub(in crate::renderer) fn current(&self, key: u64) -> bool { key != 0 && self.key == key && self.map.is_some() }
    fn clear(&mut self) { self.map = None; self.key = 0; self.light = None; }
    fn map(&mut self, device: &wgpu::Device, layout: CubeUvLayout) -> &mut EnvironmentMap {
        if self.map.as_ref().is_none_or(|m| m.layout != layout) {
            self.map = Some(EnvironmentMap::new(device, layout));
        }
        self.map.as_mut().expect("installed map")
    }
}

fn peak_color(rgb: [f32; 3]) -> [f32; 3] {
    let peak = rgb.into_iter().fold(0.0f32, f32::max);
    if peak > 1e-8 { rgb.map(|c| c.max(0.0) / peak) } else { [0.0; 3] }
}

/// Hemisphere radiance is constant above the horizon. Only the tiny 16-face
/// CubeUV atlas is needed: its sharp level is sampled by both the BSP diffuse
/// compositor and GI. Broader levels provide the analytic hemisphere average
/// for the existing irradiance readers; no atmosphere/LUT/prefilter job.
fn authored_atlas(layout: CubeUvLayout, rgb: [f32; 3]) -> Vec<u16> {
    let mut pixels = vec![0u16; (layout.width * layout.height * 4) as usize];
    let levels = layout.levels();
    for (i, level) in levels.iter().enumerate() {
        let s = level.size;
        for face in 0..6u32 {
            for y in 0..s { for x in 0..s {
                let u = (x as f32 - 0.5) / (s - 2) as f32 * 2.0 - 1.0;
                let v = (y as f32 - 0.5) / (s - 2) as f32 * 2.0 - 1.0;
                // Inverse of cube_uv_face_uv in the common environment ABI.
                let d = match face {
                    0 => Vec3::new(1.0, v, u), 1 => Vec3::new(-u, 1.0, -v),
                    2 => Vec3::new(-u, v, 1.0), 3 => Vec3::new(-1.0, v, -u),
                    4 => Vec3::new(-u, -1.0, v), _ => Vec3::new(u, v, -1.0),
                }.normalize();
                let sharp = if d.y >= 0.0 { 1.0 } else { 0.0 };
                let blur = i as f32 / (levels.len() - 1).max(1) as f32;
                let response = sharp * (1.0 - blur) + (d.y * 0.5 + 0.5) * blur;
                let at = (((level.y + (face / 3) * s + y) * layout.width
                    + level.x + (face % 3) * s + x) * 4) as usize;
                // Existing atmosphere -> engine diffuse/GI conversion is 0.5.
                let value = rgb.map(|c| (c * 2.0 * response).clamp(0.0, 65504.0));
                pixels[at..at+4].copy_from_slice(&[crate::materials::f32_to_f16_bits(value[0]),
                    crate::materials::f32_to_f16_bits(value[1]), crate::materials::f32_to_f16_bits(value[2]),
                    crate::materials::f32_to_f16_bits(value[0] * 0.2126 + value[1] * 0.7152 + value[2] * 0.0722)]);
            }}
        }
    }
    pixels
}

impl Renderer {
    pub(in crate::renderer) fn uses_resolved_sky_slot(&self) -> bool {
        !self.atmosphere_lights_world() || self.relight_sky_color_mode != 0 || self.relight_sun_color_mode != 0
            || (self.sun_override && (self.snow_light_weight() > 0.0 || self.weather_sun_cut() > 0.0))
    }

    /// Chromaticity for native sky atlases: the sky colour override, shifted
    /// by snow weather. Without an override the native hue is unknown on the
    /// CPU, so a partial snow strength blends from neutral.
    fn relit_native_sky_tint(&self) -> Option<[f32; 3]> {
        let base = self.sky_color_override();
        if self.snow_light_weight() <= 0.0 { return base; }
        Some(self.snow_shift_sky(base.unwrap_or([1.0; 3])))
    }

    fn sky_color_override(&self) -> Option<[f32; 3]> {
        match self.relight_sky_color_mode {
            1 => self.world.as_ref().and_then(|w| w.authored_sky_light).map(peak_color),
            2 => Some(peak_color(self.relight_sky_color)),
            _ => None,
        }
    }

    pub(in crate::renderer) fn vanilla_sky_rgb(&self) -> Option<[f32; 3]> {
        let world = self.world.as_ref()?;
        let authored = world.authored_sky_light.unwrap_or_else(|| {
            // No compiler light directive: use the actual decoded primary sky
            // box's existing linear mean, never synthetic Blue Water daylight.
            if world.primary_skybox.is_some() { world.sky_average } else { [0.0; 3] }
        });
        // Match the existing Vanilla sky's twilight transition rather than
        // inventing a separate atmosphere/time model. Quantize to avoid tiny
        // time changes continuously re-composing the cached receivers.
        let night = (self.vanilla_sky_night_strength() * 100.0).round() / 100.0;
        let luminance = authored[0] * 0.2126 + authored[1] * 0.7152 + authored[2] * 0.0722;
        let rgb = std::array::from_fn(|i| {
            let gain = [0.0125, 0.01875, 0.03][i];
            (authored[i] + (luminance - authored[i]) * night * 0.35) * (1.0 + (gain - 1.0) * night)
        });
        Some(if let Some(color) = self.sky_color_override() {
            let peak = rgb.into_iter().fold(0.0f32, f32::max);
            color.map(|c| c * peak)
        } else { rgb })
    }

    pub(in crate::renderer) fn cached_relight_environment_key(&self) -> Option<u64> {
        if !self.sun_override || !matches!(self.relighting_mode, 1 | 2) || self.sky_world_lighting_strength <= 0.0 { return None; }
        if !self.atmosphere_lights_world() {
            let rgb = self.snow_sky_rgb()?;
            let sun = self.relit_celestial();
            let world = self.world.as_ref()?;
            return Some(hash_config(&(0x56414e494c4c4153u64, world.remap_asset_hash, rgb.map(f32::to_bits),
                sun.direction.map(|v| (v * 200.0).round() as i32), sun.color.map(f32::to_bits), sun.intensity.to_bits())).max(1));
        }
        let base = self.ponlai_relight_environment_key()?;
        if base == 0 || !self.uses_resolved_sky_slot() { return Some(base); }
        let color = self.relit_native_sky_tint().map(|c| c.map(f32::to_bits));
        let solar = (self.relight_sun_color_mode != 0).then(|| self.relit_sun().color.map(f32::to_bits));
        Some(hash_config(&(0x52454c4954474854u64, 2u8, base, color, solar, self.relight_sun_color_mode,
            (self.snow_light_key(), self.weather_sun_cut().to_bits()))).max(1))
    }

    /// Publish an immutable lighting snapshot at a frame boundary. Vanilla
    /// writes ~168 KiB only when its inputs change; native overrides are one
    /// small atlas transform on a new lighting key, never an atmosphere bake.
    pub(in crate::renderer) fn tick_relight_sky(&mut self) {
        if self.sun_override {
            let [r, g, b] = self.relit_sun().color.map(f32::to_bits);
            // The snow light also scales intensity; refresh when it toggles.
            let snow = self.snow_light_key();
            let direct_key = [r, g, b, snow as u32, (snow >> 32) as u32, self.weather_sun_cut().to_bits()];
            if self.relight_sky.direct_key != Some(direct_key) {
                self.relight_sky.direct_key = Some(direct_key);
                self.update_lighting_settings();
                self.update_grass_environment();
            }
        } else { self.relight_sky.direct_key = None; }
        let atmosphere = self.atmosphere_lights_world();
        if self.relight_sky.atmosphere != atmosphere {
            self.relight_sky.clear();
            self.relight_sky.atmosphere = atmosphere;
        }
        if !self.uses_resolved_sky_slot() || !self.sun_override || self.sky_world_lighting_strength <= 0.0 {
            self.relight_sky.clear(); return;
        }
        let Some(key) = self.cached_relight_environment_key() else { self.relight_sky.clear(); return; };
        if self.relight_sky.current(key) { return; }
        let sun = self.relit_celestial();
        let toward = -Vec3::from_array(sun.direction);
        if !atmosphere {
            let Some(rgb) = self.snow_sky_rgb() else { return; };
            let light = CelestialLight { direction: toward, color: Vec3::from_array(sun.color),
                intensity: sun.intensity / 255.0 * crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY,
                night: self.blue_water_night() };
            let slot = &mut self.relight_sky;
            let layout = CubeUvLayout::from_max_mip(4);
            let map = slot.map(&self.device, layout);
            let pixels = authored_atlas(layout, rgb);
            self.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &map.texture, mip_level: 0,
                origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, bytemuck::cast_slice(&pixels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(layout.width * 8), rows_per_image: Some(layout.height) },
                wgpu::Extent3d { width: layout.width, height: layout.height, depth_or_array_layers: 1 });
            map.generation += 1;
            let uniforms = EnvironmentUniforms::new(&layout, map.generation, &light, toward, Vec3::Y, 0.0);
            self.queue.write_buffer(&map.uniforms, 0, bytemuck::bytes_of(&uniforms));
            slot.key = key; slot.light = Some(light);
            return;
        }
        let Some(base_key) = self.ponlai_relight_environment_key() else { return; };
        if !self.ponlai_relight.current(base_key) { return; }
        let color = self.relit_native_sky_tint();
        let mut light = match self.ponlai_relight.light() { Some(light) => light, None => return };
        if !light.night { light.color = Vec3::from_array(sun.color); }
        light.intensity *= self.relight_weather_fraction();
        let solar_dir = -Vec3::from_array(self.active_sun().direction);
        let moon_dir = self.blue_water_moon_toward().unwrap_or(Vec3::Y);
        let phase = self.blue_water_environment.moon_phase;
        // Field borrows: the source atlas stays owned by its display backend.
        let Some(source) = self.ponlai_relight.environment() else { return; };
        let slot = &mut self.relight_sky;
        let layout = source.layout;
        slot.map(&self.device, layout);
        let map = slot.map.as_mut().expect("installed map");
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Relighting sky override") });
        let extent = wgpu::Extent3d { width: layout.width, height: layout.height, depth_or_array_layers: 1 };
        if let Some(color) = color {
            let pipeline = slot.tint_pipeline.get_or_insert_with(|| {
                use blue_water_gpu::shader_host::entry::{loaded, output, uniform};
                use crate::renderer::slang_source::{slang_file, SlangSource};
                SlangSource::new(slang_file!("lighting/relight_sky_tint")).compute_pipeline(&self.device, "Relighting sky chromaticity", "main", &[
                    loaded(0, wgpu::TextureViewDimension::D2),
                    output(1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureViewDimension::D2),
                    uniform(2),
                ])
            });
            use wgpu::util::DeviceExt;
            let params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("Relight sky tint"),
                contents: bytemuck::bytes_of(&[color[0], color[1], color[2], 0.0]), usage: wgpu::BufferUsages::UNIFORM });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Relight sky tint"), layout: &pipeline.get_bind_group_layout(0), entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&source.view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&map.view) },
                wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
            ] });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Relight sky tint"), timestamp_writes: None });
            pass.set_pipeline(pipeline); pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(layout.width.div_ceil(8), layout.height.div_ceil(8), 1);
        } else {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo { texture: &source.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyTextureInfo { texture: &map.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, extent);
        }
        map.generation += 1;
        let uniforms = EnvironmentUniforms::new(&layout, map.generation, &light, solar_dir, moon_dir, phase);
        self.queue.write_buffer(&map.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.queue.submit([encoder.finish()]);
        slot.key = key; slot.light = Some(light);
    }
}
