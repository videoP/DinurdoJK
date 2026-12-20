//! Native (Slang) pipeline stages for the preserved Blue Water sky and cloud code.
//!
//! The vendor crates still compose WGSL with naga_oil. That WGSL is kept as each pipeline's descriptor and
//! fallback, while the host may substitute compiled Slang stages. To do so it needs three facts that wgpu cannot report:
//! - which shader file and defines a module came from;
//! - the sorted binding list of every bind group layout;
//! - the group lists of every pipeline layout.
//!
//! The crates create those objects through the functions here, which record them. A pipeline whose module or
//! layout was not recorded, or that the host does not map, is created from its WGSL descriptor exactly as before.
//! Nothing is ever guessed: a wrong binding map would silently misread resources, because passthrough modules get
//! no wgpu validation.
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::{Mutex, OnceLock};

/// The WGSL file (its naga_oil `file_path`) and the boolean defines that are true, sorted.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShaderIdentity {
    pub path: String,
    pub defs: Vec<String>,
}

/// The host's native stages. Return `None` to keep the WGSL descriptor.
pub trait NativeHook: Send + Sync {
    fn render(
        &self,
        device: &wgpu::Device,
        shader: &ShaderIdentity,
        groups: &[Vec<u32>],
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> Option<wgpu::RenderPipeline>;
    fn compute(
        &self,
        device: &wgpu::Device,
        shader: &ShaderIdentity,
        groups: &[Vec<u32>],
        desc: &wgpu::ComputePipelineDescriptor<'_>,
    ) -> Option<wgpu::ComputePipeline>;
}

static HOOK: OnceLock<Box<dyn NativeHook>> = OnceLock::new();

/// Install the host's native stages once per process; later calls are ignored.
pub fn install(hook: Box<dyn NativeHook>) {
    let _ = HOOK.set(hook);
}

/// The registries hold clones of the handles they describe, so a dropped object cannot have its identity reused
/// by a new one while its entry remains. Each registry is bounded by `CAP`: the oldest entry is evicted first, and
/// an evicted object's pipelines simply keep WGSL. The sky and clouds create a few dozen of each per rebuild.
const CAP: usize = 512;

struct Bounded<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K: Clone + Eq + Hash, V: Clone> Bounded<K, V> {
    fn insert(slot: &Mutex<Option<Self>>, key: K, value: V) {
        let mut guard = slot.lock().unwrap_or_else(|p| p.into_inner());
        let this = guard.get_or_insert_with(|| Self { map: HashMap::new(), order: VecDeque::new() });
        if this.map.insert(key.clone(), value).is_none() {
            this.order.push_back(key);
            if this.order.len() > CAP {
                if let Some(old) = this.order.pop_front() {
                    this.map.remove(&old);
                }
            }
        }
    }
    fn get(slot: &Mutex<Option<Self>>, key: &K) -> Option<V> {
        let guard = slot.lock().unwrap_or_else(|p| p.into_inner());
        guard.as_ref()?.map.get(key).cloned()
    }
}

static MODULES: Mutex<Option<Bounded<wgpu::ShaderModule, ShaderIdentity>>> = Mutex::new(None);
static BIND_GROUP_LAYOUTS: Mutex<Option<Bounded<wgpu::BindGroupLayout, Vec<u32>>>> = Mutex::new(None);
static PIPELINE_LAYOUTS: Mutex<Option<Bounded<wgpu::PipelineLayout, Vec<Vec<u32>>>>> = Mutex::new(None);

/// Remember where a composed module came from. Non-boolean defines leave it unrecorded (WGSL only).
pub fn record_module<'a>(
    module: &wgpu::ShaderModule,
    path: &str,
    defs: impl IntoIterator<Item = (&'a str, &'a naga_oil::compose::ShaderDefValue)>,
) {
    if HOOK.get().is_none() {
        return;
    }
    let mut names = Vec::new();
    for (name, value) in defs {
        match value {
            naga_oil::compose::ShaderDefValue::Bool(true) => names.push(name.to_owned()),
            naga_oil::compose::ShaderDefValue::Bool(false) => {}
            _ => return,
        }
    }
    names.sort();
    Bounded::insert(&MODULES, module.clone(), ShaderIdentity { path: path.to_owned(), defs: names });
}

/// `Device::create_bind_group_layout`, recording the layout's sorted bindings.
pub fn bind_group_layout(device: &wgpu::Device, desc: &wgpu::BindGroupLayoutDescriptor<'_>) -> wgpu::BindGroupLayout {
    let layout = device.create_bind_group_layout(desc);
    if HOOK.get().is_some() {
        let mut bindings: Vec<u32> = desc.entries.iter().map(|e| e.binding).collect();
        bindings.sort_unstable();
        Bounded::insert(&BIND_GROUP_LAYOUTS, layout.clone(), bindings);
    }
    layout
}

/// `Device::create_pipeline_layout`, recording its groups when every bind group layout is known.
pub fn pipeline_layout(device: &wgpu::Device, desc: &wgpu::PipelineLayoutDescriptor<'_>) -> wgpu::PipelineLayout {
    let layout = device.create_pipeline_layout(desc);
    if HOOK.get().is_some() {
        let groups: Option<Vec<Vec<u32>>> = desc
            .bind_group_layouts
            .iter()
            .map(|group| match group {
                None => Some(Vec::new()),
                Some(group) => Bounded::get(&BIND_GROUP_LAYOUTS, *group),
            })
            .collect();
        if let Some(groups) = groups {
            Bounded::insert(&PIPELINE_LAYOUTS, layout.clone(), groups);
        }
    }
    layout
}

fn known(layout: Option<&wgpu::PipelineLayout>, modules: &[&wgpu::ShaderModule]) -> Option<(ShaderIdentity, Vec<Vec<u32>>)> {
    let groups = Bounded::get(&PIPELINE_LAYOUTS, layout?)?;
    let shader = Bounded::get(&MODULES, modules.first()?)?;
    for module in &modules[1..] {
        if Bounded::get(&MODULES, module)? != shader {
            return None;
        }
    }
    Some((shader, groups))
}

/// `Device::create_render_pipeline`, with the host's native stages when it maps this shader.
pub fn render_pipeline(device: &wgpu::Device, desc: &wgpu::RenderPipelineDescriptor<'_>) -> wgpu::RenderPipeline {
    if let Some(hook) = HOOK.get() {
        let mut modules = vec![desc.vertex.module];
        modules.extend(desc.fragment.as_ref().map(|f| f.module));
        if let Some((shader, groups)) = known(desc.layout, &modules) {
            if let Some(pipeline) = hook.render(device, &shader, &groups, desc) {
                return pipeline;
            }
        }
    }
    device.create_render_pipeline(desc)
}

/// `Device::create_compute_pipeline`, with the host's native stage when it maps this shader.
pub fn compute_pipeline(device: &wgpu::Device, desc: &wgpu::ComputePipelineDescriptor<'_>) -> wgpu::ComputePipeline {
    if let Some(hook) = HOOK.get() {
        if let Some((shader, groups)) = known(desc.layout, &[desc.module]) {
            if let Some(pipeline) = hook.compute(device, &shader, &groups, desc) {
                return pipeline;
            }
        }
    }
    device.create_compute_pipeline(desc)
}
