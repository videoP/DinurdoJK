//! Authored BSP water samples the existing Source-lake normal-only ripple atlas.
use crate::ocean::{interaction::VanillaWakeContact, lake_wakes::LakeWakes, OCEAN_UNITS_PER_METER};
use blue_water_gpu::lake_ripples::{RippleAtlas, LAYERS, SPAN};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WakeUniform {
    // xy: atlas world origin in game units, z: reciprocal world span, w: active layer count.
    info: [f32; 4],
    // x: still-water height in renderer units, yzw reserved.
    planes: [[f32; 4]; LAYERS as usize],
}

pub(in crate::renderer) struct VanillaWakeGpu {
    atlas: RippleAtlas,
    uniform: wgpu::Buffer,
    active: bool,
}
impl VanillaWakeGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            atlas: RippleAtlas::new(device),
            uniform: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vanilla lake wake planes"), contents: bytemuck::bytes_of(&<WakeUniform as bytemuck::Zeroable>::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }), active: false,
        }
    }
    pub fn bindings(&self) -> (&wgpu::TextureView, &wgpu::Buffer) { (&self.atlas.view, &self.uniform) }
    pub fn disable(&mut self, queue: &wgpu::Queue) {
        if self.active {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&<WakeUniform as bytemuck::Zeroable>::zeroed()));
            self.active = false;
        }
    }
    pub fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        history: &mut LakeWakes, mode: u8, contacts: &[VanillaWakeContact], now: f32,
        camera: [f32; 3], strength: f32) {
        if mode != 2 || strength <= 0.0 {
            history.clear(); self.disable(queue); return;
        }
        history.update_vanilla(contacts, now);
        let origin = LakeWakes::origin(camera);
        let mut uniform = <WakeUniform as bytemuck::Zeroable>::zeroed();
        uniform.info = [origin[0]*OCEAN_UNITS_PER_METER, origin[1]*OCEAN_UNITS_PER_METER,
            1.0/(SPAN*OCEAN_UNITS_PER_METER), 0.0];
        for slot in history.vanilla_slots(camera, origin) {
            let stamps = history.stamps(slot, now, origin, strength);
            if stamps.is_empty() { continue; }
            let layer = uniform.info[3] as usize;
            self.atlas.encode(queue, encoder, layer, &stamps);
            uniform.planes[layer][0] = slot as u32 as i32 as f32;
            uniform.info[3] += 1.0;
        }
        if uniform.info[3] == 0.0 { self.disable(queue); return; }
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.active = true;
    }
}
