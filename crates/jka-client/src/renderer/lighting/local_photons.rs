//! Experimental bounded first-hit photon density estimator for static fixtures.
//! Photons carry scalar power for one fixture; the caller accumulates its exact
//! RGB color. No per-frame work, no indirect bounce energy in the direct map.
use super::{LocalReceiverIndex, StaticAoTexelSample, Vec3, scene};
use super::super::lightmap_local as local;
use rayon::prelude::*;
use std::{collections::HashMap, f32::consts::PI, sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering}};

pub(super) struct Hit {
    pub position: Vec3,
    pub normal: Vec3,
    pub transmission: f32,
    pub patch: u32,
}
#[derive(Clone, Copy)]
struct Photon { position: Vec3, normal: Vec3, incoming: Vec3, power: f32, patch: u32 }
#[derive(Default)]
struct Bin { seen: u32, photons: Vec<Photon> }
const BIN_CAP: usize=128;

/// 1 current, 4 original, 5 balanced, 6 dense, 7 GPU original.
pub(super) fn is_photon(method:u8)->bool { matches!(method,1|4|5|6|7) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Model { Current, Original, Balanced, Dense }
impl Model {
    pub(super) fn from_method(method:u8)->Self {
        match method {4|7=>Self::Original,5=>Self::Balanced,6=>Self::Dense,_=>Self::Current}
    }
    fn cap(self)->usize { if self==Self::Dense {512}else{BIN_CAP} }
    fn count(self,base:u32)->u32 {if self==Self::Dense {base*2}else{base}}
}

fn hash(mut x:u32)->u32 { x^=x>>16; x=x.wrapping_mul(0x7feb352d); x^=x>>15; x=x.wrapping_mul(0x846ca68b); x^(x>>16) }
fn sample(i:u32,dim:u32)->f32 { ((hash(i.wrapping_add(dim.wrapping_mul(0x9e3779b9)))>>8) as f32+0.5)*(1.0/16777216.0) }
fn key(p:Vec3,cell:f32)->[i32;3] { (p/cell).floor().as_ivec3().to_array() }
fn direction(n:Vec3, two:bool, i:u32)->(Vec3,f32) {
    let u=sample(i,3); let phi=2.0*PI*sample(i,4);
    let (s,c)=phi.sin_cos();
    if n.length_squared()<0.5 {
        let z=1.0-2.0*u; let r=(1.0-z*z).max(0.0).sqrt();
        return (Vec3::new(r*c,r*s,z),4.0*PI);
    }
    let n=if two && sample(i,5)<0.5 {-n} else {n};
    let (x,y)=scene::quad_basis(n);
    let r=u.sqrt();
    (x*(r*c)+y*(r*s)+n*(1.0-u).sqrt(),PI*if two {2.0}else{1.0})
}

/// Samples a rectangle over its entire area, including long thin strips.
/// Nonrectangular fixtures retain all existing weighted piece positions.
/// All PDFs are normalized; changing the ray count changes variance, not power.
#[derive(Clone,Copy)]
struct Emission { origin:Vec3, direction:Vec3, range:f32, scale:f32, falloff:EmissionFalloff }
#[derive(Clone,Copy)]
enum EmissionFalloff { Quad {center:Vec3,radius:f32}, InverseSquare {spread:f32}, Linear {radius:f32} }
fn emission(light:&scene::DynamicLight, shape:Option<&scene::LampShape>, i:u32)->Emission {
    let ln=Vec3::from_array(light.emitter_normal).normalize_or_zero();
    if let Some(q)=local::bake_quad(light,shape) {
        let center=Vec3::from_array(q.center);
        let ex=Vec3::from_array(q.axis_x);
        let ey=ln.cross(ex.normalize_or_zero())*q.half_y;
        let (dir,solid_angle)=direction(ln,light.emitter_two_sided,i);
        let side=if dir.dot(ln)>=0.0 {1.0}else{-1.0};
        let origin=center+ex*(sample(i,0)*2.0-1.0)+ey*(sample(i,1)*2.0-1.0)+ln*(side*0.1);
        let radius=local::quad_radius(light,q);
        Emission {origin,direction:dir,range:radius+ex.length()+ey.length()+8.0,
            scale:3.0*light.intensity*(solid_angle/PI),falloff:EmissionFalloff::Quad {center:center+ln*8.0,radius}}
    } else {
        let pieces=shape.filter(|_|light.falloff==scene::DynamicLightFalloff::InverseSquare).map_or(&[][..],|s|s.pieces.as_slice());
        let (l,weight)=if pieces.is_empty() {(*light,1.0)} else {
            let j=((sample(i,2)*pieces.len() as f32) as usize).min(pieces.len()-1);
            (local::piece_light(light,&pieces[j]),pieces.len() as f32)
        };
        let (dir,solid_angle)=direction(ln,l.emitter_two_sided,i);
        Emission {origin:Vec3::from_array(l.position),direction:dir,range:l.radius,
            scale:solid_angle*l.intensity*weight,falloff:if l.falloff==scene::DynamicLightFalloff::InverseSquare {
                EmissionFalloff::InverseSquare {spread:l.extra_distance}
            }else{EmissionFalloff::Linear {radius:l.radius}}}
    }
}
fn deposit(e:Emission,hit:Hit,count:u32)->Option<Photon> {
    let d=hit.position.distance(e.origin);
    let correction=match e.falloff {
        EmissionFalloff::Quad {center,radius} => (1.0-(hit.position.distance(center)/radius).powi(8)).clamp(0.0,1.0),
        EmissionFalloff::InverseSquare {spread} => d*d/(d*d+spread*spread).max(256.0),
        EmissionFalloff::Linear {radius} => d*d*(1.0-d/radius).max(0.0).powi(2)*0.35,
    };
    let power=e.scale*correction*hit.transmission/count as f32;
    (power.is_finite() && power>0.0 && hit.normal.length_squared()>0.5).then_some(Photon {
        position:hit.position,normal:hit.normal,incoming:-e.direction,power,patch:hit.patch,
    })
}
fn emit(light:&scene::DynamicLight,shape:Option<&scene::LampShape>,i:u32,count:u32,
    trace:&(impl Fn(Vec3,Vec3,f32)->Option<Hit>+Sync))->Option<Photon> {
    let e=emission(light,shape,i);
    deposit(e,trace(e.origin,e.direction,e.range)?,count)
}

/// Compact deterministic reservoir per bin avoids an unbounded gather near
/// emitters. Each retained photon represents seen/retained original photons.
fn insert(bins:&mut HashMap<[i32;3],Bin>,cell:f32,p:Photon,i:u32,cap:usize) {
    let bin=bins.entry(key(p.position,cell)).or_default();
    bin.seen+=1;
    if bin.photons.len()<cap {bin.photons.push(p);} else {
        let slot=(hash(i^0x59a2d9f3) % bin.seen) as usize;
        if slot<cap {bin.photons[slot]=p;}
    }
}

fn gather(bins:&HashMap<[i32;3],Bin>,cell:f32,p:Vec3,n:Vec3,patch:u32,model:Model)->f32 {
    let k=key(p,cell); let r2=cell*cell; let mut total=0.0;
    let mut narrow=0.0; let mut narrow_hits=0usize;
    // Current retains the previous experimental settings exactly. Balanced
    // only narrows by 20%, and only with substantially more retained samples.
    let narrow_fraction:f32=if model==Model::Current {0.5}else{0.8};
    let narrow_r2=r2*narrow_fraction*narrow_fraction;
    for z in -1..=1 {for y in -1..=1 {for x in -1..=1 {
        let Some(bin)=bins.get(&[k[0]+x,k[1]+y,k[2]+z]) else {continue;};
        let scale=bin.seen as f32/bin.photons.len() as f32;
        for q in &bin.photons {
            let mismatched=if model==Model::Current {patch!=q.patch && (patch!=0 || q.patch!=0)}
                else {patch!=0 && q.patch!=0 && patch!=q.patch};
            if mismatched {continue;}
            if n.dot(q.normal)<0.65 {continue;}
            let d=q.position-p;
            // Reject nearby parallel surfaces and the back of thin walls.
            // Gather within the photon's local surface tangent, not in volume.
            let h=d.dot(q.normal);
            if match model {
                Model::Current => h.abs()>0.5 || d.dot(n).abs()>1.0,
                Model::Original => h.abs()>1.0,
                Model::Balanced|Model::Dense => h.abs()>0.75 || d.dot(n).abs()>1.0,
            } {continue;}
            let dist2=(d.length_squared()-h*h).max(0.0);
            if dist2>=r2 {continue;}
            let cosine=q.normal.dot(q.incoming).max(0.001);
            let shading=(n.dot(q.incoming).max(0.0)/cosine).min(4.0);
            let power=q.power*scale*shading;
            total+=power*(1.0-dist2/r2);
            // Dense photon regions support a narrower kernel. Sparse regions
            // retain the original wide kernel rather than amplifying noise.
            if model!=Model::Original && dist2<narrow_r2 {
                narrow+=power*(1.0-dist2/narrow_r2);narrow_hits+=1;
            }
        }
    }}}
    // Integral of the quadratic disk kernel is pi*r^2/2.
    if model==Model::Original {return total*2.0/(PI*r2);}
    let blend=if model==Model::Current {((narrow_hits as f32-8.0)/24.0).clamp(0.0,1.0)}
        else {((narrow_hits as f32-32.0)/64.0).clamp(0.0,1.0)};
    (total*(1.0-blend)+narrow/(narrow_fraction*narrow_fraction)*blend)*2.0/(PI*r2)
}

/// Compact emitter description for the GPU version of emission(). Preserve
/// rectangle axes, weighted pieces, emission PDFs and the original falloff.
fn resident_emitter(light:&scene::DynamicLight,shape:Option<&scene::LampShape>)->Vec<[f32;4]> {
    let n=Vec3::from_array(light.emitter_normal).normalize_or_zero();
    let normal=n.extend(if light.emitter_two_sided{1.0}else{0.0}).to_array();
    if let Some(q)=local::bake_quad(light,shape) {
        let ex=Vec3::from_array(q.axis_x);let ey=n.cross(ex.normalize_or_zero())*q.half_y;
        let radius=local::quad_radius(light,q);
        return vec![normal,[0.0,0.0,0.0,0.0],Vec3::from_array(q.center).extend(radius).to_array(),ex.extend(light.intensity).to_array(),ey.extend(radius+ex.length()+ey.length()+8.0).to_array()];
    }
    let pieces=shape.filter(|_|light.falloff==scene::DynamicLightFalloff::InverseSquare).map_or(&[][..],|s|s.pieces.as_slice());
    let count=pieces.len().max(1);let kind=if light.falloff==scene::DynamicLightFalloff::InverseSquare{1.0}else{2.0};
    let mut params=vec![normal,[kind,count as f32,0.0,0.0]];
    let mut push=|l:scene::DynamicLight,weight:f32|{
        params.push(Vec3::from_array(l.position).extend(l.radius).to_array());
        params.push([l.intensity*weight,l.extra_distance,0.0,0.0]);
    };
    if pieces.is_empty(){push(*light,1.0);}else{for piece in pieces{push(local::piece_light(light,piece),count as f32);}}
    params
}

/// Per-bake CPU photon totals, shared by page workers. Updates happen once
/// per emitted map or reconstructed layer, never per ray or receiver.
#[derive(Default)]
pub(super) struct CpuPhotonStats {
    maps: AtomicU64,
    emitted: AtomicU64,
    hits: AtomicU64,
    receivers: AtomicU64,
}
impl CpuPhotonStats {
    pub(super) fn summary(&self, model: Model) -> Option<String> {
        let maps=self.maps.load(Ordering::Relaxed);
        (maps!=0).then(||format!("[WorldLighting] CPU photons [{model:?}]: {maps} fixture/page maps, {} launched, {} hits, {} receiver candidates across both resolutions",
            self.emitted.load(Ordering::Relaxed),self.hits.load(Ordering::Relaxed),self.receivers.load(Ordering::Relaxed)))
    }
}

pub(super) struct PhotonMap {bins:HashMap<[i32;3],Bin>,cell:f32,count:u32,hits:usize,model:Model,gpu_map:Option<super::direct_gpu::GpuPhotonMap>}

pub(super) fn build(light:&scene::DynamicLight,shape:Option<&scene::LampShape>,bounds:(Vec3,Vec3),model:Model,cancel:&AtomicBool,
    trace:&(impl Fn(Vec3,Vec3,f32)->Option<Hit>+Sync),stats:&CpuPhotonStats,gpu:Option<&super::direct_gpu::GpuTrace>,report:impl Fn(u32)+Sync)->PhotonMap {
    // Physical footprint determines the budget, not the lightmap resolution.
    // The lower-resolution moving-shadow layer samples the same distribution.
    let extent=((bounds.1-bounds.0)*0.5).max_element().max(1.0);
    let base_count=((extent/8.0).powi(2)*16.0).clamp(8192.0,131072.0) as u32;
    // Keep the same support radius for the density experiment. Only change
    // sample count and reservoir capacity, not the emitter energy or falloff.
    let count=model.count(base_count);
    let cell=(extent*8.0/(base_count as f32).sqrt()).clamp(6.0,48.0);
    if let Some(gpu)=gpu {
        let params=resident_emitter(light,shape);
        let result=gpu.prepare_resident_photon_map(&params,count,cell,cancel,|i| {
            let p=emit(light,shape,i,count,trace)?;
            Some([p.position.extend(p.power).to_array(),p.normal.extend(f32::from_bits(p.patch)).to_array(),p.incoming.extend(0.0).to_array()])
        },&report);
        let gpu_map=match result {
            Ok(map)=>Some(map),
            Err(e)=>{if !cancel.load(Ordering::Relaxed) {eprintln!("[DIRECT GPU PHOTONS] resident bake failed: {e}");gpu.failed.store(true,Ordering::Relaxed);}None}
        };
        return PhotonMap {bins:HashMap::new(),cell,count,hits:0,model,gpu_map};
    }
    let emitted=AtomicU32::new(0);
    let mut bins=HashMap::new();let mut hits=0usize;
    let photons:Vec<_>=(0..count.div_ceil(512)).into_par_iter().map(|block| {
        let first=block*512;let last=(first+512).min(count);
        let hits:Vec<_>=(first..last).filter_map(|i| {
            if cancel.load(Ordering::Relaxed){None}else{emit(light,shape,i,count,trace).map(|p|(i,p))}
        }).collect();
        let done=emitted.fetch_add(last-first,Ordering::Relaxed)+last-first;
        report(55*done/count);hits
    }).collect();
    for (i,p) in photons.into_iter().flatten(){insert(&mut bins,cell,p,i,model.cap());hits+=1;}
    stats.maps.fetch_add(1,Ordering::Relaxed);
    stats.emitted.fetch_add(u64::from(count),Ordering::Relaxed);
    stats.hits.fetch_add(hits as u64,Ordering::Relaxed);
    rverbose!(2, "[WorldLighting] local photons [{model:?}]: {count} launched, {hits} hits, {} bins, kernel {cell:.1} units",bins.len());
    PhotonMap {bins,cell,count,hits,model,gpu_map:None}
}

pub(super) fn reconstruct(map:&PhotonMap,light:&scene::DynamicLight,shape:Option<&scene::LampShape>,
    samples:&[Option<StaticAoTexelSample>],index:&LocalReceiverIndex,bounds:(Vec3,Vec3),cancel:&AtomicBool,stats:&CpuPhotonStats,gpu:Option<&super::direct_gpu::GpuTrace>,report:impl Fn(u32)+Sync)->Vec<f32> {
    let candidates=index.candidates(bounds.0,bounds.1,samples);
    let mut layer=index.zero_layer.clone();
    if candidates.is_empty() || cancel.load(Ordering::Relaxed) {report(95);return layer;}
    if let Some(g)=gpu {
        let Some(gpu_map)=&map.gpu_map else {report(95);return layer;};
        let mut done=0usize;
        for chunk in candidates.chunks(super::direct_gpu::PHOTON_BATCH) {
            if cancel.load(Ordering::Relaxed) {return layer;}
            if g.failed.load(Ordering::Relaxed) {return layer;}
            let active:Vec<_>=chunk.par_iter().filter_map(|&i| {
                let s=samples[i].unwrap();let p=Vec3::from_array(s.position);let n=Vec3::from_array(s.normal).normalize_or_zero();
                let upper=local::fixture_unoccluded(light,shape,p,n);
                if !upper.is_finite() || upper<=1e-8 {return None;}
                Some((i,[p.extend(upper).to_array(),n.extend(f32::from_bits(s.patch_group)).to_array()]))
            }).collect();
            if !active.is_empty() {
                let points:Vec<_>=active.iter().map(|(_,p)|*p).collect();
                match g.gather_photons(gpu_map,&points,cancel) {
                    Ok(values)=>{for ((i,_),v) in active.into_iter().zip(values){layer[i]=v;}},
                    Err(e)=>{if !cancel.load(Ordering::Relaxed){eprintln!("[DIRECT GPU PHOTONS] gather failed: {e}");g.failed.store(true,Ordering::Relaxed);}return layer;}
                }
            }
            done+=chunk.len();report(55+(40*done/candidates.len()) as u32);
        }
        report(95);return layer;
    }
    let (bins,cell)=(&map.bins,map.cell);
    let gathered=AtomicU32::new(0);
    let values:Vec<_>=candidates.par_chunks(256).map(|chunk| {
        let values:Vec<_>=chunk.iter().map(|&i| {
            if cancel.load(Ordering::Relaxed) {return 0.0;}
            let s=samples[i].unwrap(); let p=Vec3::from_array(s.position); let n=Vec3::from_array(s.normal).normalize_or_zero();
            let upper=local::fixture_unoccluded(light,shape,p,n);
            if !upper.is_finite() || upper<=1e-8 {0.0} else {gather(bins,cell,p,n,s.patch_group,map.model).clamp(0.0,upper)}
        }).collect();
        let done=gathered.fetch_add(chunk.len() as u32,Ordering::Relaxed)+chunk.len() as u32;
        report(55+(40*u64::from(done)/candidates.len() as u64) as u32); values
    }).collect();
    for (&i,v) in candidates.iter().zip(values.into_iter().flatten()) {layer[i]=v;}
    stats.receivers.fetch_add(candidates.len() as u64,Ordering::Relaxed);
    rverbose!(2, "[WorldLighting] photon gather: {} receivers, {} reused photons ({} hits)",candidates.len(),map.count,map.hits);
    report(95); layer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn gpu_original_preserves_method_ids() {
        assert!(!is_photon(3));
        assert!(is_photon(7));
        assert_eq!(Model::from_method(7),Model::from_method(4));
        assert_eq!(Model::from_method(6),Model::Dense);
    }
    #[test] fn emission_pdf_and_orientation() {
        for i in 0..4096 {
            let (d,w)=direction(Vec3::Z,false,i);
            assert!((d.length()-1.0).abs()<0.001 && d.z>=0.0 && w==PI);
            let (d,w)=direction(Vec3::ZERO,false,i);
            assert!((d.length()-1.0).abs()<0.001 && w==4.0*PI);
        }
    }
    #[test] fn original_and_balanced_preserve_sparse_kernel_normalization() {
        let mut bins=HashMap::new();
        let p=Photon {position:Vec3::ZERO,normal:Vec3::Z,incoming:Vec3::Z,power:2.0,patch:1};
        insert(&mut bins,8.0,p,0,BIN_CAP);
        for model in [Model::Original,Model::Balanced,Model::Dense] {
            assert!((gather(&bins,8.0,Vec3::ZERO,Vec3::Z,0,model)-4.0/(PI*64.0)).abs()<1e-6);
            assert_eq!(gather(&bins,8.0,Vec3::ZERO,Vec3::Z,2,model),0.0);
        }
        assert_eq!(gather(&bins,8.0,Vec3::ZERO,Vec3::Z,0,Model::Current),0.0);
    }
    #[test] fn gather_rejects_opposite_and_parallel_surfaces() {
        let mut bins=HashMap::new();
        let p=Photon {position:Vec3::ZERO,normal:Vec3::Z,incoming:Vec3::Z,power:2.0,patch:0};
        insert(&mut bins,8.0,p,0,BIN_CAP);
        assert!((gather(&bins,8.0,Vec3::ZERO,Vec3::Z,0,Model::Current)-4.0/(PI*64.0)).abs()<1e-6);
        assert_eq!(gather(&bins,8.0,Vec3::ZERO,-Vec3::Z,0,Model::Current),0.0);
        assert_eq!(gather(&bins,8.0,Vec3::Z*2.0,Vec3::Z,0,Model::Current),0.0);
    }
}
