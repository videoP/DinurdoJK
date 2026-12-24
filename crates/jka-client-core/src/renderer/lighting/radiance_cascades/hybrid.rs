//! Method 4 source separation. Only the final receiver is combined; the two
//! transport histories never sample one another. The existing BSP/model ABI
//! is retained. A later cached World GI producer can replace the world lane.
use super::{forward::Forward, preview::{PreviewKey, SinglePreview}, rnm_bake::BakeSource, static_scene::StaticScene};
use crate::pipeline_jobs::{PipelineJobKey, PipelineJobManager};
use crate::renderer::{GI_DYNAMIC, GI_WORLD, GpuImage, WorldGpu, screen_slang::ComputeProgram, static_ao::types::StaticAoLightmapTriangle};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Pipeline job family of the lanes (slots `GI_WORLD`, `GI_DYNAMIC`) and their
/// composition (slot `BOTH`). A lane rasterizes the map's luxels, places its probes
/// and makes about 20 pipelines: close to a second with everything cached.
const JOB: &str = "live gi";
const BOTH: u8 = GI_WORLD | GI_DYNAMIC;

/// Drops what is still being built, for a cache that goes away.
pub(super) fn cancel_jobs(jobs: &mut PipelineJobManager) {
    for slot in [GI_WORLD, GI_DYNAMIC, BOTH] { jobs.cancel_slot(JOB, u32::from(slot)); }
}

/// The map data a lane is built from, held by the worker that builds it.
struct LaneSource {
    triangles: Arc<Vec<StaticAoLightmapTriangle>>,
    sizes: Arc<Vec<[u32;2]>>,
    visibility: Option<jka_assets::bsp::Visibility>,
    grid: Option<([f32;3],[f32;3],[u32;3])>,
    scene: Option<Arc<StaticScene>>,
}
impl LaneSource {
    fn new(world: &WorldGpu) -> Option<Self> {
        let source = world.static_ao_source.as_ref()?;
        Some(Self { triangles: source.lightmap_triangles.clone(), sizes: source.lightmap_sizes.clone(),
            visibility: world.visibility.clone(), grid: world.entity_light_grid.as_ref().map(|grid| grid.layout()),
            scene: world.rc_static_scene.clone() })
    }
    fn bake(&self) -> BakeSource<'_> {
        BakeSource { triangles: &self.triangles, sizes: &self.sizes, visibility: self.visibility.as_ref(), grid: self.grid }
    }
}
/// `build` with its validation errors. Error scopes belong to the calling thread.
fn validated<T>(device: &wgpu::Device, build: impl FnOnce() -> Result<T,String>) -> Result<T,String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = build();
    match crate::renderer::block_on(scope.pop()) { Some(error) => Err(error.to_string()), None => result }
}
/// Takes the finished job, or queues it. A worker that died on it is not asked again.
fn poll_job<T: Send + 'static>(jobs: &mut PipelineJobManager, key: PipelineJobKey, build: impl FnOnce() -> Result<Box<dyn FnOnce() -> Result<T,String> + Send>,&'static str>) -> Option<Result<T,String>> {
    if let Some(result) = jobs.take_ready::<Result<T,String>>(key) { return Some(result); }
    if jobs.is_compiling(key) { return None; }
    match build() {
        Ok(build) => (!jobs.request(key, "live GI", build)).then(|| Err("setup worker stopped".into())),
        Err(error) => Some(Err(error.into())),
    }
}

pub(in crate::renderer) fn program() -> ComputeProgram {
    ComputeProgram::new("gi_hybrid", include_str!("hybrid.slang"))
}
fn view_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}
fn buffer_entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() }
}
pub(in crate::renderer) fn dispatch(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::ComputePipeline, entries: &[wgpu::BindGroupEntry<'_>], size: [u32; 3]) {
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GI receiver composition"), layout: &pipeline.get_bind_group_layout(0), entries,
    });
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("GI receiver composition"), timestamp_writes: None });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(size[0], size[1], size[2]);
}
fn image(device: &wgpu::Device, size: wgpu::Extent3d, dimension: wgpu::TextureDimension) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor { label: Some("Combined GI receiver"), size, mip_level_count: 1, sample_count: 1, dimension,
        format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING, view_formats: &[] })
}
fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}
struct PackedVolume {
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    dispatch: [u32; 3],
}
impl PackedVolume {
    fn new(device: &wgpu::Device, a: &wgpu::Texture, b: &wgpu::Texture) -> Result<Self,String> {
        let size = a.size();
        if size != b.size() { return Err("GI probe layouts differ".into()); }
        let width = size.width.checked_mul(2).ok_or("GI probe width overflow")?;
        if width > device.limits().max_texture_dimension_3d { return Err("packed GI probe volume exceeds 3D texture limit".into()); }
        let texture = image(device, wgpu::Extent3d { width, ..size }, wgpu::TextureDimension::D3);
        let view = texture.create_view(&Default::default());
        Ok(Self { a: a.create_view(&Default::default()), b: b.create_view(&Default::default()), texture, view,
            dispatch: [size.width.div_ceil(4),size.height.div_ceil(4),size.depth_or_array_layers.div_ceil(4)] })
    }
    fn record(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::ComputePipeline) {
        dispatch(device, encoder, pipeline, &[view_entry(5,&self.a),view_entry(6,&self.b),view_entry(7,&self.view)], self.dispatch);
    }
}
pub(super) struct Combined {
    pub(super) id: u64,
    pub(super) pages: Vec<GpuImage>,
    pub(super) forward: Forward,
    entity: Option<(PackedVolume,wgpu::Buffer)>,
    probes: Option<PackedVolume>,
    a: wgpu::TextureView,
    b: wgpu::TextureView,
    output: wgpu::TextureView,
    size: wgpu::Extent3d,
    full: wgpu::ComputePipeline,
    incremental: wgpu::ComputePipeline,
    pack: wgpu::ComputePipeline,
    pub(super) rebuild: bool,
}
/// One lane's receiver images, as handles the composing worker can hold.
struct Receivers {
    atlas: wgpu::Texture,
    pages: usize,
    layout: [u32;4],
    material: Option<(wgpu::Texture,wgpu::Texture)>,
    probes: Option<([f32;3],f32)>,
    entity: Option<wgpu::Texture>,
    entity_layout: Option<([f32;3],[f32;3],[u32;3])>,
}
impl Receivers {
    fn new(lane: &SinglePreview) -> Option<Self> {
        let lane = lane.surfel()?;
        let (_, pages) = lane.atlas_pages()?;
        Some(Self { atlas: pages.first()?._texture.clone(), pages: pages.len(), layout: lane.atlas_layout(),
            material: lane.material_images(), probes: lane.probe_volume(),
            entity: lane.entity_probe_texture().cloned(), entity_layout: lane.entity_probe_layout() })
    }
}
impl Combined {
    fn new(device: &wgpu::Device, w: Receivers, d: Receivers) -> Result<Self,String> {
        let (a, b) = (&w.atlas, &d.atlas);
        let size = a.size();
        if w.pages != d.pages || size != b.size() || w.layout != d.layout { return Err("GI atlas layouts differ".into()); }
        // A third atlas is only required while both source classes are used.
        // Bound this intermediate separately; large packed experiments can
        // use a single source until independent shading bindings are added.
        let bytes = u64::from(size.width)*u64::from(size.height)*u64::from(size.depth_or_array_layers)*8;
        if bytes > 256*1024*1024 { return Err("combined GI receiver exceeds 256 MiB limit".into()); }
        let texture = image(device, size, wgpu::TextureDimension::D2);
        let output = array_view(&texture);
        let packed = w.layout[0] != 0;
        let pages = (0..w.pages).map(|i| GpuImage::new(texture.clone(), texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array), base_array_layer: if packed {0} else {i as u32}, array_layer_count: Some(1), ..Default::default()
        }))).collect();
        let (probes, forward_images) = match (w.material, d.material, w.probes, d.probes) {
            (Some((wa, unused)),Some((da,_)),Some(wl),Some(dl)) if wl == dl => {
                let packed = PackedVolume::new(device,&wa,&da)?;
                let images = Some((packed.texture.clone(),unused));
                (Some(packed),images)
            }
            (None,None,None,None) => (None,None),
            _ => return Err("GI fallback probe layouts differ".into()),
        };
        let entity = match (&w.entity,&d.entity,w.entity_layout,d.entity_layout) {
            (Some(a),Some(b),Some(wa),Some(da)) if wa == da => {
                let packed = PackedVolume::new(device,a,b)?;
                let (origin,cell,dims) = wa;
                let mut info = crate::renderer::lighting::upload::irradiance_volume_uniform(origin,cell,dims,1.0);
                info.volume_enabled_pad[1] = 1.0;
                let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label:Some("Combined GI model probe layout"),contents:bytemuck::bytes_of(&info),usage:wgpu::BufferUsages::UNIFORM });
                Some((packed,buffer))
            }
            (None,None,None,None) => None,
            _ => return Err("GI model probe layouts differ".into()),
        };
        let forward = Forward::new(device,[1,1],4.0,w.layout,forward_images,w.probes,probes.is_some(),true)?;
        let program = program();
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new((1u64<<63)|(1u64<<62));
        let id = NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        Ok(Self { id,pages,forward,entity,probes,a:array_view(a),b:array_view(b),output,size,
            full:program.pipeline(device,"full"), incremental:program.pipeline(device,"incremental"),pack:program.pipeline(device,"pack_volume"),rebuild:true })
    }
    pub(super) fn entity(&self) -> Option<(&wgpu::TextureView,&wgpu::Buffer)> {
        self.entity.as_ref().map(|(volume,info)| (&volume.view,info))
    }
    pub(super) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, w: &SinglePreview, d: &SinglePreview, entities: bool) {
        let entries = [view_entry(0,&self.a),view_entry(1,&self.b),view_entry(2,&self.output)];
        if self.rebuild {
            dispatch(device,encoder,&self.full,&entries,[self.size.width.div_ceil(8),self.size.height.div_ceil(8),self.size.depth_or_array_layers]);
            self.rebuild=false;
        } else {
            // Compose only the texels actually touched by either solver.
            for (records,start,count) in w.surfel().unwrap().atlas_updates().iter().chain(d.surfel().unwrap().atlas_updates()) {
                let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {label:Some("GI composite window"), contents:bytemuck::cast_slice(&[*start,*count,0,0]),usage:wgpu::BufferUsages::UNIFORM});
                let mut bindings=entries.to_vec();
                bindings.extend([buffer_entry(3,records),buffer_entry(4,&params)]);
                dispatch(device,encoder,&self.incremental,&bindings,[count.div_ceil(64),1,1]);
            }
        }
        if let Some(volume) = &self.probes { volume.record(device,encoder,&self.pack); }
        if entities { if let Some((volume,_)) = &self.entity { volume.record(device,encoder,&self.pack); } }
    }
}
#[derive(Default)]
pub(super) struct Hybrid {
    /// Tells this cache's jobs from those of an earlier map or size.
    id: u64,
    pub(super) world: Option<Box<SinglePreview>>,
    pub(super) dynamic: Option<Box<SinglePreview>>,
    pub(super) combined: Option<Box<Combined>>,
    pub(super) selected: u8,
    failed: u8,
    composition_failed: bool,
    scale: u32,
    odd_budget_to_dynamic: bool,
}
// The cvar is a cap for scheduled primary surfel rays across both lanes,
// not a separate allowance for each. Odd rays alternate to avoid starving a
// lane at very low budgets (including total=1). Probe, shadow and placement
// validation rays are separate work, as in the original surfel scheduler.
fn split_ray_budget(total: u32, selected: u8, odd_to_dynamic: bool) -> [u32; 2] {
    match (selected & GI_WORLD != 0, selected & GI_DYNAMIC != 0) {
        (true, true) => {
            let world = total / 2 + u32::from(!odd_to_dynamic) * (total % 2);
            [world, total - world]
        }
        (true, false) => [total, 0],
        (false, true) => [0, total],
        (false, false) => [0, 0],
    }
}

impl Hybrid {
    pub(super) fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self { id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), ..Self::default() }
    }
    pub(super) fn ray_budgets(&mut self, total: u32) -> [u32; 2] {
        let result = split_ray_budget(total, self.selected, self.odd_budget_to_dynamic);
        if self.selected == BOTH {
            self.odd_budget_to_dynamic = !self.odd_budget_to_dynamic;
        }
        result
    }
    /// Whether a wanted lane can be shown. Missing parts are built on a worker: until
    /// then the picture uses the lane that exists, or goes without live GI.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, adapter: &wgpu::Adapter, key: PreviewKey,
        world: Option<&WorldGpu>, wanted: u8, jobs: &mut PipelineJobManager) -> bool {
        let mut selected = wanted & !self.failed;
        for (bit, lane) in [(GI_WORLD,&mut self.world),(GI_DYNAMIC,&mut self.dynamic)] {
            if wanted & bit == 0 {
                if self.selected & bit != 0 { if let Some(p) = lane { p.invalidate_surfel(); } }
                continue;
            }
            if lane.is_some() || self.failed & bit != 0 { continue; }
            let built = poll_job(jobs, PipelineJobKey::new(JOB, u32::from(bit), self.id), || {
                let source = world.and_then(LaneSource::new).ok_or("this map has no lightmap receivers")?;
                let (device, queue, adapter) = (device.clone(), queue.clone(), adapter.clone());
                Ok(Box::new(move || validated(&device, || SinglePreview::new(&device,&queue,&adapter,key.0,key.1,key.2,key.3,key.4,
                    Some(source.bake()),None,source.scene.as_deref(),bit==GI_WORLD).map(Box::new))))
            });
            match built {
                Some(Ok(p)) => { *lane=Some(p); eprintln!("[GI] {} history allocated",if bit==GI_WORLD {"world"} else {"dynamic"}); },
                Some(Err(error)) => { self.failed |= bit; selected &= !bit; eprintln!("[GI] source {bit} unavailable: {error}"); }
                None => selected &= !bit,
            }
        }
        if selected == BOTH && self.combined.is_none() {
            if !self.composition_failed {
                let (world, dynamic) = (&self.world, &self.dynamic);
                let built = poll_job(jobs, PipelineJobKey::new(JOB, u32::from(BOTH), self.id), || {
                    let receivers = |lane: &Option<Box<SinglePreview>>| lane.as_deref().and_then(Receivers::new).ok_or("a lane has no atlas");
                    let (w, d) = (receivers(world)?, receivers(dynamic)?);
                    let device = device.clone();
                    Ok(Box::new(move || validated(&device, || Combined::new(&device,w,d).map(Box::new))))
                });
                match built {
                    Some(Ok(c)) => self.combined=Some(c),
                    Some(Err(error)) => { self.composition_failed=true; eprintln!("[GI] combined receiver unavailable; world-only fallback: {error}"); }
                    None => {}
                }
            }
            if self.combined.is_none() { selected=GI_WORLD; }
        }
        let scale=crate::renderer::surfel_scale().to_bits();
        if self.selected != selected || self.scale != scale {
            if let Some(c)=&mut self.combined { c.rebuild=true; }
            if self.selected != selected { eprintln!("[GI] active lanes: world={} dynamic={}",selected&GI_WORLD!=0,selected&GI_DYNAMIC!=0); }
        }
        self.selected=selected;
        self.scale=scale;
        selected!=0
    }
    pub(super) fn single(&self) -> Option<&SinglePreview> {
        match self.selected { GI_WORLD=>self.world.as_deref(),GI_DYNAMIC=>self.dynamic.as_deref(),_=>None }
    }
    pub(super) fn single_mut(&mut self) -> Option<&mut SinglePreview> {
        match self.selected { GI_WORLD=>self.world.as_deref_mut(),GI_DYNAMIC=>self.dynamic.as_deref_mut(),_=>None }
    }
    pub(super) fn combined(&self) -> Option<&Combined> {
        (self.selected == BOTH).then_some(()).and(self.combined.as_deref())
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn shared_primary_ray_budget() {
        for budget in [0, 1, 2, 3, 99_999, 100_000] {
            for alternate in [false, true] {
                let [w, d] = split_ray_budget(budget, GI_WORLD | GI_DYNAMIC, alternate);
                assert_eq!(w + d, budget);
                assert!(w.abs_diff(d) <= 1);
                assert_eq!(split_ray_budget(budget, GI_WORLD, alternate), [budget, 0]);
                assert_eq!(split_ray_budget(budget, GI_DYNAMIC, alternate), [0, budget]);
                assert_eq!(split_ray_budget(budget, 0, alternate), [0, 0]);
            }
        }
        assert_eq!(split_ray_budget(1, GI_WORLD | GI_DYNAMIC, false), [1, 0]);
        assert_eq!(split_ray_budget(1, GI_WORLD | GI_DYNAMIC, true), [0, 1]);
    }
}
