//! Ponlai's display grade for the water's own light, beside its sky's.
//! Every water material binds it beside its sky atlas and applies it to
//! its last color, so only water pixels pay for it; all zero leaves the water as it was.
use crate::original_surface::placeholder;

/// The mode (0 off, 1 display values, 2 linear ones) and exposure, then the grade's 14 columns.
pub type Values = [[f32; 4]; 15];

#[derive(Clone, PartialEq)]
pub struct WaterGrade {
    pub uniform: wgpu::Buffer,
    pub lut: wgpu::TextureView,
}

impl WaterGrade {
    /// Off until `write`: a new buffer is all zero.
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("water grade"),
                size: std::mem::size_of::<Values>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            lut: placeholder(device, "water grade stand-in", wgpu::TextureFormat::Rgba16Float,
                wgpu::TextureViewDimension::D3, 1),
        }
    }

    pub fn write(&self, queue: &wgpu::Queue, values: &Values) {
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(values));
    }
}
