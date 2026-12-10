//! Method 4 source separation. Only the final receiver is combined; the two
//! transport histories never sample one another. The existing BSP/model ABI
//! is retained. A later cached World GI producer can replace the world lane.
use super::{forward::Forward, preview::{PreviewKey, SinglePreview}, rnm_bake::BakeSource};
use crate::renderer::{GpuImage, WorldGpu, screen_slang::ComputeProgram};
use wgpu::util::DeviceExt;

pub(in crate::renderer) fn program(device: &wgpu::Device) -> ComputeProgram {
    ComputeProgram::new(device, "GI source composition", include_str!("hybrid.wgsl").into(), include_str!("hybrid.slang").into())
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
impl Combined {
    fn new(device: &wgpu::Device, world: &SinglePreview, dynamic: &SinglePreview) -> Result<Self,String> {
        let w = world.surfel().ok_or("world GI is not surfel")?;
        let d = dynamic.surfel().ok_or("dynamic GI is not surfel")?;
        let (_, wp) = w.atlas_pages().ok_or("missing world GI atlas")?;
        let (_, dp) = d.atlas_pages().ok_or("missing dynamic GI atlas")?;
        let a = &wp.first().ok_or("empty world GI atlas")?._texture;
        let b = &dp.first().ok_or("empty dynamic GI atlas")?._texture;
        let size = a.size();
        if wp.len() != dp.len() || size != b.size() || w.atlas_layout() != d.atlas_layout() { return Err("GI atlas layouts differ".into()); }
        // A third atlas is only required while both source classes are used.
        // Bound this intermediate separately; large packed experiments can
        // use a single source until independent shading bindings are added.
        let bytes = u64::from(size.width)*u64::from(size.height)*u64::from(size.depth_or_array_layers)*8;
        if bytes > 256*1024*1024 { return Err("combined GI receiver exceeds 256 MiB limit".into()); }
        let texture = image(device, size, wgpu::TextureDimension::D2);
        let output = array_view(&texture);
        let packed = w.atlas_layout()[0] != 0;
        let pages = (0..wp.len()).map(|i| GpuImage::new(texture.clone(), texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array), base_array_layer: if packed {0} else {i as u32}, array_layer_count: Some(1), ..Default::default()
        }))).collect();
        let (probes, forward_images) = match (w.material_images(), d.material_images(), w.probe_volume(), d.probe_volume()) {
            (Some((wa, unused)),Some((da,_)),Some(wl),Some(dl)) if wl == dl => {
                let packed = PackedVolume::new(device,&wa,&da)?;
                let images = Some((packed.texture.clone(),unused));
                (Some(packed),images)
            }
            (None,None,None,None) => (None,None),
            _ => return Err("GI fallback probe layouts differ".into()),
        };
        let entity = match (w.entity_probe_texture(),d.entity_probe_texture(),w.entity_probe_layout(),d.entity_probe_layout()) {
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
        let forward = Forward::new(device,[1,1],4.0,w.atlas_layout(),forward_images,w.probe_volume(),probes.is_some(),true)?;
        let program = program(device);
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
    pub(super) world: Option<SinglePreview>,
    pub(super) dynamic: Option<SinglePreview>,
    pub(super) combined: Option<Combined>,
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
    use crate::renderer::{GI_WORLD, GI_DYNAMIC};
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
    pub(super) fn ray_budgets(&mut self, total: u32) -> [u32; 2] {
        let result = split_ray_budget(total, self.selected, self.odd_budget_to_dynamic);
        if self.selected == (crate::renderer::GI_WORLD | crate::renderer::GI_DYNAMIC) {
            self.odd_budget_to_dynamic = !self.odd_budget_to_dynamic;
        }
        result
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, adapter: &wgpu::Adapter, key: PreviewKey,
        bake: Option<BakeSource<'_>>, world: Option<&WorldGpu>, wanted: u8) -> bool {
        use crate::renderer::{GI_WORLD,GI_DYNAMIC};
        for (bit, lane) in [(GI_WORLD,&mut self.world),(GI_DYNAMIC,&mut self.dynamic)] {
            if wanted & bit == 0 {
                if self.selected & bit != 0 { if let Some(p) = lane { p.invalidate_surfel(); } }
                continue;
            }
            if lane.is_none() && self.failed & bit == 0 {
                let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
                let result = SinglePreview::new(device,queue,adapter,key.0,key.1,key.2,key.3,key.4,bake,world,bit==GI_WORLD);
                match (result,crate::renderer::block_on(scope.pop())) {
                    (Ok(p),None) => { *lane=Some(p); eprintln!("[GI] {} history allocated",if bit==GI_WORLD {"world"} else {"dynamic"}); },
                    (result,error) => { self.failed |= bit; eprintln!("[GI] source {bit} unavailable: {:?} {:?}",result.err(),error); }
                }
            }
        }
        let mut selected = wanted & !self.failed;
        if selected == (GI_WORLD|GI_DYNAMIC) && self.combined.is_none() && !self.composition_failed {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let result = Combined::new(device,self.world.as_ref().unwrap(),self.dynamic.as_ref().unwrap());
            match (result,crate::renderer::block_on(scope.pop())) {
                (Ok(c),None) => self.combined=Some(c),
                (result,error) => { self.composition_failed=true; eprintln!("[GI] combined receiver unavailable; world-only fallback: {:?} {:?}",result.err(),error); }
            }
        }
        if selected == (GI_WORLD|GI_DYNAMIC) && self.combined.is_none() { selected=GI_WORLD; }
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
        match self.selected { crate::renderer::GI_WORLD=>self.world.as_ref(),crate::renderer::GI_DYNAMIC=>self.dynamic.as_ref(),_=>None }
    }
    pub(super) fn single_mut(&mut self) -> Option<&mut SinglePreview> {
        match self.selected { crate::renderer::GI_WORLD=>self.world.as_mut(),crate::renderer::GI_DYNAMIC=>self.dynamic.as_mut(),_=>None }
    }
    pub(super) fn combined(&self) -> Option<&Combined> {
        (self.selected == (crate::renderer::GI_WORLD|crate::renderer::GI_DYNAMIC)).then_some(()).and(self.combined.as_ref())
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::renderer::{GI_WORLD, GI_DYNAMIC};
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
