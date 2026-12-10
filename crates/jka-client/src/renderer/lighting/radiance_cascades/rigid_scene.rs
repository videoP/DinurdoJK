//! Opt-in material capture from the exact MD3 instances admitted to the shared
//! TLAS. No second BLAS, no texture decoding or capture on the ordinary path.
use crate::renderer::{DynamicModelSurface, RayTracedRigidInstance, lighting::ray_tracing::RayTracedRigidMeshKey};
use std::{collections::HashMap, sync::Arc};
use wgpu::util::DeviceExt;

// Opaque geometry never enters the legacy non-opaque candidate handler. Keep
// the high half of the 24-bit custom ID space distinct from its alpha records.
pub(in crate::renderer) const RIGID_ID_BASE: u32 = 0x0080_0000;
const MAX_RECORDS: usize = (0x00ff_ffff - RIGID_ID_BASE) as usize;

pub(in crate::renderer) struct RigidCapture {
    words: Vec<u32>,
    records: Vec<[u32;4]>,
    meshes: HashMap<(RayTracedRigidMeshKey, usize), u32>,
    images: HashMap<usize,u32>,
    budget_words: usize,
    pub(in crate::renderer) omitted: usize,
}
pub(in crate::renderer) struct RigidScene {
    pub(super) words: wgpu::Buffer,
    pub(in crate::renderer) records: usize,
    pub(in crate::renderer) omitted: usize,
}
impl RigidCapture {
    pub(in crate::renderer) fn new(device: &wgpu::Device, max_bytes: u64) -> Self {
        let limits = device.limits();
        let limit = max_bytes.min(limits.max_buffer_size)
            .min(u64::from(limits.max_storage_buffer_binding_size));
        Self { words: Vec::new(), records: Vec::new(), meshes: HashMap::new(), images:HashMap::new(),
            budget_words: (limit/4) as usize, omitted: 0 }
    }
    /// Called only for an actual opaque TLAS slot. MD3 transforms are uniform
    /// scale + basis; object-space normals can use the same TLAS linear map.
    pub(in crate::renderer) fn capture(&mut self, source: &RayTracedRigidInstance,
        surface: &DynamicModelSurface) -> Option<u32> {
        let result = self.capture_inner(source, surface);
        if result.is_none() { self.omitted += 1; }
        result
    }
    fn capture_inner(&mut self, source: &RayTracedRigidInstance,
        surface: &DynamicModelSurface) -> Option<u32> {
        // Reject absent/unsupported image data, rather than treating missing
        // materials as white emitters/reflectors. FX and glow are not diffuse.
        if surface.authored_glow { return None; }
        let texture = surface.texture.as_ref()?;
        let image_key = Arc::as_ptr(texture) as usize;
        let key = (source.mesh_key(false), image_key);
        if let Some(&id) = self.meshes.get(&key) { return Some(id); }
        if self.records.len() >= MAX_RECORDS || texture.rgba16f.is_some()
            || texture.width == 0 || texture.height == 0
            || texture.width > i32::MAX as u32 || texture.height > i32::MAX as u32 { return None; }
        let mesh = source.model.surfaces.get(source.surface_index as usize)?;
        let vertices = mesh.frame_vertices(source.frame as usize)?;
        let indices = &mesh.indices;
        if vertices.is_empty() || indices.is_empty() || indices.len()%3 != 0
            || indices.iter().any(|&i| i as usize >= vertices.len()) { return None; }
        let pixels = (texture.width as usize).checked_mul(texture.height as usize)?;
        let rgba = texture.rgba.get(..pixels.checked_mul(4)?)?;
        let existing_image = self.images.get(&image_key).copied();
        let image_words = if existing_image.is_some() { 0 } else { pixels.checked_add(4)? };
        let extra = vertices.len().checked_mul(5)?.checked_add(indices.len())?.checked_add(image_words)?;
        let total = self.words.len().checked_add(extra)?
            .checked_add(4)?.checked_add((self.records.len()+1).checked_mul(4)?)?;
        if total > self.budget_words || total > u32::MAX as usize { return None; }
        let vertex_base = self.words.len() as u32;
        for v in vertices { self.words.extend(v.normal.into_iter().chain(v.uv).map(f32::to_bits)); }
        let index_base = self.words.len() as u32;
        self.words.extend(indices.iter().copied());
        let image_base = if let Some(base) = existing_image { base } else {
            let base = self.words.len() as u32;
            self.words.extend([texture.width, texture.height,
                u32::from(texture.clamp) | (u32::from(texture.srgb)<<1), 0]);
            self.words.extend(rgba.chunks_exact(4).map(|p|u32::from_le_bytes([p[0],p[1],p[2],p[3]])));
            self.images.insert(image_key,base);
            base
        };
        let id = RIGID_ID_BASE + self.records.len() as u32;
        self.records.push([vertex_base,index_base,(indices.len()/3) as u32,image_base]);
        self.meshes.insert(key,id);
        Some(id)
    }
    /// Header: record count, data offset, reserved, reserved. Offsets in each
    /// four-word record are relative to the data section. Immutable for frame.
    pub(in crate::renderer) fn finish(self, device: &wgpu::Device) -> RigidScene {
        let count = self.records.len();
        let mut words = Vec::with_capacity(4+count*4+self.words.len());
        words.extend([count as u32,(4+count*4) as u32,0,0]);
        words.extend(self.records.into_iter().flatten());
        words.extend(self.words);
        RigidScene { words:device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC captured opaque MD3 materials"),contents:bytemuck::cast_slice(&words),
            usage:wgpu::BufferUsages::STORAGE }), records:count, omitted:self.omitted }
    }
}
