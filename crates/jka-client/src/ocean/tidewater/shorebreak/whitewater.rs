//! ShoreBreak whitewater. One persistent particle pool per active coast.
//! World depth is sampled after the ocean pass, before the underwater composite.
//! Christopher Canavan, MIT (release-licenses/ShoreBreak-MIT.txt).
use super::*;
use wgpu::util::DeviceExt;

const BLOBS: u32 = 163840;
const DROPS: u32 = 81920;
const STRANDS: u32 = 16384;
const TOTAL: u32 = BLOBS + DROPS + STRANDS;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(super) struct SprayPrograms {
    advance: Kernel,
    rates: Kernel,
    emit: Kernel,
    layout: wgpu::BindGroupLayout,
    front: wgpu::RenderPipeline,
    volume: wgpu::RenderPipeline,
    mip: wgpu::RenderPipeline,
    sand: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    drop: wgpu::RenderPipeline,
    ligament: wgpu::RenderPipeline,
}

impl SprayPrograms {
    pub(super) fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        samples: u32,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let advance = kernel(
            device,
            frame,
            "ShoreBreak integrate",
            source!("ShoreBreak__Advance"),
            &[(0, Uniform), (1, Storage), (2, Storage)],
            (64, 1, 1),
        )?;
        let rates = kernel(
            device,
            frame,
            "ShoreBreak emission rates",
            source!("ShoreBreak__Rates"),
            &[(0, Uniform), (1, Storage), (2, ReadStorage), (3, ReadStorage)],
            (15, 1, 1),
        )?;
        let emit = kernel(
            device,
            frame,
            "ShoreBreak emit",
            source!("ShoreBreak__Emit"),
            &[
                (0, Uniform),
                (1, Storage),
                (2, Storage),
                (3, ReadStorage),
                (4, ReadStorage),
            ],
            (240, 1, 1),
        )?;
        let depth = if samples > 1 { DepthMs } else { Unfilterable };
        let layout = group1_layout(
            device,
            "ShoreBreak particles",
            &[
                (0, ReadStorage),
                (1, Texture),
                (2, depth),
                (3, Texture),
                (4, Texture),
                (5, Texture),
                (6, Texture),
                (7, Uniform),
                (8, Texture),
            ],
            wgpu::ShaderStages::VERTEX_FRAGMENT,
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ShoreBreak whitewater"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let mut defs = std::collections::BTreeMap::new();
        if samples > 1 {
            defs.insert("SB_MS".into(), "1".into());
        }
        let groups: &[&[u32]] = &[&GROUP0, &[0, 1, 2, 3, 4, 5, 6, 7, 8]];
        let src = source!("ShoreBreak__Spray");
        let make = |v: &str,
                    f: &str,
                    count: u32,
                    formats: &[wgpu::TextureFormat],
                    blend: Option<wgpu::BlendState>|
         -> Result<_, String> {
            let vs = stage_with(device, src, v, Stage::Vertex, &defs, groups, (1, 1, 1))?;
            let fs = stage_with(device, src, f, Stage::Fragment, &defs, groups, (1, 1, 1))?;
            let targets: Vec<_> = formats
                .iter()
                .map(|&format| {
                    Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                })
                .collect();
            Ok(
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(f),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &vs,
                        entry_point: Some(v),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &fs,
                        entry_point: Some(f),
                        compilation_options: Default::default(),
                        targets: &targets,
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: crate::pipeline_cache::get().as_ref(),
                }),
            )
        };
        let blend = |operation| {
            let c = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation,
            };
            Some(wgpu::BlendState { color: c, alpha: c })
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Ok(Self {
            advance,
            rates,
            emit,
            front: make(
                "vsBlob",
                "fsFront",
                1,
                &[wgpu::TextureFormat::R16Float],
                blend(wgpu::BlendOperation::Max),
            )?,
            volume: make(
                "vsBlob",
                "fsBlob",
                1,
                &[HDR, HDR, wgpu::TextureFormat::Rg16Float],
                blend(wgpu::BlendOperation::Add),
            )?,
            mip: make("vsResolve", "fsMip", 1, &[HDR], None)?,
            sand: make("vsResolve", "fsSand", samples, &[format], over)?,
            resolve: make("vsResolve", "fsResolve", samples, &[format], over)?,
            drop: make("vsDrop", "fsDrop", samples, &[format], over)?,
            ligament: make("vsLig", "fsLig", samples, &[format], over)?,
            layout,
        })
    }
}

// whitewater/foamNoise.js. Mulberry32 (Tommy Ettinger, public domain).
fn noise(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    fn layer(cells: i32, mut seed: u32) -> Vec<[f32; 2]> {
        let mut rnd = || {
            seed = seed.wrapping_add(0x6d2b79f5);
            let mut t = (seed ^ (seed >> 15)).wrapping_mul(1 | seed);
            t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
            (t ^ (t >> 14)) as f32 / 4294967296.
        };
        let pts: Vec<_> = (0..cells * cells).map(|_| [rnd(), rnd()]).collect();
        (0..128 * 128)
            .map(|i| {
                let x = (f64::from(i % 128) + 0.5) / 128. * f64::from(cells);
                let y = (f64::from(i / 128) + 0.5) / 128. * f64::from(cells);
                let (mut a, mut b) = (9., 9.);
                for gy in y as i32 - 1..=y as i32 + 1 {
                    for gx in x as i32 - 1..=x as i32 + 1 {
                        let p = pts[(gy.rem_euclid(cells) * cells + gx.rem_euclid(cells)) as usize];
                        let d = (f64::from(gx) + f64::from(p[0]) - x)
                            .hypot(f64::from(gy) + f64::from(p[1]) - y);
                        if d < a {
                            b = a;
                            a = d;
                        } else if d < b {
                            b = d;
                        }
                    }
                }
                [a as f32, b as f32]
            })
            .collect()
    }
    let (a, b, c) = (layer(7, 11), layer(15, 23), layer(10, 37));
    let mut data = Vec::with_capacity(128 * 128 * 6);
    for i in 0..a.len() {
        let lump = |f: f32| (1. - f / 0.75).max(0.).powf(0.8);
        data.extend(
            [
                lump(a[i][0]),
                lump(b[i][0]),
                c[i][0] / 0.7,
                (c[i][1] - c[i][0]) / 0.5,
            ]
            .map(|v| (v * 255.).round() as u8),
        );
    }
    let mut n = 128;
    while n > 1 {
        let start = data.len() - n * n * 4;
        for y in (0..n).step_by(2) {
            for x in (0..n).step_by(2) {
                for ch in 0..4 {
                    let i = start + (y * n + x) * 4 + ch;
                    let sum: u16 = [0, 4, n * 4, n * 4 + 4]
                        .iter()
                        .map(|&d| u16::from(data[i + d]))
                        .sum();
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        n /= 2;
    }
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("ShoreBreak foamNoise"),
                size: wgpu::Extent3d {
                    width: 128,
                    height: 128,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 8,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &data,
        )
        .create_view(&Default::default())
}

struct Targets {
    size: (u32, u32),
    front: wgpu::TextureView,
    thick: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    detail: wgpu::TextureView,
    lump: wgpu::TextureView,
}
impl Targets {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let scale = (1080. / size.1 as f32).min(0.6);
        let width = ((size.0 as f32 * scale).round() as u32).max(1);
        let height = ((size.1 as f32 * scale).round() as u32).max(1);
        let tex = |format, mip_level_count| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ShoreBreak whitewater"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let count = 1 + width.max(height).ilog2();
        let t = tex(HDR, count);
        let levels = (0..count)
            .map(|i| {
                t.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: i,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Self {
            size,
            levels,
            thick: t.create_view(&Default::default()),
            front: tex(wgpu::TextureFormat::R16Float, 1).create_view(&Default::default()),
            detail: tex(HDR, 1).create_view(&Default::default()),
            lump: tex(wgpu::TextureFormat::Rg16Float, 1).create_view(&Default::default()),
        }
    }
}

pub(super) struct Spray {
    counters: wgpu::Buffer,
    particles: wgpu::Buffer,
    advance: wgpu::BindGroup,
    rates: wgpu::BindGroup,
    emit: wgpu::BindGroup,
    noise: wgpu::TextureView,
    targets: Option<Targets>,
}
impl Spray {
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &SprayPrograms,
        field: &Field,
        segments: &wgpu::Buffer,
    ) -> Self {
        let particles = buffer(
            device,
            "ShoreBreak particles",
            TOTAL as usize * 64,
            U::STORAGE,
        );
        // The first six words stay compatible with replay readback. Two
        // words per emitter for each of two fronts on every contour edge.
        let counters = buffer(
            device,
            "ShoreBreak cursors and emission intervals",
            (6 + LIMIT * 2 * 15 * 2) * std::mem::size_of::<u32>(),
            U::STORAGE | U::COPY_SRC,
        );
        let advance = group(
            device,
            "ShoreBreak integrate",
            &p.advance.layout,
            &[
                field.params.as_entire_binding(),
                particles.as_entire_binding(),
                counters.as_entire_binding(),
            ],
        );
        let rates = group(
            device,
            "ShoreBreak emission rates",
            &p.rates.layout,
            &[
                field.params.as_entire_binding(),
                counters.as_entire_binding(),
                segments.as_entire_binding(),
                field.slices.as_entire_binding(),
            ],
        );
        let emit = group(
            device,
            "ShoreBreak emit",
            &p.emit.layout,
            &[
                field.params.as_entire_binding(),
                particles.as_entire_binding(),
                counters.as_entire_binding(),
                segments.as_entire_binding(),
                field.slices.as_entire_binding(),
            ],
        );
        Self {
            counters,
            particles,
            advance,
            rates,
            emit,
            noise: noise(device, queue),
            targets: None,
        }
    }
    pub(super) fn step(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        p: &SprayPrograms,
        frame: &wgpu::BindGroup,
        edges: u32,
    ) {
        pass.set_bind_group(0, frame, &[]);
        pass.set_pipeline(&p.advance.pipeline);
        pass.set_bind_group(1, &self.advance, &[]);
        pass.dispatch_workgroups(TOTAL / 64, 1, 1);
        pass.set_pipeline(&p.rates.pipeline);
        pass.set_bind_group(1, &self.rates, &[]);
        pass.dispatch_workgroups(edges * 2, 1, 1);
        pass.set_pipeline(&p.emit.pipeline);
        pass.set_bind_group(1, &self.emit, &[]);
        pass.dispatch_workgroups(edges * 2, 1, 1);
    }
}

impl OceanGpu {
    pub(crate) fn tidewater_spray_active(&self) -> bool {
        let Some(r) = &self.tidewater else {
            return false;
        };
        let Some((index, _)) = r.shore.pool else {
            return false;
        };
        r.shore.active.is_some()
            && r.slots[index]
                .as_ref()
                .is_some_and(|s| s.surf && s.ready && s.count > 0)
    }
    pub(crate) fn draw_tidewater_spray(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        timer: &mut dyn crate::ocean::ShoreTimer,
    ) {
        use crate::ocean::ShorePhase;
        let Some(r) = &mut self.tidewater else { return };
        let (Some(sim), Some(programs)) = (&mut r.shore.active, &r.shore.programs) else {
            return;
        };
        let p = &programs.spray;
        let frame = &sim.frames[sim.parity];
        let s = &mut sim.spray;
        let size = (color.texture().width(), color.texture().height());
        if s.targets.as_ref().map(|t| t.size) != Some(size) {
            s.targets = Some(Targets::new(device, size));
        }
        let t = s.targets.as_ref().unwrap();
        let bind = |front, thick, detail, lump| {
            group(
                device,
                "ShoreBreak splats",
                &p.layout,
                &[
                    s.particles.as_entire_binding(),
                    V(&s.noise),
                    V(depth),
                    V(front),
                    V(thick),
                    V(detail),
                    V(lump),
                    sim.field.params.as_entire_binding(),
                    V(&r.scene.color),
                ],
            )
        };
        timer.encoder(encoder, ShorePhase::SprayVolume, false);
        let mut splat = |pipeline: &wgpu::RenderPipeline,
                         group: wgpu::BindGroup,
                         views: &[&wgpu::TextureView],
                         vertices,
                         instances| {
            let attachments: Vec<_> = views
                .iter()
                .map(|view| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })
                })
                .collect();
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ShoreBreak volume"),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.draw(0..vertices, 0..instances);
        };
        let unused = &s.noise;
        splat(
            &p.front,
            bind(unused, unused, unused, unused),
            &[&t.front],
            6,
            BLOBS,
        );
        splat(
            &p.volume,
            bind(&t.front, unused, unused, unused),
            &[&t.levels[0], &t.detail, &t.lump],
            6,
            BLOBS,
        );
        for m in t.levels.windows(2) {
            splat(&p.mip, bind(unused, &m[0], unused, unused), &[&m[1]], 3, 1);
        }
        timer.encoder(encoder, ShorePhase::SprayVolume, true);
        let g = bind(&t.front, &t.thick, &t.detail, &t.lump);
        let probe = sim.replay.as_ref().filter(|r| r.sample());
        if let Some(replay) = probe {
            replay.capture(device, encoder, &t.thick, "thickness");
            replay.rates(device, encoder, &s.counters);
        }
        let attachments = [Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: resolve,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })];
        let descriptor = wgpu::RenderPassDescriptor {
            label: Some("ShoreBreak whitewater resolve"),
            color_attachments: &attachments,
            ..Default::default()
        };
        let mut pass = encoder.begin_render_pass(&descriptor);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &g, &[]);
        timer.pass(&mut pass, ShorePhase::Sand, false);
        pass.set_pipeline(&p.sand);
        pass.draw(0..3, 0..1);
        timer.pass(&mut pass, ShorePhase::Sand, true);
        if let Some(replay) = probe {
            drop(pass);
            replay.capture(device, encoder, color, "surface");
            pass = encoder.begin_render_pass(&descriptor);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &g, &[]);
        }
        timer.pass(&mut pass, ShorePhase::Resolve, false);
        pass.set_pipeline(&p.resolve);
        pass.draw(0..3, 0..1);
        timer.pass(&mut pass, ShorePhase::Resolve, true);
        timer.pass(&mut pass, ShorePhase::Droplets, false);
        pass.set_pipeline(&p.ligament);
        pass.draw(0..42, BLOBS + DROPS..TOTAL);
        pass.set_pipeline(&p.drop);
        pass.draw(0..6, BLOBS..TOTAL);
        timer.pass(&mut pass, ShorePhase::Droplets, true);
        drop(pass);
        if let Some(replay) = probe {
            replay.capture(device, encoder, color, "composite");
        }
    }
}
