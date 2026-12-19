//! Fixed-time local Costadelsol comparison. Only enabled by the offline runner.
//! Copies the actual game passes, including MSAA resolve, without a GPU wait.
use super::*;
use std::path::PathBuf;

pub(super) struct Replay {
    dir: PathBuf,
    tick: u32,
    ready: bool,
}

impl Replay {
    pub fn requested() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("DJK_SHOREBREAK_REPLAY")?);
        if !dir.is_dir() {
            return None;
        }
        Some(Self {
            dir,
            tick: 0,
            ready: false,
        })
    }

    pub fn align(&mut self, patch: &mut Patch) {
        let x = 918. / OCEAN_UNITS_PER_METER;
        let z = -2008. / OCEAN_UNITS_PER_METER;
        let distance = |p: &CoastPoint| (p[0] - x).powi(2) + (p[1] - z).powi(2);
        let Some(anchor) = patch
            .points
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        else {
            return;
        };
        self.ready = distance(anchor) < 4.;
        self.tick = 0;
        if !self.ready {
            return;
        }
        let zero = anchor[7];
        eprintln!(
            "[ShoreBreak replay] B origin {:?}, {} edges",
            &anchor[..4],
            patch.segments.len()
        );
        for point in &mut patch.points {
            point[6] = -2.;
            point[7] -= zero;
        }
    }

    pub fn step(
        &mut self,
        queue: &wgpu::Queue,
        frame: &wgpu::Buffer,
        eye: [f32; 2],
        time: f32,
    ) -> f32 {
        if !self.ready
            || (eye[0] * OCEAN_UNITS_PER_METER - 758.).abs() > 2.
            || (eye[1] * OCEAN_UNITS_PER_METER + 1930.).abs() > 2.
        {
            return time;
        }
        self.tick += 1;
        let t = self.tick as f32 / 120.;
        let clock = [self.tick, t.to_bits(), (1.0f32 / 120.).to_bits()];
        queue.write_buffer(
            frame,
            std::mem::offset_of!(Frame, frame_index) as u64,
            bytemuck::cast_slice(&clock),
        );
        t
    }
    pub fn sample(&self) -> bool {
        matches!(self.tick, 348 | 374 | 410 | 492)
    }

    pub fn rates(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        counters: &wgpu::Buffer,
    ) {
        let cpu = staging(device, 24);
        encoder.copy_buffer_to_buffer(counters, 0, &cpu, 0, 24);
        self.save(encoder, cpu, "rates".to_owned());
    }

    pub fn capture(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        label: &str,
    ) {
        let texture = view.texture();
        let fmt = texture.format();
        // The main pass can defer its MSAA resolve until after the ocean.
        // Resolve a snapshot without changing the primary color attachment.
        let snapshot;
        let texture = if texture.sample_count() > 1 {
            snapshot = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ShoreBreak replay resolve"),
                size: texture.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let resolved = snapshot.create_view(&Default::default());
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ShoreBreak replay snapshot"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: Some(&resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            }));
            &snapshot
        } else {
            texture
        };
        if !texture.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            eprintln!(
                "[ShoreBreak replay] {label} cannot copy {fmt:?} {:?}",
                texture.usage()
            );
            return;
        }
        let size = texture.size();
        let pitch = (size.width * fmt.block_copy_size(None).unwrap()).next_multiple_of(256);
        let cpu = staging(device, pitch as u64 * size.height as u64);
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &cpu,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(size.height),
                },
            },
            size,
        );
        self.save(
            encoder,
            cpu,
            format!("{label}-{}-{}-{pitch}-{fmt:?}", size.width, size.height),
        );
    }
    fn save(&self, encoder: &mut wgpu::CommandEncoder, cpu: wgpu::Buffer, label: String) {
        let path = self.dir.join(format!("{}-{label}.raw", self.tick));
        let read = cpu.clone();
        encoder.map_buffer_on_submit(&cpu, wgpu::MapMode::Read, .., move |r| {
            if let Err(e) = r {
                eprintln!("[ShoreBreak replay] {e}");
                return;
            }
            match read.slice(..).get_mapped_range() {
                Ok(bytes) => {
                    if let Err(e) = std::fs::write(&path, &bytes) {
                        eprintln!("[ShoreBreak replay] {e}");
                    }
                }
                Err(e) => eprintln!("[ShoreBreak replay] {e}"),
            }
            read.unmap();
        });
    }
}
fn staging(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ShoreBreak replay sample"),
        size,
        usage: U::COPY_DST | U::MAP_READ,
        mapped_at_creation: false,
    })
}
