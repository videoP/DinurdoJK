//! Where the fish live and how they swim. Apart from the short flight from a player, all of it is a function
//! of the map, the server and the server's clock, so every client shows the same fish in the same places.
use glam::Vec3;
use std::sync::Arc;
use super::{SPECIES, Species, TAU};
use crate::ocean::{OCEAN_UNITS_PER_METER as U, OceanSurface, water_kind::WaterKind};

const MAX_SIDE: usize = 1025;
pub(super) const MAX_FISH: usize = 384; // Per density tier, per tile.
const DENSITY_TIERS: usize = 4;
// Every tile of water gets its own set of species; larger surfaces grow the tiles.
const TILE_METERS: f32 = 80.0;
const MAX_TILES_SIDE: usize = 12;
// How far a school can wander outside the tile that owns it.
const TILE_MARGIN_METERS: f32 = 60.0;
// Water area (m2) that supports the whole species list. Less water holds fewer and smaller schools.
const FULL_WATER: f32 = 4000.0;
// Fish at least this long (m) are rationed in small water.
const LARGE: f32 = 0.85;
// Directions in which each school knows how far the open water reaches.
const RAYS: usize = 32;
// Furthest a frightened fish leaves its path (m), and how quickly it returns (rad/s).
pub(super) const DRIFT: f32 = 8.0;
/// A shot frightens fish this far (m) from the diver. They react after the shortest to the longest time, and dart this long.
const ALARM_REACH: f32 = 10.0;
const ALARM_REACTION: (f32, f32) = (0.08, 0.28);
const ALARM_SECONDS: f32 = 0.5;
const CALM: f32 = 0.6;

// A fixed map-space raster per authored water surface, not a camera-centred window.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct HabitatKey { pub slot: usize, pub origin: [f32; 2], pub size: [usize; 2], pub cell: f32, pub plane: f32 }
impl HabitatKey {
    pub fn new(slot: usize, s: &OceanSurface) -> Option<Self> {
        let extent = [(s.maximum[0]-s.minimum[0]).max(0.0), (s.maximum[1]-s.minimum[1]).max(0.0)];
        if !extent.iter().all(|v| v.is_finite()) { return None; }
        // Keep metre resolution on ordinary maps. The existing BSP raster has a
        // 1025-sample limit; enlarge the spacing only for exceptionally large surfaces.
        let cell = U.max(extent[0].max(extent[1])/(MAX_SIDE-6) as f32);
        let origin = [s.minimum[0]-2.0*cell,s.minimum[1]-2.0*cell];
        let size = extent.map(|v| ((v/cell).ceil() as usize+5).clamp(5,MAX_SIDE));
        Some(Self { slot, origin, size, cell, plane: s.plane_height })
    }
}
// Over water deeper than their authored band, open-water species stay in the top layer.
const DEEP_SWIM_METERS: f32 = 20.0;
// Chance per tile and density tier that a species with no in-band water spawns over
// deeper water instead. Reef, bottom and nursery species never do.
fn deep_water_chance(name: &str) -> f32 {
    match name {
        "cardinalShoal" | "durgonShoal" => 0.35,
        "idolShoal" => 0.30,
        "wrasseShoal" => 0.25,
        "aweoweoShoal" | "OcellatedEagleRay" | "BottlenoseDolphin" => 0.20,
        "GreenSeaTurtle" | "LeatherbackTurtleAdult" | "napoleonWrasse" | "OceanSunfish" => 0.15,
        _ => 0.0,
    }
}
/// `swell`: the sea state's surf depth (m), 0 for flat water. Fish need that much more water under them and
/// swim at least that far below the still surface, so a wave trough does not leave them in the air.
pub(super) struct Habitat { pub key: HabitatKey, pub bed: Arc<Vec<f32>>, pub swell: f32, pub kind: WaterKind }
/// The one fish of fresh water, until there are models of freshwater fish: a puffer whose young live in estuaries.
const FRESH_FISH: &str = "WhiteSpottedPufferfish";
/// Ponds are shallower than reefs: the water (m) it needs there, and how many a full tile holds.
const FRESH_MIN_DEPTH: f32 = 0.6;
const FRESH_BUDGET: f32 = 8.0;
impl Habitat {
    /// Metres from `p` down to the lowest bed corner around it.
    pub fn bed_below(&self, p: Vec3) -> f32 {
        let [nx,nz]=self.key.size;
        let x=((p.x-self.key.origin[0])/self.key.cell).clamp(0.0,(nx-2) as f32) as usize;
        let z=((p.z-self.key.origin[1])/self.key.cell).clamp(0.0,(nz-2) as f32) as usize;
        let bed=[z*nx+x,z*nx+x+1,(z+1)*nx+x,(z+1)*nx+x+1].into_iter()
            .map(|i|self.bed[i]).filter(|h|h.is_finite()).fold(0.0,f32::min);
        ((p.y-self.key.plane-bed)/U).max(0.0)
    }
    /// Lowest and highest swimming height, or None outside suitable water.
    fn column(&self, p: Vec3, sp: Species, length: f32) -> Option<(f32,f32)> {
        let x = (p.x-self.key.origin[0])/self.key.cell;
        let z = (p.z-self.key.origin[1])/self.key.cell;
        let [nx,nz] = self.key.size;
        if x < 0.0 || z < 0.0 || x >= (nx-1) as f32 || z >= (nz-1) as f32 { return None; }
        let (x,z)=(x.floor() as usize,z.floor() as usize);
        let mut floor = f32::NEG_INFINITY;
        for dz in 0..=1 { for dx in 0..=1 {
            let h = self.bed[(z+dz)*nx+x+dx];
            if !h.is_finite() || h >= 0.0 { return None; }
            floor=floor.max(h);
        }}
        let least=if self.kind==WaterKind::Fresh {FRESH_MIN_DEPTH} else {sp.min_depth};
        if -floor/U < least+self.swell { return None; }
        let (lo,hi)=self.limits(floor,sp,length,deep_water_chance(sp.name) > 0.0);
        (lo<hi).then_some((lo,hi))
    }
    fn limits(&self, floor: f32, sp: Species, length: f32, deep: bool) -> (f32,f32) {
        let floor=if deep { floor.max(-DEEP_SWIM_METERS*U) } else { floor };
        let lo=self.key.plane+floor+(if sp.mode=="bed" {length*0.12} else if sp.mode=="glide" {0.04} else {0.18+length*0.35})*U;
        let hi=self.key.plane+(sp.ceiling.min(-0.15).min(-self.swell)-length*0.20)*U;
        (lo,hi)
    }
    /// `column` without its steps between cells: never below the cell's highest corner.
    fn smooth_column(&self, p: Vec3, sp: Species, length: f32, deep: bool) -> (f32,f32) {
        let [nx,nz]=self.key.size;
        let x=((p.x-self.key.origin[0])/self.key.cell).clamp(1.0,(nx-3) as f32);
        let z=((p.z-self.key.origin[1])/self.key.cell).clamp(1.0,(nz-3) as f32);
        let (ix,iz)=(x as usize,z as usize);
        let top=|x:usize,z:usize| {
            let mut top=f32::NEG_INFINITY;
            for z in z-1..=(z+1).min(nz-1) { for x in x-1..=(x+1).min(nx-1) {
                let h=self.bed[z*nx+x];
                if h.is_finite() && h<0.0 { top=top.max(h); }
            }}
            if top.is_finite() { top } else { 0.0 }
        };
        let (fx,fz)=(x-ix as f32,z-iz as f32);
        let near=top(ix,iz)*(1.0-fx)+top(ix+1,iz)*fx;
        let far=top(ix,iz+1)*(1.0-fx)+top(ix+1,iz+1)*fx;
        let (lo,hi)=self.limits(near*(1.0-fz)+far*fz,sp,length,deep);
        (lo.min(hi),hi)
    }
    /// Open water around `home` in every direction, up to `reach` metres.
    fn rays(&self, home: Vec3, sp: Species, length: f32, reach: f32) -> [f32; RAYS] {
        let step=self.key.cell;
        std::array::from_fn(|i| {
            let a=i as f32/RAYS as f32*TAU;
            let d=Vec3::new(a.cos(),0.0,a.sin());
            let mut r=0.0;
            while r<reach*U && self.column(home+d*(r+step),sp,length).is_some() { r+=step; }
            r.min(reach*U)
        })
    }
}
struct Rng(u32);
impl Rng {
    fn next(&mut self)->f32 { self.0=self.0.wrapping_add(0x6d2b79f5); let mut t=self.0; t=(t^(t>>15)).wrapping_mul(t|1); t^=t.wrapping_add((t^(t>>7)).wrapping_mul(t|61)); ((t^(t>>14))>>8) as f32 / 16777216.0 }
    fn range(&mut self,a:f32,b:f32)->f32 { a+(b-a)*self.next() }
    fn angle(&mut self)->f32 { self.next()*TAU }
}
/// An angle that has turned at `rate` since server time zero. f64, as servers run for weeks.
fn turn(time: f64, rate: f32, phase: f32) -> f32 {
    (time*f64::from(rate)+f64::from(phase)).rem_euclid(std::f64::consts::TAU) as f32
}
fn flat(angle: f32, radius: f32) -> Vec3 { Vec3::new(angle.cos()*radius,0.0,angle.sin()*radius) }

#[derive(Clone,Copy)]
pub(super) struct Fish {
    pub length: f32, pub seed: f32,
    /// Place in the school: distance from its centre (0..1), direction, height (-1..1).
    spot: [f32; 3],
    phase: [f32; 2], depth: f32, beat: f32,
    // Local to this client: the flight from players, and what the drawing smooths over time.
    pub drift: Vec3, pub rush: Vec3, extra: f32,
    pub steering: super::authored::Steering,
    pub heading: Vec3, pub bend: f32, pub shown: f32,
}
#[derive(Clone, Copy, PartialEq)]
enum Shape { School, Ball, Hover }
pub(super) struct Group {
    pub sp: usize, pub first: usize, pub end: usize, pub home: Vec3,
    shape: Shape, deep: bool,
    /// Control points of a closed curve round `home` that stays inside the water.
    clear: [f32; RAYS],
    radius: f32, pub spread: f32, wander: f32,
    rate: f32, spin: f32, rise: f32, depth: f32, sway: f32, phase: [f32; 4],
    /// Bait school that this patrol circles. Always an earlier group, so it is shown whenever this one is.
    follow: Option<usize>,
    pub seen: u32,
}
impl Group {
    /// Uniform cubic B-spline: a weighted mean of its control points, so it cannot leave the water.
    fn clear_at(&self, angle: f32) -> f32 {
        let u=(angle/TAU).rem_euclid(1.0)*RAYS as f32;
        let i=(u as usize).min(RAYS-1);
        let t=u-i as f32;
        let c=|k:usize| self.clear[(i+RAYS+k-1)%RAYS];
        let v=(1.0-t).powi(3)*c(0)+(3.0*t*t*t-6.0*t*t+4.0)*c(1)+(-3.0*t*t*t+3.0*t*t+3.0*t+1.0)*c(2)+t*t*t*c(3);
        (v/6.0).max(0.05*U)
    }
    /// Eases an offset from `home` to a stop before the shore.
    fn hold(&self, p: Vec3) -> Vec3 {
        let r=p.length();
        let limit=self.clear_at(p.z.atan2(p.x));
        let (soft,rest)=(limit*0.7,limit*0.3);
        if r<=soft { p } else { p*((soft+rest*(1.0-(-(r-soft)/rest).exp()))/r) }
    }
}
pub(super) struct Population {
    pub habitat: Arc<Habitat>,
    // Home-sampling range in habitat cells: [min x, max x, min z, max z].
    tile: [f32; 4], pub fish: Vec<Fish>,
    // Whole groups, and cumulative tier boundaries. A density edit selects a prefix of groups.
    pub groups: Vec<Group>, tier_ends: [usize; DENSITY_TIERS],
}
fn density_group_count(tier_ends: &[usize; DENSITY_TIERS], density: f32) -> usize {
    let density = if density.is_finite() { density.clamp(0.0, DENSITY_TIERS as f32) } else { 1.0 };
    let full = density.floor() as usize;
    let base = if full == 0 { 0 } else { tier_ends[full - 1] };
    if full == DENSITY_TIERS { return base; }
    let fraction = density - full as f32;
    base + ((tier_ends[full] - base) as f32 * fraction).ceil() as usize
}
impl Population {
    pub fn tiles(habitat: Habitat, server: u32) -> Vec<Self> {
        let habitat=Arc::new(habitat);
        let key=habitat.key;
        let span=key.size.map(|n|(n-3) as f32);
        let side=span.map(|v|((v*key.cell/(TILE_METERS*U)).ceil() as usize).clamp(1,MAX_TILES_SIDE));
        let step=[span[0]/side[0] as f32,span[1]/side[1] as f32];
        // Each tile has its own random numbers, so the order they are built in does not matter.
        let mut tiles=crate::ocean::coast_bed::background_map(side[0]*side[1],|i| {
            let (x,z)=(i%side[0],i/side[0]);
            let tile=[1.0+x as f32*step[0],1.0+(x+1) as f32*step[0],1.0+z as f32*step[1],1.0+(z+1) as f32*step[1]];
            let mut p=Self::empty(Arc::clone(&habitat),tile);
            p.seed((z*MAX_TILES_SIDE+x) as u32,server);
            p
        });
        tiles.retain(|p|!p.fish.is_empty());
        // Keep a record of a fishless surface so it is not requested again.
        if tiles.is_empty() { tiles.push(Self::empty(habitat,[0.0;4])); }
        tiles
    }
    fn empty(habitat: Arc<Habitat>, tile: [f32;4]) -> Self {
        Self { habitat, tile, fish:Vec::new(),groups:Vec::new(),tier_ends:[0; DENSITY_TIERS] }
    }
    pub fn near(&self, eye: Vec3) -> bool {
        let k=&self.habitat.key;
        let at=|axis:usize,cells:f32|k.origin[axis]+cells*k.cell;
        let dx=(at(0,self.tile[0])-eye.x).max(eye.x-at(0,self.tile[1])).max(0.0);
        let dz=(at(1,self.tile[2])-eye.z).max(eye.z-at(1,self.tile[3])).max(0.0);
        dx.hypot(dz) < (65.0+TILE_MARGIN_METERS)*U
    }
    /// Swimmable area of the tile in square metres.
    fn water_area(&self) -> f32 {
        let h=&self.habitat;let [nx,nz]=h.key.size;
        let range=|a:f32,b:f32,n:usize| (a as usize)..(b.ceil() as usize).min(n);
        let wet=range(self.tile[2],self.tile[3],nz).map(|z| range(self.tile[0],self.tile[1],nx)
            .filter(|&x|{let v=h.bed[z*nx+x];v.is_finite()&&v < -0.5*U}).count()).sum::<usize>();
        wet as f32*(h.key.cell/U).powi(2)
    }
    fn seed(&mut self, tile_id: u32, server: u32) {
        self.fish.clear(); self.groups.clear();
        let area=self.water_area();
        if area<=0.0 { return; }
        let share=(area/FULL_WATER).min(1.0);
        let fresh=self.habitat.kind==WaterKind::Fresh;
        let most=if fresh {FRESH_BUDGET} else {35.0};
        let budget=((most*share).ceil() as usize).max(1);
        let mut large=if share>=1.0 { usize::MAX } else { (share*6.0).ceil() as usize };
        let h=Arc::clone(&self.habitat);
        // The surface's slot is not used: it can depend on local water settings.
        let mut rng=Rng(h.key.origin[0].to_bits().rotate_left(11)^h.key.origin[1].to_bits().rotate_left(23)
            ^h.key.plane.to_bits().rotate_left(5)^server.wrapping_mul(83492791)^tile_id.wrapping_mul(2654435761));
        // Upstream homes are hand-authored around its reef/bay. For BSP maps,
        // search the corresponding depth bands in the real water footprint.
        // All tiers are built here, independent of the camera and of the density setting.
        for tier in 0..DENSITY_TIERS {
            let (tier_start,tier_groups)=(self.fish.len(),self.groups.len());
            let mut giants=0;
            let mut order:Vec<usize>=if fresh {SPECIES.iter().position(|sp|sp.name==FRESH_FISH).into_iter().cycle().take(budget).collect()}
                else {(0..SPECIES.len()).collect()};
            for i in (1..order.len()).rev(){let j=(rng.next()*(i+1) as f32) as usize;order.swap(i,j);}
            for spid in order {
                if self.groups.len()-tier_groups>=budget {break;}
                let mut sp=SPECIES[spid];let longest=sp.length[1];
                if fresh {sp.band=[FRESH_MIN_DEPTH,f32::INFINITY];}
                if longest>=LARGE && large==0 {continue;}
                if sp.mode=="giant" && (giants>0 || rng.next()>0.08) {continue;}
                let count=match sp.mode {"bait"=>64,"fry"=>32,"school"=>24,"shoal"=>10,"mill"|"hover"=>16,"forage"=>8,"pair"=>2,"patrol"=>6,_=>1};
                let count=if count>2 {((count as f32*share.sqrt()).round() as usize).max(3)} else {count};
                if self.fish.len()-tier_start+count>MAX_FISH {continue;}
                let length=(sp.length[0]+longest)*0.5;
                let shape=match sp.mode {"bait"|"mill"=>Shape::Ball,"hover"=>Shape::Hover,_=>Shape::School};
                let spread=match sp.mode {
                    "hover"=>sp.home_radius,"mill"=>sp.home_radius*0.9,
                    _ if count>1=>length*sp.sep*0.75*(count as f32).cbrt(),
                    _=>0.0,
                };
                let roam=match sp.mode {
                    "hover"=>0.0,"mill"=>0.4,"bait"=>sp.home_radius*0.3,"lurk"=>sp.home_radius,
                    "pair"=>sp.home_radius*rng.range(0.5,1.0),
                    "patrol"|"cruise"|"turtle"|"glide"|"giant"=>sp.home_radius*0.65,
                    _=>sp.home_radius.min(12.0)*0.65,
                };
                // Larger fish need open water around them, not just enough depth.
                let (room,reach)=if sp.mode=="giant" || longest>=3.0 {(longest*2.5,longest*4.0)}else if longest>=0.3 {(longest*6.0,longest*10.0)} else {(0.5,0.0)};
                let reach=(roam+spread*1.5+1.0).max(reach);
                let mut found=None;let mut probes=0;
                // Prefer the authored depth band; only then consider deeper water.
                'search: for deep in [false,true] {
                    if deep && rng.next()>=deep_water_chance(sp.name) {break;}
                    for _ in 0..160 {
                        let p=Vec3::new(h.key.origin[0]+rng.range(self.tile[0],self.tile[1])*h.key.cell,h.key.plane,h.key.origin[1]+rng.range(self.tile[2],self.tile[3])*h.key.cell);
                        let Some((lo,hi))=h.column(p,sp,longest) else{continue};
                        // For open-water species this saturates at DEEP_SWIM_METERS.
                        // The authored bands start below the surf, so shallow species move out with it.
                        let depth=(h.key.plane-lo)/U+if sp.mode=="glide" {0.04}else{0.18+longest*0.35}-h.swell;
                        if depth<sp.band[0]||(!deep&&depth>sp.band[1]) {continue;}
                        probes+=1;
                        if probes>24 {break 'search;}
                        let rays=h.rays(p,sp,longest,reach);
                        if mean(&rays)<room {continue;}
                        found=Some((Vec3::new(p.x,(lo+hi)*0.5,p.z),rays,hi-lo));break 'search;
                    }
                }
                let Some((mut home,mut rays,height))=found else{continue};
                // Jacks patrol a bait school when one is close enough.
                let mut follow=None;
                if sp.mode=="patrol" {
                    let bait=self.groups.iter().position(|g|SPECIES[g.sp].mode=="bait"&&g.home.distance(home)<30.0*U);
                    if let Some(i)=bait {
                        let g=&self.groups[i];
                        let around=h.rays(g.home,sp,longest,g.radius/U+8.0+spread);
                        if mean(&around)>=3.0 {follow=Some(i);home=g.home;rays=around;}
                    }
                }
                let open=mean(&rays);
                let spread=spread.min(open*0.6);
                let radius=if count==1 {roam.max(length*1.5)}else{roam}.min(open*0.7);
                let speed=sp.cruise*length*if sp.mode=="lurk"{0.6}else{1.0};
                let side=if rng.next()<0.5{-1.0}else{1.0};
                let rate=if follow.is_some() {speed*1.3/6.0} else if radius>0.05 {(speed/radius).min(0.5)} else {0.0};
                let wander=match shape {Shape::Hover=>(spread*0.12).max(length*1.5),_=>spread*0.3};
                let spin=match shape {
                    _ if spread<=0.0=>0.0,
                    Shape::Ball=>(speed/spread).min(1.0)*side,
                    Shape::School=>(0.6*speed/spread).min(1.0),
                    Shape::Hover=>(0.6*speed/wander).min(1.0)*side,
                };
                let sway=(sp.depth[1]-sp.depth[0])*0.25;
                let climb=(sway*height/U).max(0.01);
                let first=self.fish.len();
                for _ in 0..count {
                    self.fish.push(Fish{length:rng.range(sp.length[0],longest),seed:rng.next()*0.9,
                        spot:[rng.next().sqrt(),rng.angle(),rng.range(-1.0,1.0)],phase:[rng.angle(),rng.angle()],
                        depth:rng.range(sp.depth[0],sp.depth[1]),beat:rng.next(),
                        drift:Vec3::ZERO,rush:Vec3::ZERO,extra:0.0,heading:Vec3::ZERO,steering:Default::default(),bend:0.0,shown:1.0});
                }
                if sp.mode=="giant" {giants+=1;}
                self.groups.push(Group{sp:spid,first,end:self.fish.len(),home,shape,deep:deep_water_chance(sp.name)>0.0,
                    // The lowest nearby ray, so that the curve between two rays stays under both.
                    clear:std::array::from_fn(|i|(0..5).map(|k|rays[(i+RAYS+k-2)%RAYS]).fold(f32::INFINITY,f32::min)),
                    radius:radius*U,spread:spread*U,wander:wander*U,rate:rate*side,spin,rise:(0.41*rate).min(0.25*speed/climb),
                    depth:rng.range(sp.depth[0],sp.depth[1]),sway,
                    phase:[rng.angle(),rng.angle(),rng.angle(),rng.angle()],follow,seen:0});
                if longest>=LARGE {large-=1;}
            }
            self.tier_ends[tier] = self.groups.len();
        }
    }
    pub fn enabled_groups(&self, density: f32) -> usize { density_group_count(&self.tier_ends, density) }
    pub fn enabled_count(&self, density: f32) -> usize {
        self.enabled_groups(density).checked_sub(1).map_or(0,|last|self.groups[last].end)
    }
    /// Time spent swimming. Only stingrays differ from the server clock: they rest on the bottom.
    pub fn clock(&self, g: usize, time: f64) -> f64 {
        let g=&self.groups[g];
        if SPECIES[g.sp].mode!="glide" {return time;}
        // 52 s of every 65 s, easing in and out over 3 s.
        let time=time+f64::from(g.phase[2])*10.0;
        let round=(time/65.0).floor();let u=time-round*65.0;
        round*49.0+if u<3.0 {u*u/6.0} else if u<49.0 {u-1.5} else if u<52.0 {49.0-(52.0-u).powi(2)/6.0} else {49.0}
    }
    /// The school's centre relative to its home.
    pub fn centre(&self, g: &Group, s: f64) -> Vec3 {
        if let Some(bait)=g.follow {
            // Circle the bait, now and then cutting through it.
            let dash=(0.5+0.5*turn(s,0.4,g.phase[1]).sin()).powi(6);
            return self.centre(&self.groups[bait],s)+flat(turn(s,g.rate,g.phase[0]),(6.0-5.0*dash)*U);
        }
        let angle=turn(s,g.rate,g.phase[0])+0.35*turn(s,g.rate*0.53,g.phase[1]).sin();
        flat(angle,g.radius*(0.75+0.25*turn(s,g.rate*1.7,g.phase[2]).sin()))
    }
    /// Where the fish is after `s` seconds of swimming, before any flight.
    pub fn at(&self, g: &Group, f: &Fish, s: f64) -> Vec3 {
        let sp=SPECIES[g.sp];
        let place=match g.shape {
            Shape::Ball=>flat(turn(s,g.spin,f.phase[0]),g.spread*(0.3+0.7*f.spot[0])),
            Shape::School=>flat(f.spot[1],g.spread*f.spot[0])
                +Vec3::new(turn(s,g.spin,f.phase[0]).sin(),0.0,turn(s,g.spin*0.73,f.phase[1]).sin())*g.wander,
            Shape::Hover=>flat(f.spot[1],g.spread*f.spot[0])
                +flat(turn(s,g.spin,f.phase[0]),g.wander*(1.0+0.3*turn(s,g.spin*0.37,f.phase[1]).sin())),
        };
        let mut p=g.home+g.hold(self.centre(g,s)+place);
        let (lo,hi)=self.habitat.smooth_column(p,sp,f.length,g.deep);
        let mut depth=if g.shape==Shape::Hover {f.depth} else {g.depth+g.sway*turn(s,g.rise,g.phase[3]).sin()};
        if sp.mode=="turtle" {
            // Up for a breath every 130 s: 30 s up, 5 s at the surface, 30 s down.
            let u=(s+f64::from(g.phase[1])*20.0).rem_euclid(130.0) as f32;
            let k=(u/30.0).min((65.0-u)/30.0).clamp(0.0,1.0);
            depth+=(0.98-depth)*k*k*(3.0-2.0*k);
        }
        let layer=if g.shape==Shape::Hover {0.0} else {f.spot[2]*g.spread*0.4};
        p.y=(lo+(hi-lo)*depth.clamp(0.0,1.0)+layer).clamp(lo,hi);
        p
    }
    /// Swimming velocity at `s`, given the position there. Keeps its direction while a ray rests.
    pub fn velocity(&self, g: usize, i: usize, s: f64, at: Vec3) -> Vec3 {
        (self.at(&self.groups[g],&self.fish[i],s+0.1)-at)*10.0+self.fish[i].rush
    }
    /// Tail beats since server time zero, plus those spent fleeing.
    pub fn beats(&self, g: usize, i: usize, time: f64, s: f64) -> f64 {
        let sp=SPECIES[self.groups[g].sp];let f=&self.fish[i];
        time*f64::from(sp.freq[0])+s*f64::from(sp.freq[1]*sp.cruise)+f64::from(f.beat+f.extra)
    }
    /// Moves a fish away from `scare` (eyes, and how many times further than usual they frighten) and back towards its path. Returns the path position, displaced position and start of an escape burst.
    pub fn advance(&mut self, g: usize, i: usize, s: f64, dt: f32, scare: &[(Vec3,f32)], alarm: Option<super::Alarm>, fresh: bool) -> (Vec3,Vec3,bool) {
        let base=self.at(&self.groups[g],&self.fish[i],s);
        let sp=SPECIES[self.groups[g].sp];
        let f=&mut self.fish[i];
        if fresh {f.drift=Vec3::ZERO;f.rush=Vec3::ZERO;f.heading=Vec3::ZERO;f.steering=Default::default();f.bend=0.0;f.shown=1.0;}
        let scale=f.length*U;
        let mut push=Vec3::ZERO;
        for &(eye,wary) in scare {
            let reach=sp.flee*wary*U;
            let away=base+f.drift-eye;let distance=away.length();
            if distance<reach {
                let k=1.0-distance/reach;let d=away.normalize_or_zero();
                push+=Vec3::new(d.x,d.y*0.4,d.z)*(k*k*12.0+k*3.0)*sp.accel*scale;
            }
        }
        let mut burst=sp.burst;
        if let Some(alarm)=alarm.filter(|_|sp.flee>0.0) {
            // Every fish has its own reaction time. Then it darts out of the way of the spear, and off.
            let t=alarm.age-(ALARM_REACTION.0+(ALARM_REACTION.1-ALARM_REACTION.0)*f.seed);
            let away=base+f.drift-alarm.at;
            if (0.0..ALARM_SECONDS).contains(&t) && away.length()<ALARM_REACH*U {
                let beside=away-alarm.along*away.dot(alarm.along);
                // One right on the line goes to the side its seed says.
                let side=Vec3::Y.cross(alarm.along).normalize_or(Vec3::X)*if f.seed*16.0%1.0<0.5 {1.0}else{-1.0};
                let flat=Vec3::new(beside.x,beside.y*0.5,beside.z);
                let d=(flat+side*0.1*U).normalize_or(side)+alarm.along*0.4;
                burst*=1.6;
                push+=d.normalize_or(side)*burst*scale*12.0;
            }
        }
        if push==Vec3::ZERO && f.drift==Vec3::ZERO && f.rush==Vec3::ZERO {return (base,base,false);}
        let threshold = (super::INK_SPEED * scale).powi(2);
        let starting = push != Vec3::ZERO && f.rush.length_squared() <= threshold;
        f.rush+=(push-f.drift*(CALM*CALM)-f.rush*(2.0*CALM))*dt;
        f.rush=f.rush.clamp_length_max(burst*scale);
        f.drift=(f.drift+f.rush*dt).clamp_length_max(DRIFT*U);
        f.extra+=sp.freq[1]*f.rush.length()/scale*dt;
        if push==Vec3::ZERO && f.drift.length()<0.005*U && f.rush.length()<0.005*U {f.drift=Vec3::ZERO;f.rush=Vec3::ZERO;}
        let f=self.fish[i];
        let escape = starting && f.rush.length_squared() > threshold && f.rush.dot(push) > 0.0;
        (base,self.displaced(g,&f,base),escape)
    }
    /// A fish's path position plus its flight, kept inside the water.
    pub fn displaced(&self, g: usize, f: &Fish, base: Vec3) -> Vec3 {
        if f.drift==Vec3::ZERO {return base;}
        let group=&self.groups[g];
        let away=base+f.drift-group.home;
        let level=Vec3::new(away.x,0.0,away.z);
        let mut p=group.home+level.clamp_length_max(group.clear_at(level.z.atan2(level.x)));
        let (lo,hi)=self.habitat.smooth_column(p,SPECIES[group.sp],f.length,group.deep);
        p.y=(base.y+f.drift.y).clamp(lo,hi);
        p
    }
    /// Open water all the way to a lure. The last stretch may be shallower than the fish likes.
    pub fn open_to(&self, from: Vec3, lure: Vec3, sp: Species, length: f32) -> bool {
        let way=Vec3::new(lure.x-from.x,0.0,lure.z-from.z);
        let distance=way.length();let direction=way.normalize_or_zero();
        let mut r=0.0;
        while r<distance-1.5*U {
            if self.habitat.column(from+direction*r,sp,length).is_none() {return false;}
            r+=self.habitat.key.cell;
        }
        true
    }
}
fn mean(rays: &[f32; RAYS]) -> f32 { rays.iter().sum::<f32>()/(RAYS as f32*U) }

#[cfg(test)]
mod tests {
    use super::*;

    /// A square pool of the given side and depth in metres, dry all round.
    fn pool(side: usize, depth: f32, server: u32) -> Vec<Population> {
        let n=side+5;
        let bed=(0..n*n).map(|i|{
            let (x,z)=(i%n,i/n);
            if (2..n-2).contains(&x)&&(2..n-2).contains(&z) {-depth*U} else {f32::NAN}
        }).collect();
        Population::tiles(Habitat{key:HabitatKey{slot:0,origin:[0.0;2],size:[n,n],cell:U,plane:0.0},bed:Arc::new(bed),swell:0.0,kind:WaterKind::Salt},server)
    }
    fn total(tiles: &[Population], density: f32) -> usize { tiles.iter().map(|p|p.enabled_count(density)).sum() }

    #[test]
    fn density_selects_monotonic_complete_group_prefixes() {
        let tiers = [8, 15, 24, 30];
        for (density, expected) in [(0.25,2),(0.5,4),(1.0,8),(1.5,12),(2.0,15),(4.0,30),(99.0,30),(f32::NAN,8)] {
            assert_eq!(density_group_count(&tiers,density),expected);
        }
        assert_eq!(density_group_count(&[0,0,0,0],4.0),0);
    }
    #[test]
    fn small_pools_hold_few_fish_and_no_giants() {
        for server in 0..20 {
            let small=pool(14,7.0,server);
            assert!(total(&small,1.0)<=40 && total(&small,4.0)<=160);
            assert!(small.iter().flat_map(|p|&p.groups).all(|g|SPECIES[g.sp].length[1]<1.2));
            assert!(total(&pool(80,7.0,server),1.0)>4*total(&small,1.0));
        }
    }
    #[test]
    fn every_client_sees_the_same_fish_and_they_stay_in_the_water() {
        let (a,b,c)=(pool(40,8.0,7),pool(40,8.0,7),pool(40,8.0,8));
        let place=|tiles:&[Population],time:f64| tiles.iter().flat_map(|p|p.groups.iter().enumerate().flat_map(move |(i,g)|{
            let s=p.clock(i,time);
            p.fish[g.first..g.end].iter().map(move |f|p.at(g,f,s)).collect::<Vec<_>>()
        })).collect::<Vec<_>>();
        for step in 0..40 {
            let time=1_000_000.0+f64::from(step)*7.3;
            let now=place(&a,time);
            assert!(!now.is_empty() && now==place(&b,time) && now!=place(&c,time));
            for p in &now {
                assert!((2.0..=42.0).contains(&(p.x/U)) && (2.0..=42.0).contains(&(p.z/U)) && p.y<0.0 && p.y> -8.0*U);
            }
            // No jumps: nothing moves faster than a dash.
            for (p,q) in now.iter().zip(place(&a,time+0.05)) {assert!(p.distance(q)<0.4*U);}
        }
    }
    #[test]
    fn a_scared_fish_returns_to_the_shared_path() {
        let mut tiles=pool(40,8.0,7);
        let p=&mut tiles[0];
        let (base,_,_)=p.advance(0,0,0.0,0.05,&[],None,true);
        let eye=base+Vec3::new(0.5*U,0.0,0.0);
        for _ in 0..40 {p.advance(0,0,0.0,0.05,&[(eye,1.0)],None,false);}
        let (base,now,_)=p.advance(0,0,0.0,0.05,&[(eye,1.0)],None,false);
        assert!(now.distance(base)>0.05*U);
        for _ in 0..1200 {p.advance(0,0,0.0,0.05,&[],None,false);}
        let (base,now,_)=p.advance(0,0,0.0,0.05,&[],None,false);
        assert_eq!(base,now);
    }
}
