//! Cached World GI producer: lightmap-space bake with Source radiosity normal
//! mapping. See rnm_bake.wgsl for the reference mapping (Source vrad bump
//! lightmaps). cached_bake.rs owns the only caller.
//!
//! One thread per packed chart receiver traces independent diffuse paths per
//! dispatch and keeps running sums, so there are no atomics; camera-ordered
//! work tiles bound the rays per frame and tracing stops at the selected
//! sample target. The output is one rgba16float texture holding the four RNM
//! layers (flat irradiance, then the three basis irradiances) as packed tiles.
//!
//! Once the lightmaps converge, ambient-cube probes on the BSP lightgrid
//! lattice are baked with the same explicit path transport (Source vrad leaf_ambient_lighting.cpp
//! ComputeAmbientFromSphericalSamples) into the Bevy irradiance-volume atlas
//! layout; models add it as indirect light (ModelRenderer::install_indirect_probe_volume).
use crate::renderer::{GpuImage, StaticAoLightmapTriangle};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[path = "shared_surfels.rs"]
pub mod shared_surfels;

const NONE: u32 = u32::MAX;
/// Probe rays per pass, the probe ray budget per frame, and the samples per
/// probe after which probe tracing stops. Source traces 162 fixed directions
/// (NUMVERTEXNORMALS) with cone supersampling; random sphere directions need
/// more for the same noise level.
const PROBE_RAYS: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params { counts: [u32;4], page: [u32;4], settings: [f32;4], packed: [u32;4], borders: [u32;4] }

/// Lightmap receivers of the current world (StaticAoWorldSource).
#[derive(Clone, Copy)]
pub(in crate::renderer) struct BakeSource<'a> {
    pub triangles: &'a [StaticAoLightmapTriangle],
    pub sizes: &'a [[u32;2]],
    /// BSP leaf clusters for q3map2's luxel solid test; None skips it.
    pub visibility: Option<&'a jka_assets::bsp::Visibility>,
    /// BSP lightgrid lattice (JKA origin, cell size, cell counts) for the
    /// model probe volume; None bakes no probes.
    pub grid: Option<([f32;3], [f32;3], [u32;3])>,
}

/// q3map2 light.cpp TraceGrid: a grid point inside solid (ClusterForPointExt
/// fails) is nudged by step * (Random() - 0.5) * gridSize per axis, step
/// growing by 0.005 up to 1.0; with no open point it stays unlit. Random() is
/// replaced by a fixed LCG so the placement is deterministic. Returns JKA
/// positions, None for points left unlit.
pub(in crate::renderer) fn place_probes(visibility: Option<&jka_assets::bsp::Visibility>, origin: [f32;3], size: [f32;3], bounds: [u32;3])
    -> (Vec<Option<[f32;3]>>, usize) {
    let mut seed = 0x2545_f491_u32;
    let mut random = || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 8) as f32 / 16_777_216.0 };
    let mut nudged = 0;
    let mut points = Vec::with_capacity(bounds.iter().map(|&b| b as usize).product());
    for z in 0..bounds[2] { for y in 0..bounds[1] { for x in 0..bounds[0] {
        let base = [origin[0] + x as f32 * size[0], origin[1] + y as f32 * size[1], origin[2] + z as f32 * size[2]];
        let Some(visibility) = visibility else { points.push(Some(base)); continue };
        if visibility.cluster_at(base).is_some() { points.push(Some(base)); continue; }
        let mut found = None;
        let mut step = 0.0_f32;
        while { step += 0.005; step <= 1.0 } {
            let p = [base[0] + step * (random() - 0.5) * size[0], base[1] + step * (random() - 0.5) * size[1],
                base[2] + step * (random() - 0.5) * size[2]];
            if visibility.cluster_at(p).is_some() { found = Some(p); break; }
        }
        if found.is_some() { nudged += 1; }
        points.push(found);
    }}}
    (points, nudged)
}

/// GPU state of the model probe volume.
struct Probes {
    points: wgpu::Buffer,
    accum: wgpu::Buffer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    count: u32,
    bounds: [u32;3],
    cursor: u64,
    reported: u64,
    trace: wgpu::ComputePipeline,
}

/// q3map2 light_ydnar.c MapSingleLuxel (default options): the sample point
/// offset by DEFAULT_LIGHTMAP_SAMPLE_OFFSET (1) along the normal must lie in
/// a non-solid BSP leaf (ClusterForPointExt); otherwise try the eight NUDGE
/// (0.5) offsets in the lightmap plane, else the luxel is occluded and the
/// chart border fill supplies it. Returns the (possibly nudged) surface point.
/// Not ported: the opaque detail-brush test inside a leaf (no brushes here)
/// and the last-resort drawvert origin.
pub(in crate::renderer) fn place_luxel(visibility: Option<&jka_assets::bsp::Visibility>, position: glam::Vec3, normal: glam::Vec3) -> Option<glam::Vec3> {
    const SAMPLE_OFFSET: f32 = 1.0;
    const NUDGE: f32 = 0.5;
    let Some(visibility) = visibility else { return Some(position) };
    // Texels are in renderer (Y-up) space; the BSP tree is in JKA space.
    let open = |p: glam::Vec3| visibility.cluster_at(crate::scene::jka_position((p + normal * SAMPLE_OFFSET).to_array())).is_some();
    if open(position) { return Some(position); }
    let (t, b) = normal.any_orthonormal_pair();
    [(-NUDGE, 0.0), (NUDGE, 0.0), (0.0, NUDGE), (0.0, -NUDGE), (-NUDGE, NUDGE), (NUDGE, -NUDGE), (NUDGE, NUDGE), (-NUDGE, -NUDGE)]
        .iter().map(|&(x, y)| position + t * x + b * y).find(|&p| open(p))
}

/// Group receivers into contiguous 32x32 UV work tiles in canonical tile
/// order (camera independent). WorkTiles orders the tiles by camera distance
/// at dispatch time; stable old indices break ties within a tile.
const PRIORITY_TILE: u32 = 32;
fn group_receivers_by_tile(texels: &mut Vec<[f32;8]>, index: &mut [u32], dilate: &mut [[u32;4]], size:[u32;2], pages:u32) {
    let nx = size[0].div_ceil(PRIORITY_TILE);
    let ny = size[1].div_ceil(PRIORITY_TILE);
    let count = (nx as usize)*(ny as usize)*(pages as usize);
    let mut tiles: Vec<Vec<u32>> = vec![Vec::new();count];
    for (i,t) in texels.iter().enumerate() {
        let xy=t[7].to_bits();
        let tile=((t[3].to_bits()&255)*ny + (xy>>16)/PRIORITY_TILE)*nx + (xy&65535)/PRIORITY_TILE;
        tiles[tile as usize].push(i as u32);
    }
    let mut remap=vec![0u32;texels.len()];
    let mut sorted=Vec::with_capacity(texels.len());
    for tile in &tiles { for &old in tile {
        remap[old as usize]=sorted.len() as u32; sorted.push(texels[old as usize]);
    }}
    *texels=sorted;
    for i in index { if *i!=NONE { *i=remap[*i as usize]; } }
    for d in dilate {d[2]=remap[d[2] as usize];}
}

#[derive(Clone, Debug)]
struct WorkTile { start:u32, count:u32, done:u64, min:glam::Vec3, max:glam::Vec3 }
struct WorkTiles { tiles:Vec<WorkTile>, order:Vec<usize>, next:usize, camera:glam::Vec3, sorted_camera:Option<glam::Vec3>, target:u64, rays_per_texel:u32 }
// Preserve the exact sample count for every allowed target, including
// non-power-of-two targets rounded to a multiple of 16. The effective
// window must divide both the target and each subsequent preview tier.
fn weighted_ray_window(requested:u32, target:u64)->u32 {
    requested.min(1u32 << target.trailing_zeros().min(7))
}
impl WorkTiles {
    fn new(texels:&[[f32;8]], target:u64, camera:[f32;3], rays_per_texel:u32)->Self {
        let tile_key=|t:&[f32;8]| {let xy=t[7].to_bits(); (t[3].to_bits()&255,(xy&65535)/PRIORITY_TILE,(xy>>16)/PRIORITY_TILE)};
        let mut tiles=Vec::new(); let mut start=0;
        while start<texels.len() {
            let key=tile_key(&texels[start]); let mut end=start; let mut min=glam::Vec3::splat(f32::INFINITY); let mut max=-min;
            while end<texels.len() && tile_key(&texels[end])==key {let p=glam::Vec3::from_array(texels[end][..3].try_into().unwrap());min=min.min(p);max=max.max(p);end+=1;}
            tiles.push(WorkTile{start:start as u32,count:(end-start) as u32,done:0,min,max});start=end;
        }
        Self{tiles,order:Vec::new(),next:0,camera:glam::Vec3::from_array(camera),sorted_camera:None,target,rays_per_texel}
    }
    fn update(&mut self,camera:[f32;3]) {let p=glam::Vec3::from_array(camera); if p.is_finite(){self.camera=p;}}
    fn reset(&mut self){for tile in &mut self.tiles {tile.done=0;}self.sorted_camera=None;}
    /// One sample window per receiver in a dispatch, as contiguous receiver
    /// ranges (`[first, count]`, at most PACKED_RANGE_MAX), nearest tiles
    /// first. Finish the current round before revisiting any receiver.
    /// Reordering mid-round cannot repeat work: each tile retains its own
    /// completed prefix for the current round. Returns (receivers, preview).
    fn packed_window(&mut self, block:u32, cursor:u64, count:u32, out:&mut Vec<[u32;2]>) -> (u32,bool) {
        out.clear();
        let round=cursor/u64::from(count)+1;
        let level=round*u64::from(self.rays_per_texel);
        if self.sorted_camera.is_none_or(|c|c.distance_squared(self.camera)>128.0*128.0) {
            let camera=self.camera;
            self.order.clear(); self.order.extend(0..self.tiles.len());
            self.order.sort_unstable_by(|&a,&b| {
                let dist=|i:usize| {let t=&self.tiles[i];camera.clamp(t.min,t.max).distance_squared(camera)};
                dist(a).total_cmp(&dist(b)).then(a.cmp(&b))
            });
            self.next=0; self.sorted_camera=Some(camera);
        }
        if cursor%u64::from(count)==0 {self.next=0;}
        let mut taken=0u32;
        while taken<block {
            let Some(&i)=self.order.get(self.next) else {break};
            let t=&mut self.tiles[i];
            let end=u64::from(t.count)*round;
            if t.done>=end {self.next+=1;continue;}
            let first=t.start+(t.done%u64::from(t.count)) as u32;
            let n=(block-taken).min((end-t.done) as u32);
            let full=out.len()>=PACKED_RANGE_MAX as usize;
            match out.last_mut() {
                Some(r) if r[0]+r[1]==first => r[1]+=n,
                _ if !full => out.push([first,n]),
                _ => break,
            }
            taken+=n;
            t.done+=u64::from(n);
            if t.done==end {self.next+=1;}
        }
        debug_assert!(taken!=0);
        // Near-first preview on the first pass and subsequent sample tiers.
        // The complete final resolve (including all interpolation neighbours)
        // already follows the last gather, so do not duplicate it here.
        (taken, level<self.target && (round==1 || matches!(level,16|64|256)))
    }
}


/// Receiver geometry is independent of the light sources and sample budget.
/// Store canonical (not camera-sorted) records and border mappings; the dense
/// lookup table is reconstructed from the packed coordinates on each load.
const GEOMETRY_MAGIC: &[u8;8] = b"DJKGEO03";
fn geometry_file_key(path:&std::path::Path)->Option<u64>{u64::from_str_radix(path.file_stem()?.to_str()?.rsplit_once('-')?.1,16).ok()}
pub(super) fn geometry_version() -> u64 {
    static V: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *V.get_or_init(|| super::super::cache_compat::fingerprint(&[
        b"receiver-geometry-v2", include_bytes!("rnm_bake.rs"),
        include_bytes!("../../static_ao/atlas.rs"), include_bytes!("../../static_ao/bvh.rs"),
    ]))
}
pub(super) fn prune_geometry(path:&std::path::Path) {
    if let Some(dir)=path.parent(){for ext in ["geo","probes"] {super::super::cache_compat::prune_versions(dir,ext,geometry_version(),|s|s.split_once('-').is_some_and(|(a,b)|super::super::cache_compat::hex16(a)&&super::super::cache_compat::hex16(b)));}}
}
const GEOMETRY_MAX_BYTES: u64 = 512 * 1024 * 1024;
type ReceiverGeometry = (Vec<[f32;8]>, Vec<u32>, Vec<[u32;4]>, usize);

/// Cached packed charts: AO's tiled receiver rasterization, with explicit
/// chart IDs for neighbour repair. Only the compact records, dense u32
/// address table and sparse gutter/invalid targets survive tile processing.
fn build_chart_receivers(source: BakeSource, size:[u32;2], scope:Option<crate::renderer::light_bench::Scope>) -> Result<ReceiverGeometry,String> {
    use glam::Vec3;
    use crate::renderer::StaticAoTexelSample;
    let [w,h]=size;
    let plane=w as usize*h as usize;
    let mut index=vec![NONE;plane];
    let mut texels=Vec::<[f32;8]>::new();
    let mut charts=Vec::<u32>::new();
    let mut repair=Vec::<(u32,u32,StaticAoTexelSample)>::new();
    let mut occluded=0usize;
    crate::renderer::static_ao::atlas::visit_lighting_tiles(source.triangles,size,|x,y,sample,target,owner| {
        if let Some(s)=sample {
            if scope.is_some_and(|v|!v.includes(&[s.position])) {return;}
            let n=Vec3::from_array(s.normal).normalize_or_zero();
            let p=Vec3::from_array(s.position);
            if n.length_squared()>0.5 && n.is_finite() && p.is_finite() {
                if let Some(p)=place_luxel(source.visibility,p,n) {
                    index[y as usize*w as usize+x as usize]=texels.len() as u32;
                    texels.push([p.x,p.y,p.z,0.0,n.x,n.y,n.z,f32::from_bits(x|(y<<16))]);
                    charts.push(owner);
                    return;
                }
            }
            occluded+=1;
        }
        if let Some(t)=target.filter(|t|scope.is_none_or(|s|s.includes(&[t.position]))) {repair.push((x|(y<<16),owner,t));}
    });
    if texels.is_empty(){return Err("World GI: no valid packed receivers".into());}
    let point=|t:&[f32;8]| (Vec3::new(t[0],t[1],t[2]),Vec3::new(t[4],t[5],t[6]));
    let at=|x:i32,y:i32| -> Option<usize> {
        if x<0||y<0||x>=w as i32||y>=h as i32{return None;}
        let j=index[y as usize*w as usize+x as usize];(j!=NONE).then_some(j as usize)
    };
    let masks:Vec<u32>=texels.iter().enumerate().map(|(i,t)| {
        let xy=t[7].to_bits();let (x,y)=((xy&65535) as i32,(xy>>16) as i32);
        let (p,n)=point(t);
        let near=|dx,dy|at(x+dx,y+dy).filter(|&j|charts[j]==charts[i])
            .map(|j|point(&texels[j])).filter(|&(_,nj)|nj.dot(n)>0.5).map(|(pj,_)|pj.distance(p));
        let spacing=[(1,0),(-1,0),(0,1),(0,-1)].into_iter().filter_map(|(dx,dy)|near(dx,dy))
            .filter(|&d|d>1e-3).fold(f32::INFINITY,f32::min);
        let mut mask=0u32;
        if spacing.is_finite(){for dy in -1..=1 {for dx in -1..=1 {
            if (dx,dy)!=(0,0)&&near(dx,dy).is_some_and(|d|d<=3.0*spacing){mask|=1<<((dy+1)*3+dx+1);}
        }}}
        mask
    }).collect();
    for (t,mask) in texels.iter_mut().zip(masks){t[3]=f32::from_bits(mask<<8);}
    // Never borrow from another chart or from a previously copied gutter.
    // Four luxels can bridge small placement holes without arbitrary blur.
    let mut dilate=Vec::with_capacity(repair.len());
    for (xy,owner,target) in repair {
        let (x,y)=((xy&65535) as i32,(xy>>16) as i32);
        let tp=Vec3::from_array(target.position);let tn=Vec3::from_array(target.normal);
        let mut best=None::<(f32,usize)>;
        for dy in -4i32..=4 {for dx in -4i32..=4 {
            let Some(j)=at(x+dx,y+dy) else {continue};
            if charts[j]!=owner {continue;}
            let (p,n)=point(&texels[j]);if n.dot(tn)<=0.5{continue;}
            let d=p.distance_squared(tp);
            if best.is_none_or(|(old,_)|d<old){best=Some((d,j));}
        }}
        if let Some((_,j))=best{dilate.push([0,xy,j as u32,0]);}
    }
    for d in &dilate {let xy=d[1];index[(xy>>16) as usize*w as usize+(xy&65535) as usize]=d[2];}
    Ok((texels,index,dilate,occluded))
}

fn load_receiver_geometry(path:&std::path::Path, size:[u32;2], pages:u32, max_binding:u64) -> std::io::Result<ReceiverGeometry> {
    use std::io::{self,Read};
    let bad = || io::Error::new(io::ErrorKind::InvalidData,"invalid World GI receiver cache");
    let mut file=io::BufReader::new(std::fs::File::open(path)?);
    let mut magic=[0u8;8]; file.read_exact(&mut magic)?;
    if &magic!=GEOMETRY_MAGIC {return Err(bad());}
    let mut key=[0u8;8];file.read_exact(&mut key)?;if Some(u64::from_le_bytes(key))!=geometry_file_key(path){return Err(bad());}
    let mut r=flate2::read::DeflateDecoder::new(file);
    let mut header=[0u32;6]; r.read_exact(bytemuck::cast_slice_mut(&mut header))?;
    let [w,h,p,count,borders,occluded]=header;
    if [w,h]!=size || p!=pages {return Err(bad());}
    let pixels=u64::from(w)*u64::from(h)*u64::from(p);
    if count==0 || u64::from(count)+u64::from(borders)>pixels
        || u64::from(count)*64>max_binding || pixels*4>max_binding || u64::from(borders)*16>max_binding
        || u64::from(count)*32+u64::from(borders)*16>GEOMETRY_MAX_BYTES {return Err(bad());}
    let mut texels=vec![[0.0f32;8];count as usize];
    let mut dilate=vec![[0u32;4];borders as usize];
    r.read_exact(bytemuck::cast_slice_mut(&mut texels))?;
    r.read_exact(bytemuck::cast_slice_mut(&mut dilate))?;
    let mut checksum=[0u8;8];r.read_exact(&mut checksum)?;
    let hash=super::cached_world::hash_bytes(super::cached_world::hash_bytes(0,bytemuck::cast_slice(&texels)),bytemuck::cast_slice(&dilate));
    if u64::from_le_bytes(checksum)!=hash || r.read(&mut [0u8;1])?!=0 {return Err(bad());}
    let mut index=vec![NONE;pixels as usize];
    let address=|page:u32,xy:u32|->Option<usize>{let x=xy&65535;let y=xy>>16;if page>=p||x>=w||y>=h{return None;}Some(((u64::from(page)*u64::from(h)+u64::from(y))*u64::from(w)+u64::from(x)) as usize)};
    for (i,t) in texels.iter().enumerate(){
        if !t[..3].iter().chain(t[4..7].iter()).all(|v|v.is_finite()) {return Err(bad());}
        let a=address(t[3].to_bits()&255,t[7].to_bits()).ok_or_else(bad)?;
        if index[a]!=NONE {return Err(bad());} index[a]=i as u32;
    }
    for d in &dilate {
        let a=address(d[0],d[1]).ok_or_else(bad)?;
        if index[a]!=NONE || d[2]>=count {return Err(bad());}index[a]=d[2];
    }
    Ok((texels,index,dilate,occluded as usize))
}
fn save_receiver_geometry(path:&std::path::Path,size:[u32;2],pages:u32,texels:&[[f32;8]],dilate:&[[u32;4]],occluded:usize)->std::io::Result<()> {
    use std::io::{self,Write};
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent)?;}
    let temp=path.with_extension(format!("geo.{}.{}.tmp",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
    let result=(|| {
        let mut file=io::BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?);
        file.write_all(GEOMETRY_MAGIC)?;
        file.write_all(&geometry_file_key(path).ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"geometry cache filename"))?.to_le_bytes())?;
        let mut w=flate2::write::DeflateEncoder::new(file,flate2::Compression::fast());
        w.write_all(bytemuck::cast_slice(&[size[0],size[1],pages,texels.len() as u32,dilate.len() as u32,occluded.min(u32::MAX as usize) as u32]))?;
        w.write_all(bytemuck::cast_slice(texels))?;w.write_all(bytemuck::cast_slice(dilate))?;
        let hash=super::cached_world::hash_bytes(super::cached_world::hash_bytes(0,bytemuck::cast_slice(texels)),bytemuck::cast_slice(dilate));
        w.write_all(&hash.to_le_bytes())?;
        let mut file=w.finish()?;file.flush()?;file.get_ref().sync_all()?;drop(file);
        std::fs::rename(&temp,path)
    })();
    if result.is_err(){let _=std::fs::remove_file(temp);}result
}

// Match BakeWorkRanges in the WGSL/Slang modules: up to 2048
// [first receiver, exclusive cumulative thread end] pairs in one 16 KiB
// uniform. A uniform avoids adding a storage buffer to the
// 17-storage-binding ray kernel.
const PACKED_RANGE_MAX: u32 = 2048;
const PACKED_INDEX_BYTES: u64 = PACKED_RANGE_MAX as u64 * 8;
/// Estimated ray queries per gather dispatch. Large enough to keep the GPU
/// saturated; WorldGiPacer owns the per-frame budget.
const DISPATCH_RAY_QUERIES: u32 = 4_194_304;
#[derive(Clone,Copy)]
enum PackedKind { Gather { preview:bool }, Fill }
struct PackedJob { offset:u64, threads:u32, ranges:u32, kind:PackedKind }
struct PackedWork {
    params:wgpu::Buffer,
    ranges:wgpu::Buffer,
    resolve:wgpu::ComputePipeline,
    fill:wgpu::ComputePipeline,
    receivers:Vec<[u32;2]>,
    borders:Vec<[u32;2]>,
    upload:Vec<u8>,
    jobs:Vec<PackedJob>,
}
impl PackedWork {
    fn new(device:&wgpu::Device,resolve:wgpu::ComputePipeline,fill:wgpu::ComputePipeline)->Self {
        let buffer=|label,size|device.create_buffer(&wgpu::BufferDescriptor{
            label:Some(label),size,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false,
        });
        Self{params:buffer("GI packed params",std::mem::size_of::<Params>() as u64),
            ranges:buffer("GI packed ranges",PACKED_INDEX_BYTES),resolve,fill,
            receivers:Vec::with_capacity(PACKED_RANGE_MAX as usize),borders:Vec::new(),upload:Vec::new(),jobs:Vec::new()}
    }
    /// Params followed by the ranges as [first, cumulative end] pairs.
    fn append(upload:&mut Vec<u8>,jobs:&mut Vec<PackedJob>,params:Params,ranges:&[[u32;2]],kind:PackedKind) {
        debug_assert!(!ranges.is_empty() && ranges.len()<=PACKED_RANGE_MAX as usize);
        let offset=upload.len() as u64;
        upload.extend_from_slice(bytemuck::bytes_of(&params));
        let mut end=0u32;
        for r in ranges {end+=r[1];upload.extend_from_slice(bytemuck::bytes_of(&[r[0],end]));}
        jobs.push(PackedJob{offset,threads:end,ranges:ranges.len() as u32,kind});
    }
}

/// Gather the original dilation/interpolation record ranges whose owning
/// anchor is in this batch: two searches per receiver range.
fn packed_borders(receivers:&[[u32;2]],sources:&[u32],out:&mut Vec<[u32;2]>) {
    out.clear();
    for r in receivers {
        let begin=sources.partition_point(|&i|i<r[0]) as u32;
        let end=sources.partition_point(|&i|i<r[0]+r[1]) as u32;
        if end==begin {continue;}
        match out.last_mut() {
            Some(o) if o[0]+o[1]==begin => o[1]+=end-begin,
            _ => out.push([begin,end-begin]),
        }
    }
}

/// 64-thread workgroups over two dimensions (65535 per dimension).
fn workgroups(threads:u32)->[u32;2] {let g=threads.div_ceil(64);let x=g.min(65535);[x,g.div_ceil(x)]}

type ProbePoints = (Vec<[f32;4]>, usize, usize, usize);
/// Lightgrid probe positions (renderer space, w=1; zero for unlit points)
/// with the nudged, neighbour-filled and unlit counts.
fn probe_points(visibility: Option<&jka_assets::bsp::Visibility>, origin: [f32;3], cell: [f32;3], bounds: [u32;3]) -> ProbePoints {
    let (points, nudged) = place_probes(visibility, origin, cell, bounds);
    // Points left unlit (in solid) would darken models through the
    // trilinear filter; R_SetupEntityLightingGrid skips such points and
    // renormalizes. Here each takes the nearest valid point within two
    // cells (Chebyshev), so it repeats that probe's value.
    let index = |x: i64, y: i64, z: i64| (x + i64::from(bounds[0]) * (y + i64::from(bounds[1]) * z)) as usize;
    let mut filled = 0;
    let mut unlit = 0;
    let mut gpu = Vec::with_capacity(points.len());
    for z in 0..i64::from(bounds[2]) { for y in 0..i64::from(bounds[1]) { for x in 0..i64::from(bounds[0]) {
        let own = points[index(x, y, z)];
        let near = own.or_else(|| (1..=2).find_map(|r| {
            let mut best: Option<(i64, [f32;3])> = None;
            for dz in -r..=r { for dy in -r..=r { for dx in -r..=r {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if nx < 0 || ny < 0 || nz < 0 || nx >= i64::from(bounds[0]) || ny >= i64::from(bounds[1]) || nz >= i64::from(bounds[2]) { continue; }
                if let Some(p) = points[index(nx, ny, nz)] {
                    let d = dx * dx + dy * dy + dz * dz;
                    if best.is_none_or(|(bd, _)| d < bd) { best = Some((d, p)); }
                }
            }}}
            best.map(|(_, p)| p)
        }));
        if own.is_none() { if near.is_some() { filled += 1 } else { unlit += 1 } }
        let p = near.map(crate::scene::render_position);
        gpu.push(p.map_or([0.0; 4], |p| [p[0], p[1], p[2], 1.0]));
    }}}
    (gpu, nudged, filled, unlit)
}
/// Probe placement depends only on the BSP and lightgrid, so it is cached
/// beside the receiver geometry under the same version and geometry key.
const PROBE_MAGIC: &[u8;8] = b"DJKPRB01";
fn load_probe_points(path: &std::path::Path, bounds: [u32;3]) -> std::io::Result<ProbePoints> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid probe placement cache");
    let bytes = std::fs::read(path)?;
    let count = bounds.iter().map(|&b| b as usize).product::<usize>();
    let head = 8 + 8 + 12 + 12;
    if bytes.len() != head + count * 16 + 8 || &bytes[..8] != PROBE_MAGIC { return Err(bad()); }
    let word = |i: usize| u32::from_le_bytes(bytes[16 + 4 * i..20 + 4 * i].try_into().unwrap());
    if u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != geometry_file_key(path).ok_or_else(bad)? || [word(0), word(1), word(2)] != bounds { return Err(bad()); }
    let body = &bytes[head..head + count * 16];
    if u64::from_le_bytes(bytes[head + count * 16..].try_into().unwrap()) != super::cached_world::hash_bytes(0, body) { return Err(bad()); }
    let gpu: Vec<[f32;4]> = body.chunks_exact(16).map(bytemuck::pod_read_unaligned).collect();
    if !gpu.iter().flatten().all(|v| v.is_finite()) { return Err(bad()); }
    Ok((gpu, word(3) as usize, word(4) as usize, word(5) as usize))
}
fn save_probe_points(path: &std::path::Path, bounds: [u32;3], points: &ProbePoints) -> std::io::Result<()> {
    let key = geometry_file_key(path).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "probe cache filename"))?;
    let body: &[u8] = bytemuck::cast_slice(&points.0);
    let mut bytes = Vec::with_capacity(40 + body.len() + 8);
    bytes.extend_from_slice(PROBE_MAGIC);
    bytes.extend_from_slice(&key.to_le_bytes());
    for v in [bounds[0], bounds[1], bounds[2], points.1 as u32, points.2 as u32, points.3 as u32] { bytes.extend_from_slice(&v.to_le_bytes()); }
    bytes.extend_from_slice(body);
    bytes.extend_from_slice(&super::cached_world::hash_bytes(0, body).to_le_bytes());
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let temp = path.with_extension(format!("probes.{}.tmp", std::process::id()));
    std::fs::write(&temp, &bytes)?;
    std::fs::rename(&temp, path).inspect_err(|_| { let _ = std::fs::remove_file(&temp); })
}

pub(in crate::renderer) struct RnmBake {
    id: u64,
    bench_run:u64,
    texels: wgpu::Buffer,
    transport_dummy:wgpu::Buffer,
    accum: wgpu::Buffer,
    texel_index: wgpu::Buffer,
    dilate: wgpu::Buffer,
    border_sources: Vec<u32>,
    shared_blends: Option<wgpu::Buffer>,
    packed: [u32;4],
    final_cursor: u32,
    output_view: wgpu::TextureView,
    page: GpuImage,
    count: u32,
    target: u64,
    rays_per_texel:u32,
    bounces: u32,
    size: [u32;2],
    page_count: u32,
    /// Texel passes done since the last reset.
    cursor: u64,
    work_tiles: WorkTiles,
    packed_work: PackedWork,
    tick: u32,
    /// Source parameters the accumulation was made with; a change restarts it.
    inputs: Option<[u32;21]>,
    reported: u64,
    trace: wgpu::ComputePipeline,
    stats: wgpu::ComputePipeline,
    stats_queued: bool,
    stats_pending: Option<(wgpu::Buffer,std::sync::mpsc::Receiver<Result<(),String>>)>,
    started: std::time::Instant,
    resolve: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    probes: Option<Probes>,
}

impl RnmBake {
    /// `source` is the single packed chart page built by CachedBake; `packed`
    /// is the output extent and tile columns of the four RNM layers.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new_at(device: &wgpu::Device, source: BakeSource, size: [u32;2], target_samples:u32,bounces:u32,packed:([u32;2],u32),camera:[f32;3],geometry_cache:Option<&std::path::Path>,scope:Option<crate::renderer::light_bench::Scope>) -> Result<Self,String> {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        if source.sizes.len() != 1 { return Err("World GI bake expects one packed chart page".into()); }
        let page_count = 1u32;
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 17 {return Err("RNM transport shader requires 17 storage buffer bindings".into());}
        if size[0] > limits.max_texture_dimension_2d || size[1] > limits.max_texture_dimension_2d || size[0] > 0xffff || size[1] > 0xffff {
            return Err(format!("World GI chart page {}x{} exceeds texture limits (increase r_worldGITexel)", size[0], size[1]));
        }
        let max_binding=u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        // Setup step wall times for the GI benchmark report.
        let mut lap=std::time::Instant::now();
        let mut laps=String::new();
        let mut split=|name:&str|{use std::fmt::Write;let now=std::time::Instant::now();let _=write!(laps," {name}_s={:.3}",(now-lap).as_secs_f64());lap=now;};
        let cached=geometry_cache.and_then(|path|{prune_geometry(path); match load_receiver_geometry(path,size,page_count,max_binding){
            Ok(data)=>{rverbose!(1, "[WorldGI] receiver geometry cache hit: {}",path.display());Some(data)},
            Err(e)=>{super::super::cache_compat::remove_invalid(path,&e);eprintln!("[WorldGI] receiver geometry cache miss: {e}");None}
        }});
        let (mut texels,mut texel_index,mut dilate,occluded)=if let Some(data)=cached {data}else {
            let (texels,index,dilate,occluded)=build_chart_receivers(source,size,scope)?;
            if let Some(path)=geometry_cache {
                if texels.len() as u64*32+dilate.len() as u64*16<=GEOMETRY_MAX_BYTES {
                    let path=path.to_owned();let records=texels.clone();let borders=dilate.clone();
                    std::thread::spawn(move||match save_receiver_geometry(&path,size,page_count,&records,&borders,occluded){
                        Ok(())=>rverbose!(1, "[WorldGI] receiver geometry cache saved: {}",path.display()),
                        Err(e)=>eprintln!("[WorldGI] receiver geometry cache write failed: {e}"),
                    });
                }
            }
            (texels,index,dilate,occluded)
        };
        let accum_stride=64u64;
        split("receiver_geometry");
        if texels.is_empty() {return Err("World GI has no usable receivers".into());}
        group_receivers_by_tile(&mut texels,&mut texel_index,&mut dilate,size,page_count);
        let atlas_receivers=texels.len();
        let stride=crate::renderer::world_gi_surfel_stride();
        let blends=if stride>1 {Some(shared_surfels::compact(&mut texels,&mut texel_index,&mut dilate,size,stride))}else{None};
        let count=u32::try_from(texels.len()).map_err(|_|"lightmap bake: texel overflow")?;
        crate::renderer::light_bench::gi_note(crate::renderer::light_bench::gi_run(),||format!("surfel_stride={stride} atlas_receivers={atlas_receivers} traced_surface_samples={count} shared_receivers={} interpolation_records={}",atlas_receivers-count as usize,blends.as_ref().map_or(0,|b|b.len())));
        if stride>1 {rverbose!(1,"[WorldGI] static surfels: {count}/{atlas_receivers} independent gathers, stride {stride}");}
        let target=u64::from(target_samples.div_ceil(PROBE_RAYS)*PROBE_RAYS);
        // Larger windows start at their own preview tier and use a smaller
        // divisor when necessary to keep arbitrary rounded targets exact.
        let rays_per_texel=weighted_ray_window(crate::renderer::world_gi_ray_window(),target);
        let work_tiles=WorkTiles::new(&texels,target,camera,rays_per_texel);
        split("receiver_order");
        dilate.sort_unstable_by_key(|d|d[2]);
        let border_sources:Vec<u32>=dilate.iter().map(|d|d[2]).collect();
        let dilate_count = dilate.len() as u32;
        if dilate.is_empty() { dilate.push([NONE, 0, 0, 0]); }

        let init = |label: &str, contents: &[u8]| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label), contents, usage: wgpu::BufferUsages::STORAGE,
        });
        let zeroed = |label: &str, bytes: u64| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        if [u64::from(count)*accum_stride, texel_index.len() as u64*4, dilate.len() as u64*16].into_iter().any(|n| n>max_binding) {
            return Err("World GI temporary buffers exceed device limit; increase r_cachedWorldTexel".into());
        }
        let texels_buffer = init("RNM bake texels", bytemuck::cast_slice(&texels));
        let texel_index = init("RNM bake texel index", bytemuck::cast_slice(&texel_index));
        let dilate_buffer = init("RNM bake chart borders", bytemuck::cast_slice(&dilate));
        if blends.as_ref().is_some_and(|b|b.len() as u64*16>max_binding) {return Err("World GI surfel blend buffer exceeds device limit".into());}
        let shared_blends=blends.as_ref().map(|b|init("RNM shared surfel interpolation",bytemuck::cast_slice(b)));
        let accum = zeroed("RNM bake sums", u64::from(count) * accum_stride);
        let (extent,cols)=packed;
        let output_size=[extent[0],extent[1],1];
        let packed_layout=[cols,size[0].div_ceil(128)*128,size[1].div_ceil(128)*128,0];
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("RNM baked lightmaps"),
            size: wgpu::Extent3d { width: output_size[0], height: output_size[1], depth_or_array_layers: output_size[2] },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
        });
        let output_view = output.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default()
        });
        let page = GpuImage::new(output.clone(), output.create_view(&wgpu::TextureViewDescriptor {
            label: Some("RNM baked GI atlas"), dimension: Some(wgpu::TextureViewDimension::D2Array), array_layer_count: Some(1), ..Default::default()
        }));
        if u64::from(limits.max_uniform_buffer_binding_size)<PACKED_INDEX_BYTES {return Err("World GI requires a 16 KiB uniform buffer binding".into());}
        split("buffers");
        let module = super::trace::bake_module(device)?;
        let (fill,packed_fill)=if shared_blends.is_some() {
            let program=crate::renderer::screen_slang::ComputeProgram::new(device,"RNM shared surfel reconstruction",include_str!("shared_fill.wgsl").to_owned(),String::new());
            (super::pipeline(device,&program,"bake_fill_shared"),super::pipeline(device,&program,"bake_fill_shared_packed"))
        }else{(super::pipeline(device,&module,"bake_fill_borders"),super::pipeline(device,&module,"bake_fill_borders_packed"))};
        let packed_work=PackedWork::new(device,super::pipeline(device,&module,"bake_resolve_packed"),packed_fill);
        let trace=super::pipeline(device, &module, "bake_trace_packed");
        let stats=super::pipeline(device,&module,"bake_stats");
        let resolve=super::pipeline(device, &module, "bake_resolve");
        split("pipelines");
        let probes = source.grid.filter(|(_, _, b)| b.iter().all(|&n| n > 0)).and_then(|(origin, cell, bounds)| {
            let atlas = [bounds[0], bounds[1].checked_mul(2)?, bounds[2].checked_mul(3)?];
            let limit = device.limits().max_texture_dimension_3d;
            if atlas.iter().any(|&n| n > limit) {
                eprintln!("[RC] probe volume: lightgrid {}x{}x{} exceeds 3D texture limits; models keep the lightgrid", bounds[0], bounds[1], bounds[2]);
                return None;
            }
            let probe_cache=geometry_cache.map(|p|p.with_extension("probes"));
            let (gpu, nudged, filled, unlit) = probe_cache.as_deref().and_then(|path| match load_probe_points(path, bounds) {
                Ok(points) => Some(points),
                Err(e) => { if e.kind()!=std::io::ErrorKind::NotFound {eprintln!("[WorldGI] probe placement cache miss: {e}");} None }
            }).unwrap_or_else(|| {
                let placed = probe_points(source.visibility, origin, cell, bounds);
                if let Some(path) = probe_cache.clone() {
                    let data = placed.clone();
                    std::thread::spawn(move || if let Err(e) = save_probe_points(&path, bounds, &data) { eprintln!("[WorldGI] probe placement cache write failed: {e}"); });
                }
                placed
            });
            let count = u32::try_from(gpu.len()).ok()?;
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("RNM baked probe volume"),
                size: wgpu::Extent3d { width: atlas[0], height: atlas[1], depth_or_array_layers: atlas[2] },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
            });
            let probes = Probes {
                points: init("RNM probe points", bytemuck::cast_slice(&gpu)),
                accum: zeroed("RNM probe face sums", u64::from(count) * 6 * 16),
                view: texture.create_view(&Default::default()),
                texture,
                count, bounds, cursor: 0, reported: 0,
                trace: super::pipeline(device, &module, "probe_trace"),
            };
            rverbose!(1, "[RC] probe volume: {count} lightgrid probes ({}x{}x{}), {nudged} nudged out of solid, {filled} copied from a neighbour, {unlit} unlit",
                bounds[0], bounds[1], bounds[2]);
            Some(probes)
        });
        split("probes");
        crate::renderer::light_bench::gi_note(crate::renderer::light_bench::gi_run(),||format!("prepare_steps{laps}"));
        let bytes = texels_buffer.size() + texel_index.size() + dilate_buffer.size() + accum.size() + shared_blends.as_ref().map_or(0,|b|b.size())
            + u64::from(output_size[0]) * u64::from(output_size[1]) * u64::from(output_size[2]) * 8
            + packed_work.params.size()+packed_work.ranges.size();
        rverbose!(1, "[RC] lightmap bake: {count} texels on {page_count} pages of {}x{}, {} border texels, {occluded} occluded luxels{}, {:.1} MiB",
            size[0], size[1], dilate_count, if source.visibility.is_none() { " (no BSP visibility: solid test skipped)" } else { "" },
            bytes as f64 / (1024.0 * 1024.0));
        Ok(Self {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            bench_run:crate::renderer::light_bench::gi_run(),
            texels: texels_buffer, transport_dummy:init("RNM empty transport",&[0u8;16]), accum, texel_index, dilate: dilate_buffer, border_sources, shared_blends, packed:packed_layout, final_cursor:0, output_view, page,
            count, target, rays_per_texel, bounces, size, page_count, cursor: 0, work_tiles, packed_work, tick: 0, inputs: None, reported: 0,
            trace, stats,
            stats_queued:false, stats_pending:None, started:std::time::Instant::now(),
            resolve,
            fill,
            probes,
        })
    }

    fn probe_samples(probes: &Probes) -> u64 { probes.cursor * u64::from(PROBE_RAYS) / u64::from(probes.count.max(1)) }

    pub(super) fn bounces(&self)->u32 {self.bounces}
    pub(super) fn update_camera(&mut self,camera:[f32;3]){self.work_tiles.update(camera);}
    pub(super) fn preview_image(&self)->(u64,&GpuImage) {(self.id,&self.page)}
    pub(super) fn progress(&self)->(u32,&'static str) {
        let texels=u64::from(self.count);
        let probe_count=self.probes.as_ref().map_or(0,|p|u64::from(p.count));
        let total=(texels+probe_count)*self.target+texels;
        let done=self.cursor*u64::from(self.rays_per_texel)+u64::from(self.final_cursor)
            +self.probes.as_ref().map_or(0,|p|p.cursor*u64::from(PROBE_RAYS));
        let stage=if self.samples()<16 {"WORLD GI: PREVIEW"} else if self.samples()<self.target {"WORLD GI: BAKING"}
            else if self.final_cursor<self.count {"WORLD GI: RESOLVE"} else {"WORLD GI: PROBES"};
        (((done*1000/total.max(1)).min(994)) as u32,stage)
    }

    fn probes_done(&self) -> bool {
        self.probes.as_ref().is_none_or(|probes| Self::probe_samples(probes) >= self.target)
    }

    pub(super) fn world_texture(&self)->&wgpu::Texture { &self.page._texture }
    pub(super) fn probe_texture(&self)->Option<&wgpu::Texture> {self.probes.as_ref().map(|p|&p.texture)}
    fn samples(&self) -> u64 { self.cursor * u64::from(self.rays_per_texel) / u64::from(self.count) }

    /// Converged for the last light sources. A sky view is only needed while
    /// tracing; if the sources changed, record() restarts on the next frame.
    pub(in crate::renderer) fn converged_hint(&self) -> bool {
        self.inputs.is_some() && self.samples() >= self.target && self.final_cursor == self.count && self.probes_done()
    }

    /// Converged for these light sources: nothing to record this frame.
    pub(in crate::renderer) fn converged(&self, inputs: &[u32;21]) -> bool {
        self.inputs.as_ref() == Some(inputs) && self.samples() >= self.target && self.final_cursor == self.count && self.probes_done()
    }

    // Call exactly once after world and probe work has been encoded. Queue
    // readback via map_buffer_on_submit; no synchronous wait or full atlas copy.
    pub(super) fn queue_sampling_stats(&mut self, device:&wgpu::Device, encoder:&mut wgpu::CommandEncoder) {
        if self.stats_queued {return;} self.stats_queued=true;
        let blocks=self.count.div_ceil(256);
        let bytes=u64::from(blocks)*16;
        let params=Params{counts:[self.count,0,0,self.target as u32],page:[0;4],settings:[0.0;4],packed:[0;4],borders:[0;4]};
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("GI stats params"),contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM});
        let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("GI stats"),size:bytes,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
        let readback=device.create_buffer(&wgpu::BufferDescriptor{label:Some("GI stats readback"),size:bytes,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let empty=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&self.stats.get_bind_group_layout(0),entries:&[]});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&self.stats.get_bind_group_layout(1),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},wgpu::BindGroupEntry{binding:2,resource:self.accum.as_entire_binding()},wgpu::BindGroupEntry{binding:15,resource:buffer.as_entire_binding()}]});
        {let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("GI sampling statistics"),timestamp_writes:None});pass.set_pipeline(&self.stats);pass.set_bind_group(0,&empty,&[]);pass.set_bind_group(1,&group,&[]);let g=blocks.div_ceil(64);let x=g.min(65535);pass.dispatch_workgroups(x,g.div_ceil(x),1);}
        encoder.copy_buffer_to_buffer(&buffer,0,&readback,0,bytes);
        let (tx,signal)=std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&readback,wgpu::MapMode::Read,..,move |result|{let _=tx.send(result.map_err(|e|e.to_string()));});
        self.stats_pending=Some((readback,signal));
        crate::renderer::light_bench::gi_work(self.bench_run,"WORLD GI: SAMPLING STATS",1,u64::from(blocks),1,bytes);
    }

    pub(super) fn poll_sampling_stats(&mut self)->bool {
        let Some((buffer,signal))=self.stats_pending.take() else {return true;};
        match signal.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty)=>{self.stats_pending=Some((buffer,signal));return false;}
            Ok(Ok(()))=>{},
            _=>{eprintln!("[WorldGI] stats readback failed");return true;}
        }
        let result=buffer.slice(..).get_mapped_range();
        match result {
            Ok(data)=>{
                let mut rays=0u64;let mut lo=u32::MAX;let mut hi=0u32;
                for row in data.chunks_exact(16) {let v=|i:usize|u32::from_le_bytes(row[4*i..4*i+4].try_into().unwrap());rays+=u64::from(v(0));lo=lo.min(v(2));hi=hi.max(v(3));}
                drop(data);
                let run=self.bench_run;
                let note=||format!("receivers={} target={} accumulated_primary_paths={rays} avg={:.1} min={lo} max={hi} gather_and_probes_wall_s={:.3}",self.count,self.target,rays as f64/f64::from(self.count),self.started.elapsed().as_secs_f64());
                crate::renderer::light_bench::gi_note(run,||note());
                rverbose!(1,"[WorldGI BENCH] {}",note());
            }
            Err(e)=>eprintln!("[WorldGI] stats map failed: {e}"),
        }
        buffer.unmap(); true
    }

    /// One progressive bake step. `inputs` identifies the light sources; a
    /// change discards the accumulation. `scene_group` binds trace.wgsl's
    /// group 0 for the tracing pipeline.
    pub(super) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        inputs: [u32;21], normal_bias: f32, trace_distance: f32,
        scene_group: &dyn Fn(&wgpu::ComputePipeline) -> wgpu::BindGroup, pages: &wgpu::Buffer,
        ray_budget:u32, segment_cost:u32, transport:Option<&super::transport::Transport>, direct:&wgpu::TextureView, timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) {
        if ray_budget==0 {return;}
        self.reset_inputs(encoder,inputs);
        // Bound estimated ray queries even in unpaced/minimized mode.
        let cost = segment_cost.max(1);
        let segments=if transport.is_some(){2}else{self.bounces+1};
        let mut remaining=(ray_budget.min(crate::renderer::WORLD_GI_MAX_RAYS)/cost).max(1);
        let dispatch_limit=(DISPATCH_RAY_QUERIES/cost).max(1);
        if self.samples()<self.target {
            self.record_packed(device,encoder,normal_bias,trace_distance,scene_group,pages,remaining,dispatch_limit,segments,transport,direct,timer);
            return;
        }
        // Bound individual dispatches and consume the allowance across logical
        // groups. Only the first batch owns the existing profiler timestamp pair.
        let mut first=true;
        for _ in 0..256 {
            let before=self.cursor;
            let before_final=self.final_cursor;
            let before_probes=self.probes.as_ref().map_or(0,|p|p.cursor);
            let allowance=remaining.min(dispatch_limit);
            let mut no_timer=|_:&mut wgpu::CommandEncoder,_:u8,_:bool|{};
            let batch_timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)=if first {&mut *timer}else{&mut no_timer};
            self.record_final(device,encoder,normal_bias,trace_distance,scene_group,pages,allowance,transport,direct,batch_timer);
            first=false;
            let delta=self.cursor.saturating_sub(before);
            let probe_delta=self.probes.as_ref().map_or(0,|p|p.cursor).saturating_sub(before_probes);
            let final_delta=self.final_cursor.saturating_sub(before_final);
            if delta==0 && probe_delta==0 && final_delta==0 {break;}
            let spent=delta.saturating_mul(u64::from(segments*self.rays_per_texel))
                .saturating_add(probe_delta.saturating_mul(u64::from(segments*PROBE_RAYS)))
                .saturating_add(u64::from(final_delta));
            remaining=remaining.saturating_sub(spent.min(u64::from(u32::MAX)) as u32);
            if remaining<segments*self.rays_per_texel {break;}
        }
    }
    fn reset_inputs(&mut self,encoder:&mut wgpu::CommandEncoder,inputs:[u32;21]) {
        if self.inputs != Some(inputs) {
            if self.inputs.is_some() { eprintln!("[RC] lightmap bake: light sources changed, restarting"); }
            encoder.clear_buffer(&self.accum, 0, None);
            if let Some(probes) = &mut self.probes {
                encoder.clear_buffer(&probes.accum, 0, None);
                probes.cursor = 0;
                probes.reported = 0;
            }
            self.inputs = Some(inputs);
            self.cursor = 0;
            self.work_tiles.reset();
            self.final_cursor = 0;
            self.reported = 0;
            self.stats_queued=false; self.stats_pending=None; self.started=std::time::Instant::now();
            let run=self.bench_run;
            crate::renderer::light_bench::gi_note(run,||format!("receiver_count={} probe_count={} rays_per_texel_window={} rays_per_probe_window=16 texel_buffer_bytes={} accum_bytes={} index_bytes={} dilation_bytes={} shared_blend_bytes={} probe_buffer_bytes={}",self.count,self.probes.as_ref().map_or(0,|p|p.count),self.rays_per_texel,self.texels.size(),self.accum.size(),self.texel_index.size(),self.dilate.size(),self.shared_blends.as_ref().map_or(0,|b|b.size()),self.probes.as_ref().map_or(0,|p|p.points.size()+p.accum.size())));
            crate::renderer::light_bench::gi_note(run,||format!("packed_range_max={} dispatch_ray_queries={} packed_scratch_bytes={}",PACKED_RANGE_MAX,DISPATCH_RAY_QUERIES,PACKED_INDEX_BYTES+std::mem::size_of::<Params>() as u64));
        }
    }

    /// Pack camera-prioritized tiles into ray-budget-sized dispatches. The
    /// scratch uniform buffers are updated by *ordered encoder copies*, not
    /// queue.write_buffer (which would overwrite earlier unsubmitted jobs).
    /// One immutable upload and one set of bind groups per admitted frame;
    /// no CPU wait, readback, or new per-dispatch GPU resource.
    #[allow(clippy::too_many_arguments)]
    fn record_packed(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,
        normal_bias:f32,trace_distance:f32,scene_group:&dyn Fn(&wgpu::ComputePipeline)->wgpu::BindGroup,
        pages:&wgpu::Buffer,mut remaining:u32,dispatch_limit:u32,segments:u32,
        transport:Option<&super::transport::Transport>,direct:&wgpu::TextureView,
        timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)) {
        let before_samples=self.samples();
        let work=&mut self.packed_work;
        work.upload.clear();work.jobs.clear();
        let (meta,solution,slot)=transport.map_or((&self.transport_dummy,&self.transport_dummy,0),|t|t.bindings());
        let mut packed=self.packed;packed[3]=slot;
        let per_receiver=segments*self.rays_per_texel;
        let mut gather_dispatches=0u64;
        let mut gather_receivers=0u64;
        let mut preview_dispatches=0u64;
        let mut preview_receivers=0u64;
        let mut preview_borders=0u64;
        for _ in 0..256 {
            // samples(), without borrowing packed_work.
            if self.cursor*u64::from(self.rays_per_texel)/u64::from(self.count)>=self.target {break;}
            let block=(remaining.min(dispatch_limit)/per_receiver).max(1);
            let (window,preview)=self.work_tiles
                .packed_window(block,self.cursor,self.count,&mut work.receivers);
            if window==0 {break;}
            self.tick=self.tick.wrapping_add(1);
            let mut params=Params{counts:[self.count,work.receivers.len() as u32,window,self.rays_per_texel],
                page:[self.size[0],self.size[1],self.page_count,self.tick],
                settings:[normal_bias,trace_distance,0.0,0.0],packed,borders:[0;4]};
            PackedWork::append(&mut work.upload,&mut work.jobs,params,&work.receivers,PackedKind::Gather{preview});
            gather_dispatches+=1;gather_receivers+=u64::from(window);
            if preview {
                preview_dispatches+=1;preview_receivers+=u64::from(window);
                packed_borders(&work.receivers,&self.border_sources,&mut work.borders);
                if !work.borders.is_empty() {
                    let threads=work.borders.iter().map(|r|r[1]).sum::<u32>();
                    params.counts[1]=work.borders.len() as u32;params.borders[1]=threads;
                    PackedWork::append(&mut work.upload,&mut work.jobs,params,&work.borders,PackedKind::Fill);
                    preview_dispatches+=1;preview_borders+=u64::from(threads);
                }
            }
            self.cursor+=u64::from(window);
            remaining=remaining.saturating_sub(window.saturating_mul(per_receiver));
            if remaining<per_receiver {break;}
        }
        if work.jobs.is_empty() {return;}
        let work=&self.packed_work;
        // COPY_SRC is immutable after creation. WGPU keeps it alive through
        // submission; later frames may reuse the CPU scratch immediately.
        let upload=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{
            label:Some("GI packed frame upload"),contents:&work.upload,usage:wgpu::BufferUsages::COPY_SRC,
        });
        let group=|pipeline:&wgpu::ComputePipeline,bindings:&[u32]| {
            let entries:Vec<_>=bindings.iter().map(|&binding|wgpu::BindGroupEntry{binding,resource:match binding {
                0=>work.params.as_entire_binding(),1=>self.texels.as_entire_binding(),2=>self.accum.as_entire_binding(),
                4=>self.texel_index.as_entire_binding(),5=>pages.as_entire_binding(),
                6=>wgpu::BindingResource::TextureView(&self.output_view),7=>self.dilate.as_entire_binding(),
                11=>meta.as_entire_binding(),12=>solution.as_entire_binding(),16=>wgpu::BindingResource::TextureView(direct),
                17=>self.shared_blends.as_ref().expect("shared fill binding").as_entire_binding(),18=>work.ranges.as_entire_binding(),
                _=>unreachable!("packed GI binding"),
            }}).collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("GI packed bake"),layout:&pipeline.get_bind_group_layout(1),entries:&entries})
        };
        let empty=|pipeline:&wgpu::ComputePipeline|device.create_bind_group(&wgpu::BindGroupDescriptor{
            label:Some("GI packed empty"),layout:&pipeline.get_bind_group_layout(0),entries:&[],
        });
        let trace_scene=scene_group(&self.trace);
        let trace_group=group(&self.trace,&[0,1,2,5,11,12,16,18]);
        let resolve_groups=(preview_receivers!=0).then(||(empty(&work.resolve),group(&work.resolve,&[0,1,2,4,6,18])));
        let fill_bindings:&[u32]=if self.shared_blends.is_some(){&[0,1,2,4,6,7,17,18]}else{&[0,1,2,4,6,7,18]};
        let fill_groups=(preview_borders!=0).then(||(empty(&work.fill),group(&work.fill,fill_bindings)));
        let dispatch=|encoder:&mut wgpu::CommandEncoder,pipeline:&wgpu::ComputePipeline,g0:&wgpu::BindGroup,g1:&wgpu::BindGroup,count:u32| {
            let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("GI packed work"),timestamp_writes:None});
            pass.set_pipeline(pipeline);pass.set_bind_group(0,g0,&[]);pass.set_bind_group(1,g1,&[]);
            let [x,y]=workgroups(count);pass.dispatch_workgroups(x,y,1);
        };
        let params_bytes=std::mem::size_of::<Params>() as u64;
        let mut first=true;
        let mut first_preview_timing=false;
        for job in &work.jobs {
            if first_preview_timing && matches!(job.kind,PackedKind::Gather{..}) {
                timer(encoder,2,true);first_preview_timing=false;
            }
            encoder.copy_buffer_to_buffer(&upload,job.offset,&work.params,0,params_bytes);
            encoder.copy_buffer_to_buffer(&upload,job.offset+params_bytes,&work.ranges,0,u64::from(job.ranges)*8);
            match job.kind {
                PackedKind::Gather{preview}=>{
                    if first {timer(encoder,1,false);}
                    dispatch(encoder,&self.trace,&trace_scene,&trace_group,job.threads);
                    if first {timer(encoder,1,true);}
                    if preview {
                        let (g0,g1)=resolve_groups.as_ref().expect("packed resolve groups");
                        if first {timer(encoder,2,false);first_preview_timing=true;}
                        dispatch(encoder,&work.resolve,g0,g1,job.threads);
                    }
                    first=false;
                }
                PackedKind::Fill=>{
                    let (g0,g1)=fill_groups.as_ref().expect("packed fill groups");
                    dispatch(encoder,&work.fill,g0,g1,job.threads);
                }
            }
        }
        if first_preview_timing {timer(encoder,2,true);}
        crate::renderer::light_bench::gi_work(self.bench_run,"WORLD GI: BAKING",gather_dispatches,gather_receivers,0,0);
        if preview_dispatches!=0 {crate::renderer::light_bench::gi_work(self.bench_run,"WORLD GI: PREVIEW RESOLVE",preview_dispatches,preview_receivers,0,0);}
        self.report_samples(before_samples);
    }

    /// After the gather: the final full resolve in canonical order, then the
    /// probe volume.
    #[allow(clippy::too_many_arguments)]
    fn record_final(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        normal_bias:f32,trace_distance:f32,
        scene_group:&dyn Fn(&wgpu::ComputePipeline)->wgpu::BindGroup,pages:&wgpu::Buffer,
        ray_budget:u32,transport:Option<&super::transport::Transport>,direct:&wgpu::TextureView,timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)) {
        if self.final_cursor==self.count {
            self.record_probes(device, encoder, normal_bias, trace_distance, scene_group, pages, ray_budget, transport,direct,timer);
            return;
        }
        let segments=if transport.is_some(){2}else{self.bounces+1};
        let block=self.count.min((ray_budget/segments/self.rays_per_texel).max(1));
        let start=self.final_cursor;
        let window=(self.count-start).min(block*4);
        let border_start=self.border_sources.partition_point(|&i|i<start);
        let border_end=self.border_sources.partition_point(|&i|i<start+window);
        let border_count=(border_end-border_start) as u32;
        self.tick = self.tick.wrapping_add(1);
        let mut packed=self.packed;packed[3]=transport.map_or(0,|t|t.bindings().2);
        let params = Params {
            counts: [self.count, start, window, self.rays_per_texel],
            page: [self.size[0], self.size[1], self.page_count, self.tick],
            settings: [normal_bias, trace_distance, 0.0, 0.0],
            packed,borders:[border_start as u32,border_count,0,0],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RNM bake params"), contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = |pipeline: &wgpu::ComputePipeline, bindings: &[u32]| {
            let entries: Vec<_> = bindings.iter().map(|&binding| wgpu::BindGroupEntry { binding, resource: match binding {
                0 => uniform.as_entire_binding(), 1 => self.texels.as_entire_binding(), 2 => self.accum.as_entire_binding(),
                4 => self.texel_index.as_entire_binding(), 6 => wgpu::BindingResource::TextureView(&self.output_view),
                7 => self.dilate.as_entire_binding(), 17=>self.shared_blends.as_ref().expect("shared fill binding").as_entire_binding(),
                _ => unreachable!("final resolve binding"),
            }}).collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RNM bake"),
                layout: &pipeline.get_bind_group_layout(1), entries: &entries })
        };
        let [x, y] = workgroups(window);
        timer(encoder, 2, false);
        {
            let resolve = group(&self.resolve, &[0, 1, 2, 4, 6]);
            let fill_bindings:&[u32]=if self.shared_blends.is_some(){&[0,1,2,4,6,7,17]}else{&[0,1,2,4,6,7]};
            let fill = (border_count != 0).then(|| group(&self.fill, fill_bindings));
            // Auto layouts keep an empty group 0 for the entry points that
            // use only the bake group.
            let empty = |pipeline: &wgpu::ComputePipeline| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("RNM bake empty"), layout: &pipeline.get_bind_group_layout(0), entries: &[] });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RNM bake resolve"), timestamp_writes: None });
            pass.set_pipeline(&self.resolve);
            pass.set_bind_group(0, &empty(&self.resolve), &[]);
            pass.set_bind_group(1, &resolve, &[]);
            pass.dispatch_workgroups(x, y, 1);
            if let Some(fill) = &fill {
                let [fx, fy] = workgroups(border_count);
                pass.set_pipeline(&self.fill);
                pass.set_bind_group(0, &empty(&self.fill), &[]);
                pass.set_bind_group(1, fill, &[]);
                pass.dispatch_workgroups(fx, fy, 1);
            }
        }
        timer(encoder, 2, true);
        crate::renderer::light_bench::gi_work(self.bench_run,"WORLD GI: RESOLVE",1+u64::from(border_count!=0),u64::from(window),0,0);
        self.final_cursor+=window;
    }
    fn report_samples(&mut self,before_samples:u64) {
        let samples = self.samples();
        if self.bench_run!=0 {
            let first_tier=self.target.min(16u64.max(u64::from(self.rays_per_texel)));
            for tier in [first_tier,64,256,self.target] {
                if before_samples<tier && samples>=tier {crate::renderer::light_bench::gi_note(self.bench_run,||format!("scheduled_sample_tier={tier} wall_s={:.3} (CPU scheduling milestone, not GPU completion)",self.started.elapsed().as_secs_f64()));}
            }
        }
        for milestone in [256u64, 1024, 4096, self.target] {
            if samples >= milestone && self.reported < milestone {
                self.reported = milestone;
                rverbose!(1,"[RC] lightmap bake: {samples} samples per texel{}",
                    if milestone == self.target { " (world samples complete; final resolve and probes follow)" } else { "" });
            }
        }
    }

    /// One probe pass. Runs only after the lightmaps converge; probe paths
    /// use the same explicit transport as the lightmap gather.
    #[allow(clippy::too_many_arguments)]
    fn record_probes(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        normal_bias: f32, trace_distance: f32,
        scene_group: &dyn Fn(&wgpu::ComputePipeline) -> wgpu::BindGroup, pages: &wgpu::Buffer,
        ray_budget:u32, transport:Option<&super::transport::Transport>,direct:&wgpu::TextureView,timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) {
        let (meta,work,slot)=transport.map_or((&self.transport_dummy,&self.transport_dummy,0),|t|t.bindings());
        let Some(probes) = &mut self.probes else { return };
        if Self::probe_samples(probes) >= self.target { return; }
        let remaining = u64::from(probes.count)*self.target/u64::from(PROBE_RAYS)-probes.cursor;
        let window = probes.count.min((ray_budget/(if transport.is_some(){2}else{self.bounces+1})/PROBE_RAYS).max(1)).min(remaining.min(u64::from(u32::MAX)) as u32);
        let start = (probes.cursor % u64::from(probes.count)) as u32;
        let window=window.min(probes.count-start);
        self.tick = self.tick.wrapping_add(1);
        // The probe lattice size rides in settings.zw as bits.
        let params = Params {
            counts: [probes.count, start, window, PROBE_RAYS],
            page: [self.size[0], self.size[1], self.page_count, (probes.cursor/u64::from(probes.count)) as u32],
            settings: [normal_bias, trace_distance, f32::from_bits(probes.bounds[0]), f32::from_bits(probes.bounds[1])],
            packed:[0,0,0,slot],borders:[0;4],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RNM probe params"), contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM,
        });
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: pages.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 8, resource: probes.points.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 9, resource: probes.accum.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&probes.view) },
            wgpu::BindGroupEntry { binding:11,resource:meta.as_entire_binding() },
            wgpu::BindGroupEntry { binding:12,resource:work.as_entire_binding() },
            wgpu::BindGroupEntry { binding:16,resource:wgpu::BindingResource::TextureView(direct) },
        ];
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RNM probes"),
            layout: &probes.trace.get_bind_group_layout(1), entries: &entries });
        let g = window.div_ceil(64);
        let x = g.min(65535);
        timer(encoder, 3, false);
        {
            let scene = scene_group(&probes.trace);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RNM probe trace"), timestamp_writes: None });
            pass.set_pipeline(&probes.trace);
            pass.set_bind_group(0, &scene, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.dispatch_workgroups(x, g.div_ceil(x), 1);
        }
        timer(encoder, 3, true);
        crate::renderer::light_bench::gi_work(self.bench_run,"WORLD GI: PROBES",1,u64::from(window),0,0);
        probes.cursor += u64::from(window);
        let samples = Self::probe_samples(probes);
        for milestone in [256, 1024, self.target] {
            if samples >= milestone && probes.reported < milestone {
                probes.reported = milestone;
                rverbose!(1,"[RC] probe volume: {samples} samples per probe{}",
                    if milestone == self.target { " (converged, tracing stopped)" }
                    else { "" });
            }
        }
    }
}

#[cfg(test)]
mod progressive_tests {
    use super::*;
    #[test]
    fn packed_rounds_keep_each_receiver_unique_and_exact() {
        let texels:Vec<[f32;8]>=(0..137u32).map(|i| {
            // Deliberately many small tiles, with reverse world-space order.
            [(137-i) as f32*128.0,0.0,0.0,0.0,0.0,1.0,0.0,f32::from_bits(i*11)]
        }).collect();
        for requested in [4,8,16,32,64,128] {
            for target in [64,80,144,1024] {
                let rays=weighted_ray_window(requested,target);
                let mut tiles=WorkTiles::new(&texels,target,[0.0;3],rays);
                let count=texels.len() as u32;
                let mut cursor=0u64;let mut samples=vec![0u64;texels.len()];let mut ranges=Vec::new();
                while cursor<u64::from(count)*target/u64::from(rays) {
                    tiles.update([(cursor%7) as f32*1024.0,0.0,0.0]);
                    let block=(cursor%23+1) as u32;
                    let (taken,_)=tiles.packed_window(block,cursor,count,&mut ranges);
                    let mut ids:Vec<u32>=ranges.iter().flat_map(|r|r[0]..r[0]+r[1]).collect();
                    assert!(taken!=0 && ids.len()==taken as usize && taken<=block);
                    ids.sort_unstable();ids.dedup();assert_eq!(ids.len(),taken as usize);
                    for &i in &ids {samples[i as usize]+=u64::from(rays);}
                    cursor+=u64::from(taken);
                }
                assert!(samples.iter().all(|&n|n==target));
            }
        }
        let mut borders=Vec::new();
        packed_borders(&[[5,2],[1,1]],&[0,1,1,2,5,5,6,7],&mut borders);
        assert_eq!(borders.iter().flat_map(|r|r[0]..r[0]+r[1]).collect::<Vec<_>>(),vec![4,5,6,1,2]);
    }
}
