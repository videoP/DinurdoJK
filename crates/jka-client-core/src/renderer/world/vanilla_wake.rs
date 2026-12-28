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
    #[allow(clippy::too_many_arguments)]
    pub fn encode(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        history: &mut LakeWakes, mode: u8, contacts: &[VanillaWakeContact], now: f32,
        camera: [f32; 3], strength: f32,
        surfaces: &[(crate::ocean::OceanSurface, crate::ocean::OceanSlotMask)],
        ocean_owners: crate::ocean::OceanSlotMask, rain: Option<blue_water_gpu::lake_rain::Rain<'_>>) {
        let actors = mode == 2 && strength > 0.0;
        if actors {
            history.update_vanilla(contacts, now);
        } else {
            history.clear();
        }
        let rain = rain.filter(|_| !surfaces.is_empty());
        if !actors && rain.is_none() { self.disable(queue); return; }

        let origin = LakeWakes::origin(camera);
        let mut uniform = <WakeUniform as bytemuck::Zeroable>::zeroed();
        uniform.info = [origin[0]*OCEAN_UNITS_PER_METER, origin[1]*OCEAN_UNITS_PER_METER,
            1.0/(SPAN*OCEAN_UNITS_PER_METER), 0.0];

        // Nearest distinct heights inside the atlas. Skip faces whose native
        // replacement is live, including when only part of a map is promoted.
        let mut heights = [0.0f32; LAYERS as usize];
        let mut count = 0;
        if rain.is_some() {
            for &(surface, owners) in surfaces {
                if owners & ocean_owners != 0 || (0..2).any(|axis| {
                    surface.maximum[axis] < uniform.info[axis]
                        || surface.minimum[axis] > uniform.info[axis] + SPAN * OCEAN_UNITS_PER_METER
                }) { continue; }
                let y = surface.plane_height;
                if heights[..count].iter().any(|h| (*h - y).abs() <= 2.0) { continue; }
                let at = heights[..count].partition_point(|h| (*h - camera[1]).abs() <= (y - camera[1]).abs());
                if at == heights.len() { continue; }
                count = (count + 1).min(heights.len());
                heights.copy_within(at..count - 1, at + 1);
                heights[at] = y;
            }
        }
        if count > 0 { self.atlas.enable_vanilla_rain(device); }

        // Keep actor wakes first. Where rain shares a height, draw both into
        // the same cleared layer so the BSP stage needs just one texture read.
        if actors {
            for slot in history.vanilla_slots(camera, origin) {
                let stamps = history.stamps(slot, now, origin, strength);
                if stamps.is_empty() { continue; }
                let layer = uniform.info[3] as usize;
                let y = slot as u32 as i32 as f32;
                let drops = rain.filter(|_| heights[..count].iter().any(|h| (*h - y).abs() <= 2.0));
                self.atlas.encode_layer(queue, encoder, layer, &stamps, drops.map(|d| (origin, y, d)));
                uniform.planes[layer][0] = y;
                uniform.info[3] += 1.0;
            }
        }
        for &y in &heights[..count] {
            let layer = uniform.info[3] as usize;
            if layer == uniform.planes.len() { break; }
            if uniform.planes[..layer].iter().any(|p| (p[0] - y).abs() <= 2.0) { continue; }
            self.atlas.encode_layer(queue, encoder, layer, &[], rain.map(|d| (origin, y, d)));
            uniform.planes[layer][0] = y;
            uniform.info[3] += 1.0;
        }
        if uniform.info[3] == 0.0 { self.disable(queue); return; }
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.active = true;
    }
}
