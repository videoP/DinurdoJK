//! Lightmap-space GI bake with Source radiosity normal mapping (r_rcMethod 2).
//! See rnm_bake.wgsl for the reference mapping (Source vrad bump lightmaps).
//!
//! One thread per lightmap texel traces independent diffuse paths per
//! frame and keeps running sums, so there are no atomics; a rotating window
//! bounds the rays per frame and tracing stops at the selected sample target. The output
//! is one rgba16float array, four layers per lightmap page (flat irradiance,
//! then the three basis irradiances), bound per page in the world shader's
//! slot 34 (WorldGpu::rnm_lightmaps) while the bake is the active RC method.
//!
//! Once the lightmaps converge, ambient-cube probes on the BSP lightgrid
//! lattice are baked with the same explicit path transport (Source vrad leaf_ambient_lighting.cpp
//! ComputeAmbientFromSphericalSamples) into the Bevy irradiance-volume atlas
//! layout that dynamic models sample (ModelRenderer::install_baked_irradiance_volume).
use crate::renderer::{GpuImage, StaticAoLightmapTriangle};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

const NONE: u32 = u32::MAX;
/// Rays per texel per pass and the per-frame ray budget.
const RAYS_PER_TEXEL: u32 = 4;
/// Samples per texel after which tracing stops (the result stays bound).
const LAYERS: u32 = 4;
/// Probe rays per pass, the probe ray budget per frame, and the samples per
/// probe after which probe tracing stops. Source traces 162 fixed directions
/// (NUMVERTEXNORMALS) with cone supersampling; random sphere directions need
/// more for the same noise level.
const PROBE_RAYS: u32 = 16;
/// Probe samples before the volume replaces the lightgrid volume on models.
const PROBE_BIND: u64 = 256;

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
    info: wgpu::Buffer,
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

/// Atlas tiles can contain distant charts: use the nearest covered receiver
/// rather than the UV tile centre as the priority. Stable old indices break ties.
const PRIORITY_TILE: u32 = 32;
fn prioritize_receivers(texels: &mut Vec<[f32;8]>, index: &mut [u32], dilate: &mut [[u32;4]], size:[u32;2], pages:u32, camera:[f32;3]) {
    let nx = size[0].div_ceil(PRIORITY_TILE);
    let ny = size[1].div_ceil(PRIORITY_TILE);
    let count = (nx as usize)*(ny as usize)*(pages as usize);
    let mut tiles: Vec<(f32,Vec<u32>)> = (0..count).map(|_|(f32::INFINITY,Vec::new())).collect();
    let camera = glam::Vec3::from_array(camera);
    for (i,t) in texels.iter().enumerate() {
        let xy=t[7].to_bits();
        let tile=((t[3].to_bits()&255)*ny + (xy>>16)/PRIORITY_TILE)*nx + (xy&65535)/PRIORITY_TILE;
        let d=glam::Vec3::new(t[0],t[1],t[2]).distance_squared(camera);
        let entry=&mut tiles[tile as usize];
        entry.0=entry.0.min(d); entry.1.push(i as u32);
    }
    let mut order:Vec<usize>=(0..count).filter(|&i|!tiles[i].1.is_empty()).collect();
    order.sort_unstable_by(|&a,&b|tiles[a].0.total_cmp(&tiles[b].0).then(a.cmp(&b)));
    let mut remap=vec![0u32;texels.len()];
    let mut sorted=Vec::with_capacity(texels.len());
    for t in order { for &old in &tiles[t].1 {
        remap[old as usize]=sorted.len() as u32; sorted.push(texels[old as usize]);
    }}
    *texels=sorted;
    for i in index { if *i!=NONE { *i=remap[*i as usize]; } }
    for d in dilate {d[2]=remap[d[2] as usize];}
}

/// A first, low-sample pass across nearby-first batches gives an early preview.
/// The second pass converges each batch, with no discarded or duplicated rays.
fn progressive_window(cursor:u64,count:u32,block:u32,target:u64)->(u32,u32) {
    let first=target.min(16)/u64::from(RAYS_PER_TEXEL);
    let initial=u64::from(count)*first;
    let (offset,passes)=if cursor<initial {(cursor,first)} else {(cursor-initial,(target/u64::from(RAYS_PER_TEXEL))-first)};
    debug_assert!(passes>0);
    // Stable logical groups: budget changes may split a pass, but cannot
    // redefine the cursor's meaning or skip/repeat samples. The groups retain
    // the camera-prioritized order of the receiver buffer.
    const GROUP:u64=65_536;
    let group_start=(offset/(GROUP*passes))*GROUP;
    let group_len=GROUP.min(u64::from(count)-group_start);
    let within=(offset-group_start*passes)%group_len;
    ((group_start+within) as u32,block.min((group_len-within) as u32))
}


/// Receiver geometry is independent of the light sources and sample budget.
/// Store canonical (not camera-sorted) records and border mappings; the dense
/// lookup table is reconstructed from the packed coordinates on each load.
const GEOMETRY_MAGIC: &[u8;8] = b"DJKGEO01";
const GEOMETRY_MAX_BYTES: u64 = 512 * 1024 * 1024;
type ReceiverGeometry = (Vec<[f32;8]>, Vec<u32>, Vec<[u32;4]>, usize);

/// Cached packed charts: AO's tiled receiver rasterization, with explicit
/// chart IDs for neighbour repair. Only the compact records, dense u32
/// address table and sparse gutter/invalid targets survive tile processing.
fn build_chart_receivers(source: BakeSource, size:[u32;2]) -> Result<ReceiverGeometry,String> {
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
        if let Some(t)=target {repair.push((x|(y<<16),owner,t));}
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

pub(in crate::renderer) struct RnmBake {
    id: u64,
    texels: wgpu::Buffer,
    accum: wgpu::Buffer,
    flat: wgpu::Buffer,
    texel_index: wgpu::Buffer,
    dilate: wgpu::Buffer,
    border_sources: Vec<u32>,
    packed: [u32;4],
    final_cursor: u32,
    output_view: wgpu::TextureView,
    pages: Vec<GpuImage>,
    count: u32,
    target: u64,
    bounces: u32,
    size: [u32;2],
    page_count: u32,
    /// Texel passes done since the last reset.
    cursor: u64,
    tick: u32,
    /// Source parameters the accumulation was made with; a change restarts it.
    inputs: Option<[u32;21]>,
    reported: u64,
    trace: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
    probes: Option<Probes>,
}

impl RnmBake {
    pub(in crate::renderer) fn new(device: &wgpu::Device, source: BakeSource) -> Result<Self, String> {
        let size = crate::renderer::lighting::cached_world_layout::extent(source.triangles, source.sizes, crate::renderer::cached_world_texel(), &device.limits());
        Self::new_at(device,source,size,crate::renderer::world_gi_samples(),crate::renderer::world_gi_bounces(),None,[0.0;3],None)
    }
    pub(super) fn new_at(device: &wgpu::Device, source: BakeSource, size: [u32;2], target_samples:u32,bounces:u32,packed:Option<([u32;2],u32)>,camera:[f32;3],geometry_cache:Option<&std::path::Path>) -> Result<Self,String> {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let page_count = u32::try_from(source.sizes.len()).map_err(|_| "lightmap bake: page count overflow")?;
        if page_count == 0 { return Err("lightmap bake: this map has no lightmap pages".into()); }
        let limits = device.limits();
        if size[0] > limits.max_texture_dimension_2d || size[1] > limits.max_texture_dimension_2d || size[0] > 0xffff || size[1] > 0xffff
            || u64::from(page_count) * u64::from(LAYERS) > u64::from(limits.max_texture_array_layers)
            || page_count > 0x100 {
            return Err(format!("lightmap bake: {page_count} pages of {}x{} exceed texture limits (increase r_cachedWorldTexel)", size[0], size[1]));
        }
        let max_binding=u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        let cached=geometry_cache.and_then(|path|match load_receiver_geometry(path,size,page_count,max_binding){
            Ok(data)=>{eprintln!("[WorldGI] receiver geometry cache hit: {}",path.display());Some(data)},
            Err(e)=>{eprintln!("[WorldGI] receiver geometry cache miss: {e}");None}
        });
        let (mut texels,mut texel_index,mut dilate,occluded)=if let Some(data)=cached {data}else if packed.is_some() && page_count==1 {
            let (texels,index,dilate,occluded)=build_chart_receivers(source,size)?;
            if let Some(path)=geometry_cache {
                if texels.len() as u64*32+dilate.len() as u64*16<=GEOMETRY_MAX_BYTES {
                    let path=path.to_owned();let records=texels.clone();let borders=dilate.clone();
                    std::thread::spawn(move||match save_receiver_geometry(&path,size,page_count,&records,&borders,occluded){
                        Ok(())=>eprintln!("[WorldGI] receiver geometry cache saved: {}",path.display()),
                        Err(e)=>eprintln!("[WorldGI] receiver geometry cache write failed: {e}"),
                    });
                }
            }
            (texels,index,dilate,occluded)
        }else{
        let sizes = vec![size; source.sizes.len()];
        let samples = crate::renderer::static_ao::bvh::rasterize_lightmap_texels(source.triangles, &sizes, 1);
        // Uncovered luxels within reach of a triangle get the clamp-to-edge
        // point on the NEAREST triangle in UV space: the surface whose bilinear
        // footprint reads them (q3map2 keeps such partial luxels in the
        // surface's own lightmap block; the atlas has no gutters beyond it).
        let (band, _) = crate::renderer::static_ao::bvh::rasterize_lightmap_band(source.triangles, &sizes, 1.5);
        let plane = size[0] as usize * size[1] as usize;
        let mut texels = Vec::<[f32;8]>::new();
        let mut texel_index = vec![NONE; plane * source.sizes.len()];
        let mut occluded = 0usize;
        for (page, page_samples) in samples.iter().enumerate() {
            for (pixel, sample) in page_samples.iter().enumerate() {
                let Some(sample) = sample else { continue };
                let n = glam::Vec3::from_array(sample.normal);
                if !n.is_finite() || n.length_squared() < 0.25 || !sample.position.iter().all(|v| v.is_finite()) { continue; }
                let n = n.normalize();
                let Some(p) = place_luxel(source.visibility, glam::Vec3::from_array(sample.position), n) else {
                    occluded += 1;
                    continue;
                };
                let (x, y) = ((pixel % size[0] as usize) as u32, (pixel / size[0] as usize) as u32);
                texel_index[page * plane + pixel] = u32::try_from(texels.len()).map_err(|_| "lightmap bake: texel overflow")?;
                let p = p.to_array();
                texels.push([p[0], p[1], p[2], f32::from_bits(page as u32), n.x, n.y, n.z, f32::from_bits(x | (y << 16))]);
            }
        }
        let count = u32::try_from(texels.len()).map_err(|_| "lightmap bake: texel overflow")?;
        if count == 0 { return Err("lightmap bake: no lightmap texels".into()); }
        let width = size[0] as i32;
        let height = size[1] as i32;
        let covered = |texel_index: &[u32], page: usize, x: i32, y: i32| -> Option<usize> {
            if x < 0 || y < 0 || x >= width || y >= height { return None; }
            let src = texel_index[page * plane + y as usize * size[0] as usize + x as usize];
            (src != NONE).then_some(src as usize)
        };
        let point = |t: &[f32;8]| (glam::Vec3::new(t[0], t[1], t[2]), glam::Vec3::new(t[4], t[5], t[6]));
        // Same-surface 3x3 neighbours (bit (dy+1)*3+(dx+1), stored above the
        // page byte). Charts that merely touch in the atlas are unrelated
        // surfaces, and one draw batch can hold many of them, so the test is
        // geometric: agreeing normals and a world distance within a few luxel
        // spacings (the nearest axis neighbour's distance).
        let masks: Vec<u32> = texels.iter().map(|t| {
            let page = t[3].to_bits() as usize;
            let (x, y) = ((t[7].to_bits() & 0xffff) as i32, (t[7].to_bits() >> 16) as i32);
            let (p, n) = point(t);
            let near = |dx: i32, dy: i32| covered(&texel_index, page, x + dx, y + dy)
                .map(|j| point(&texels[j])).filter(|&(_, nj)| nj.dot(n) > 0.5).map(|(pj, _)| pj.distance(p));
            let spacing = [(1,0),(-1,0),(0,1),(0,-1)].iter().filter_map(|&(dx, dy)| near(dx, dy))
                .filter(|&d| d > 1.0e-3).fold(f32::INFINITY, f32::min);
            let mut mask = 0u32;
            if spacing.is_finite() {
                for dy in -1..=1 { for dx in -1..=1 {
                    if (dx, dy) != (0, 0) && near(dx, dy).is_some_and(|d| d <= 3.0 * spacing) {
                        mask |= 1 << ((dy + 1) * 3 + (dx + 1));
                    }
                }}
            }
            mask
        }).collect();
        for (t, mask) in texels.iter_mut().zip(&masks) {
            t[3] = f32::from_bits(t[3].to_bits() | (mask << 8));
        }
        // One border ring: a bilinear tap just outside a chart reads the
        // covered neighbour nearest (in world space, same facing) to the
        // border luxel's clamp-to-edge point on its own surface.
        let mut dilate = Vec::<[u32;4]>::new();
        for page in 0..source.sizes.len() {
            for y in 0..height { for x in 0..width {
                let pixel = y as usize * size[0] as usize + x as usize;
                if texel_index[page * plane + pixel] != NONE { continue; }
                let Some(target) = band[page][pixel] else { continue };
                let (tp, tn) = (glam::Vec3::from_array(target.position), glam::Vec3::from_array(target.normal));
                let found = [(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,1),(1,-1),(-1,-1)].iter().filter_map(|&(dx, dy)| {
                    let src = covered(&texel_index, page, x + dx, y + dy)?;
                    // Only covered texels, never another border texel.
                    let (sp, sn) = point(&texels[src]);
                    (texels[src][7].to_bits() == ((x + dx) as u32 | (((y + dy) as u32) << 16)) && sn.dot(tn) > 0.5)
                        .then(|| (sp.distance(tp), src))
                }).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, src)) = found { dilate.push([page as u32, x as u32 | ((y as u32) << 16), src as u32, 0]); }
            }}
        }
        for d in &dilate {
            let (x, y) = ((d[1] & 0xffff) as usize, (d[1] >> 16) as usize);
            texel_index[d[0] as usize * plane + y * size[0] as usize + x] = d[2];
        }
        if let Some(path)=geometry_cache {
            if texels.len() as u64*32+dilate.len() as u64*16<=GEOMETRY_MAX_BYTES {
                let path=path.to_owned();let records=texels.clone();let borders=dilate.clone();
                std::thread::spawn(move||match save_receiver_geometry(&path,size,page_count,&records,&borders,occluded){
                    Ok(())=>eprintln!("[WorldGI] receiver geometry cache saved: {}",path.display()),
                    Err(e)=>eprintln!("[WorldGI] receiver geometry cache write failed: {e}"),
                });
            }
        }
        (texels,texel_index,dilate,occluded)
        };
        let count=u32::try_from(texels.len()).map_err(|_|"lightmap bake: texel overflow")?;
        if packed.is_some() { prioritize_receivers(&mut texels,&mut texel_index,&mut dilate,size,page_count,camera); }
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
        if [u64::from(count)*64, texel_index.len() as u64*4, dilate.len() as u64*16].into_iter().any(|n| n>max_binding) {
            return Err("World GI temporary buffers exceed device limit; increase r_cachedWorldTexel".into());
        }
        let texels_buffer = init("RNM bake texels", bytemuck::cast_slice(&texels));
        let texel_index = init("RNM bake texel index", bytemuck::cast_slice(&texel_index));
        let dilate_buffer = init("RNM bake chart borders", bytemuck::cast_slice(&dilate));
        let accum = zeroed("RNM bake sums", u64::from(count) * 64);
        let flat = zeroed("RNM bake flat irradiance", u64::from(count) * 16);
        let (output_size,packed_layout)=packed.map_or(([size[0],size[1],page_count*LAYERS],[0;4]),|(extent,cols)|
            ([extent[0],extent[1],1],[cols,size[0].div_ceil(128)*128,size[1].div_ceil(128)*128,0]));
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
        let pages = (0..if packed.is_some(){1}else{page_count}).map(|page| {
            let view = output.create_view(&wgpu::TextureViewDescriptor {
                label: Some("RNM baked lightmap page"), dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_array_layer: if packed.is_some(){0}else{page * LAYERS}, array_layer_count: Some(if packed.is_some(){1}else{LAYERS}), ..Default::default()
            });
            GpuImage::new(output.clone(), view)
        }).collect();
        let module = super::trace::bake_module(device)?;
        let probes = source.grid.filter(|(_, _, b)| b.iter().all(|&n| n > 0)).and_then(|(origin, cell, bounds)| {
            let atlas = [bounds[0], bounds[1].checked_mul(2)?, bounds[2].checked_mul(3)?];
            let limit = device.limits().max_texture_dimension_3d;
            if atlas.iter().any(|&n| n > limit) {
                eprintln!("[RC] probe volume: lightgrid {}x{}x{} exceeds 3D texture limits; models keep the lightgrid", bounds[0], bounds[1], bounds[2]);
                return None;
            }
            let (points, nudged) = place_probes(source.visibility, origin, cell, bounds);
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
            let count = u32::try_from(gpu.len()).ok()?;
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("RNM baked probe volume"),
                size: wgpu::Extent3d { width: atlas[0], height: atlas[1], depth_or_array_layers: atlas[2] },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC, view_formats: &[],
            });
            let info = crate::renderer::lighting::upload::irradiance_volume_uniform(origin, cell, bounds, 1.0);
            let probes = Probes {
                points: init("RNM probe points", bytemuck::cast_slice(&gpu)),
                accum: zeroed("RNM probe face sums", u64::from(count) * 6 * 16),
                view: texture.create_view(&Default::default()),
                texture,
                info: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("RNM probe volume uniform"), contents: bytemuck::bytes_of(&info), usage: wgpu::BufferUsages::UNIFORM }),
                count, bounds, cursor: 0, reported: 0,
                trace: super::pipeline(device, &module, "probe_trace"),
            };
            eprintln!("[RC] probe volume: {count} lightgrid probes ({}x{}x{}), {nudged} nudged out of solid, {filled} copied from a neighbour, {unlit} unlit",
                bounds[0], bounds[1], bounds[2]);
            Some(probes)
        });
        let bytes = texels_buffer.size() + texel_index.size() + dilate_buffer.size() + accum.size() + flat.size()
            + u64::from(output_size[0]) * u64::from(output_size[1]) * u64::from(output_size[2]) * 8;
        eprintln!("[RC] lightmap bake: {count} texels on {page_count} pages of {}x{}, {} border texels, {occluded} occluded luxels{}, {:.1} MiB",
            size[0], size[1], dilate_count, if source.visibility.is_none() { " (no BSP visibility: solid test skipped)" } else { "" },
            bytes as f64 / (1024.0 * 1024.0));
        Ok(Self {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            texels: texels_buffer, accum, flat, texel_index, dilate: dilate_buffer, border_sources, packed:packed_layout, final_cursor:0, output_view, pages,
            count, target:u64::from(target_samples.div_ceil(PROBE_RAYS)*PROBE_RAYS), bounces, size, page_count, cursor: 0, tick: 0, inputs: None, reported: 0,
            trace: super::pipeline(device, &module, "bake_trace"),
            resolve: super::pipeline(device, &module, "bake_resolve"),
            fill: super::pipeline(device, &module, "bake_fill_borders"),
            probes,
        })
    }

    fn probe_samples(probes: &Probes) -> u64 { probes.cursor * u64::from(PROBE_RAYS) / u64::from(probes.count.max(1)) }

    pub(super) fn bounces(&self)->u32 {self.bounces}
    pub(super) fn preview_image(&self)->(u64,&GpuImage) {(self.id,&self.pages[0])}
    pub(super) fn progress(&self)->(u32,&'static str) {
        let texels=u64::from(self.count);
        let probe_count=self.probes.as_ref().map_or(0,|p|u64::from(p.count));
        let total=(texels+probe_count)*self.target+texels;
        let done=self.cursor*u64::from(RAYS_PER_TEXEL)+u64::from(self.final_cursor)
            +self.probes.as_ref().map_or(0,|p|p.cursor*u64::from(PROBE_RAYS));
        let stage=if self.samples()<16 {"WORLD GI: PREVIEW"} else if self.samples()<self.target {"WORLD GI: BAKING"}
            else if self.final_cursor<self.count {"WORLD GI: RESOLVE"} else {"WORLD GI: PROBES"};
        (((done*1000/total.max(1)).min(994)) as u32,stage)
    }

    fn probes_done(&self) -> bool {
        self.probes.as_ref().is_none_or(|probes| Self::probe_samples(probes) >= self.target)
    }

    /// The model probe volume (identity, atlas view, Bevy volume uniform)
    /// once it has enough samples to replace the lightgrid volume.
    pub(in crate::renderer) fn probe_volume(&self) -> Option<(u64, &wgpu::TextureView, &wgpu::Buffer)> {
        let probes = self.probes.as_ref()?;
        (Self::probe_samples(probes) >= PROBE_BIND).then_some((self.id, &probes.view, &probes.info))
    }

    /// Identity and per-page views for WorldGpu::rnm_lightmaps.
    pub(in crate::renderer) fn pages(&self) -> (u64, &[GpuImage]) { (self.id, &self.pages) }

    pub(super) fn world_texture(&self)->&wgpu::Texture { &self.pages[0]._texture }
    pub(super) fn probe_texture(&self)->Option<&wgpu::Texture> {self.probes.as_ref().map(|p|&p.texture)}
    fn samples(&self) -> u64 { self.cursor * u64::from(RAYS_PER_TEXEL) / u64::from(self.count) }

    /// Converged for the last light sources. A sky view is only needed while
    /// tracing; if the sources changed, record() restarts on the next frame.
    pub(in crate::renderer) fn converged_hint(&self) -> bool {
        self.inputs.is_some() && self.samples() >= self.target && self.final_cursor == self.count && self.probes_done()
    }

    /// Converged for these light sources: nothing to record this frame.
    pub(in crate::renderer) fn converged(&self, inputs: &[u32;21]) -> bool {
        self.inputs.as_ref() == Some(inputs) && self.samples() >= self.target && self.final_cursor == self.count && self.probes_done()
    }

    /// One progressive bake step. `inputs` identifies the light sources; a
    /// change discards the accumulation. `scene_group` binds trace.wgsl's
    /// group 0 for the tracing pipeline.
    pub(in crate::renderer) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        inputs: [u32;21], normal_bias: f32, trace_distance: f32,
        scene_group: &dyn Fn(&wgpu::ComputePipeline) -> wgpu::BindGroup, pages: &wgpu::Buffer,
        ray_budget:u32, segment_cost:u32, timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) {
        if ray_budget==0 {return;}
        // Bound estimated ray queries even in unpaced/minimized mode.
        let cost = segment_cost.max(1);
        let mut remaining=(ray_budget.min(524_288)/cost).max(1);
        let dispatch_limit=(131_072/cost).max(1);
        // Bound individual dispatches and consume the allowance across logical
        // groups. Only the first batch owns the existing profiler timestamp pair.
        let mut first=true;
        for _ in 0..16 {
            let before=if self.inputs==Some(inputs){self.cursor}else{0};
            let allowance=remaining.min(dispatch_limit);
            let mut no_timer=|_:&mut wgpu::CommandEncoder,_:u8,_:bool|{};
            let batch_timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)=if first {&mut *timer}else{&mut no_timer};
            self.record_one(device,encoder,inputs,normal_bias,trace_distance,scene_group,pages,allowance,batch_timer);
            first=false;
            let delta=self.cursor.saturating_sub(before);
            if delta==0 || self.samples()>=self.target {break;}
            let spent=delta.saturating_mul(u64::from((self.bounces+1)*RAYS_PER_TEXEL));
            remaining=remaining.saturating_sub(spent.min(u64::from(u32::MAX)) as u32);
            if remaining<(self.bounces+1)*RAYS_PER_TEXEL {break;}
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn record_one(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        inputs:[u32;21],normal_bias:f32,trace_distance:f32,
        scene_group:&dyn Fn(&wgpu::ComputePipeline)->wgpu::BindGroup,pages:&wgpu::Buffer,
        ray_budget:u32,timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)) {
        if self.inputs != Some(inputs) {
            if self.inputs.is_some() { eprintln!("[RC] lightmap bake: light sources changed, restarting"); }
            encoder.clear_buffer(&self.accum, 0, None);
            encoder.clear_buffer(&self.flat, 0, None);
            if let Some(probes) = &mut self.probes {
                encoder.clear_buffer(&probes.accum, 0, None);
                probes.cursor = 0;
                probes.reported = 0;
            }
            self.inputs = Some(inputs);
            self.cursor = 0;
            self.final_cursor = 0;
            self.reported = 0;
        }
        let resolving=self.samples()>=self.target;
        if resolving && self.final_cursor==self.count {
            self.record_probes(device, encoder, normal_bias, trace_distance, scene_group, pages, ray_budget, timer);
            return;
        }
        let block=self.count.min((ray_budget/(self.bounces+1)/RAYS_PER_TEXEL).max(1));
        let (start,window)=if resolving {
            (self.final_cursor,(self.count-self.final_cursor).min(block*4))
        }else{
            progressive_window(self.cursor,self.count,block,self.target)
        };
        let border_start=self.border_sources.partition_point(|&i|i<start);
        let border_end=self.border_sources.partition_point(|&i|i<start+window);
        let border_count=(border_end-border_start) as u32;
        self.tick = self.tick.wrapping_add(1);
        let params = Params {
            counts: [self.count, start, window, RAYS_PER_TEXEL],
            page: [self.size[0], self.size[1], self.page_count, self.tick],
            settings: [normal_bias, trace_distance, 0.0, 0.0],
            packed:self.packed,borders:[border_start as u32,border_count,0,0],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RNM bake params"), contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = |pipeline: &wgpu::ComputePipeline, bindings: &[u32]| {
            let entries: Vec<_> = bindings.iter().map(|&binding| wgpu::BindGroupEntry { binding, resource: match binding {
                0 => uniform.as_entire_binding(), 1 => self.texels.as_entire_binding(), 2 => self.accum.as_entire_binding(),
                3 => self.flat.as_entire_binding(), 4 => self.texel_index.as_entire_binding(), 5 => pages.as_entire_binding(),
                6 => wgpu::BindingResource::TextureView(&self.output_view), _ => self.dilate.as_entire_binding(),
            }}).collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RNM bake"),
                layout: &pipeline.get_bind_group_layout(1), entries: &entries })
        };
        let workgroups = |n: u32| { let g = n.div_ceil(64); let x = g.min(65535); [x, g.div_ceil(x), 1] };
        let [x, y, _] = workgroups(window);
        if !resolving {
        timer(encoder, 1, false);
        {
            let scene = scene_group(&self.trace);
            let bake = group(&self.trace, &[0, 1, 2, 3, 4, 5]);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RNM bake trace"), timestamp_writes: None });
            pass.set_pipeline(&self.trace);
            pass.set_bind_group(0, &scene, &[]);
            pass.set_bind_group(1, &bake, &[]);
            pass.dispatch_workgroups(x, y, 1);
        }
        timer(encoder, 1, true);
        }
        timer(encoder, 2, false);
        {
            let resolve = group(&self.resolve, &[0, 1, 2, 3, 4, 6]);
            let fill = (border_count != 0).then(|| group(&self.fill, &[0, 1, 2, 4, 6, 7]));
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
                let [fx, fy, _] = workgroups(border_count);
                pass.set_pipeline(&self.fill);
                pass.set_bind_group(0, &empty(&self.fill), &[]);
                pass.set_bind_group(1, fill, &[]);
                pass.dispatch_workgroups(fx, fy, 1);
            }
        }
        timer(encoder, 2, true);
        if resolving { self.final_cursor+=window; return; }
        self.cursor += u64::from(window);
        let samples = self.samples();
        for milestone in [256u64, 1024, 4096, self.target] {
            if samples >= milestone && self.reported < milestone {
                self.reported = milestone;
                eprintln!("[RC] lightmap bake: {samples} samples per texel{}",
                    if milestone == self.target { " (world samples complete; final resolve and probes follow)" } else { "" });
            }
        }
    }

    /// One probe pass. Runs only after the lightmaps converge: probe rays
    /// read the converged flat irradiance at their hits (multi-bounce).
    #[allow(clippy::too_many_arguments)]
    fn record_probes(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        normal_bias: f32, trace_distance: f32,
        scene_group: &dyn Fn(&wgpu::ComputePipeline) -> wgpu::BindGroup, pages: &wgpu::Buffer,
        ray_budget:u32, timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) {
        let Some(probes) = &mut self.probes else { return };
        if Self::probe_samples(probes) >= self.target { return; }
        let remaining = u64::from(probes.count)*self.target/u64::from(PROBE_RAYS)-probes.cursor;
        let window = probes.count.min((ray_budget/(self.bounces+1)/PROBE_RAYS).max(1)).min(remaining.min(u64::from(u32::MAX)) as u32);
        let start = (probes.cursor % u64::from(probes.count)) as u32;
        let window=window.min(probes.count-start);
        self.tick = self.tick.wrapping_add(1);
        // page keeps the lightmap layout (secondary_irradiance reads it); the
        // probe lattice size rides in settings.zw as bits.
        let params = Params {
            counts: [probes.count, start, window, PROBE_RAYS],
            page: [self.size[0], self.size[1], self.page_count, (probes.cursor/u64::from(probes.count)) as u32],
            settings: [normal_bias, trace_distance, f32::from_bits(probes.bounds[0]), f32::from_bits(probes.bounds[1])],
            packed:[0;4],borders:[0;4],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RNM probe params"), contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM,
        });
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: self.flat.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: self.texel_index.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: pages.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 8, resource: probes.points.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 9, resource: probes.accum.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&probes.view) },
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
        probes.cursor += u64::from(window);
        let samples = Self::probe_samples(probes);
        for milestone in [PROBE_BIND, 1024, self.target] {
            if samples >= milestone && probes.reported < milestone {
                probes.reported = milestone;
                eprintln!("[RC] probe volume: {samples} samples per probe{}",
                    if milestone == self.target { " (converged, tracing stopped)" }
                    else if milestone == PROBE_BIND { " (bound for models)" } else { "" });
            }
        }
    }
}

#[cfg(test)]
mod progressive_tests {
    use super::*;
    #[test]
    fn each_receiver_gets_target_samples() {
        for (count,block,target) in [(13,5,64),(10,5,16),(3,3,128),(17,4,80),(65_539,1234,64)] {
            let mut cursor=0; let mut samples=vec![0u64;count as usize];
            while cursor<u64::from(count)*target/u64::from(RAYS_PER_TEXEL) {
                let dynamic_block=1+(block-1).max(1).min((cursor%u64::from(block.max(2))) as u32);
                let (start,window)=progressive_window(cursor,count,dynamic_block,target);
                assert!(window>0 && start+window<=count);
                for i in start..start+window {samples[i as usize]+=u64::from(RAYS_PER_TEXEL);}
                cursor+=u64::from(window);
            }
            assert!(samples.iter().all(|&v|v==target));
        }
    }
}
