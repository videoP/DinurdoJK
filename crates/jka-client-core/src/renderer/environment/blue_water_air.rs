//! Apply the preserved atmosphere froxels to JKA's opaque receiver before water transmission.
use blue_water_gpu::scene_copy::SceneCopy;
use blue_water_render::CameraUniforms;
/// Screen tiles x tiles x distance slices of the shelter volume.
const SHELTER_SIZE: (u32, u32, u32) = (96, 56, 32);
pub(super) struct AirComposite {
    copy: SceneCopy,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    roof: wgpu::TextureView,
    shelter_view: wgpu::TextureView,
    shelter_layout: wgpu::BindGroupLayout,
    shelter_group: wgpu::BindGroup,
    shelter_pipeline: wgpu::ComputePipeline,
}
impl AirComposite {
    pub fn new(
        device: &wgpu::Device,
        key: (u32, u32, u32, wgpu::TextureFormat),
        air: &blue_water_render::AerialVolume,
    ) -> Self {
        let copy = SceneCopy::new(device, key.0, key.1, key.2);
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Blue Water opaque air camera"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tex = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water opaque aerial"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex(
                    1,
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2,
                ),
                tex(
                    2,
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2,
                ),
                tex(7, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D3),
                tex(
                    3,
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::D3,
                ),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let roof_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("no roof field"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        });
        let roof = roof_texture.create_view(&Default::default());
        let shelter_view = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Blue Water air shelter volume"),
            size: wgpu::Extent3d { width: SHELTER_SIZE.0, height: SHELTER_SIZE.1, depth_or_array_layers: SHELTER_SIZE.2 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        let compute = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None,
        };
        let shelter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water air shelter"),
            entries: &[
                compute(0, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                compute(5, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                compute(6, wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float,
                    view_dimension: wgpu::TextureViewDimension::D3 }),
            ],
        });
        let shelter_group = shelter_group(device, &shelter_layout, &uniforms, &roof, &shelter_view);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Blue Water opaque air"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                texture(1, &copy.color),
                texture(2, &copy.depth),
                texture(3, &air.volume_view),
                texture(7, &shelter_view),
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&air.sampler),
                },
            ],
        });
        // Reuse the original binding-free sampling functions unchanged.
        let library = include_str!(
            "../../../../../vendor/blue-water-sea-and-sky/shared/render/shaders/aerial_volume.wgsl"
        )
        .lines()
        .filter(|line| !line.starts_with("#define_import_path"))
        .collect::<Vec<_>>()
        .join("\n");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blue Water original aerial sampling"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{library}\n{}", include_str!("blue_water_air.wgsl")).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Blue Water opaque aerial"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(key.3.into())],
            }),
            primitive: Default::default(),
            // Reversed-Z: opaque pixels have depth > 0, clear sky has 0.
            // The fullscreen triangle emits depth 0 and LESS tests only
            // receivers with depth > 0, keeping the original color untouched
            // on sky pixels without running the expensive fragment shader.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::renderer::depth_format(),
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: key.2,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let shelter_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&shelter_layout)],
            immediate_size: 0,
        });
        let shelter_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Blue Water air shelter"),
            layout: Some(&shelter_pipeline_layout),
            module: &module,
            entry_point: Some("shelter"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            shelter_view,
            shelter_layout,
            shelter_group,
            shelter_pipeline,
            copy,
            uniforms,
            group,
            pipeline,
            layout,
            roof,
        }
    }
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &CameraUniforms,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        air: &blue_water_render::AerialVolume,
        roof: &(wgpu::TextureView, [f32; 4]),
        map_height: f32,
        toward_sun: [f32; 4],
    ) {
        if self.roof != roof.0 {
            self.roof = roof.0.clone();
            self.shelter_group = shelter_group(device, &self.shelter_layout, &self.uniforms, &self.roof, &self.shelter_view);
        }
        let mut values = [0.0f32; 32];
        values[..16].copy_from_slice(&camera.inverse_view_projection);
        values[16..19].copy_from_slice(&camera.position);
        values[19] = map_height;
        values[20..24].copy_from_slice(&camera.viewport);
        values[24..28].copy_from_slice(&roof.1);
        values[28..32].copy_from_slice(&toward_sun);
        queue.write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&values));
        // No roof field (zero scale): the composite treats all air as open.
        if roof.1[2] > 0.0 {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Blue Water air shelter"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.shelter_pipeline);
            pass.set_bind_group(0, &self.shelter_group, &[]);
            pass.dispatch_workgroups(SHELTER_SIZE.0.div_ceil(8), SHELTER_SIZE.1.div_ceil(8), 1);
        }
        self.copy.capture(device, encoder, color, depth);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Blue Water opaque air composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None, // read-only; the scene depth is never changed
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
fn shelter_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniforms: &wgpu::Buffer,
    roof: &wgpu::TextureView, shelter: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shared BSP roof admission for aerial"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(roof) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(shelter) },
        ],
    })
}
