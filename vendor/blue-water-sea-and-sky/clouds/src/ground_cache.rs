//! Cached-panorama ground shadow: the receivers' map is replaced whole, never swept slice by slice.
//! A hidden staging map is marched by the native `ground_main` from one frozen set of uniforms (one camera, wind,
//! evolution and light), then crossfaded into the receivers' map. The map lies in the clouds' drifting frame, so the
//! receivers' live wind offset keeps every snapshot moving with the clouds between refreshes.
use std::time::{Duration, Instant};
use super::{field_resources, CloudUniforms};
use crate::gpu::{self, Texture};

/// Texels per bake slice: the native rolling slice (`GROUND_TEXELS_PER_UPDATE`).
const SLICE: u32 = 16384;
/// Minimum wall time between slices; a 1024² map bakes in about 2 s, a 512² one in about 0.5 s.
const SLICE_GAP: Duration = Duration::from_millis(33);
/// Start to start of consecutive bakes.
const REFRESH: Duration = Duration::from_secs(8);
const FADE: Duration = Duration::from_secs(1);
const BLEND_GAP: Duration = Duration::from_millis(33);

fn slice_count(total: u32, cursor: u32) -> u32 {
    SLICE.min(total.saturating_sub(cursor))
}

/// The crossfade pipeline, kept for the layer's lifetime (the cache itself is dropped outside the panorama).
pub(super) struct Blend {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}
impl Blend {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let layout = gpu::layout(device, "cloud ground crossfade", &[
            gpu::texture_2d_entry(0),
            gpu::texture_2d_entry(1),
            gpu::storage_2d_entry(2, wgpu::TextureFormat::Rgba8Unorm),
            gpu::uniform_entry(3),
        ]);
        let module = crate::shaders::shader_module(device, include_str!("../shaders/ground_blend.wgsl"),
            "naval-clouds/shaders/ground_blend.wgsl", &[]);
        let pipeline = gpu::compute_pipeline(device, "cloud ground crossfade", &module, "ground_blend", &[Some(&layout)]);
        Self { layout, pipeline }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    None,
    Bake(u32),
    Blend,
    Finish,
}

pub(super) struct GroundCache {
    size: u32,
    previous: Texture,
    staging: Texture,
    frozen: wgpu::Buffer,
    /// Bound at each bake start: the field textures can be replaced between bakes.
    field: Option<wgpu::BindGroup>,
    staging_group: wgpu::BindGroup,
    amount: wgpu::Buffer,
    blend_group: wgpu::BindGroup,
    uniforms: CloudUniforms,
    cursor: u32,
    baking: bool,
    started: Instant,
    last_slice: Instant,
    fade: Option<Instant>,
    last_blend: Instant,
    step: Step,
}

impl GroundCache {
    pub(super) fn new(device: &wgpu::Device, size: u32, display: &Texture, out_layout: &wgpu::BindGroupLayout,
        blend: &Blend, now: Instant) -> Self {
        let previous = gpu::target(device, "cloud ground previous", size, size, wgpu::TextureFormat::Rgba8Unorm);
        let staging = gpu::target(device, "cloud ground staging", size, size, wgpu::TextureFormat::Rgba8Unorm);
        let buffer = |label, size| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let frozen = buffer("cloud ground frozen uniforms", std::mem::size_of::<CloudUniforms>() as u64);
        let amount = buffer("cloud ground crossfade amount", 16);
        let staging_group = gpu::bind_group(device, "cloud ground staging", out_layout,
            &[(0, wgpu::BindingResource::TextureView(&staging.view))]);
        let blend_group = gpu::bind_group(device, "cloud ground crossfade", &blend.layout, &[
            (0, wgpu::BindingResource::TextureView(&previous.view)),
            (1, wgpu::BindingResource::TextureView(&staging.view)),
            (2, wgpu::BindingResource::TextureView(&display.view)),
            (3, amount.as_entire_binding()),
        ]);
        // The receivers' map is complete on entry (native sweep or seed); the first bake waits a refresh period.
        Self { size, previous, staging, frozen, field: None, staging_group, amount, blend_group,
            uniforms: bytemuck::Zeroable::zeroed(), cursor: 0, baking: false, started: now, last_slice: now, fade: None,
            last_blend: now, step: Step::None }
    }

    pub(super) fn size(&self) -> u32 {
        self.size
    }

    /// The receivers' map was just marched whole: abandon any bake or fade and wait a full refresh period.
    pub(super) fn reset(&mut self, now: Instant) {
        self.baking = false;
        self.field = None;
        self.fade = None;
        self.started = now;
        self.step = Step::None;
    }

    /// Forget last frame's step (a converged or inactive frame encodes nothing).
    pub(super) fn clear_step(&mut self) {
        self.step = Step::None;
    }

    /// Schedules this frame's work. `live` holds this frame's uniforms (camera, drift, light).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device: &wgpu::Device, upload: &mut naval_render::UploadSink<'_>,
        live: &CloudUniforms, field_layout: &wgpu::BindGroupLayout,
        textures: [&Texture; 5], samplers: &[wgpu::Sampler; 2], now: Instant) {
        self.step = Step::None;
        if let Some(start) = self.fade {
            let t = (now.duration_since(start).as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0);
            if t >= 1.0 {
                self.fade = None;
                self.step = Step::Finish;
            } else if now.duration_since(self.last_blend) >= BLEND_GAP {
                let smooth = t * t * (3.0 - 2.0 * t);
                upload.write_buffer(&self.amount, 0, bytemuck::cast_slice(&[smooth, 0.0f32, 0.0, 0.0]));
                self.last_blend = now;
                self.step = Step::Blend;
            }
            return;
        }
        if !self.baking && now.duration_since(self.started) >= REFRESH {
            self.baking = true;
            self.cursor = 0;
            self.started = now;
            self.uniforms = *live;
            let [weather, shape, detail, turbulence, blue_noise] = textures;
            self.field = Some(gpu::bind_group(device, "cloud ground frozen field", field_layout,
                &field_resources(&self.frozen, weather, shape, detail, turbulence, blue_noise, samplers)));
        }
        if self.baking && now.duration_since(self.last_slice) >= SLICE_GAP {
            let total = self.size * self.size;
            let count = slice_count(total, self.cursor);
            self.uniforms.ground[1] = self.cursor as f32;
            self.uniforms.ground[2] = count as f32;
            upload.write_buffer(&self.frozen, 0, bytemuck::bytes_of(&self.uniforms));
            self.cursor += count;
            self.last_slice = now;
            self.step = Step::Bake(count);
            if self.cursor >= total {
                self.baking = false;
                self.fade = Some(now);
                self.last_blend = now;
            }
        }
    }

    pub(super) fn encode(&self, encoder: &mut wgpu::CommandEncoder, display: &Texture,
        ground: &wgpu::ComputePipeline, blend: &Blend) {
        let copy = |encoder: &mut wgpu::CommandEncoder, from: &Texture, to: &Texture| {
            encoder.copy_texture_to_texture(from.texture.as_image_copy(), to.texture.as_image_copy(),
                from.texture.size());
        };
        let crossfade = |encoder: &mut wgpu::CommandEncoder| {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cloud ground crossfade"), timestamp_writes: None });
            pass.set_pipeline(&blend.pipeline);
            pass.set_bind_group(0, &self.blend_group, &[]);
            pass.dispatch_workgroups(self.size.div_ceil(8), self.size.div_ceil(8), 1);
        };
        match self.step {
            Step::None => {}
            Step::Bake(count) => {
                let Some(field) = &self.field else { return };
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("cloud ground staging bake"), timestamp_writes: None });
                    pass.set_pipeline(ground);
                    pass.set_bind_group(2, field, &[]);
                    pass.set_bind_group(3, &self.staging_group, &[]);
                    pass.dispatch_workgroups(count.div_ceil(64), 1, 1);
                }
                // The bake's last slice starts the fade: snapshot what the receivers show now.
                if self.fade.is_some() {
                    copy(encoder, display, &self.previous);
                }
            }
            Step::Blend => crossfade(encoder),
            Step::Finish => copy(encoder, &self.staging, display),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slices_cover_every_texel_once() {
        for size in [512u32, 1024, 513] {
            let total = size * size;
            let mut cursor = 0;
            while cursor < total {
                let n = slice_count(total, cursor);
                assert!(n > 0 && n <= SLICE);
                cursor += n;
            }
            assert_eq!(cursor, total);
        }
    }
}
