//! r_ponlaiMapGrade where no relighting compositor writes the light: the map's own vertex light while
//! relighting is off, and the models' light in every mode (light grid on the CPU, light volume as a
//! graded copy). The lightmaps' copy is weather_light_sky.rs, the relit ones baked_sun_cache.rs.
//! All of it runs when the grade changes; nothing is added to a pixel.
use crate::renderer::models::types::EntityMapGrade;
use crate::renderer::{EntityAmbientLightingMode, Renderer};
use blue_water_gpu::water_grade::{Values, WaterGrade};
use std::time::Instant;
use wgpu::util::DeviceExt;

/// The models' light takes a moving clock's grade at most this often, and only once it looks different.
const MODEL_SECONDS: f32 = 1.0 / 30.0;
/// The same for the light volume, which is graded whole each time.
const VOLUME_SECONDS: f32 = 0.1;

/// A moving clock changes the grade a little every frame: the map's own light takes it once a second.
pub(in crate::renderer) fn drifted(old: Option<&Values>, new: Option<&Values>, at: Option<Instant>) -> bool {
    old.zip(new).is_some_and(|(old, new)| old[0] == new[0])
        && at.is_some_and(|at| at.elapsed().as_secs_f32() < 1.0)
}

/// Built on the daylight trace's worker.
pub(in crate::renderer) struct Pipelines {
    vertices: wgpu::ComputePipeline,
    volume: wgpu::ComputePipeline,
}

impl Pipelines {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        use crate::renderer::slang_source::{slang_file, SlangSource};
        use blue_water_gpu::shader_host::entry::{loaded, output, read, sampled, sampler, uniform, write};
        let volume = wgpu::TextureViewDimension::D3;
        Self {
            vertices: SlangSource::new(slang_file!("lighting/vertex_grade")).compute_pipeline(device, "Ponlai vertex grade", "main",
                &[read(0), write(1), uniform(2), sampled(3, volume), sampler(4), uniform(5)]),
            volume: SlangSource::new(slang_file!("lighting/irradiance_grade")).compute_pipeline(device, "Ponlai light volume grade", "main",
                &[loaded(0, volume), loaded(1, volume), uniform(2), sampled(3, volume), sampler(4), uniform(5),
                    output(6, wgpu::TextureFormat::Rgba16Float, volume)]),
        }
    }
}

/// `Receiver` of vertex_grade.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Receiver {
    gpu_index: u32,
    share: f32,
    unused: [u32; 2],
    color: [f32; 4],
}

struct Vertices {
    receivers: wgpu::Buffer,
    count: u32,
    /// First receiver of the moving brushes, whose poses rewrite their vertices.
    inline_start: u32,
    grade: WaterGrade,
    shown: Values,
    at: Instant,
}

struct Volume {
    texture: wgpu::Texture,
    daylight: wgpu::TextureView,
    grade: WaterGrade,
    shown: Values,
    at: Instant,
}

/// The world's part (`WeatherLightSky::map_grade`).
#[derive(Default)]
pub(in crate::renderer) struct MapGrade {
    pub(in crate::renderer) pipelines: Option<Pipelines>,
    /// While the vertex buffer holds graded colors.
    vertices: Option<Vertices>,
    /// While the models read the graded volume.
    volume: Option<Volume>,
    /// One share per light grid cell, filled in beside solid ones.
    pub(in crate::renderer) probes: Vec<u8>,
}

impl MapGrade {
    pub(in crate::renderer) fn vertices_active(&self) -> bool { self.vertices.is_some() }
    /// Forget the graded light volume; true if the models were reading one.
    pub(in crate::renderer) fn drop_volume(&mut self) -> bool { self.volume.take().is_some() }
}

fn grade(renderer: &Renderer, values: &Values) -> WaterGrade {
    let mut grade = WaterGrade::new(&renderer.device);
    grade.lut = renderer.ponlai_grade_lut_view.clone();
    grade.write(&renderer.queue, values);
    grade
}

impl Renderer {
    /// The grade of the map's own light: relighting is off and the daylight share is traced.
    pub(in crate::renderer) fn authored_map_grade(&self) -> Option<Values> {
        if self.sun_override { return None; }
        self.ponlai_map_grade_values().filter(|grade| grade[0][3] > 0.5)
    }

    fn grade_receivers(&self) -> Vec<Receiver> {
        let Some(world) = self.world.as_ref() else { return Vec::new(); };
        let light = &world.static_sun.weather_light;
        light.vertices.iter().zip(&light.vertex_colors).map(|(&(gpu_index, share), &color)| Receiver {
            gpu_index, share: f32::from(share) / 255.0, unused: [0; 2],
            // World vertices carry the current static AO; moving brushes lie behind them.
            color: world.static_ao_gpu_vertices.get(gpu_index as usize).map_or(color, |vertex| vertex.color),
        }).collect()
    }

    fn dispatch_vertex_grade(&self, first: u32, on: bool) {
        let Some(world) = self.world.as_ref() else { return; };
        let state = &world.static_sun.weather_light.map_grade;
        let (Some(pipelines), Some(vertices)) = (state.pipelines.as_ref(), state.vertices.as_ref()) else { return; };
        if first >= vertices.count { return; }
        let range = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ponlai vertex grade"), contents: bytemuck::bytes_of(&[first, u32::from(on), 0, 0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.dispatch_grade(&pipelines.vertices, "Ponlai vertex grade", &[
            vertices.receivers.as_entire_binding(), world.vertex_buffer.as_entire_binding(),
            vertices.grade.uniform.as_entire_binding(), wgpu::BindingResource::TextureView(&vertices.grade.lut),
            wgpu::BindingResource::Sampler(&self.ponlai_grade_sampler), range.as_entire_binding(),
        ], [(vertices.count - first).div_ceil(64), 1, 1]);
    }

    fn dispatch_grade(&self, pipeline: &wgpu::ComputePipeline, label: &str, resources: &[wgpu::BindingResource], groups: [u32; 3]) {
        let entries: Vec<_> = resources.iter().enumerate()
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding: binding as u32, resource: resource.clone() }).collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label), layout: &pipeline.get_bind_group_layout(0), entries: &entries,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some(label), timestamp_writes: None });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Before relighting's compositor: gives it the map's own vertex colors back.
    pub(in crate::renderer) fn restore_graded_vertices(&mut self) {
        if self.authored_map_grade().is_some() { return; }
        self.dispatch_vertex_grade(0, false);
        if let Some(world) = self.world.as_mut() { world.static_sun.weather_light.map_grade.vertices = None; }
    }

    /// After relighting's compositor, which restores the colors when it ends.
    pub(in crate::renderer) fn sync_graded_vertices(&mut self) {
        let Some(values) = self.authored_map_grade() else { return; };
        let Some(world) = self.world.as_mut() else { return; };
        if world.baked_sun_cache.as_ref().is_some_and(|cache| cache.vertex_sky_active()) { return; }
        let light = &mut world.static_sun.weather_light;
        if light.vertices.is_empty() || light.map_grade.pipelines.is_none() { return; }
        if let Some(vertices) = light.map_grade.vertices.as_mut() {
            if vertices.shown == values || drifted(Some(&vertices.shown), Some(&values), Some(vertices.at)) { return; }
            vertices.grade.write(&self.queue, &values);
            (vertices.shown, vertices.at) = (values, Instant::now());
        } else {
            let receivers = self.grade_receivers();
            let grade = grade(self, &values);
            let Some(world) = self.world.as_mut() else { return; };
            let statics = world.static_ao_gpu_vertices.len();
            world.static_sun.weather_light.map_grade.vertices = Some(Vertices {
                receivers: self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Ponlai vertex grade"), contents: bytemuck::cast_slice(&receivers),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                }),
                count: receivers.len() as u32,
                inline_start: receivers.partition_point(|receiver| (receiver.gpu_index as usize) < statics) as u32,
                grade, shown: values, at: Instant::now(),
            });
        }
        self.dispatch_vertex_grade(0, true);
    }

    /// The world's vertices were uploaded again, with new colors.
    pub(in crate::renderer) fn reapply_graded_vertices(&self) {
        let Some(vertices) = self.world.as_ref().and_then(|world| world.static_sun.weather_light.map_grade.vertices.as_ref()) else { return; };
        self.queue.write_buffer(&vertices.receivers, 0, bytemuck::cast_slice(&self.grade_receivers()));
        self.dispatch_vertex_grade(0, true);
    }

    /// Moving brushes were posed again.
    pub(in crate::renderer) fn reapply_graded_inline_vertices(&self) {
        let first = self.world.as_ref().and_then(|world| world.static_sun.weather_light.map_grade.vertices.as_ref())
            .map(|vertices| vertices.inline_start);
        if let Some(first) = first { self.dispatch_vertex_grade(first, true); }
    }

    /// The models' light, before they are prepared.
    pub(in crate::renderer) fn sync_entity_map_grade(&mut self) {
        // With relighting off the map is graded only once its daylight is traced.
        let values = self.ponlai_map_grade_values().filter(|grade| self.sun_override || grade[0][3] > 0.5);
        let linear = self.dynamic_model_renderer.classic_light_linear;
        let new = values.map(|grade| EntityMapGrade { grade, linear });
        let old = self.dynamic_model_renderer.entity_map_grade;
        let take = match (&old, &new) {
            // Only the clock moved.
            (Some(old), Some(new)) if old.linear == new.linear && old.grade[0] == new.grade[0] =>
                self.entity_map_grade_at.is_none_or(|at| at.elapsed().as_secs_f32() >= MODEL_SECONDS)
                    && crate::renderer::environment::ponlai::map_grade::seen_apart(&old.grade, &new.grade),
            _ => old != new,
        };
        if take {
            self.dynamic_model_renderer.entity_map_grade = new;
            self.entity_map_grade_at = Some(Instant::now());
        }
        self.sync_graded_light_volume(self.dynamic_model_renderer.entity_map_grade.map(|taken| taken.grade));
    }

    fn sync_graded_light_volume(&mut self, values: Option<Values>) {
        // The relit volume holds the grade itself (model_light_probes.rs).
        if self.model_light_volume_live() { return; }
        let values = values.filter(|_| self.dynamic_model_renderer.entity_ambient_lighting == EntityAmbientLightingMode::BevyIrradianceVolume);
        let Some(world) = self.world.as_ref() else { return; };
        let (state, source) = (&world.static_sun.weather_light.map_grade, &world._static_light_grid);
        let size = source._irradiance_volume_texture.size();
        let cells = wgpu::Extent3d { width: size.width, height: size.height / 2, depth_or_array_layers: size.depth_or_array_layers / 3 };
        let ready = source.enabled && state.pipelines.is_some()
            && state.probes.len() == (cells.width * cells.height * cells.depth_or_array_layers) as usize;
        let Some(values) = values.filter(|_| ready) else {
            if state.volume.is_none() { return; }
            let view = source.irradiance_volume_view.clone();
            self.dynamic_model_renderer.set_irradiance_view(&self.device, view);
            if let Some(world) = self.world.as_mut() { world.static_sun.weather_light.map_grade.volume = None; }
            return;
        };
        if let Some(volume) = &state.volume {
            if volume.shown == values || (volume.shown[0] == values[0] && volume.at.elapsed().as_secs_f32() < VOLUME_SECONDS) { return; }
            volume.grade.write(&self.queue, &values);
        } else {
            let descriptor = |label, size, format, usage| wgpu::TextureDescriptor {
                label: Some(label), size, mip_level_count: 1, sample_count: 1,
                dimension: wgpu::TextureDimension::D3, format, usage, view_formats: &[],
            };
            let daylight = self.device.create_texture_with_data(&self.queue,
                &descriptor("light grid daylight", cells, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING),
                wgpu::util::TextureDataOrder::LayerMajor, &state.probes).create_view(&Default::default());
            let texture = self.device.create_texture(&descriptor("graded light volume", size, wgpu::TextureFormat::Rgba16Float,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING));
            let view = texture.create_view(&Default::default());
            let volume = Volume { texture, daylight, grade: grade(self, &values), shown: values, at: Instant::now() };
            if let Some(world) = self.world.as_mut() { world.static_sun.weather_light.map_grade.volume = Some(volume); }
            self.dynamic_model_renderer.set_irradiance_view(&self.device, view);
        }
        let Some(world) = self.world.as_mut() else { return; };
        if let Some(volume) = world.static_sun.weather_light.map_grade.volume.as_mut() {
            (volume.shown, volume.at) = (values, Instant::now());
        }
        let Some(world) = self.world.as_ref() else { return; };
        let (state, source) = (&world.static_sun.weather_light.map_grade, &world._static_light_grid);
        let (Some(volume), Some(pipelines)) = (state.volume.as_ref(), state.pipelines.as_ref()) else { return; };
        self.dispatch_grade(&pipelines.volume, "Ponlai light volume grade", &[
            wgpu::BindingResource::TextureView(&source.irradiance_volume_view), wgpu::BindingResource::TextureView(&volume.daylight),
            volume.grade.uniform.as_entire_binding(), wgpu::BindingResource::TextureView(&volume.grade.lut),
            wgpu::BindingResource::Sampler(&self.ponlai_grade_sampler),
            source.irradiance_volume_uniform_buffer.as_entire_binding(),
            wgpu::BindingResource::TextureView(&volume.texture.create_view(&Default::default())),
        ], [size.width.div_ceil(4), size.height.div_ceil(4), size.depth_or_array_layers.div_ceil(4)]);
    }
}
