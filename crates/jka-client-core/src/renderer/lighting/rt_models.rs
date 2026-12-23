//! Local RT light receivers for the existing transient model geometry stream.
use super::*;
use crate::renderer::models::native::{Recipe, TrackedPipeline, VertexStage};
use crate::renderer::models::pipelines::create_dynamic_model_pipeline_recipe_tracked;
use crate::renderer::screen_slang;

struct CompiledRtModelReceivers {
    key: (wgpu::TextureFormat, u32, bool, bool),
    lights_layout: wgpu::BindGroupLayout,
    vertex: VertexStage,
    opaque: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    mask_blend: wgpu::RenderPipeline,
}

pub(super) struct RtModelReceivers {
    pub key: (wgpu::TextureFormat, u32, bool, bool),
    pub lights_layout: wgpu::BindGroupLayout,
    pub lights: wgpu::BindGroup,
    /// The accepted vertex stage of the opaque pipeline, reused by the capsule mask.
    pub vertex: VertexStage,
    pub opaque: wgpu::RenderPipeline,
    pub mask: wgpu::RenderPipeline,
    pub blend: wgpu::RenderPipeline,
    pub mask_blend: wgpu::RenderPipeline,
}

impl Renderer {
    pub(super) fn ensure_rt_model_receivers(&mut self) {
        if self.dynamic_lights_mode != DynamicLightsMode::RayTracedHardware
            || !self.hardware_rt_active()
        {
            return;
        }
        let key = (
            self.scene_format(),
            self.msaa_samples,
            self.dynamic_model_renderer.legacy_fog_compiled,
            self.map_light_simulation_active(),
        );
        if let Some(rt) = self.ray_traced_shadows.as_mut() {
            discard_incompatible_receivers(&mut rt.model_receivers, key);
            if rt.model_receivers.is_some() {
                return;
            }
        }
        let Some(rt) = self.ray_traced_shadows.as_ref() else {
            return;
        };
        if self.world.is_none() {
            return;
        }

        let job_key = PipelineJobKey::new("rt-model-receivers", 0, pipeline_hash(&key));
        if let Some(compiled) = self
            .pipeline_jobs
            .take_ready::<CompiledRtModelReceivers>(job_key)
        {
            // Bind groups carry map-owned light buffers, so build this cheap piece
            // on the render thread at install time. A worker result can therefore
            // survive a map transition without retaining or rebinding stale buffers.
            let Some(world) = self.world.as_ref() else {
                return;
            };
            let lights = model_lights_bind_group(
                &self.device, &compiled.lights_layout, world, &self.lighting_settings_buffer,
            );
            if let Some(rt) = self.ray_traced_shadows.as_mut() {
                rt.model_receivers = Some(RtModelReceivers {
                    key: compiled.key,
                    lights_layout: compiled.lights_layout,
                    lights,
                    vertex: compiled.vertex,
                    opaque: compiled.opaque,
                    mask: compiled.mask,
                    blend: compiled.blend,
                    mask_blend: compiled.mask_blend,
                });
            }
            return;
        }

        let device = self.device.clone();
        let camera_layout = self.camera_layout.clone();
        let texture_layout = self.dynamic_model_renderer.texture_layout.clone();
        let model_lighting_layout = self.dynamic_model_renderer.lighting_layout.clone();
        let receiver_layout = rt.receiver_layout.clone();
        self.pipeline_jobs
            .request(job_key, "RT dynamic-model receiver pipelines", move || {
                let lights_layout = light_layout(&device);
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("RT model receiver layout"),
                    bind_group_layouts: &[
                        Some(&camera_layout),
                        Some(&texture_layout),
                        Some(&lights_layout),
                        Some(&receiver_layout),
                        Some(&model_lighting_layout),
                    ],
                    immediate_size: 0,
                });
                let source = model_shader_source(key.3).expect("RT model shader anchors");
                crate::renderer::lighting::rt_diagnostics::dump_shader("model-rt", &source);
                let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("RT model receivers"),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                });
                // The Slang port carries the default receiver features only.
                let slang = crate::renderer::lighting::rt_diagnostics::config()
                    .receiver
                    .glass
                    .then(|| screen_slang::rt_model_source(key.3));
                let pipeline = |alpha| match slang.as_deref() {
                    Some(source) => create_dynamic_model_pipeline_recipe_tracked(
                        &device, &layout, &shader, key.0, key.1, alpha, key.2, true, true,
                        Recipe { tidewater: false, vertex: source, fragment: source, groups: screen_slang::RT_MODEL_GROUPS },
                    ),
                    None => TrackedPipeline {
                        pipeline: create_dynamic_model_pipeline_inner(
                            &device, &layout, &shader, key.0, key.1, alpha, key.2, true, true, false, false,
                        ),
                        vertex: VertexStage { module: shader.clone(), slang: false, source_material: false },
                    },
                };
                let opaque = pipeline(DynamicModelAlphaMode::Opaque);
                CompiledRtModelReceivers {
                    key,
                    lights_layout,
                    vertex: opaque.vertex,
                    opaque: opaque.pipeline,
                    mask: pipeline(DynamicModelAlphaMode::Mask).pipeline,
                    blend: pipeline(DynamicModelAlphaMode::Blend).pipeline,
                    mask_blend: pipeline(DynamicModelAlphaMode::MaskBlend).pipeline,
                }
            });
    }
}

/// Map-owned light buffers and the local-light shadow cache. Rebuilt on
/// install and when a Studio scene parks or restores that cache.
pub(super) fn model_lights_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    world: &crate::renderer::WorldGpu,
    lighting_settings_buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("RT model local lights"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: world.light_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: world._cluster_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: lighting_settings_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&world.local_shadows.cube_view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&world.local_shadows.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 17,
                resource: world.local_shadows.glass_buffer.as_entire_binding(),
            },
        ],
    })
}

fn discard_incompatible_receivers(
    receivers: &mut Option<RtModelReceivers>,
    key: (wgpu::TextureFormat, u32, bool, bool),
) {
    // A worker may take several frames. Old pipelines cannot bridge a change
    // in attachment format/MSAA; normal model lighting is the safe fallback.
    if receivers.as_ref().is_some_and(|models| models.key != key) {
        *receivers = None;
    }
}

fn light_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let mut entries = std::array::from_fn::<_, 3, _>(|binding| wgpu::BindGroupLayoutEntry {
        binding: binding as u32,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: if binding == 2 {
                wgpu::BufferBindingType::Uniform
            } else {
                wgpu::BufferBindingType::Storage { read_only: true }
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }).to_vec();
    entries.extend([
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::CubeArray,
                multisampled: false,
            },
            count: None,
        },
        comparison_sampler_entry(5),
        wgpu::BindGroupLayoutEntry {
            binding: 17,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
    ]);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("RT model local lights"),
        entries: &entries,
    })
}

// Reuse the authoritative BSP attenuation, segment sampling and alpha-query
// helpers. Checked anchors fail loudly if their declarations change.
pub(super) fn declaration<'a>(source: &'a str, anchor: &str) -> Result<&'a str, String> {
    let start = source
        .find(anchor)
        .ok_or_else(|| format!("missing {anchor}"))?;
    let body = source[start..]
        .find('{')
        .ok_or_else(|| format!("missing body: {anchor}"))?
        + start;
    let mut depth = 0;
    for (offset, byte) in source.as_bytes()[body..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&source[start..body + offset + 1]);
                }
            }
            _ => {}
        }
    }
    Err(format!("unterminated {anchor}"))
}

// The receiver variant appends one vertex attribute to md3.wgsl's VertexIn, which
// declares DynamicModelVertex's own attributes by literal location. It must land
// past all of them, and on the same location the pipeline's second vertex buffer
// binds; a new vertex field otherwise silently collides with it.
const _: () = assert!(
    RT_RECEIVER_RAW_COLOR_LOCATION == 7,
    "update the injected VertexIn raw_color location in model_shader_source"
);

fn model_shader_source(map_lights: bool) -> Result<String, String> {
    let donor = ray_traced_world_shader_source(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_lean.wgsl")))?;
    let mut source = format!(
        "enable wgpu_ray_query;\n{}\n",
        crate::weather::with_model_weather(
            &include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/md3.wgsl")).replace("\r\n", "\n"),
        )
    );
    source.push_str(include_str!("../../studio_lighting.wgsl"));
    // RT model receivers only compile the opaque, mask, and blend entry points.
    // The regular model's glass entry points need a separate glass resource
    // group, which is absent from this receiver layout.
    for anchor in ["@fragment\nfn fs_glass(", "@fragment fn fs_glass_mask("] {
        let glass_fragment = declaration(&source, anchor)?.to_owned();
        source = source.replacen(&glass_fragment, "", 1);
    }
    for anchor in [
        "struct PointLight ",
        "struct ClusterRecord ",
        "struct LightingSettings ",
    ] {
        source.push_str(declaration(&donor, anchor)?);
        source.push_str(";\n");
    }
    let start = donor
        .find("@group(3) @binding(8)")
        .ok_or("missing RT bindings")?;
    let last = donor
        .find("@group(3) @binding(14)")
        .ok_or("missing RT alpha bindings")?;
    let end = last
        + donor[last..]
            .find(';')
            .ok_or("missing RT binding terminator")?
        + 1;
    source.push_str(&donor[start..end]);
    source.push_str(
        "\n@group(2) @binding(0) var<storage, read> dynamic_lights: array<PointLight>;\n\
        @group(2) @binding(1) var<storage, read> light_clusters: array<ClusterRecord>;\n\
        @group(2) @binding(2) var<uniform> lighting_settings: LightingSettings;\n\
        @group(2) @binding(4) var local_shadow_texture: texture_depth_cube_array;\n\
        @group(2) @binding(5) var local_shadow_sampler: sampler_comparison;\n\
        const ENABLE_LOCAL_SHADOWS: bool = true;\n\
        const ENABLE_RAY_TRACED_SHADOWS: bool = true;\n",
    );
    source.push_str(&format!(
        "const ENABLE_MAP_LIGHT_SIMULATION: bool = {map_lights};\n"
    ));
    for line in donor
        .lines()
        .filter(|line| line.starts_with("const CLUSTER_") || line.starts_with("const LOCAL_SHADOW_NEAR:"))
    {
        source.push_str(line);
        source.push('\n');
    }
    for name in [
        "rt_rand_f",
        "rt_sample_count",
        "rt_local_sample_count",
        "rt_sample_local_emitter",
        "rt_emitter_seed",
        "rt_sample_local_emitter_seed",
        "rt_alpha_repeat_coord",
        "rt_rgba_texel",
        "rt_sample_rgba",
        "rt_sample_alpha",
        "rt_tc_stretch_wave",
        "rt_alpha_generated_uv",
        "rt_alpha_candidate_blocks",
        "rt_candidate_glass_throughput",
        "rt_trace_shadow_throughput",
        "rt_trace_shadow_query",
        "rt_local_shadow_rgb",
        "rt_trace_shadow_visibility",
        "ray_traced_local_shadow_visibility",
        "rt_trace_local_visibility",
        "sample_local_shadow_visibility",
        "baked_local_moving_maybe",
        "baked_local_moving_visibility",
        "local_light_shadow_visibility",
        "local_light_shadow_rgb",
        "q3map_effective_distance",
        "q3map_surface_angle",
        "local_light_attenuation",
        "q3map_light_scalar",
        "q3map_fast_contribution_visible",
        "local_light_surface_scale",
        "emitter_visibility",
        "cluster_for_fragment",
    ] {
        if !crate::renderer::lighting::rt_diagnostics::config().receiver.glass
            && matches!(name, "rt_candidate_glass_throughput" | "rt_trace_shadow_throughput") {
            continue;
        }
        source.push_str(declaration(&donor, &format!("fn {name}("))?);
        source.push('\n');
    }
    if crate::renderer::lighting::rt_diagnostics::config().receiver.glass {
        for name in ["RasterGlassTriangle", "RasterGlassSlot"] {
            source.push_str(declaration(&donor, &format!("struct {name} "))?);
            source.push_str(";\n");
        }
        source.push_str("@group(2) @binding(17) var<storage, read> raster_glass_slots: array<RasterGlassSlot>;\n");
        source.push_str(declaration(&donor, "fn raster_glass_throughput(")?);
        source.push('\n');
    }
    for (from, to, count) in [
        (
            "@location(3) color: vec4<f32>,",
            "@location(3) color: vec4<f32>,\n    @location(7) raw_color: vec4<f32>,",
            1,
        ),
        (
            "@location(3) world_position: vec3<f32>,",
            // MD3 outputs 6/7 are cloak varyings; preserve the raw-color
            // vertex input at 7 and use a free inter-stage output location.
            "@location(3) world_position: vec3<f32>,\n    @location(8) raw_color: vec4<f32>,",
            1,
        ),
        (
            "output.color = input.color;",
            "output.color = input.color;\n    output.raw_color = input.raw_color;",
            1,
        ),
        (
            "studio_light_color(model_lit_surface(input, tex, input.color.a), tex * vec4<f32>(abs(input.color.rgb), input.color.a), input.normal, input.world_position), input.normal, input.world_position, input.water_wetness)",
            "rt_model_color(input, tex), input.normal, input.world_position, input.water_wetness)",
            2,
        ),
    ] {
        if source.matches(from).count() != count {
            return Err(format!("model shader anchor changed: {from}"));
        }
        source = source.replace(from, to);
    }
    source.push_str(include_str!("../../rt_receiver_flags.wgsl"));
    source.push_str(include_str!("../../rt_local_rate_surface.wgsl"));
    source.push_str(include_str!("../../rt_local_rate_read.wgsl"));
    source.push_str(include_str!("../../rt_solari_ris.wgsl"));
    source.push_str(declaration(&donor, "fn rt_rate_local_shadow_rgb(")?);
    source.push_str(&rt_sampled_light_loops(
        &include_str!("../../rt_model_lighting.wgsl").replace("\r\n", "\n"),
    )?);
    Ok(source)
}
