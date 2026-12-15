//! Tidewater reef geometry/material adapter. Purely cosmetic; never modifies BSP or collision.
use crate::{ocean::{reef::{Settings, TYPES}, WaterVolume, OCEAN_UNITS_PER_METER as U}, scene::{DrawBatch, DrawClass, GpuVertex, DirectionalSun}};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::sync::{Arc, OnceLock};
use crate::renderer::ao_fields::{ReefAoCaster, MAX_REEF_CASTERS};
use jka_assets::bsp::Visibility;
use jka_movement::{CollisionWorld, TraceWorld};
use std::{collections::{BTreeMap, BTreeSet}, ops::Range};
use wgpu::util::DeviceExt;
use crate::renderer::{screen_slang, lighting::shadow_resources::TidewaterReceiverBinding};
// Placement budget is local, not a map-wide stopping condition.
const MAX_CELL_TRIALS: usize = 512;
const CELLS_PER_FRAME: usize = 2;
const CACHE_RADIUS: i32 = 20; // cells (160 m), beyond the 110 m draw range.
const MAX_VISIBLE: usize = 12_288;
const CELL: f32 = 8.0;
const WATER: i32 = 4;
const SOLID: i32 = 1;
const MAX_TOP: f32 = 0.6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    origin_scale: [f32; 4],
    q: [f32; 4],
    colors_info: [f32; 4],
    stretch_flex: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    view_proj: [[f32; 4]; 4],
    eye_time: [f32; 4],
    sun: [f32; 4],
    sun_color: [f32; 4],
    wind: [f32; 4],
}
struct Colony {
    instance: Instance,
    species: usize,
    variant: usize,
    radius: f32,
    material: u8,
    cluster: Option<usize>,
    threshold: f32,
    water_level: f32,
    depth: f32,
    up: f32,
}
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    fn range(&mut self, limits: [f32; 2]) -> f32 { limits[0] + self.next() * (limits[1] - limits[0]) }
    fn pick(&mut self, n: usize) -> usize { ((self.next() * n as f32) as usize).min(n-1) }
}
fn to_jka(p: Vec3) -> [f32; 3] { [p.x, -p.z, p.y] }
fn is_water(collision: &mut CollisionWorld, p: Vec3) -> bool {
    let c = collision.point_contents(to_jka(p), jka_movement::ENTITY_NONE);
    c & WATER != 0 && c & SOLID == 0
}
fn cell(p: Vec3) -> (i32, i32) { ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32) }

#[derive(Clone, Copy)]
struct Piece {
    vertices: [Vec3; 3],
    normal: Vec3,
    material: u8,
    cumulative_area: f32,
}

// Clip to the actual cell footprint before sampling. A huge terrain triangle
// must contribute to every intersected cell rather than exhaust a triangle cap.
fn clip_polygon(poly: &[Vec3], axis: usize, edge: f32, lower: bool) -> Vec<Vec3> {
    let mut out = Vec::new();
    let Some(&last) = poly.last() else { return out; };
    let mut prev = last;
    let inside = |p: Vec3| if lower { p[axis] >= edge } else { p[axis] <= edge };
    for &next in poly {
        if inside(prev) != inside(next) {
            let t = (edge - prev[axis]) / (next[axis] - prev[axis]);
            out.push(prev.lerp(next, t.clamp(0.0, 1.0)));
        }
        if inside(next) { out.push(next); }
        prev = next;
    }
    out
}

pub(in crate::renderer) struct ReefMap {
    pieces: BTreeMap<(i32, i32), Vec<Piece>>,
    volumes: Vec<WaterVolume>,
    cells: BTreeMap<(i32, i32), Vec<Colony>>,
    last_cell: Option<(i32, i32)>,
    pending: Vec<(i32, i32)>,
    gpu: Option<Gpu>,
    groups: Vec<Vec<Instance>>,
    flat: Vec<Instance>,
    draws: Vec<(usize, Range<u32>)>,
    ao_casters: Vec<ReefAoCaster>,
}
impl ReefMap {
    /// Index submerged terrain at world upload. Actual candidate generation is
    /// streamed near the camera; cached cells reproduce exactly after eviction.
    pub(in crate::renderer) fn prepare(vertices: &[GpuVertex], batches: &[DrawBatch], volumes: &[WaterVolume],
        collision: Option<&mut CollisionWorld>, _visibility: Option<&Visibility>) -> Option<Self> {
        if collision.is_none() {
            eprintln!("[REEF] skipped: no collision world");
            return None;
        }
        if volumes.is_empty() {
            eprintln!("[REEF] skipped: no BSP water brush bounds");
            return None;
        }
        let mut pieces = BTreeMap::<(i32,i32), Vec<Piece>>::new();
        let mut seen = BTreeSet::new();
        for b in batches {
            if !b.competitive_primary_stage || b.water || b.thermal_lava || b.acid_slime || b.force_sight_only
                || !matches!(b.pipeline.class, DrawClass::Opaque | DrawClass::Mask)
                || !seen.insert((b.vertices.start,b.vertices.end)) { continue; }
            let Some(vs) = vertices.get(b.vertices.start as usize..b.vertices.end as usize) else { continue; };
            for tri in vs.chunks_exact(3) {
                let [a,bp,c] = [0,1,2].map(|i| Vec3::from_array(tri[i].position));
                if !a.is_finite() || !bp.is_finite() || !c.is_finite() { continue; }
                let normal = Vec3::from_array(tri[0].normal) + Vec3::from_array(tri[1].normal) + Vec3::from_array(tri[2].normal);
                if !normal.is_finite() || normal.y <= 0.0 { continue; }
                let n = normal.normalize_or_zero();
                let lo = a.min(bp).min(c); let hi = a.max(bp).max(c);
                // Broadphase only: exact water contents checked during sampling.
                if !volumes.iter().any(|v| (0..3).all(|axis| hi[axis] + 2.0 >= v.minimum[axis] && lo[axis] <= v.maximum[axis])) { continue; }
                let (x0,z0) = cell(lo/U); let (x1,z1) = cell(hi/U);
                let step = CELL*U;
                for x in x0..=x1 {
                    let xpoly = clip_polygon(&[a,bp,c],0,x as f32*step,true);
                    let xpoly = clip_polygon(&xpoly,0,(x+1) as f32*step,false);
                    if xpoly.len()<3 {continue;}
                    for z in z0..=z1 {
                        if !volumes.iter().any(|v| x as f32*step <= v.maximum[0] && (x+1) as f32*step >= v.minimum[0]
                            && z as f32*step <= v.maximum[2] && (z+1) as f32*step >= v.minimum[2]
                            && hi.y+2.0 >= v.minimum[1] && lo.y <= v.maximum[1]) {continue;}
                        let poly = clip_polygon(&xpoly,2,z as f32*step,true);
                        let poly = clip_polygon(&poly,2,(z+1) as f32*step,false);
                        for i in 1..poly.len().saturating_sub(1) {
                            let v = [poly[0],poly[i],poly[i+1]];
                            let area = (v[1]-v[0]).cross(v[2]-v[0]).length()*0.5/(U*U);
                            if !area.is_finite() || area <= 0.000001 {continue;}
                            let list = pieces.entry((x,z)).or_default();
                            let cumulative_area = list.last().map_or(0.0, |p|p.cumulative_area)+area;
                            list.push(Piece {vertices:v,normal:n,material:b.surface_material,cumulative_area});
                        }
                    }
                }
            }
        }
        eprintln!("[REEF] indexed {} seabed cells; candidates stream near camera (no map-wide cap)",pieces.len());
        if pieces.is_empty() {return None;}
        Some(Self {pieces,volumes:volumes.to_vec(),cells:BTreeMap::new(),last_cell:None,pending:Vec::new(),gpu:None,groups:Vec::new(),flat:Vec::new(),draws:Vec::new(),ao_casters:Vec::new()})
    }

    fn generate_cell(key: (i32,i32), pieces: &[Piece], volumes: &[WaterVolume], collision: &mut CollisionWorld,
        visibility: Option<&Visibility>) -> Vec<Colony> {
        let mut rng = Rng(20260923 ^ (key.0 as u32).wrapping_mul(0x9e3779b9) ^ (key.1 as u32).wrapping_mul(0x85ebca6b));
        let total_area = pieces.last().map_or(0.0, |p|p.cumulative_area);
        let samples = (total_area*4.0 + rng.next()).floor().min(MAX_CELL_TRIALS as f32) as usize;
        let mut colonies = Vec::new();
        for _ in 0..samples {
            let pick = rng.next()*total_area;
            let Some(piece) = pieces.get(pieces.partition_point(|p|p.cumulative_area <= pick).min(pieces.len().saturating_sub(1))) else {continue;};
            let [a,bp,c]=piece.vertices;
            let n=piece.normal;
            let mut r = rng.next(); let mut s = rng.next();
            if r+s>1.0 { r=1.0-r; s=1.0-s; }
            let p = a+(bp-a)*r+(c-a)*s;
            let probe=p+Vec3::Y*2.0;
            let level = volumes.iter().filter(|v| (0..3).all(|axis| probe[axis] >= v.minimum[axis] && probe[axis] <= v.maximum[axis]))
                .map(|v| v.maximum[1]).fold(f32::NEG_INFINITY, f32::max);
            let depth=(level-p.y)/U;
            if !depth.is_finite() || depth <= 0.0 || !is_water(collision, probe) { continue; }
            // Adapt Tidewater's crest/fore/back/patch/deep proportions to
            // arbitrary BSP floors. No authored island coordinates.
            let zone = if depth<3.0 {0} else if depth<6.0 {2} else if depth<12.0 {1} else if depth<18.0 {3} else {4};
            let total: f32 = TYPES.iter().map(|t| t.weights[zone]).sum();
            let mut pick=rng.next()*total;
            let Some(kind)=TYPES.iter().position(|t| {pick-=t.weights[zone];pick<0.0}) else {continue;};
            let t=&TYPES[kind]; let variant=rng.pick(t.variants.len()); let v=&t.variants[variant];
            let mut scale=rng.range(t.scale); let sy=rng.range(t.sy); let sx=rng.range(t.sxz);
            let q=Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(n,t.align).normalize_or_zero()) * Quat::from_rotation_y(rng.next()*std::f32::consts::TAU);
            // Conservative envelope includes tilt/warp/sway; skip shapes
            // that cannot fit without shrinking far below upstream size.
            let stretch=Vec3::new(sx,sy,1.0/sx); let stretch_max=stretch.max_element();
            let fit=(depth-MAX_TOP)/(v.radius*stretch_max + t.flex.abs()+0.01);
            scale=scale.min(fit);
            if scale<t.scale[0]*0.4 {continue;}
            let radius=v.radius*scale*stretch_max + t.flex.abs()*scale+0.1;
            let origin=p/U-Vec3::Y*(t.sink*v.top*scale*sy);
            let top=(origin+Vec3::Y*radius)*U;
            if !is_water(collision,top) {continue;}
            // Check the colony's center above the base as well as its top.
            // A sloped or stacked brush cannot spawn coral in air.
            let center=(origin+Vec3::Y*(radius*0.6))*U;
            if !is_water(collision,center) {continue;}
            let cluster=visibility.and_then(|vis|vis.cluster_at(to_jka(probe)));
            let colors_info=[t.colors1[rng.pick(t.colors1.len())] as f32,t.colors2[rng.pick(t.colors2.len())] as f32,rng.next(),t.surface as f32];
            let instance=Instance { origin_scale:[origin.x,origin.y,origin.z,scale], q:q.to_array(), colors_info,
                stretch_flex:[stretch.x,stretch.y,stretch.z,t.flex] };
            colonies.push(Colony {instance,species:kind,variant,radius,material:piece.material,
                cluster,threshold:rng.next()*2.0,water_level:level/U,depth,up:n.y});
        }
        colonies
    }

    fn stream(&mut self, eye: Vec3, collision: &mut CollisionWorld, visibility: Option<&Visibility>) {
        let key = cell(eye/U);
        if self.last_cell != Some(key) {
            self.last_cell=Some(key);
            self.cells.retain(|&(x,z),_| (x-key.0).abs()<=CACHE_RADIUS && (z-key.1).abs()<=CACHE_RADIUS);
            self.pending.clear();
            let range=(110.0/CELL).ceil() as i32;
            for x in key.0-range..=key.0+range {for z in key.1-range..=key.1+range {
                let k=(x,z);
                if self.pieces.contains_key(&k) && !self.cells.contains_key(&k) {self.pending.push(k);}
            }}
            // Pop the nearest cells first. No global budget can starve another cell.
            self.pending.sort_unstable_by_key(|&(x,z)| std::cmp::Reverse((x-key.0).pow(2)+(z-key.1).pow(2)));
        }
        if self.pending.is_empty() {return;}
        let start=std::time::Instant::now();
        for _ in 0..CELLS_PER_FRAME {
            let Some(k)=self.pending.pop() else {break;};
            if let Some(p)=self.pieces.get(&k) {
                let colonies=Self::generate_cell(k,p,&self.volumes,collision,visibility);
                self.cells.insert(k,colonies); // empty cells are also cached
            }
            if start.elapsed().as_secs_f32()>=0.0015 {break;}
        }
        if self.pending.is_empty() {
            let count: usize = self.cells.values().map(Vec::len).sum();
            eprintln!("[REEF] nearby cells ready: {} cached cells, {count} candidates", self.cells.len());
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn prepare_frame(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, format:wgpu::TextureFormat,
        samples:u32, settings:Settings, view_proj:Mat4, eye:Vec3, time:f32, sun:DirectionalSun,
        visibility:Option<&Visibility>, cluster:Option<usize>, pvs:bool, collision:Option<&mut CollisionWorld>,
        wireframe:bool, receiver:&TidewaterReceiverBinding, ao_enabled:bool) {
        self.draws.clear();
        self.ao_casters.clear();
        let Some(collision)=collision else {return;};
        self.stream(eye,collision,visibility);
        if self.gpu.as_ref().is_none_or(|g|g.format!=format || g.samples!=samples) {
            self.gpu=Some(Gpu::new(device,queue,format,samples,receiver));
        }
        let Some(g)=self.gpu.as_mut() else {return;};
        g.sync_receiver(device,receiver);
        self.groups.resize_with(g.meshes.len(),Vec::new);
        for group in &mut self.groups {group.clear();}
        let densities=settings.densities(); let eye_m=eye/U;
        let min_up=settings.max_slope.to_radians().cos().max(0.0);
        let frustum=crate::renderer::lighting::local_shadows::ClipFrustum::from_view_proj(view_proj);
        let (cx,cz)=cell(eye_m); let range=(110.0/CELL).ceil() as i32;
        let mut visible=Vec::new();
        for x in cx-range..=cx+range {for z in cz-range..=cz+range {
            let Some(colonies)=self.cells.get(&(x,z)) else {continue;};
            for c in colonies {
                if c.threshold>=densities[c.species] || !settings.permits(c.material)
                    || c.depth<settings.min_depth || c.depth>settings.max_depth || c.up<min_up {continue;}
                if pvs && visibility.is_some_and(|v| !v.r_in_pvs(cluster,c.cluster)) {continue;}
                let pos=Vec3::from_array(c.instance.origin_scale[..3].try_into().unwrap());
                let distance=pos.distance(eye_m);
                let t=&TYPES[c.species]; let v=&t.variants[c.variant];
                let soft=matches!(t.surface,16|17);
                let max_range=if soft {40.0} else if eye_m.y<c.water_level {45.0} else if c.radius>0.6 {110.0} else {35.0};
                let d=distance/c.radius.max(0.01);
                if distance>max_range+c.radius || d>*t.lod.last().unwrap() {continue;}
                let r=Vec3::splat(c.radius*U); let pos_u=pos*U;
                if !frustum.intersects_aabb((pos_u-r).to_array(),(pos_u+r).to_array()) {continue;}
                let lod=t.lod.iter().position(|&limit|d<limit).unwrap_or(v.meshes.len()-1).min(v.meshes.len()-1);
                visible.push((distance,v.meshes[lod],c.instance,v.meshes[0],c.radius,soft));
            }
        }}
        // Nearest-first budget; stable positions and density thresholds.
        if visible.len()>MAX_VISIBLE {visible.select_nth_unstable_by(MAX_VISIBLE,|a,b|a.0.total_cmp(&b.0));visible.truncate(MAX_VISIBLE);}
        if ao_enabled {
            // Same filtered visible population, independent of render LOD. Select
            // by apparent size, not species or insertion order. Soft cards are
            // alpha-cutout surfaces, so baking their solid triangles is incorrect.
            let mut candidates:Vec<_> = visible.iter().filter(|(d,_,_,_,r,soft)|
                !*soft && *d < 20.0 && *d < *r * 32.0).collect();
            let score=|v:&&(f32,usize,Instance,usize,f32,bool)| v.0 / v.4.max(0.01);
            if candidates.len()>MAX_REEF_CASTERS {
                candidates.select_nth_unstable_by(MAX_REEF_CASTERS,|a,b|score(a).total_cmp(&score(b)));
                candidates.truncate(MAX_REEF_CASTERS);
            }
            candidates.sort_unstable_by(|a,b|score(a).total_cmp(&score(b)));
            for &(_,_,instance,base,_,_) in candidates {
                let origin=Vec3::from_array(instance.origin_scale[..3].try_into().unwrap())*U;
                let stretch=Vec3::from_array(instance.stretch_flex[..3].try_into().unwrap());
                let matrix=Mat4::from_scale_rotation_translation(stretch*instance.origin_scale[3],Quat::from_array(instance.q),origin);
                // Sway and per-colony warping are not part of the static bake.
                // Reduce influence for the most flexible species instead of
                // baking a new field for every animated pose.
                let strength=(1.0-instance.stretch_flex[3].abs()).clamp(0.35,1.0);
                self.ao_casters.push(ReefAoCaster{triangles:reef_ao_triangles(base),matrix,strength});
            }
        }
        for (_,mesh,instance,_,_,_) in visible {self.groups[mesh].push(instance);}
        self.flat.clear();
        for (mesh,group) in self.groups.iter().enumerate() {
            if group.is_empty(){continue;}
            let start=self.flat.len() as u32;self.flat.extend_from_slice(group);self.draws.push((mesh,start..self.flat.len() as u32));
        }
        if self.flat.is_empty(){return;}
        if wireframe {g.ensure_wireframe(device);}
        queue.write_buffer(&g.instances,0,bytemuck::cast_slice(&self.flat));
        let light=Vec3::from_array(sun.direction).normalize_or_zero()*-1.0;
        let f=Frame {view_proj:view_proj.to_cols_array_2d(),eye_time:[eye_m.x,eye_m.y,eye_m.z,time],
            sun:[light.x,light.y,light.z,(sun.intensity/100.0).clamp(0.0,2.0)],sun_color:[sun.color[0],sun.color[1],sun.color[2],0.0],wind:[0.12,0.0,0.0,0.0]};
        queue.write_buffer(&g.uniform,0,bytemuck::bytes_of(&f));
    }
    pub(in crate::renderer) fn ao_casters(&self)->&[ReefAoCaster] { &self.ao_casters }
    pub(in crate::renderer) fn draw(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=self.gpu.as_ref() else {return;};
        if self.draws.is_empty(){return;}
        pass.set_bind_group(0,&g.bind,&[]);
        pass.set_bind_group(1,&g.receiver_bind,&[]);
        pass.set_vertex_buffer(0,g.vertices.slice(..));pass.set_vertex_buffer(1,g.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..),wgpu::IndexFormat::Uint32);
        let mut soft_state=None;
        for (mesh,instances) in &self.draws {
            let m=&g.meshes[*mesh];
            let soft=matches!(self.groups[*mesh][0].colors_info[3] as u32,16|17);
            if soft_state!=Some(soft) {pass.set_pipeline(if soft {&g.soft}else{&g.hard});soft_state=Some(soft);}
            pass.draw_indexed(m.indices.clone(),m.base_vertex,instances.clone());
        }
    }
    /// Reuse the color pass's filtered instance ranges, mesh LODs and deformation.
    /// The lines are depth tested, but never modify scene depth.
    pub(in crate::renderer) fn draw_wireframe(&self, pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=self.gpu.as_ref() else {return;};
        let Some(wire)=g.wire.as_ref() else {return;};
        if self.draws.is_empty(){return;}
        pass.set_pipeline(wire);
        pass.set_bind_group(0,&g.bind,&[]);
        pass.set_bind_group(1,&g.receiver_bind,&[]);
        pass.set_vertex_buffer(0,g.vertices.slice(..));
        pass.set_vertex_buffer(1,g.instances.slice(..));
        pass.set_index_buffer(g.indices.slice(..),wgpu::IndexFormat::Uint32);
        for (mesh,instances) in &self.draws {
            let m=&g.meshes[*mesh];
            pass.draw_indexed(m.indices.clone(),m.base_vertex,instances.clone());
        }
    }
}
// Immutable high-detail geometry in engine units. One Arc per base mesh, shared
// across maps and LODs; decode only on first actual AO use of that variant.
fn reef_ao_triangles(base:usize)->Arc<Vec<[[f32;3];3]>> {
    static TEMPLATES:OnceLock<Vec<OnceLock<Arc<Vec<[[f32;3];3]>>>>> = OnceLock::new();
    let bytes=include_bytes!("../../ocean/reef/meshes.bin");
    let templates=TEMPLATES.get_or_init(|| {
        let count=TYPES.iter().flat_map(|t|t.variants.iter()).map(|v|v.meshes[0]).max().unwrap_or(0)+1;
        (0..count).map(|_|OnceLock::new()).collect()
    });
    Arc::clone(templates[base].get_or_init(|| {
        let mut offset=0;
        for mesh in 0..=base {
            let nv=u32::from_le_bytes(bytes[offset..offset+4].try_into().unwrap()) as usize;
            let ni=u32::from_le_bytes(bytes[offset+4..offset+8].try_into().unwrap()) as usize;
            offset+=8;
            let vertices=&bytes[offset..offset+nv*40]; offset+=nv*40;
            let indices=&bytes[offset..offset+ni*4]; offset+=ni*4;
            if mesh!=base {continue;}
            let pos=|i:usize| std::array::from_fn(|a| f32::from_le_bytes(vertices[i*40+a*4..i*40+a*4+4].try_into().unwrap())*U);
            return Arc::new(indices.chunks_exact(12).map(|t|std::array::from_fn(|j|pos(u32::from_le_bytes(t[j*4..j*4+4].try_into().unwrap()) as usize))).collect());
        }
        unreachable!("reef base mesh missing")
    }))
}
struct Mesh {indices:Range<u32>,base_vertex:i32}
struct Gpu {
    format:wgpu::TextureFormat,samples:u32,hard:wgpu::RenderPipeline,soft:wgpu::RenderPipeline,
    vertices:wgpu::Buffer,indices:wgpu::Buffer,instances:wgpu::Buffer,uniform:wgpu::Buffer,
    bind:wgpu::BindGroup,meshes:Vec<Mesh>,
    shader:wgpu::ShaderModule,layout:wgpu::PipelineLayout,wire:Option<wgpu::RenderPipeline>,
    receiver_layout:wgpu::BindGroupLayout, receiver_bind:wgpu::BindGroup, receiver_generation:Option<u64>,
}
impl Gpu {
    fn new(device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,samples:u32,receiver:&TidewaterReceiverBinding)->Self {
        let bytes=include_bytes!("../../ocean/reef/meshes.bin");
        let mut offset=0; let mut vertices=Vec::<u8>::new();let mut indices=Vec::<u8>::new();let mut meshes=Vec::new();
        while offset<bytes.len(){
            let nv=u32::from_le_bytes(bytes[offset..offset+4].try_into().unwrap()) as usize;
            let ni=u32::from_le_bytes(bytes[offset+4..offset+8].try_into().unwrap()) as usize;offset+=8;
            let base_vertex=(vertices.len()/40) as i32;let start=(indices.len()/4) as u32;
            vertices.extend_from_slice(&bytes[offset..offset+nv*40]);offset+=nv*40;
            indices.extend_from_slice(&bytes[offset..offset+ni*4]);offset+=ni*4;
            meshes.push(Mesh{indices:start..start+ni as u32,base_vertex});
        }
        let vertices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef generator vertices"),contents:&vertices,usage:wgpu::BufferUsages::VERTEX});
        let indices=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Reef generator indices"),contents:&indices,usage:wgpu::BufferUsages::INDEX});
        let instances=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef visible instances"),size:(MAX_VISIBLE*std::mem::size_of::<Instance>()) as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let uniform=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Reef frame"),size:std::mem::size_of::<Frame>() as u64,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let size=wgpu::Extent3d{width:64,height:64,depth_or_array_layers:64};
        let noise=device.create_texture(&wgpu::TextureDescriptor{label:Some("Tidewater reef noise"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,format:wgpu::TextureFormat::Rgba8Unorm,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&noise,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},include_bytes!("../../ocean/reef/noise.rgba"),wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(64)},size);
        let view=noise.create_view(&Default::default());
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{address_mode_u:wgpu::AddressMode::Repeat,address_mode_v:wgpu::AddressMode::Repeat,address_mode_w:wgpu::AddressMode::Repeat,mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Reef layout"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D3,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
        ]});
        let bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef bindings"),layout:&layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&view)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(&sampler)},
        ]});
        let receiver_layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Reef shared Tidewater receiver layout"),entries:&TidewaterReceiverBinding::layout_entries(0)});
        let receiver_bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef shared Tidewater receiver"),layout:&receiver_layout,entries:&receiver.entries(0)});
        let pipeline_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Reef pipeline layout"),bind_group_layouts:&[Some(&layout),Some(&receiver_layout)],immediate_size:0});
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Tidewater reef material"),source:wgpu::ShaderSource::Wgsl(include_str!("../../ocean/reef/reef.wgsl").into())});
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        const I:[wgpu::VertexAttribute;4]=wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
        let make=|soft:bool|screen_slang::render(device,screen_slang::ScreenShader::Reef,&wgpu::RenderPipelineDescriptor{
            label:Some(if soft{"Reef soft organisms"}else{"Reef hard colonies"}),layout:Some(&pipeline_layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),Some(wgpu::VertexBufferLayout{array_stride:64,step_mode:wgpu::VertexStepMode::Instance,attributes:&I})],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some(if soft{"fs_soft"}else{"fs_hard"}),targets:&[Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            primitive:wgpu::PrimitiveState{cull_mode:if soft{None}else{Some(wgpu::Face::Back)},..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(true),depth_compare:Some(crate::renderer::camera_depth_compare()),stencil:Default::default(),bias:Default::default()}),
            multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        });
        let hard=make(false);let soft=make(true);
        Self{format,samples,hard,soft,vertices,indices,instances,uniform,bind,meshes,shader,layout:pipeline_layout,wire:None,receiver_layout,receiver_bind,receiver_generation:receiver.generation()}
    }

    fn sync_receiver(&mut self,device:&wgpu::Device,receiver:&TidewaterReceiverBinding) {
        if self.receiver_generation==receiver.generation() {return;}
        self.receiver_bind=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Reef shared Tidewater receiver"),layout:&self.receiver_layout,entries:&receiver.entries(0)});
        self.receiver_generation=receiver.generation();
    }

    // Lazy debug-only PSO; rebuilt only if the owning GPU target changes.
    fn ensure_wireframe(&mut self,device:&wgpu::Device) {
        if self.wire.is_some() || !device.features().contains(wgpu::Features::POLYGON_MODE_LINE) {return;}
        const V:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4];
        const I:[wgpu::VertexAttribute;4]=wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
        self.wire=Some(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
            label:Some("Reef wireframe"),layout:Some(&self.layout),
            vertex:wgpu::VertexState{module:&self.shader,entry_point:Some("vs"),buffers:&[
                Some(wgpu::VertexBufferLayout{array_stride:40,step_mode:wgpu::VertexStepMode::Vertex,attributes:&V}),
                Some(wgpu::VertexBufferLayout{array_stride:64,step_mode:wgpu::VertexStepMode::Instance,attributes:&I}),
            ],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&self.shader,entry_point:Some("fs_wireframe"),targets:&[Some(wgpu::ColorTargetState{format:self.format,blend:None,write_mask:wgpu::ColorWrites::ALL})],compilation_options:Default::default()}),
            // Two-sided debug mesh: depth hides occluded edges of solid coral.
            primitive:wgpu::PrimitiveState{polygon_mode:wgpu::PolygonMode::Line,cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(crate::renderer::camera_depth_compare()),stencil:Default::default(),bias:wgpu::DepthBiasState{constant:16,slope_scale:0.0,clamp:0.0}}),
            multisample:wgpu::MultisampleState{count:self.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
        }));
    }
}
