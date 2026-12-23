//! Sky source for the RC tracer: authored skybox faces or a native atmosphere
//! snapshot, baked into a linear equirectangular texture. Upstream
//! DX12RadianceCascades samples its skybox on outermost-cascade misses.

/// Must match sky_bake.wgsl SKY_SIZE.
const SIZE: [u32; 2] = [512, 256];
pub(in crate::renderer) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What the RC tracer sees on outermost-cascade misses.
#[derive(Clone, Copy)]
pub(in crate::renderer) enum SkySource<'a> {
    /// Authored skybox faces rt, bk, lf, ft, up, dn (upstream behaviour).
    Faces(u64, [&'a wgpu::TextureView; 6]),
    /// Uniform radiance, e.g. the map's q3map2 sky surfacelight.
    Uniform(u64, [f32; 3]),
    /// Snapshot of the native relighting atmosphere, not the displayed BSP sky.
    Atmosphere(u64, &'a ::blue_water_sky::environment::EnvironmentMap),
}

pub(in crate::renderer) struct SkyBake {
    pipeline: wgpu::RenderPipeline,
    atmosphere_pipeline: Option<wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    /// (map identity, baked equirect view). Rebaked only when the map changes.
    baked: Option<(u64, wgpu::TextureView)>,
}

impl SkyBake {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RC sky bake"), source: wgpu::ShaderSource::Wgsl(include_str!("sky_bake.wgsl").into()),
        });
        let face = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
        };
        let layout = crate::renderer::screen_slang::single_group_layout(device, "RC sky bake",
            wgpu::ShaderStages::FRAGMENT,
            &[face, face, face, face, face, face, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)]);
        let pipeline = crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::RcSkyBake, &wgpu::RenderPipelineDescriptor {
            label: Some("RC sky bake"), layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs"), targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL,
            })], compilation_options: Default::default() }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("RC sky bake"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default()
        });
        Self { pipeline, atmosphere_pipeline: None, sampler, baked: None }
    }

    /// Returns the equirect for `source`, recording a bake on `encoder` first
    /// when the map, skybox or chosen source changed.
    pub(in crate::renderer) fn view(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        source: SkySource) -> &wgpu::TextureView {
        let identity = match source {
            SkySource::Faces(id, _) | SkySource::Atmosphere(id, _) => id,
            // Distinct key per source kind and colour.
            SkySource::Uniform(id, rgb) => rgb.iter().fold(id ^ 0x9e37_79b9_7f4a_7c15, |h, c| h.rotate_left(13) ^ u64::from(c.to_bits())),
        };
        if self.baked.as_ref().is_some_and(|(id, _)| *id == identity) {
            return &self.baked.as_ref().expect("checked above").1;
        }
        let size = match source { SkySource::Faces(..) | SkySource::Atmosphere(..) => SIZE, SkySource::Uniform(..) => [1, 1] };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("RC equirect sky"), size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        match source {
        SkySource::Atmosphere(_, environment) => {
            let pipeline = self.atmosphere_pipeline.get_or_insert_with(|| {
                let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("RC atmosphere snapshot"),
                    source: wgpu::ShaderSource::Wgsl(include_str!("sky_atmosphere.wgsl").into()),
                });
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("RC atmosphere snapshot"), bind_group_layouts: &[Some(&environment.bind_group_layout)], immediate_size: 0,
                });
                crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::RcAtmosphereSky, &wgpu::RenderPipelineDescriptor {
                    label: Some("RC atmosphere snapshot"), layout: Some(&layout),
                    vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                    fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs"), targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL,
                    })], compilation_options: Default::default() }),
                    primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
                    cache: crate::pipeline_cache::get().as_ref(),
                })
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("RC atmosphere snapshot"), color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })], ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &environment.bind_group, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            eprintln!("[WorldGI] sky source: relighting atmosphere HDR snapshot");
        }
        SkySource::Uniform(_, rgb) => {
            // A clear writes the constant radiance; no draw is needed.
            let clear = wgpu::Color { r: f64::from(rgb[0]), g: f64::from(rgb[1]), b: f64::from(rgb[2]), a: 1.0 };
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("RC uniform sky"), color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
                })], ..Default::default()
            }));
            eprintln!("[RC] sky source: map q3map_surfacelight, uniform radiance ({:.3}, {:.3}, {:.3})", rgb[0], rgb[1], rgb[2]);
        }
        SkySource::Faces(_, faces) => {
            let mut entries: Vec<_> = faces.iter().enumerate().map(|(binding, face)| wgpu::BindGroupEntry {
                binding: binding as u32, resource: wgpu::BindingResource::TextureView(face),
            }).collect();
            entries.push(wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.sampler) });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("RC sky bake"), layout: &self.pipeline.get_bind_group_layout(0), entries: &entries,
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("RC sky bake"), color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })], ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            eprintln!("[RC] sky source: map skybox faces, baked into {}x{} sky radiance", SIZE[0], SIZE[1]);
        }
        }
        self.baked = Some((identity, view));
        &self.baked.as_ref().expect("set above").1
    }
}
