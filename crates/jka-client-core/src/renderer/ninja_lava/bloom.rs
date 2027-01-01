//! r_lavaBloom: Unreal's bloom as Lava_Sparse sets it (intensity 10, threshold 1), of the lava alone. The lava's
//! emission goes to a layer of its own instead of the authored glow source, whose halo is much narrower, and the
//! result joins the glow the post pass adds. It needs a glow mode with authored glow.
use std::sync::atomic::{AtomicU32, Ordering};

use crate::renderer::ninja_fire::{demo_bloom::{self, BloomAdd, DemoBloom}, resolve_scopes};
use crate::renderer::Renderer;
use super::{LavaMesh, NinjaLavaState};

/// 0..2 (f32 bits), 1 as upstream.
static STRENGTH: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn strength() -> f32 { f32::from_bits(STRENGTH.load(Ordering::Relaxed)) }
pub fn set_strength(value: f32) {
    STRENGTH.store(if value.is_finite() { value.clamp(0.0, 2.0) } else { 1.0 }.to_bits(), Ordering::Relaxed);
}

/// What the post pass multiplies the half-resolution glow level by (`bloom_color` and its use in post.slang).
const HALF_LEVEL_WEIGHT: f32 = 0.18 * 0.32;

#[derive(Default)]
pub(in crate::renderer) struct LavaBloom {
    gpu: Option<Box<Gpu>>,
    failed: bool,
    /// Lava is in view this frame.
    live: bool,
}

struct Gpu {
    key: (u32, u32, wgpu::TextureFormat),
    layer: wgpu::TextureView,
    bloom: DemoBloom,
    add: BloomAdd,
}

impl Gpu {
    fn new(device: &wgpu::Device, key: (u32, u32, wgpu::TextureFormat), level: wgpu::TextureFormat) -> Result<Self, String> {
        let (width, height, format) = key;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let layer = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja lava bloom source"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }).create_view(&Default::default());
        let output = demo_bloom::texture(device, [width.div_ceil(2), height.div_ceil(2)]);
        let add = BloomAdd::new(device, &output, level);
        resolve_scopes(memory, validation)?;
        let bloom = DemoBloom::new(device, &layer, &output, (width, height))?;
        Ok(Self { key, layer, bloom, add })
    }
}

impl LavaBloom {
    fn live(&self) -> Option<&Gpu> { self.gpu.as_deref().filter(|_| self.live) }
}

impl NinjaLavaState {
    /// This frame's layer: the lava's emission belongs there and not in the authored glow source.
    pub(in crate::renderer) fn bloom_layer(&self) -> Option<&wgpu::TextureView> {
        self.bloom.live().map(|gpu| &gpu.layer)
    }

    /// After the layer is drawn.
    pub(in crate::renderer) fn encode_bloom(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(gpu) = self.bloom.live() { gpu.bloom.encode(encoder); }
    }

    /// Onto the finished half-resolution glow level, so the post pass needs no input of its own for it.
    pub(in crate::renderer) fn add_bloom(&self, encoder: &mut wgpu::CommandEncoder, half_level: &wgpu::TextureView) {
        if let Some(gpu) = self.bloom.live() {
            gpu.add.encode(encoder, half_level, f64::from(strength() / HALF_LEVEL_WEIGHT));
        }
    }
}

impl Renderer {
    /// After `encode_ninja_lava`; `lava`: it replaces the authored sheets this frame.
    pub(in crate::renderer) fn prepare_lava_bloom(&mut self, lava: bool) {
        let wanted = lava && strength() > 0.0 && self.glow_mode.authored() && self.thermal_vision == 0;
        let targets = self.targets.authored_glow.as_ref().zip(self.targets.bloom.as_ref()).filter(|_| wanted);
        let state = &mut self.ninja_lava;
        let in_view = state.dynamic || state.mesh.as_ref().is_some_and(LavaMesh::in_view);
        let bloom = &mut state.bloom;
        bloom.live = false;
        let Some((source, pyramid)) = targets else { bloom.gpu = None; return; };
        if bloom.failed { return; }
        let key = (source._texture.width(), source._texture.height(), source._texture.format());
        if bloom.gpu.as_ref().is_none_or(|gpu| gpu.key != key) {
            bloom.gpu = None;
            match Gpu::new(&self.device, key, pyramid._textures[0].format()) {
                Ok(gpu) => bloom.gpu = Some(Box::new(gpu)),
                Err(error) => {
                    log::warn!("[NINJA LAVA] Lava bloom unavailable ({error})");
                    bloom.failed = true;
                    return;
                }
            }
        }
        bloom.live = in_view;
    }
}
