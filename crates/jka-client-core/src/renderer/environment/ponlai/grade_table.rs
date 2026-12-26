//! Ponlai's display grade baked into one 3D table, so the cached sky looks its
//! grade up instead of evaluating the curve at each pixel: at most 2 codes of 255 apart, 0.06 ms less
//! at 1440p full of sky. The water keeps the curve: there the table measured no faster.
use crate::renderer::screen_slang::{self, ComputeShader};
use blue_water_gpu::water_grade::{Values, WaterGrade};

pub(in crate::renderer) struct GradeTable {
    pipeline: wgpu::ComputePipeline,
    sampler: wgpu::Sampler,
    source: WaterGrade,
    storage: wgpu::TextureView,
    view: wgpu::TextureView,
    built: Option<[[f32; 4]; 14]>,
}

impl GradeTable {
    pub(in crate::renderer) const SIZE: u32 = 48;

    pub(in crate::renderer) fn new(device: &wgpu::Device, lut: &wgpu::TextureView) -> Self {
        let shader = crate::renderer::slang_source::no_module(device);
        let layout = screen_slang::single_group_layout(device, "Ponlai grade table", wgpu::ShaderStages::COMPUTE, &[
            wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D3 },
            screen_slang::buffer(wgpu::BufferBindingType::Uniform),
            wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D3, multisampled: false },
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ]);
        let pipeline = screen_slang::compute(device, ComputeShader::PonlaiGradeTable, &wgpu::ComputePipelineDescriptor {
            label: Some("Ponlai grade table"), layout: Some(&layout), module: &shader, entry_point: Some("main"),
            compilation_options: Default::default(), cache: None,
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ponlai grade table"),
            size: wgpu::Extent3d { width: Self::SIZE, height: Self::SIZE, depth_or_array_layers: Self::SIZE },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING, view_formats: &[],
        });
        let view = |usage| texture.create_view(&wgpu::TextureViewDescriptor { usage: Some(usage), ..Default::default() });
        let mut source = WaterGrade::new(device);
        source.lut = lut.clone();
        Self {
            pipeline, source, built: None,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Ponlai grade table"), mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear, ..Default::default()
            }),
            storage: view(wgpu::TextureUsages::STORAGE_BINDING), view: view(wgpu::TextureUsages::TEXTURE_BINDING),
        }
    }

    pub(in crate::renderer) fn view(&self) -> &wgpu::TextureView { &self.view }
    /// Whether the table is this grade's (`Display::columns`).
    pub(in crate::renderer) fn holds(&self, columns: &[[f32; 4]; 14]) -> bool { self.built.as_ref() == Some(columns) }

    /// Rebuild the table for another grade; it holds display values (mode 1).
    pub(in crate::renderer) fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, columns: [[f32; 4]; 14]) {
        if !self.holds(&columns) {
            let mut values: Values = [[0.0; 4]; 15];
            values[0] = [1.0, 1.0, 0.0, 0.0];
            values[1..].copy_from_slice(&columns);
            self.source.write(queue, &values);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ponlai grade table"), layout: &self.pipeline.get_bind_group_layout(0), entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&self.storage) },
                    wgpu::BindGroupEntry { binding: 1, resource: self.source.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.source.lut) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Ponlai grade table") });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Ponlai grade table"), timestamp_writes: None });
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &group, &[]);
                let groups = Self::SIZE.div_ceil(4);
                pass.dispatch_workgroups(groups, groups, groups);
            }
            queue.submit([encoder.finish()]);
            self.built = Some(columns);
        }
    }
}
