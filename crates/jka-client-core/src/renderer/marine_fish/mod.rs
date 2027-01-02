//! Authored reef fish and marine wildlife, with persistent BSP water habitats.
use glam::{Mat4, Quat, Vec3};
use std::sync::{Arc, mpsc};
use crate::ocean::{OCEAN_UNITS_PER_METER as U, coast_bed::{BedProgress, Source}, water_kind::WaterKind};
use super::ninja_blood::submerged_ink::InkClouds;
use population::{DRIFT, Habitat, HabitatKey, MAX_FISH, Population};

const INK_SPEED: f32 = 0.45; // body lengths per second of flight from a player
/// Casters this near the eye reach the shadow map's window; the shadow is followed this far below them (metres).
const SHADOW_REACH: f32 = 34.0;
const SHADOW_DROP: f32 = 25.0;
const KINDS: usize = authored::TOTAL * authored::LODS;
const TAU: f32 = std::f32::consts::TAU;
#[derive(Clone, Copy)]
struct Species {
    name: &'static str, model: usize, mode: &'static str,
    length: [f32;2], band: [f32;2], depth: [f32;2], freq: [f32;2],
    cruise: f32, burst: f32, accel: f32, sep: f32,
    flee: f32, home_radius: f32,
    ceiling: f32, min_depth: f32,
}
mod acoustics;
mod authored;
pub mod models;
mod population;
pub mod species;
use species::SPECIES;
/// Asks for a visible fish to leave its school for a lure. While the claim is listed the fish stays out of
/// its school, as the fishing code draws it instead.
#[derive(Clone, Debug)]
pub struct FishClaim {
    pub id: u64,
    /// Names in `species.rs` that suit the biting fish; empty if none do.
    pub names: &'static [&'static str],
    /// The lure, in render units.
    pub point: [f32; 3],
    /// Furthest a fish may come from and the length wanted, in metres.
    pub reach: f32,
    pub length: f32,
    /// Where a spear has just passed, in render units: takes the first fish in its way instead of calling one.
    /// `names` still applies; `point`, `reach` and `length` do not.
    pub strike: Option<[[f32; 3]; 2]>,
    /// Who draws the fish once it is taken.
    pub drawn_by: DrawnBy,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawnBy {
    /// The fishing code. The fish is hidden here.
    Claimant,
    /// Still the school's renderer, at this point if one is given: the claimant has not got the fish or its model yet.
    School(Option<[f32; 3]>),
    /// The claimant's close-up model. Until the pipeline of those is compiled, which the claimant cannot know, the
    /// school's renderer goes on at this point.
    Model([f32; 3]),
}
pub use jka_render_core::draw::FishPick;
/// How far along `from`-`to` (0..1) the segment enters an ellipsoid around the origin with these half axes, if it does.
fn enters(from:Vec3,to:Vec3,half:Vec3)->Option<f32> {
    let (a,d)=(from/half,(to-from)/half);
    let c=a.length_squared()-1.0;
    if c<=0.0 {return Some(0.0);}
    let (dd,ad)=(d.length_squared(),a.dot(d));
    let root=ad*ad-dd*c;
    if dd<1e-12||root<0.0 {return None;}
    let t=(-ad-root.sqrt())/dd;
    (0.0..=1.0).contains(&t).then_some(t)
}
/// How a fish that swims along `ahead` is turned.
fn turned(ahead:Vec3)->Quat {
    Quat::from_rotation_y(ahead.x.atan2(ahead.z))*Quat::from_rotation_x(-ahead.y.clamp(-1.0,1.0).asin())
}
/// A spear gun that has just gone off: where (render units), which way, and how many seconds ago.
#[derive(Clone, Copy, Debug)]
pub struct Alarm { pub at: Vec3, pub along: Vec3, pub age: f32 }
/// What the schools react to this frame.
pub(super) struct Life<'a> {
    /// The server's `sv_serverid`; None while unknown.
    pub seed: Option<u32>,
    /// Presented server time in seconds.
    pub time: f64,
    /// Which waters are sea and which are fresh.
    pub bodies: &'a crate::ocean::water_kind::WaterBodies,
    /// Significant wave heights (m) of the sea and of fresh water as drawn; 0 for flat water.
    pub wave_heights: [f32; 2],
    /// `r_picmip` of the loaded world; the packs outlive maps, so a change reads them again.
    pub picmip: u32,
    /// Players the fish flee from, and how many times further than usual they keep away.
    pub scare: &'a [(Vec3, f32)],
    pub alarm: Option<Alarm>,
    pub claims: &'a [FishClaim],
    /// Whether the close-up fish models are drawn in this frame, or left out because their pipeline is not compiled.
    pub models_drawn: bool,
    /// The way the sun shines under water; None without fish shadows.
    pub sunlight: Option<Vec3>,
    /// The sun's part of the light at a point, for shadows laid over the scene (`life_shadows.rs`); None in Tidewater,
    /// whose receivers know it.
    pub sun_share: Option<&'a dyn Fn(Vec3) -> f32>,
}
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Instance { pos:[f32;4], q:[f32;4], swim:[f32;4], fade:[f32;4], motion:[f32;4] }
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Frame { vp:[[f32;4];4], eye:[f32;4], sun:[f32;4], light:[f32;4] }
struct Gpu { instances:wgpu::Buffer, capacity:usize }
impl Gpu {
    fn new(device:&wgpu::Device,capacity:usize)->Self {
        let instances=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Marine fish instances"),
            size:(capacity*std::mem::size_of::<Instance>()) as u64,
            usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        Self{instances,capacity}
    }
}
type Bed=Arc<Vec<f32>>;
/// The one habitat being built on a worker, and what it is built for.
struct Pending {
    source:Arc<Source>, key:HabitatKey, swell:[f32;2], seed:u32,
    progress:Arc<BedProgress>, started:std::time::Instant,
    result:mpsc::Receiver<Result<(Bed,Vec<Population>),String>>,
}
impl Drop for Pending {
    fn drop(&mut self) {self.progress.cancelled.store(true,std::sync::atomic::Ordering::Relaxed);}
}
#[derive(Default)]
pub(super) struct MarineFish {
    source:Option<Arc<Source>>, pending:Option<Pending>,
    /// Beds read from `source`, one per water surface: a new sea state or server only places the schools again.
    beds:Vec<(HabitatKey,Bed)>,
    /// Water surfaces of the drawn world, and whether fish are being shown at all.
    pools:usize, active:bool,
    populations:Vec<Population>, failed:Vec<usize>,
    gpu:Option<Gpu>, draws:Vec<(usize,u32,u32)>, casters:Vec<(usize,Instance)>, shadow_draws:Vec<(usize,u32,u32)>, upload:Vec<Instance>,
    wire_enabled:bool, packs:[Reef;3], picmip:u32, seed:u32, frame:u32,
    /// Surf depths (m) the populations were seeded for: sea, fresh water.
    swell:[f32;2],
    sounds: acoustics::Sounds,
    ink: Option<Box<InkClouds>>,
    /// Water plane of the nearest caster, and its distance.
    caster_plane: Option<(f32,f32)>,
    /// Fish out of their schools: claim, population, fish.
    taken:Vec<(u64,usize,usize)>, answered:Vec<u64>, picks:Vec<FishPick>,
}
/// The authored fish, read once on a worker when fish are first shown. Without the pack they are not drawn.
#[derive(Default)]
enum Reef { #[default] Idle, Loading(mpsc::Receiver<Result<authored::Files,String>>), Ready(Box<authored::Authored>), Missing }
impl MarineFish {
    pub(super) fn clear(&mut self) {
        self.source=None; self.pending=None; self.beds.clear(); self.reseed();
    }
    /// Places the schools again, on the beds already read. Also for a new world: its water may be numbered differently.
    pub(super) fn reseed(&mut self) {
        self.sounds=Default::default();
        self.populations.clear(); self.failed.clear(); self.taken.clear(); self.pause();
    }
    /// The work still to be done before every school is shown, for the progress HUD; a total of 0 is unknown.
    pub(super) fn hud_progress(&self)->Option<(&'static str,u32,u32)> {
        use std::sync::atomic::Ordering::Relaxed;
        if !self.active {return None;}
        if let Some(p)=&self.pending {
            if self.beds.iter().any(|b|b.0==p.key) {return Some(("Placing schools",0,0));}
            let (done,total)=(p.progress.done.load(Relaxed),p.progress.total.load(Relaxed));
            if total==0 {return Some(("Reading map geometry",0,0));}
            if done>=total && self.pools<=1 {return Some(("Placing schools",0,0));}
            // The tiles of one surface are next to each other.
            let mut slots:Vec<usize>=self.populations.iter().map(|p|p.habitat.key.slot).collect();slots.dedup();
            let finished=(slots.len()+self.failed.len()) as u32;
            return Some(("Measuring water depth",finished*100+done.min(total)*100/total,self.pools.max(1) as u32*100));
        }
        let loaded=self.packs.iter().filter(|r|matches!(r,Reef::Ready(_)|Reef::Missing)).count();
        (loaded<self.packs.len()).then_some(("Loading fish models",loaded as u32,self.packs.len() as u32))
    }
    pub(super) fn pause(&mut self) {
        self.active=false;
        self.draws.clear();
        self.shadow_draws.clear();
        self.sounds.pending=None;
        if let Some(ink) = &mut self.ink { ink.clear(); }
    }
    pub(super) fn take_call(&mut self) -> Option<jka_render_core::draw::MarineSound> { self.sounds.pending.take() }
    pub(super) fn take_picks(&mut self)->Vec<FishPick> { std::mem::take(&mut self.picks) }
    /// Sends the nearest suitable fish to each new lure and returns those whose claim has ended.
    fn answer(&mut self,claims:&[FishClaim],density:f32,time:f64) {
        self.answered.retain(|id|claims.iter().any(|c|c.id==*id));
        self.taken.retain(|t|claims.iter().any(|c|c.id==t.0));
        for claim in claims {
            if self.answered.contains(&claim.id) {continue;}
            if let Some([from,to])=claim.strike {
                // Asked again every frame until something is hit.
                if let Some((population,fish,pick))=self.strike(claim,Vec3::from_array(from),Vec3::from_array(to),density,time) {
                    self.answered.push(claim.id);
                    self.taken.push((claim.id,population,fish));self.picks.push(pick);
                }
                continue;
            }
            self.answered.push(claim.id);
            if let Some((population,fish,pick))=self.pick(claim,density,time) {
                self.taken.push((claim.id,population,fish));self.picks.push(pick);
            }
        }
    }
    /// The first fish between two points, each an ellipsoid with the proportions of its species, turned the way it swims.
    fn strike(&self,claim:&FishClaim,from:Vec3,to:Vec3,density:f32,time:f64)->Option<(usize,usize,FishPick)> {
        let mut best:Option<(f32,(usize,usize,FishPick))>=None;
        let (middle,reach)=((from+to)*0.5,from.distance(to)*0.5);
        for (pi,p) in self.populations.iter().enumerate() {
            if !p.near(middle) {continue;}
            for (gi,g) in p.groups[..p.enabled_groups(density)].iter().enumerate() {
                let sp=SPECIES[g.sp];
                let pack=authored::pack_index(sp.model);
                let Reef::Ready(models)=&self.packs[pack] else {continue};
                if !claim.names.contains(&sp.name) {continue;}
                let body=models.fish[sp.model-authored::PACKS[pack].first].body;
                let s=p.clock(gi,time);
                let away=g.home+p.centre(g,s)-middle;
                if away.x.hypot(away.z)>reach+(DRIFT+sp.length[1])*U+g.spread*1.5 {continue;}
                for i in g.first..g.end {
                    if self.taken.iter().any(|t|(t.1,t.2)==(pi,i)) {continue;}
                    let mut f=p.fish[i];
                    if g.seen!=self.frame {f.drift=Vec3::ZERO;f.rush=Vec3::ZERO;}
                    let base=p.at(g,&f,s);let point=p.displaced(gi,&f,base);
                    let size=f.length*U;
                    if point.distance_squared(middle)>(reach+size).powi(2) {continue;}
                    let velocity=(p.at(g,&f,s+0.1)-base)*10.0+f.rush;
                    let ahead=velocity.try_normalize().or(f.heading.try_normalize()).unwrap_or(Vec3::Z);
                    let back=turned(ahead).inverse();
                    let local=|at:Vec3|back*(at-point)-body.middle*size;
                    // A centimetre more for the thickness of the spear.
                    let Some(along)=enters(local(from),local(to),body.half*size+Vec3::splat(0.01*U)) else {continue};
                    if best.as_ref().is_some_and(|b|b.0<=along) {continue;}
                    best=Some((along,(pi,i,FishPick{id:claim.id,species:sp.name,point:point.to_array(),
                        velocity:(ahead*velocity.length().max(0.01*U)).to_array(),length:f.length})));
                }
            }
        }
        best.map(|b|b.1)
    }
    fn pick(&self,claim:&FishClaim,density:f32,time:f64)->Option<(usize,usize,FishPick)> {
        let lure=Vec3::from_array(claim.point);
        let mut best:Option<(f32,(usize,usize,FishPick))>=None;
        for (pi,p) in self.populations.iter().enumerate() {
            let plane=p.habitat.key.plane;
            if !p.near(lure)||lure.y>plane+U||lure.y<plane-80.0*U {continue;}
            for (gi,g) in p.groups[..p.enabled_groups(density)].iter().enumerate() {
                let sp=SPECIES[g.sp];
                if !claim.names.contains(&sp.name)||!matches!(self.packs[authored::pack_index(sp.model)],Reef::Ready(_)) {continue;}
                let s=p.clock(gi,time);
                let away=g.home+p.centre(g,s)-lure;
                if away.x.hypot(away.z)>(claim.reach+DRIFT)*U+g.spread*1.5 {continue;}
                for i in g.first..g.end {
                    if self.taken.iter().any(|t|(t.1,t.2)==(pi,i)) {continue;}
                    let mut f=p.fish[i];
                    // A flight is only kept up to date while its school is near the camera.
                    if g.seen!=self.frame {f.drift=Vec3::ZERO;f.rush=Vec3::ZERO;}
                    let base=p.at(g,&f,s);let point=p.displaced(gi,&f,base);
                    let distance=point.distance(lure);
                    if distance>claim.reach*U {continue;}
                    // A juvenile catch must not make an adult disappear and shrink at the lure.
                    if sp.model>=authored::ORIGINAL && f.length>claim.length*1.5 {continue;}
                    let score=distance*(1.0+0.5*(f.length/claim.length.max(0.01)).ln().abs());
                    if best.as_ref().is_some_and(|b|b.0<=score)||!p.open_to(point,lure,sp,f.length) {continue;}
                    let velocity=(p.at(g,&f,s+0.1)-base)*10.0+f.rush;
                    best=Some((score,(pi,i,FishPick{id:claim.id,species:sp.name,point:point.to_array(),velocity:velocity.to_array(),length:f.length})));
                }
            }
        }
        best.map(|b|b.1)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(&mut self, device:&wgpu::Device, queue:&wgpu::Queue, water:Option<&crate::ocean::bathymetry::FishWater>, eye:Vec3, vp:Mat4, height:u32, dt:f32, sun:crate::scene::DirectionalSun, format:wgpu::TextureFormat,samples:u32,wire:bool,density:f32,life:Life<'_>,assets:(&std::path::Path,Option<&std::path::Path>),receiver:&crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding) {
        self.draws.clear();self.shadow_draws.clear();self.casters.clear();self.caster_plane=None;self.wire_enabled=wire;
        let Some(crate::ocean::bathymetry::FishWater{source,surfaces})=water else{self.clear();return};
        if life.seed.is_some_and(|seed|seed!=self.seed) {self.reseed();self.seed=life.seed.unwrap_or(0);}
        let same=self.source.as_ref().is_some_and(|s|Arc::ptr_eq(s,source));
        if !same {self.clear();self.source=Some(Arc::clone(source));}
        self.active=true;
        // Where fish may spawn depends on the sea state: seed again when it changes. Quarter-metre steps.
        let swell=life.wave_heights.map(|height|(crate::ocean::reef::Settings::surf_depth(height)*4.0).ceil()/4.0);
        if swell!=self.swell {self.swell=swell;self.populations.clear();self.failed.clear();self.taken.clear();}
        if life.picmip!=self.picmip {self.picmip=life.picmip;self.packs=Default::default();}
        // Stagger uploads to bound staging memory. Existing schools become
        // available independently even if one of the new packs is missing.
        if let Some(index)=self.packs.iter().position(|r|matches!(r,Reef::Idle|Reef::Loading(_))) {
        let pack=authored::PACKS[index];
        match &self.packs[index] {
            Reef::Idle=>self.packs[index]=Reef::Loading(authored::load(pack,assets.0.to_path_buf(),assets.1.map(|p|p.to_path_buf()))),
            Reef::Loading(rx)=>match rx.try_recv() {
                Ok(Ok(mut files)) => {
                    if let Some(alpha) = files.ink.take() {
                        self.ink = Some(Box::new(InkClouds::new(device, queue, &alpha)));
                    }
                    self.packs[index] = Reef::Ready(Box::new(authored::Authored::new(device,queue,files,self.picmip)));
                }
                Ok(Err(error))=>{eprintln!("Reef fish: {error}; not drawn");self.packs[index]=Reef::Missing;}
                Err(mpsc::TryRecvError::Disconnected)=>{eprintln!("Reef fish: loader stopped; not drawn");self.packs[index]=Reef::Missing;}
                Err(mpsc::TryRecvError::Empty)=>{}
            },
            Reef::Ready(_)|Reef::Missing=>{}
        }
        }
        self.pools=surfaces.len();
        let completed=self.pending.as_ref().and_then(|p|match p.result.try_recv(){Ok(v)=>Some(v),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("worker disconnected".into())),Err(mpsc::TryRecvError::Empty)=>None});
        if let Some(result)=completed {
            let p=self.pending.take().unwrap();let slot=p.key.slot;
            // A result for a world that has since been replaced says nothing about this one.
            let current=surfaces.get(slot).and_then(|s|HabitatKey::new(slot,s))==Some(p.key);
            if Arc::ptr_eq(&p.source,source) && current {
                match result {
                    Ok((bed,tiles))=>{
                        if !self.beds.iter().any(|b|b.0==p.key) {self.beds.push((p.key,bed));}
                        // Schools seeded for an earlier sea state or server are placed again on the same bed.
                        if p.swell==self.swell && p.seed==self.seed {
                            eprintln!("Marine fish habitat {slot}: {} fish at 1x, {} at 4x, {} tiles, {:.0} ms",tiles.iter().map(|p|p.enabled_count(1.0)).sum::<usize>(),tiles.iter().map(|p|p.enabled_count(4.0)).sum::<usize>(),tiles.len(),p.started.elapsed().as_secs_f64()*1000.0);
                            self.populations.extend(tiles);
                        }
                    }
                    Err(e)=>{self.failed.push(slot);eprintln!("Marine fish habitat unavailable: {e}");}
                }
            }
        }
        // Load each authored surface once in the background, nearest first. Never discard a population
        // because another surface becomes closer, or because the camera moves.
        if self.pending.is_none() {
            let nearest=surfaces.iter().enumerate().filter_map(|(slot,s)| {
                if self.failed.contains(&slot)||self.populations.iter().any(|p|p.habitat.key.slot==slot){return None;}
                let x=eye.x.clamp(s.minimum[0],s.maximum[0]);let z=eye.z.clamp(s.minimum[1],s.maximum[1]);
                let d=Vec3::new(x-eye.x,0.0,z-eye.z).length_squared();
                Some((slot,s,d))
            }).min_by(|a,b|a.2.total_cmp(&b.2));
            if let Some((slot,s,_))=nearest {
                if let Some(key)=HabitatKey::new(slot,s) {
                    let src=Arc::clone(source);let (tx,rx)=mpsc::channel();let seed=self.seed;let swell=self.swell;let kind=life.bodies.of(s);
                    let known=self.beds.iter().find(|b|b.0==key).map(|b|Arc::clone(&b.1));
                    let progress=Arc::new(BedProgress::default());let report=Arc::clone(&progress);
                    match std::thread::Builder::new().name("marine-fish-habitat".into()).spawn(move||{
                        let bed=match known {Some(bed)=>Ok(bed),None=>src.marine_fish_bed(slot,key.plane,key.origin,key.size,key.cell,&report).map(Arc::new)};
                        let _=tx.send(bed.map(|bed|{let tiles=Population::tiles(Habitat{key,bed:Arc::clone(&bed),swell:swell[usize::from(kind==WaterKind::Fresh)],kind},seed);(bed,tiles)}));
                    }) {
                        Ok(_)=>self.pending=Some(Pending{source:Arc::clone(source),key,swell,seed,progress,started:std::time::Instant::now(),result:rx}),
                        Err(e)=>{self.failed.push(slot);eprintln!("Marine fish habitat worker: {e}");}
                    }
                }else{self.failed.push(slot);}
            }
        }
        self.answer(life.claims,density,life.time);
        self.frame=self.frame.wrapping_add(1);
        let dt=dt.clamp(0.0,0.05);
        let mut batches:[Vec<Instance>;KINDS]=std::array::from_fn(|_|Vec::new());
        let rows=vp.transpose();
        let planes=[rows.w_axis+rows.x_axis,rows.w_axis-rows.x_axis,rows.w_axis+rows.y_axis,rows.w_axis-rows.y_axis,rows.z_axis,rows.w_axis-rows.z_axis];
        let mut nearby = self.sounds.scan(life.time);
        let px_scale=rows.y_axis.truncate().length()*height as f32*0.5;
        for (pi,p) in self.populations.iter_mut().enumerate().filter(|(_,p)|p.near(eye)) {for gi in 0..p.enabled_groups(density) {
            let g=&p.groups[gi];let sp=SPECIES[g.sp];
            let pack=authored::pack_index(sp.model);
            let Reef::Ready(a)=&self.packs[pack] else {continue};
            let layer=sp.model-authored::PACKS[pack].first;
            let rig=&a.fish[layer];
            let s=p.clock(gi,life.time);
            let away=g.home+p.centre(g,s)-eye;
            if away.x.hypot(away.z)>(45.0+sp.length[1]+DRIFT)*U+g.spread*1.5 {continue;}
            let fresh=g.seen.wrapping_add(1)!=self.frame;
            let mut sun_share=None;
            p.groups[gi].seen=self.frame;
            for i in p.groups[gi].first..p.groups[gi].end {
            let (base,mut at,escape)=p.advance(gi,i,s,dt,life.scare,life.alarm,fresh);
            if let Some(t)=self.taken.iter().find(|t|(t.1,t.2)==(pi,i)) {
                match life.claims.iter().find(|c|c.id==t.0).map(|c|c.drawn_by) {
                    Some(DrawnBy::School(point))=>if let Some(point)=point {at=Vec3::from_array(point);},
                    Some(DrawnBy::Model(point)) if !life.models_drawn=>at=Vec3::from_array(point),
                    _=>{p.fish[i].shown=0.0;continue;}
                }
            }
            p.fish[i].shown=(p.fish[i].shown+dt*0.5).min(1.0);
            let length=p.fish[i].length;
            let dist=at.distance(eye);if dist>(45.0+length)*U{continue;}
            if escape && acoustics::ink_cue(sp.name).is_some() {
                if let Some(ink) = &mut self.ink {
                    ink.emit((pi, i), life.time, at, p.fish[i].rush, length, p.habitat.key.plane);
                }
            }
            // Hear animals behind the listener too. Only sample velocity for close movement.
            if let Some(scan) = &mut nearby {
                let plane = p.habitat.key.plane;
                if dist < 32.0*U && eye.y < plane + 3.0*U {
                    scan.consider(sp, &p.fish[i], at, dist/U, (plane-at.y)/U, eye.y < plane,
                        || p.velocity(gi,i,s,base)/U);
                }
            }
            let r=0.7*length*U;
            let outside=|plane:&glam::Vec4,at:Vec3|plane.dot(at.extend(1.0)) < -r*plane.truncate().length();
            let seen=!planes.iter().any(|plane|outside(plane,at));
            // A fish out of view still matters when its shadow falls into it.
            let casts=dist<SHADOW_REACH*U && life.sunlight.is_some_and(|sun| {
                let end=at+sun*SHADOW_DROP*U;
                seen || !planes.iter().any(|plane|outside(plane,at)&&outside(plane,end))
            });
            if !seen && !casts {continue;}
            let pixels=length*U*px_scale/dist.max(0.1*U);
            if pixels<1.2{continue;}
            let lod=if pixels>=320.0{0}else if pixels>=80.0{1}else if pixels>=22.0{2}else{3};
            let velocity=p.velocity(gi,i,s,base);
            let beats=p.beats(gi,i,life.time,s);
            let resting=sp.mode=="glide" && p.clock(gi,life.time+0.1)==s && p.fish[i].rush.length_squared()<0.01;
            let f=&mut p.fish[i];
            let ahead=velocity.normalize_or_zero();
            let dir=if ahead!=Vec3::ZERO{ahead}else if f.heading!=Vec3::ZERO{f.heading}else{Vec3::Z};
            // The turn per 1/30 s, smoothed over about 0.15 s.
            if f.heading!=Vec3::ZERO&&dt>0.0 {
                let turn=f.heading.cross(dir).y/(dt*30.0);
                f.bend=(f.bend+(turn-f.bend)*(1.0-(-dt*6.7).exp())).clamp(-0.3,0.3);
            }
            f.heading=dir;
            let (main,other,blend)=rig.motion(f,dir.y,resting,dt);
            let f=*f;
            let q=turned(dir);
            let phase=|clip:authored::Clip|(beats/f64::from(clip.seconds)).rem_euclid(1.0) as f32;
            let mut instance=Instance{pos:[at.x,at.y,at.z,length],q:q.to_array(),
                swim:[phase(main),main.first_matrix as f32,f.bend,layer as f32],
                fade:[1.0,0.0,rig.joints as f32,main.frames as f32],
                motion:[phase(other),other.first_matrix as f32,other.frames as f32,blend]};
            let smooth=|v:f32|{let t=v.clamp(0.0,1.0);t*t*(3.0-2.0*t)};
            let kind=sp.model*4+lod;
            // One light sample does for a school. Without sun there is no shadow.
            let strength=if !casts {0.0} else {life.sun_share.map_or(1.0,|share|*sun_share.get_or_insert_with(||share(at)))};
            if strength>0.02 {
                let mut caster=instance;caster.fade[0]=smooth(f.shown)*strength;
                if life.sun_share.is_some() {caster.fade[1]=p.habitat.bed_below(at);}
                if self.caster_plane.is_none_or(|(_,nearest)|dist<nearest) {self.caster_plane=Some((p.habitat.key.plane,dist));}
                self.casters.push((sp.model*4+(lod+1).min(3),caster));
            }
            if !seen {continue;}
            if dist>40.5*U || f.shown<1.0 {
                instance.fade[0]=(1.0-smooth((dist/U-40.5)/(45.0+length-40.5)))*smooth(f.shown);
                batches[kind].push(instance);
            } else if lod<3 && pixels<[320.0,80.0,22.0][lod]*1.15 {
                let threshold=[320.0,80.0,22.0][lod];
                let f=smooth((pixels-threshold)/(threshold*0.15));
                instance.fade[..2].copy_from_slice(&[f,0.0]);batches[kind].push(instance);
                instance.fade[..2].copy_from_slice(&[f,1.0]);batches[kind+1].push(instance);
            } else {batches[kind].push(instance);}
            }
        }}
        if let Some(scan) = nearby { self.sounds.finish(scan, life.time); }
        if let Some(ink) = &mut self.ink {
            ink.prepare(device, queue, (format, samples, super::depth_format()), vp, eye, life.time);
        }
        self.upload.clear();for (kind,b) in batches.iter().enumerate(){if !b.is_empty(){let start=self.upload.len() as u32;self.upload.extend_from_slice(b);self.draws.push((kind,start,self.upload.len() as u32));}}
        self.casters.sort_unstable_by_key(|c|c.0);
        for (kind,caster) in &self.casters {
            let at=self.upload.len() as u32;self.upload.push(*caster);
            match self.shadow_draws.last_mut() {
                Some(last) if last.0==*kind=>last.2=at+1,
                _=>self.shadow_draws.push((*kind,at,at+1)),
            }
        }
        if self.upload.is_empty(){return;}
        if self.gpu.as_ref().is_none_or(|g|g.capacity<self.upload.len()){
            self.gpu=Some(Gpu::new(device,(MAX_FISH*3).max(self.upload.len().next_power_of_two())));
        }
        let g=self.gpu.as_ref().unwrap();
        let dir=(-Vec3::from_array(sun.direction)).normalize_or_zero();let dir=if dir.length_squared()<0.1{Vec3::Y}else{dir};
        let light=Vec3::from_array(sun.color)*(sun.intensity/255.0).clamp(0.0,2.0)+Vec3::splat(0.06);
        queue.write_buffer(&g.instances,0,bytemuck::cast_slice(&self.upload));
        let frame=Frame{vp:vp.to_cols_array_2d(),eye:eye.extend(life.time.rem_euclid(60.0) as f32).to_array(),sun:dir.extend(f32::from(u8::from(format!=wgpu::TextureFormat::Rgba16Float))).to_array(),light:light.extend(0.0).to_array()};
        for (i,state) in self.packs.iter_mut().enumerate() {
            if !self.draws.iter().any(|d|authored::pack_index(d.0/4)==i) {continue;}
            if let Reef::Ready(a)=state {
                a.prepare(device,queue,&frame,format,samples,wire,receiver);
            }
        }
    }
    pub(super) fn casts_shadows(&self)->bool {!self.shadow_draws.is_empty()}
    /// Where the shadows laid over the scene lie, and their water plane. After `prepare`; `to_sun`: above the water.
    pub(super) fn decal_window(&self,to_sun:Vec3,eye:Vec3,forward:Vec3)->Option<(crate::ocean::FishShadowWindow,f32)> {
        let (plane,_)=self.caster_plane.filter(|_|self.casts_shadows())?;
        let eye=(eye-Vec3::Y*plane)/crate::ocean::OCEAN_UNITS_PER_METER;
        Some((crate::ocean::FishShadowWindow::new(to_sun.to_array(),eye.to_array(),forward)?,plane))
    }
    /// `plane`: the water's height in map units.
    pub(super) fn prepare_shadows(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,window:&crate::ocean::FishShadowWindow,plane:f32,format:wgpu::TextureFormat) {
        let frame=Frame{vp:[[0.0;4];4],eye:window.at,sun:[window.slope[0],window.slope[1],plane,0.0],light:[0.0;4]};
        for (i,state) in self.packs.iter_mut().enumerate() {
            if !self.shadow_draws.iter().any(|d|authored::pack_index(d.0/4)==i) {continue;}
            if let Reef::Ready(a)=state {a.prepare_shadow(device,queue,&frame,format);}
        }
    }
    pub(super) fn draw_shadows(&self,pass:&mut wgpu::RenderPass<'_>) {
        let Some(g)=&self.gpu else{return};
        pass.set_vertex_buffer(1,g.instances.slice(..));
        for (i,state) in self.packs.iter().enumerate() {
            let Reef::Ready(a)=state else {continue};
            let first=authored::PACKS[i].first*4;
            let mut draws=self.shadow_draws.iter().filter(|d|authored::pack_index(d.0/4)==i)
                .map(|&(k,s,e)|(k-first,s,e)).peekable();
            if draws.peek().is_some() {a.draw_shadow(pass,draws);}
        }
    }
    pub(super) fn draw(&self,pass:&mut wgpu::RenderPass<'_>){
        self.draw_animals(pass);
        if let Some(ink) = &self.ink { ink.draw(pass); }
    }
    fn draw_animals(&self,pass:&mut wgpu::RenderPass<'_>){
        let Some(g)=&self.gpu else{return};
        if self.draws.is_empty(){return;}
        pass.set_vertex_buffer(1,g.instances.slice(..));
        for (i,state) in self.packs.iter().enumerate() {
            let Reef::Ready(a)=state else {continue};
            let pack=authored::PACKS[i];
            let draws=self.draws.iter().filter(|d|authored::pack_index(d.0/4)==i)
                .map(|&(k,s,e)|(k-pack.first*4,s,e));
            if draws.clone().next().is_some(){a.draw(pass,self.wire_enabled,draws);}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_spear_hits_the_shape_of_the_fish() {
        // Flat and tall, 1 long: hit from the side, missed by as much from above.
        let half=Vec3::new(0.1,0.3,0.5);
        let t=enters(Vec3::new(-1.0,0.2,0.0),Vec3::new(1.0,0.2,0.0),half).unwrap();
        assert!((0.45..0.5).contains(&t));
        assert!(enters(Vec3::new(0.2,-1.0,0.0),Vec3::new(0.2,1.0,0.0),half).is_none());
        // Short of it, past it, and from inside.
        assert!(enters(Vec3::X*-1.0,Vec3::X*-0.5,half).is_none());
        assert!(enters(Vec3::X*0.5,Vec3::X,half).is_none());
        assert_eq!(enters(Vec3::ZERO,Vec3::X,half),Some(0.0));
        for ahead in [Vec3::X,Vec3::new(0.3,-0.5,0.8).normalize()] {assert!((turned(ahead)*Vec3::Z).distance(ahead)<1e-5);}
    }
}
