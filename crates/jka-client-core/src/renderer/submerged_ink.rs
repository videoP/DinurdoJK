//! The submerged blood volume with an animated density field in place of a fluid simulation.
use super::{BloodUniform, Target, blood_pipeline, liquid_group, liquid_layout, resolve_scopes};
use crate::ocean::OCEAN_UNITS_PER_METER as U;
use crate::renderer::slang_source::{SlangSource, slang_file};
use bytemuck::Zeroable;
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const LIFETIME: f32 = 4.5;
const MAX_CLOUDS: usize = 4;

struct Burst {
    animal: (usize, usize),
    start: f64,
    origin: Vec3,
    jet: Vec3,
    size: f32,
    waterline: f32,
}

struct Slot {
    burst: Option<Burst>,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

pub(in crate::renderer) struct InkClouds {
    slots: [Slot; MAX_CLOUDS],
    layout: wgpu::PipelineLayout,
    pipeline: Option<(Target, Option<wgpu::RenderPipeline>)>,
}

impl InkClouds {
    pub(in crate::renderer) fn new(device: &wgpu::Device, queue: &wgpu::Queue, alpha: &[u8]) -> Self {
        let density = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: Some("Marine ink density"),
            size: wgpu::Extent3d { width: 2048, height: 2048, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, alpha).create_view(&Default::default());
        let (sampler, bindings, layout) = liquid_layout(device);
        let slots = std::array::from_fn(|_| {
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Marine ink placement"),
                size: std::mem::size_of::<BloodUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = liquid_group(device, &bindings, &uniform, &density, &sampler);
            Slot { burst: None, uniform, group }
        });
        Self { slots, layout, pipeline: None }
    }

    pub(in crate::renderer) fn clear(&mut self) {
        for slot in &mut self.slots { slot.burst = None; }
    }

    pub(in crate::renderer) fn emit(&mut self, animal: (usize, usize), start: f64,
        origin: Vec3, rush: Vec3, length: f32, waterline: f32) {
        // A lingering puff also serves as the individual animal's cooldown.
        for slot in &mut self.slots {
            if let Some(b) = &slot.burst {
                if !(0.0..f64::from(LIFETIME)).contains(&(start - b.start)) {
                    slot.burst = None;
                } else if b.animal == animal {
                    return;
                }
            }
        }
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.burst.is_none()) else { return };
        slot.burst = Some(Burst {
            animal, start, origin, waterline,
            jet: -rush.normalize_or_zero(),
            size: length.clamp(0.65, 1.8) * U,
        });
    }

    pub(in crate::renderer) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue,
        target: Target, vp: Mat4, eye: Vec3, time: f64) {
        let mut active = false;
        for slot in &mut self.slots {
            let Some(b) = &slot.burst else { continue };
            let seconds = (time - b.start) as f32;
            if !(0.0..LIFETIME).contains(&seconds) {
                slot.burst = None;
                continue;
            }
            active = true;
            let age = seconds / LIFETIME;
            let jet = 1.0 - (-5.0 * seconds).exp();
            let centre = b.origin + b.size * (b.jet * (0.18 + 0.55 * jet) + Vec3::Y * (0.28 * age));
            let axis = Vec3::new(b.jet.x, 0.0, b.jet.z).try_normalize().unwrap_or(Vec3::X);
            let radius = b.size * (0.5 + 0.75 * age.sqrt());
            let height = radius * (0.18 + 0.5 * jet + 0.15 * age);
            // The atlas itself expands. Advance quickly during ejection, then let the plume disperse.
            let frame = 63.0 * age * (2.0 - age);
            let fade = 1.0 - age * age * (3.0 - 2.0 * age);
            let u = BloodUniform {
                view_proj: vp.to_cols_array_2d(),
                eye: eye.extend(0.0).to_array(),
                tangent: axis.extend(0.0).to_array(),
                bitangent: axis.cross(Vec3::Y).extend(0.0).to_array(),
                cloud_centre: centre.extend(b.waterline).to_array(),
                cloud_shape: [radius, height, 0.37 / radius, 0.44 / radius],
                ambient: [1.0; 4],
                pigment: [0.008, 0.006, 0.014, fade],
                liquid: [age, 0.0, frame, 2.1 / height],
                ..BloodUniform::zeroed()
            };
            queue.write_buffer(&slot.uniform, 0, bytemuck::bytes_of(&u));
        }
        if !active || self.pipeline.as_ref().is_some_and(|(key, _)| *key == target) { return; }
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let shader = SlangSource::new(&format!("#define DJK_MARINE_INK 1\n{}", slang_file!("effects/blood_surface")));
        let pipeline = blood_pipeline(device, &self.layout, &shader, target, true);
        let result = resolve_scopes(memory, validation);
        if let Err(error) = &result { log::warn!("Marine ink unavailable: {error}"); }
        self.pipeline = Some((target, result.ok().map(|_| pipeline)));
    }

    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((_, Some(pipeline))) = &self.pipeline else { return };
        let mut active = self.slots.iter().filter(|slot| slot.burst.is_some()).peekable();
        if active.peek().is_none() { return; }
        pass.set_pipeline(pipeline);
        for slot in active {
            pass.set_bind_group(0, &slot.group, &[]);
            pass.draw(0..36, 0..1);
        }
    }
}
