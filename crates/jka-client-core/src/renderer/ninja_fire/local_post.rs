use crate::renderer::slang_source::{slang_file, SlangSource};
use super::{FlameTarget, demo_bloom, resolve_scopes};

pub(super) struct LocalPost {
    key: (FlameTarget, (u32, u32)),
    layer: wgpu::TextureView,
    glow: wgpu::TextureView,
    sampler: wgpu::Sampler,
    shader: SlangSource,
    bloom: demo_bloom::DemoBloom,
    composite: wgpu::RenderPipeline,
    inputs: wgpu::BindGroup,
    /// Composite onto the single-sample HDR scene target, used after the heat
    /// haze has refracted the background (built on first use per format).
    scene_composite: Option<(wgpu::TextureFormat, wgpu::RenderPipeline, wgpu::BindGroup)>,
}

fn composite_pipeline(
    device: &wgpu::Device, shader: &SlangSource, target: FlameTarget, entry: &str,
) -> wgpu::RenderPipeline {
    let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
        binding, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
        },
    };
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Fire Smoke local composite"),
        entries: &[texture(0, true), texture(1, true), wgpu::BindGroupLayoutEntry {
            binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Fire Smoke local composite"), bind_group_layouts: &[Some(&group)], immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Fire Smoke local composite"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader.vertex(device, "fullscreen"), entry_point: Some("fullscreen"), buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader.fragment(device, entry), entry_point: Some(entry), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target.0, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: target.2.map(|format| wgpu::DepthStencilState {
            format, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(), bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: target.1, ..Default::default() },
        multiview_mask: None, cache: None,
    })
}

fn composite_inputs(
    device: &wgpu::Device, pipeline: &wgpu::RenderPipeline,
    layer: &wgpu::TextureView, glow: &wgpu::TextureView, sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Fire Smoke local composite"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            demo_bloom::texture_entry(0, layer), demo_bloom::texture_entry(1, glow),
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

impl LocalPost {
    pub(super) fn matches(&self, target: FlameTarget, size: (u32, u32)) -> bool {
        self.key == (target, size)
    }

    pub(super) fn new(device: &wgpu::Device, target: FlameTarget, size: (u32, u32)) -> Result<Self, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let layer = demo_bloom::texture(device, [size.0, size.1]);
        let glow = demo_bloom::texture(device, [size.0.div_ceil(2), size.1.div_ceil(2)]);
        let shader = SlangSource::new(slang_file!("effects/fire_layer_composite"));
        let composite = composite_pipeline(device, &shader, target, "composite");
        resolve_scopes(memory, validation)?;

        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear, mag_filter: wgpu::FilterMode::Linear, ..Default::default()
        });
        let inputs = composite_inputs(device, &composite, &layer, &glow, &sampler);
        resolve_scopes(memory, validation)?;
        let bloom = demo_bloom::DemoBloom::new(device, &layer, &glow, size)?;
        Ok(Self {
            key: (target, size), layer, glow, sampler, shader, bloom, composite, inputs,
            scene_composite: None,
        })
    }

    /// `draw`: the flames, true if there were any.
    pub(super) fn encode(&self, encoder: &mut wgpu::CommandEncoder, draw: impl FnOnce(&mut wgpu::RenderPass<'_>) -> bool) -> bool {
        let drawn = {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Fire Smoke local HDR layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.layer, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            draw(&mut pass)
        };
        if drawn {
            self.bloom.encode(encoder);
        }
        drawn
    }

    /// The flame layer: alpha is flame coverage.
    pub(super) fn layer(&self) -> &wgpu::TextureView {
        &self.layer
    }

    pub(super) fn size(&self) -> (u32, u32) {
        self.key.1
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.composite);
        pass.set_bind_group(0, &self.inputs, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The same composite in its own pass onto the HDR scene target.
    pub(super) fn draw_onto_scene(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) -> Result<(), String> {
        if self.scene_composite.as_ref().is_none_or(|(built, ..)| *built != format) {
            let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let pipeline = composite_pipeline(device, &self.shader, (format, 1, None), "composite_resampled");
            let inputs = composite_inputs(device, &pipeline, &self.layer, &self.glow, &self.sampler);
            resolve_scopes(memory, validation)?;
            self.scene_composite = Some((format, pipeline, inputs));
        }
        let (_, pipeline, inputs) = self.scene_composite.as_ref().expect("scene composite built");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Fire Smoke composite after heat haze"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scene, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, inputs, &[]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}
