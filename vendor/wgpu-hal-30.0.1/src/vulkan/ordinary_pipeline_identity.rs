//! Opt-in device-local exact final code + descriptor cache for ordinary BSP PSOs.
//! Weak entries only: the WGPU/renderer's existing pipeline ownership controls
//! native object lifetime; the lookup table cannot pin an otherwise dead PSO.
use super::{device::CompiledStage, DeviceShared, PipelineCache, PipelineLayout, ShaderModule};
use alloc::{string::String, sync::{Arc, Weak}, vec::Vec};
use ash::vk;
use parking_lot::Mutex;
use std::{collections::VecDeque, sync::OnceLock};

type Descriptor<'a> = crate::RenderPipelineDescriptor<'a, PipelineLayout, ShaderModule, PipelineCache>;
const MAX_ENTRIES: usize = 128;
const MAX_BYTES: usize = 64 << 20;

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("DINURDOJK_VK_ORDINARY_FINAL_IDENTITY")
        .is_some_and(|v| v == "1"))
}

// Independent A/B switch: both native mode 2 and its monolithic legacy
// control use the existing exact-identity single-flight path when requested.
pub(super) fn monolithic_single_flight() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("DINURDOJK_VK_MONOLITHIC_SINGLE_FLIGHT")
        .is_some_and(|v| v == "1"))
}

pub(super) fn eligible(desc: &Descriptor<'_>, shader_stats: bool, monolithic_trial: bool) -> bool {
    (enabled() || (monolithic_trial && monolithic_single_flight())) && !shader_stats && desc.cache.is_none()
        && matches!(desc.label, Some("JKA BSP pipeline" | "JKA encoded BSP pipeline" | "JKA BSP Legacy projected-dlight pass pipeline" | "JKA BSP legacy fog-pass pipeline"))
        && matches!(&desc.vertex_processor, crate::VertexProcessor::Standard { .. })
        && desc.fragment_stage.is_some()
}

#[derive(PartialEq, Eq)]
struct StageKey {
    hash: u64,
    entry: String,
    flags: u32,
    words: Arc<[u32]>, // Exact equality, not only the disk/trace hash.
}
impl StageKey {
    fn new(stage: &crate::ProgrammableStage<'_, ShaderModule>, compiled: &CompiledStage) -> Option<Self> {
        Some(Self {
            hash: compiled.spirv_hash,
            entry: stage.entry_point.into(),
            flags: compiled.create_info.flags.as_raw(),
            words: Arc::clone(compiled.final_words.as_ref()?),
        })
    }
}

#[derive(PartialEq, Eq)]
enum LayoutIdentity {
    Object(u64),
    Structural(Arc<super::graphics_libraries::LayoutKey>),
}

#[derive(PartialEq, Eq)]
struct Key {
    layout: LayoutIdentity,
    label: String,
    vertex: StageKey,
    fragment: StageKey,
    buffers: Vec<Option<(u64, wgt::VertexStepMode, Vec<wgt::VertexAttribute>)>>,
    primitive: wgt::PrimitiveState,
    depth: Option<wgt::DepthStencilState>,
    samples: wgt::MultisampleState,
    colors: Vec<Option<wgt::ColorTargetState>>,
    multiview: Option<core::num::NonZeroU32>,
}
impl Key {
    fn bytes(&self) -> usize {
        self.vertex.words.len().saturating_add(self.fragment.words.len()).saturating_mul(4)
    }
}

pub(super) struct SharedOrdinaryPipeline {
    pub(super) raw: vk::Pipeline,
    // Strong device ownership; the device's table contains only Weak PSOs.
    device: Arc<DeviceShared>,
}
impl SharedOrdinaryPipeline {
    pub(super) fn new(raw: vk::Pipeline, device: Arc<DeviceShared>) -> Self { Self { raw, device } }
}
impl core::fmt::Debug for SharedOrdinaryPipeline {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SharedOrdinaryPipeline").field("raw", &self.raw).finish()
    }
}
impl Drop for SharedOrdinaryPipeline {
    fn drop(&mut self) { unsafe { self.device.raw.destroy_pipeline(self.raw, None) }; }
}

pub(super) type Slot = Arc<Mutex<Weak<SharedOrdinaryPipeline>>>;
#[derive(Default)]
struct Entries { bytes: usize, entries: VecDeque<(Key, Slot)> }
#[derive(Default)]
pub(super) struct Cache(Mutex<Entries>);

impl Cache {
    pub(super) fn slot(&self, desc: &Descriptor<'_>, vs: &CompiledStage, fs: &CompiledStage, structural_layout: bool) -> Option<Slot> {
        let crate::VertexProcessor::Standard { vertex_buffers, vertex_stage } = &desc.vertex_processor else { return None; };
        let key = Key {
            layout: if structural_layout {
                match &desc.layout.graphics_layout_key {
                    Some(key) => LayoutIdentity::Structural(Arc::clone(key)),
                    None => LayoutIdentity::Object(desc.layout.graphics_id),
                }
            } else {
                LayoutIdentity::Object(desc.layout.graphics_id)
            },
            label: desc.label?.into(),
            vertex: StageKey::new(vertex_stage, vs)?,
            fragment: StageKey::new(desc.fragment_stage.as_ref()?, fs)?,
            buffers: vertex_buffers.iter().map(|b| b.as_ref().map(|b|
                (b.array_stride, b.step_mode, b.attributes.to_vec()))).collect(),
            primitive: desc.primitive, depth: desc.depth_stencil.clone(),
            samples: desc.multisample, colors: desc.color_targets.to_vec(),
            multiview: desc.multiview_mask,
        };
        // Small bounded table; the digest short-circuits almost all large word
        // comparisons. No cache lock is held during driver pipeline creation.
        let bytes = key.bytes();
        if bytes > MAX_BYTES { return None; }
        let mut resident = self.0.lock();
        if let Some(index) = resident.entries.iter().position(|(candidate, _)| candidate == &key) {
            let existing = resident.entries.remove(index)?;
            let slot = Arc::clone(&existing.1);
            resident.entries.push_back(existing);
            return Some(slot);
        }
        while resident.entries.len() >= MAX_ENTRIES || resident.bytes.saturating_add(bytes) > MAX_BYTES {
            // Do not evict an in-flight single-flight slot. Evicting a live
            // pipeline's weak reference never destroys that pipeline.
            let index = resident.entries.iter().position(|(_, slot)| Arc::strong_count(slot) == 1)?;
            let (old, _) = resident.entries.remove(index)?;
            resident.bytes -= old.bytes();
        }
        let slot = Arc::new(Mutex::new(Weak::new()));
        resident.bytes += bytes;
        resident.entries.push_back((key, Arc::clone(&slot)));
        Some(slot)
    }
}
