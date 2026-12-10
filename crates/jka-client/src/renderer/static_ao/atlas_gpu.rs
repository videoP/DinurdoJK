//! GPU side of the static BSP AO world atlas.
//!
//! One R8 occlusion texture (0 = open, 255 = fully occluded, strength already
//! applied) plus a per-GPU-vertex atlas coordinate buffer, bound at group 2
//! bindings 18/19. On Vulkan devices with sparse residency the texture is a
//! native sparse image: only blocks holding non-neutral tiles get memory, and
//! unbound blocks read as zero (no occlusion). Elsewhere (DX12, no sparse
//! support, `DINURDO_VK_SPARSE_AO=0`) the texture is dense.
use std::collections::VecDeque;
use std::time::Instant;

use wgpu::hal::vulkan::sparse_r8::{SparseBindTicket, SparseR8Image};

use super::types::{StaticAoAtlasFade, StaticAoJobKey};

/// A newly baked tile blends in over this long.
const FADE_SECONDS: f32 = 0.6;
/// More fading tiles than this finish the oldest at once.
const MAX_FADES: usize = 24;
/// Occlusion bytes written per frame (tiles plus fades).
const BYTES_PER_FRAME: usize = 4 * 1024 * 1024;

/// A tile waiting for its sparse blocks to become resident.
struct PendingWrite {
    ticket: Option<SparseBindTicket>,
    /// Newly bound blocks, cleared before the tile is written.
    clear: Vec<[u32; 4]>,
    rect: [u32; 4],
    occlusion: Vec<u8>,
    fade: bool,
}

pub(in crate::renderer) struct StaticAoAtlasGpu {
    pub(in crate::renderer) vertex_uv_buffer: wgpu::Buffer,
    texture: wgpu::Texture,
    pub(in crate::renderer) view: wgpu::TextureView,
    sparse: Option<SparseR8Image>,
    pub(in crate::renderer) size: [u32; 2],
    pub(in crate::renderer) texel: f32,
    /// Job whose layout this atlas holds (None = neutral).
    pub(in crate::renderer) key: Option<StaticAoJobKey>,
    pending: VecDeque<PendingWrite>,
    fades: Vec<StaticAoAtlasFade>,
    scratch: Vec<u8>,
}

fn r8_descriptor(label: &str, width: u32, height: u32) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

fn write_r8(queue: &wgpu::Queue, texture: &wgpu::Texture, rect: [u32; 4], bytes: &[u8]) {
    let [x, y, width, height] = rect;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width), rows_per_image: Some(height) },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

fn create_sparse(device: &wgpu::Device, width: u32, height: u32) -> Result<(wgpu::Texture, SparseR8Image), String> {
    let hal_desc = wgpu::hal::TextureDescriptor {
        label: Some("static AO atlas (sparse)"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_DST,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
    };
    let (raw, sparse) = {
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("not a Vulkan device")?;
        if !hal.sparse_r8_enabled() {
            return Err("sparse residency not enabled on this device".into());
        }
        unsafe { hal.create_sparse_r8_image(&hal_desc) }?
    };
    let desc = r8_descriptor("static AO atlas (sparse)", width, height);
    // WGPU treats imported textures as initialized; the first transition is
    // from UNDEFINED, which is harmless before any block holds data.
    let texture = unsafe {
        device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(raw, &desc, wgpu::TextureUses::UNINITIALIZED)
    };
    Ok((texture, sparse))
}

impl StaticAoAtlasGpu {
    /// 1x1 zero texture and a single "no atlas" coordinate.
    pub(in crate::renderer) fn neutral(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let texture = device.create_texture(&r8_descriptor("static AO atlas (neutral)", 1, 1));
        write_r8(queue, &texture, [0, 0, 1, 1], &[0]);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            vertex_uv_buffer: Self::uv_buffer(device, queue, &[[-1.0, -1.0]]),
            texture,
            view,
            sparse: None,
            size: [1, 1],
            texel: 0.0,
            key: None,
            pending: VecDeque::new(),
            fades: Vec::new(),
            scratch: Vec::new(),
        }
    }

    fn uv_buffer(device: &wgpu::Device, queue: &wgpu::Queue, uv: &[[f32; 2]]) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("static AO atlas vertex uv"),
            size: (uv.len().max(1) * 8) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if uv.is_empty() {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&[[-1.0f32, -1.0]]));
        } else {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(uv));
        }
        buffer
    }

    /// Allocate (or keep) the atlas for a job layout. Returns true when the
    /// bound resources changed and the group 2 bind groups must be rebuilt.
    pub(in crate::renderer) fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: StaticAoJobKey,
        width: u32,
        height: u32,
        texel: f32,
        gpu_uv: &[[f32; 2]],
    ) -> bool {
        self.pending.clear();
        self.fades.clear();
        let same_layout = self.key.is_some_and(|old| old.map_hash == key.map_hash && old.texel == key.texel)
            && self.size == [width, height] && self.texel == texel;
        self.key = Some(key);
        if same_layout && self.sparse.is_some() {
            // Strength/sample/range change: same coordinates. Only non-neutral
            // tiles are resent, so zero the resident blocks first.
            self.clear_bound(queue);
            return false;
        }
        let (texture, sparse) = match create_sparse(device, width, height) {
            Ok((texture, sparse)) => (texture, Some(sparse)),
            Err(reason) => {
                rverbose!(1, "Static BSP AO atlas: dense R8 ({reason})");
                let texture = device.create_texture(&r8_descriptor("static AO atlas", width, height));
                (texture, None)
            }
        };
        self.texture = texture;
        self.view = self.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.vertex_uv_buffer = Self::uv_buffer(device, queue, gpu_uv);
        self.size = [width, height];
        self.texel = texel;
        if let Some(sparse) = &self.sparse {
            println!(
                "Static BSP AO atlas: released sparse atlas ({:.1} MiB resident)",
                sparse.resident_bytes() as f64 / 1048576.0
            );
        }
        // A new dense texture is zero-initialized by WGPU's init tracking.
        self.sparse = sparse;
        println!(
            "Static BSP AO atlas: {width}x{height} R8 at {texel:.2} units/texel, {} ({:.1} MiB virtual)",
            match &self.sparse {
                Some(sparse) => {
                    let [gx, gy] = sparse.granularity();
                    format!("Vulkan sparse, {gx}x{gy} blocks")
                }
                None => "dense".to_string(),
            },
            f64::from(width) * f64::from(height) / 1048576.0
        );
        true
    }

    fn clear_bound(&mut self, queue: &wgpu::Queue) {
        let Some(sparse) = &self.sparse else { return };
        let [gx, gy] = sparse.granularity();
        let [width, height] = self.size;
        self.scratch.clear();
        self.scratch.resize((gx * gy) as usize, 0);
        for by in 0..height.div_ceil(gy) {
            for bx in 0..width.div_ceil(gx) {
                let (x, y) = (bx * gx, by * gy);
                if sparse.is_bound(x, y) {
                    let (w, h) = (gx.min(width - x), gy.min(height - y));
                    write_r8(queue, &self.texture, [x, y, w, h], &self.scratch[..(w * h) as usize]);
                }
            }
        }
    }

    /// Drop the atlas resources (AO off or lightmap mode). Returns true when
    /// the bind groups must be rebuilt.
    pub(in crate::renderer) fn release(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if self.key.is_none() && self.size == [1, 1] {
            return false;
        }
        if let Some(sparse) = &self.sparse {
            println!(
                "Static BSP AO atlas: released ({:.1} MiB resident of {:.1} MiB allocated)",
                sparse.resident_bytes() as f64 / 1048576.0,
                sparse.allocated_bytes() as f64 / 1048576.0
            );
        }
        *self = Self::neutral(device, queue);
        true
    }

    pub(in crate::renderer) fn busy(&self) -> bool {
        !self.pending.is_empty() || !self.fades.is_empty()
    }

    /// Queue one tile: bind its sparse blocks now, write once resident.
    pub(in crate::renderer) fn receive_tile(
        &mut self,
        queue: &wgpu::Queue,
        key: StaticAoJobKey,
        rect: [u32; 4],
        occlusion: Vec<u8>,
        fade: bool,
    ) -> Result<(), String> {
        if self.key != Some(key) {
            return Ok(());
        }
        let [x, y, w, h] = rect;
        if w == 0 || h == 0 || x + w > self.size[0] || y + h > self.size[1] || occlusion.len() != (w * h) as usize {
            return Err(format!("atlas tile {rect:?} does not fit the {}x{} atlas", self.size[0], self.size[1]));
        }
        let mut clear = Vec::new();
        let mut ticket = None;
        if let Some(sparse) = self.sparse.as_mut() {
            let [gx, gy] = sparse.granularity();
            for by in y / gy..=(y + h - 1) / gy {
                for bx in x / gx..=(x + w - 1) / gx {
                    let (bx0, by0) = (bx * gx, by * gy);
                    if !sparse.is_bound(bx0, by0) {
                        clear.push([bx0, by0, gx.min(self.size[0] - bx0), gy.min(self.size[1] - by0)]);
                    }
                }
            }
            if !clear.is_empty() {
                let hal = unsafe { queue.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("not a Vulkan queue")?;
                ticket = unsafe { sparse.bind(&hal, &[rect]) }?;
            }
        }
        self.pending.push_back(PendingWrite { ticket, clear, rect, occlusion, fade });
        Ok(())
    }

    /// Write resident pending tiles and this frame's fade blend, within budget.
    pub(in crate::renderer) fn step(&mut self, queue: &wgpu::Queue, desired: Option<StaticAoJobKey>) {
        if self.key != desired {
            self.pending.clear();
            self.fades.clear();
            return;
        }
        let mut budget = BYTES_PER_FRAME;
        while budget > 0 {
            let Some(front) = self.pending.front() else { break };
            if let (Some(ticket), Some(sparse)) = (front.ticket, self.sparse.as_ref()) {
                if !sparse.bind_complete(ticket) {
                    break;
                }
            }
            let write = self.pending.pop_front().expect("front checked");
            for &block in &write.clear {
                let bytes = (block[2] * block[3]) as usize;
                self.scratch.clear();
                self.scratch.resize(bytes, 0);
                write_r8(queue, &self.texture, block, &self.scratch);
                budget = budget.saturating_sub(bytes);
            }
            budget = budget.saturating_sub(write.occlusion.len());
            if write.fade {
                if self.fades.len() >= MAX_FADES {
                    let oldest = self.fades.remove(0);
                    write_r8(queue, &self.texture, oldest.rect, &oldest.occlusion);
                }
                self.fades.push(StaticAoAtlasFade {
                    rect: write.rect,
                    occlusion: write.occlusion,
                    started: Instant::now(),
                });
            } else {
                write_r8(queue, &self.texture, write.rect, &write.occlusion);
            }
        }
        if self.fades.is_empty() {
            return;
        }
        let fades = std::mem::take(&mut self.fades);
        let mut still = Vec::with_capacity(fades.len());
        for fade in fades {
            let t = (fade.started.elapsed().as_secs_f32() / FADE_SECONDS).clamp(0.0, 1.0);
            if t >= 1.0 {
                write_r8(queue, &self.texture, fade.rect, &fade.occlusion);
                continue;
            }
            // Fades from no occlusion; smoothstep weight in 1/256 steps.
            let weight = (t * t * (3.0 - 2.0 * t) * 256.0) as u32;
            self.scratch.clear();
            self.scratch.extend(fade.occlusion.iter().map(|&v| ((u32::from(v) * weight) >> 8) as u8));
            write_r8(queue, &self.texture, fade.rect, &self.scratch);
            still.push(fade);
        }
        self.fades = still;
    }
}
