//! Shared volume receiver for moving models, independent of the BSP resolve.
use super::{binding, image, pipeline, Core, Frame, Program};
use super::live::{cache_group, scene_group};
use crate::renderer::lighting::{radiance_cascades::{rnm_bake::{BakeSource, place_probes}, static_scene::StaticScene}, ray_tracing::RayTracedShadowResources};
use wgpu::util::DeviceExt;

const LIMIT: u64 = 65_536;
const LOCAL_BUDGET: u32 = 128;
const GLOBAL_BUDGET: u32 = 64;
const SIDE: u32 = 7;
// Refresh settled probes at a lower rate, not never: the shared surfel
// secondary cache and sky can evolve without a CPU light-list change.
const SETTLE_UPDATES: u8 = 4;
const QUIET_REFRESH: u64 = 32;
const GLOBAL_SCAN: usize = 512;

pub(super) struct EntityProbes {
    pub(super) view: wgpu::TextureView,
    pub(super) texture: wgpu::Texture,
    pub(super) info: wgpu::Buffer,
    points: wgpu::Buffer,
    history: wgpu::Buffer,
    origin: [f32;3],
    cell: [f32;3],
    dims: [u32;3],
    local_cursor: u32,
    global_cursor: usize,
    valid_indices: Vec<u32>,
    valid: Vec<bool>,
    updates: Vec<u8>,
    last_update: Vec<u64>,
    tick: u64,
    lighting_key: Option<u64>,
    last_change: u64,
    trace: wgpu::ComputePipeline,
    clear: wgpu::ComputePipeline,
    dirty: bool,
    receivers: Vec<[f32;8]>,
}
impl EntityProbes {
    pub(super) fn new(device: &wgpu::Device, shader: &Program, source: &BakeSource<'_>, sparse: bool) -> Option<Self> {
        let (origin, base_cell, base_dims) = match source.grid {
            Some(grid) => grid,
            None => {
                let (mut lo,mut hi)=(glam::Vec3::splat(f32::INFINITY),glam::Vec3::splat(f32::NEG_INFINITY));
                for tri in source.triangles {
                    for point in tri.positions {
                        let p=glam::Vec3::from_array(crate::scene::jka_position(point));
                        if p.is_finite(){lo=lo.min(p);hi=hi.max(p);}
                    }
                }
                if !hi.cmpge(lo).all(){return None;}
                (lo.to_array(),[48.0;3],(((hi-lo)/48.0).ceil().as_uvec3()+glam::UVec3::ONE).to_array())
            }
        };
        if base_dims.contains(&0) || !origin.iter().chain(base_cell.iter()).all(|v| v.is_finite()) || base_cell.iter().any(|&v| v <= 0.0) { return None; }
        let limit = device.limits().max_texture_dimension_3d;
        if limit < 3 || device.limits().max_bindings_per_bind_group < 28 { return None; }
        // Preserve the BSP lattice extents, but bound large maps and prefer
        // finer probes than the typical 64x64x128 vanilla grid where possible.
        let extent: [f32;3] = std::array::from_fn(|a| base_cell[a]*(base_dims[a]-1) as f32);
        if !extent.iter().all(|e|e.is_finite()) {return None;}
        let mut spacing = 48.0_f32;
        let (cell,dims) = loop {
            let dims = extent.map(|e| ((e/spacing).ceil() as u32).saturating_add(1));
            if dims[0] <= limit && dims[1] <= limit/2 && dims[2] <= limit/3
                && dims.iter().map(|&v|u64::from(v)).product::<u64>() <= LIMIT { break ([spacing;3],dims); }
            spacing *= 1.25;
            if !spacing.is_finite() { return None; }
        };
        let (points, _) = place_probes(source.visibility, origin, cell, dims);
        let points: Vec<[f32;4]> = points.into_iter().map(|p| p.map(crate::scene::render_position).map_or([0.0;4],|p|[p[0],p[1],p[2],1.0])).collect();
        let count = points.len() as u64;
        let valid: Vec<bool> = points.iter().map(|p| p[3] > 0.5).collect();
        let valid_indices: Vec<u32> = valid.iter().enumerate()
            .filter_map(|(i, &ok)| ok.then_some(i as u32)).collect();
        if valid_indices.is_empty() { return None; }
        if count*6*16 > u64::from(device.limits().max_storage_buffer_binding_size) { return None; }
        let extent = wgpu::Extent3d { width:dims[0], height:dims[1]*2, depth_or_array_layers:dims[2]*3 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label:Some("Surfel model indirect probes"),size:extent,mip_level_count:1,sample_count:1,
            dimension:wgpu::TextureDimension::D3,format:wgpu::TextureFormat::Rgba16Float,
            usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::STORAGE_BINDING,view_formats:&[],
        });
        let view = texture.create_view(&Default::default());
        let receivers = if sparse { super::atlas::probe_receivers(&points,dims,|[x,y,z],face|[x,y+face%2*dims[1],z+face/2*dims[2]]) } else { Vec::new() };
        let info = crate::renderer::lighting::upload::irradiance_volume_uniform(origin,cell,dims,1.0);
        let points = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {label:Some("Surfel model probe positions"),contents:bytemuck::cast_slice(&points),usage:wgpu::BufferUsages::STORAGE});
        let info = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {label:Some("Surfel model probe volume info"),contents:bytemuck::bytes_of(&info),usage:wgpu::BufferUsages::UNIFORM});
        let history = device.create_buffer(&wgpu::BufferDescriptor {label:Some("Surfel model probe history"),size:count*6*16,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        eprintln!("[SurfelGI] model receiver: {count} probes at {spacing:.0} units, up to {} rays/frame", (LOCAL_BUDGET+GLOBAL_BUDGET)*16);
        Some(Self {view,texture,info,points,history,origin,cell,dims,local_cursor:0,global_cursor:0,valid_indices,valid,
            updates:vec![0;count as usize],last_update:vec![0;count as usize],tick:0,
            lighting_key:None,last_change:0,trace:pipeline(device,shader,"entity_probe_trace"),clear:pipeline(device,shader,"entity_probe_clear"),dirty:true,receivers})
    }
    pub(super) fn take_receivers(&mut self) -> Vec<[f32;8]> { std::mem::take(&mut self.receivers) }
    pub(super) fn layout(&self) -> ([f32;3],[f32;3],[u32;3]) { (self.origin,self.cell,self.dims) }
    pub(super) fn invalidate(&mut self) {
        self.dirty = true;
        self.local_cursor=0;
        self.global_cursor=0;
        self.lighting_key=None;
    }
    // CPU scheduling metadata only. GPU history is reset together with it.
    fn schedule_probe(&mut self, i: u32, changing: bool, out: &mut Vec<u32>) {
        let index=i as usize;
        if !self.valid[index] || self.last_update[index] == self.tick { return; }
        if !changing && self.updates[index] >= SETTLE_UPDATES
            && self.tick.saturating_sub(self.last_update[index]) < QUIET_REFRESH { return; }
        self.last_update[index]=self.tick;
        self.updates[index]=self.updates[index].saturating_add(1);
        out.push(i);
    }
    fn reset(&mut self, device:&wgpu::Device, encoder:&mut wgpu::CommandEncoder) {
        encoder.clear_buffer(&self.history,0,None);
        let group = cache_group(device,&self.clear,&[image(27,&self.view)]);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("Clear model GI probes"),timestamp_writes:None});
        pass.set_pipeline(&self.clear);
        // The clear entry only uses group 1; bind the inferred empty group 0.
        let empty = device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Empty model probe scene"),layout:&self.clear.get_bind_group_layout(0),entries:&[]});
        pass.set_bind_group(0,&empty,&[]);
        pass.set_bind_group(1,&group,&[]);
        pass.dispatch_workgroups(self.dims[0].div_ceil(4),(self.dims[1]*2).div_ceil(4),(self.dims[2]*3).div_ceil(4));
        self.updates.fill(0);
        self.last_update.fill(0);
        self.tick=0;
        self.last_change=0;
        self.dirty=false;
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,core:&Core,frame:&Frame,scene:&StaticScene,rt:&RayTracedShadowResources,uniform:&wgpu::Buffer,lights:&wgpu::Buffer,sky:&wgpu::TextureView,camera:[f32;3],lighting_key:u64) {
        if self.dirty { self.reset(device,encoder); }
        self.tick += 1;
        if self.lighting_key != Some(lighting_key) {
            self.lighting_key=Some(lighting_key);
            self.last_change=self.tick;
        }
        // Give recent light changes full update bandwidth; never clear the
        // accumulated values for an ordinary moving light.
        let changing=self.tick.saturating_sub(self.last_change)<QUIET_REFRESH;
        let p = crate::scene::jka_position(camera);
        let center: [i32;3] = std::array::from_fn(|a| (((p[a]-self.origin[a])/self.cell[a]).round() as i32).clamp(0,self.dims[a] as i32-1));
        let mut indices = Vec::with_capacity((LOCAL_BUDGET+GLOBAL_BUDGET) as usize);
        // Camera-near window is rotated, plus a global round-robin tail for
        // offscreen entities. No index can be written twice in one dispatch.
        // Scan at most one local window, not just the first budget entries:
        // skip solids/settled probes without consuming any trace budget.
        for _ in 0..SIDE*SIDE*SIDE {
            if indices.len() >= LOCAL_BUDGET as usize { break; }
            let i=self.local_cursor; self.local_cursor=(i+1)%(SIDE*SIDE*SIDE);
            let offsets=[i%SIDE,(i/SIDE)%SIDE,i/(SIDE*SIDE)];
            let c: [i32;3]=std::array::from_fn(|a|center[a]+offsets[a] as i32-SIDE as i32/2);
            if (0..3).any(|a|c[a]<0 || c[a]>=self.dims[a] as i32) {continue;}
            let i=c[0] as u32+self.dims[0]*(c[1] as u32+self.dims[1]*c[2] as u32);
            self.schedule_probe(i,changing,&mut indices);
        }
        let local_count=indices.len();
        let valid_count=self.valid_indices.len();
        for _ in 0..GLOBAL_SCAN.min(valid_count) {
            if indices.len()-local_count >= GLOBAL_BUDGET as usize { break; }
            let i=self.valid_indices[self.global_cursor];
            self.global_cursor=(self.global_cursor+1)%valid_count;
            self.schedule_probe(i,changing,&mut indices);
        }
        if indices.is_empty(){return;}
        let params=[self.dims[0],self.dims[1],self.dims[2],indices.len() as u32];
        let count=params[3];
        let indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Model probe update indices"),contents:bytemuck::cast_slice(&indices),usage:wgpu::BufferUsages::STORAGE});
        let params=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Model probe update params"),contents:bytemuck::cast_slice(&params),usage:wgpu::BufferUsages::UNIFORM});
        let scene_bind=scene_group(device,&self.trace,uniform,scene,rt,Some((lights,sky)));
        let mut entries=vec![binding(0,&frame.uniform),binding(1,&core.surfels),binding(3,&core.grid),binding(4,&core.cell_ids),binding(6,&core.states),binding(23,&self.points),binding(24,&indices),binding(25,&params),binding(26,&self.history),image(27,&self.view)];
        entries.extend(core.moments.sampled());
        let cache=cache_group(device,&self.trace,&entries);
        let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("Surfel model indirect probe update"),timestamp_writes:None});
        pass.set_pipeline(&self.trace);pass.set_bind_group(0,&scene_bind,&[]);pass.set_bind_group(1,&cache,&[]);
        // One lane per ray: a 32-lane workgroup covers two probes.
        pass.dispatch_workgroups(count.div_ceil(2),1,1);
    }
}
