//! Distant lava displacement from reduced snapshots of the tile map.
use crate::renderer::slang_source::{slang_file, SlangSource};

struct Snapshot {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
    time: f32,
    due: f32,
    valid: bool,
}

/// Ocean-style spatially reduced displacement snapshots. The private lava tile
/// solver remains at its authored 60 Hz; only distant vertex WPO uses these.
/// Fragment shading, steam, activity, embers and light readback remain live.
pub(super) struct DisplacementCache {
    snapshots: [Snapshot; 2],
    pipeline: Option<(wgpu::ComputePipeline, [wgpu::BindGroup; 2])>,
    failed: bool,
}

impl DisplacementCache {
    pub(super) fn new(device: &wgpu::Device, tile: &wgpu::Texture) -> Self {
        let snapshots = std::array::from_fn(|i| {
            let size = [(tile.width() >> (i + 1)).max(1), (tile.height() >> (i + 1)).max(1)];
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Ninja lava displacement LOD snapshot"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            Snapshot { _texture: texture, view, size, time: 0.0, due: 0.0, valid: false }
        });
        Self { snapshots, pipeline: None, failed: false }
    }

    pub(super) fn view(&self, i: usize) -> &wgpu::TextureView { &self.snapshots[i].view }

    pub(super) fn update(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        tile: &wgpu::TextureView, now: f32, time: f32, stepped: bool, needed: bool) -> [f32; 4] {
        if !needed || self.failed {
            for snapshot in &mut self.snapshots { snapshot.valid = false; }
            return [0.0; 4];
        }
        // Compile only when the setting first needs the cache. Validation failure
        // is an optimization failure, never a reason to disable the lava itself.
        if self.pipeline.is_none() {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let entries = {
                use blue_water_gpu::shader_host::entry::{output, sampled, sampler};
                [sampled(0, wgpu::TextureViewDimension::D2), sampler(1),
                    output(2, wgpu::TextureFormat::Rgba16Float, wgpu::TextureViewDimension::D2)]
            };
            let pipeline = blue_water_gpu::shader_host::compute_pipeline(device, "Ninja lava displacement LOD downsample",
                &SlangSource::new(slang_file!("effects/ninja_lava_lod")).compute(device, "main"), "main", &entries);
            let layout = pipeline.get_bind_group_layout(0);
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Ninja lava LOD periodic linear sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                min_filter: wgpu::FilterMode::Linear,
                mag_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let groups = std::array::from_fn(|i| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Ninja lava LOD downsample"), layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(tile) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(self.view(i)) },
                ],
            }));
            if let Err(error) = jka_river::river_ninja::checked_scope(scope) {
                log::warn!("[NINJA LAVA] dynamic mesh LOD unavailable ({error})");
                self.failed = true;
                return [0.0; 4];
            }
            self.pipeline = Some((pipeline, groups));
        }
        let (pipeline, groups) = self.pipeline.as_ref().expect("initialized above");
        for (i, snapshot) in self.snapshots.iter_mut().enumerate() {
            let hz = crate::ocean::mesh_lod_update_hz(48.0, i);
            if !snapshot.valid { snapshot.due = now; }
            if snapshot.valid && !stepped { continue; }
            if !crate::ocean::ocean_lod_deadline(&mut snapshot.due, now, hz) { continue; }
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Ninja lava LOD displacement snapshot"), timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &groups[i], &[]);
            pass.dispatch_workgroups(snapshot.size[0].div_ceil(8), snapshot.size[1].div_ceil(8), 1);
            snapshot.time = time;
            snapshot.valid = true;
        }
        [1.0, self.snapshots[0].time, self.snapshots[1].time, 0.0]
    }
}
