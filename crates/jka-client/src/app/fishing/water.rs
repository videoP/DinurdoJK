//! CPU water contact: collision volumes, visible sheets, exact promoted footprints,
//! and authored oceans. A confirmed wet crossing is not vetoed by a depth estimate.
use super::{contents, hit_point, trace, Water, BAD_LIQUID, SOLID, U, WATER};
use crate::{ocean::{authoring::AuthoredOcean, appearance::PromotedOcean}, scene};
use glam::Vec3;
use jka_assets::bsp::{MarkSurfaces, bathymetry::FootprintTriangle};
use jka_movement::{TraceResult, TraceWorld};

pub(super) struct WaterMap<'a> {
    pub sheets: Option<&'a MarkSurfaces>,
    pub oceans: &'a [AuthoredOcean],
    pub footprints: &'a [(u32, f32, Vec<FootprintTriangle>)],
    pub promoted: &'a [PromotedOcean],
}
pub(super) enum Contact { Clear, Ground(Vec3), Water(Vec3, Water) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source { Brush, Contents, Sheet, Promoted, Authored }
#[derive(Clone, Copy)]
struct Surface { fraction: f32, point: Vec3, source: Source, water: bool }
fn native(p: Vec3) -> [f32;3] { scene::jka_position((p*U).to_array()) }
fn render(p: [f32;3]) -> Vec3 { Vec3::from_array(scene::render_position(p))/U }
fn is_water(bits: i32) -> bool { bits & WATER != 0 && bits & BAD_LIQUID == 0 }
fn choose(best: &mut Option<Surface>, candidate: Surface) {
    if (0.0..=1.0).contains(&candidate.fraction) && candidate.point.is_finite()
        && best.is_none_or(|old| candidate.fraction < old.fraction) {
        *best=Some(candidate);
    }
}
fn plane_fraction(hit: &TraceResult, from: Vec3, to: Vec3) -> Option<f32> {
    let n=Vec3::from_array(hit.normal);
    let a=Vec3::from_array(native(from));
    let b=Vec3::from_array(native(to));
    let denom=n.dot(b-a);
    if denom.abs()<1e-6 || !hit.distance.is_finite() {return None;}
    let t=(hit.distance-n.dot(a))/denom;
    // Only trust planes consistent with the swept collision. The engine's
    // reported fraction includes the clip epsilon; on a grazing hit that can
    // be considerably earlier than the actual plane crossing.
    (t.is_finite() && t>=hit.fraction-0.002).then_some(t)
}
fn covers(p:[f32;2], t:FootprintTriangle)->bool {
    let edge=|a:[f32;2], b:[f32;2]| (b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0]);
    let e=[edge(t[0],t[1]),edge(t[1],t[2]),edge(t[2],t[0])];
    let area=(t[1][0]-t[0][0])*(t[2][1]-t[0][1])-(t[1][1]-t[0][1])*(t[2][0]-t[0][0]);
    area.abs()>1e-6 && (e.iter().all(|x|*x>=0.0)||e.iter().all(|x|*x<=0.0))
}
fn horizontal_crossing(from:Vec3,to:Vec3,height:f32)->Option<(f32,Vec3)> {
    let t=(from.y-height)/(from.y-to.y);
    (0.0..=1.0).contains(&t).then(||(t,from.lerp(to,t)))
}
impl WaterMap<'_> {
    fn surface(&self, world: &mut impl TraceWorld, from: Vec3, to: Vec3) -> Option<Surface> {
        if to.y >= from.y { return None; }
        let mut best=None;
        let hit=trace(world,from,to,WATER|BAD_LIQUID);
        if hit.fraction<1.0 && hit.start_solid==0 && hit.all_solid==0 && hit.normal[2]>0.0 {
            if let Some(t)=plane_fraction(&hit,from,to) {
                if hit.contents&(WATER|BAD_LIQUID)!=0 {
                    choose(&mut best,Surface{fraction:t,point:from.lerp(to,t),source:Source::Brush,water:is_water(hit.contents)});
                }
            } else {
                // The engine may report a usable liquid trace without a plane
                // equation. Confirm it with contents rather than discard it.
                let p=hit_point(&hit);
                if is_water(contents(world,p-Vec3::Y*(0.25/U))) {
                    choose(&mut best,Surface{fraction:hit.fraction,point:p,source:Source::Contents,water:true});
                }
            }
        }
        // Independent vanilla-volume fallback: a real dry-to-wet transition
        // is authoritative even if a tiny per-tick CM trace missed the top.
        if is_water(contents(world,to)) && !is_water(contents(world,from)) {
            let (mut lo,mut hi)=(0.0,1.0);
            for _ in 0..12 {
                let mid=(lo+hi)*0.5;
                if is_water(contents(world,from.lerp(to,mid))) {hi=mid;} else {lo=mid;}
            }
            choose(&mut best,Surface{fraction:hi,point:from.lerp(to,hi),source:Source::Contents,water:true});
        }
        if let Some(hit)=self.sheets.and_then(|s|s.liquid_sheet_hit(native(from),native(to))) {
            choose(&mut best,Surface{fraction:hit.fraction,point:render(hit.point),source:Source::Sheet,water:is_water(hit.contents as i32)});
        }
        // Use the same triangle union as the promoted renderer, not merely
        // the enclosing rectangle. Native BSP Y is negative renderer Z.
        for (slot,level,triangles) in self.footprints {
            let Some(pool)=self.promoted.iter().find(|p|p.index==*slot as usize && (p.surface.plane_height-*level).abs()<1.0) else {continue;};
            let Some((t,p))=horizontal_crossing(from,to,*level/U) else {continue;};
            let q=p*U;
            if q.x<pool.surface.minimum[0] || q.x>pool.surface.maximum[0] || q.z<pool.surface.minimum[1] || q.z>pool.surface.maximum[1] {continue;}
            if triangles.iter().any(|tri|covers([q.x,-q.z],*tri)) {
                choose(&mut best,Surface{fraction:t,point:p,source:Source::Promoted,water:true});
            }
        }
        for ocean in self.oceans {
            let Some((t,p))=horizontal_crossing(from,to,ocean.height/U) else {continue;};
            let q=native(p);
            if q[0]>=ocean.mins[0] && q[0]<=ocean.maxs[0] && q[1]>=ocean.mins[1] && q[1]<=ocean.maxs[1] {
                choose(&mut best,Surface{fraction:t,point:p,source:Source::Authored,water:true});
            }
        }
        best
    }
    fn depth(&self, world:&mut impl TraceWorld, surface:Surface) -> Water {
        // Depth only affects habitat. Very shallow water, an epsilon-shifted
        // trace, or missing volume under a rendered sheet must not turn a
        // confirmed water landing into automatic retrieval.
        let p=surface.point;
        let start=p-Vec3::Y*(0.25/U);
        let flags=contents(world,start);
        let floor=trace(world,start,start-Vec3::Y*80.0,SOLID|BAD_LIQUID);
        let usable_floor=floor.fraction<1.0 && floor.start_solid==0 && floor.all_solid==0 && !is_water(floor.contents);
        let mut depth=if usable_floor {(p.y-hit_point(&floor).y).max(0.0)}else{80.0};
        if matches!(surface.source,Source::Brush|Source::Contents) && is_water(flags) {
            // Probe the contiguous liquid column; cap it by a real seabed if
            // present. Don't mistake a combined WATER|SOLID brush for seabed.
            let mut lo=0.25/U;
            let mut hi=(lo*2.0).min(depth.max(lo));
            while hi<depth && is_water(contents(world,p-Vec3::Y*hi)) {lo=hi;hi=(hi*2.0).min(depth);}
            if !is_water(contents(world,p-Vec3::Y*hi)) {
                for _ in 0..10 {let m=(lo+hi)*0.5;if is_water(contents(world,p-Vec3::Y*m)){lo=m}else{hi=m}}
                depth=lo;
            } else {depth=hi;}
        } else if floor.start_solid!=0 || floor.all_solid!=0 {
            depth=0.05;
        }
        Water{height:p.y,depth:depth.max(0.01)}
    }
    pub(super) fn at(&self,world:&mut impl TraceWorld,p:Vec3)->Option<Water>{
        let surface=self.surface(world,p+Vec3::Y*0.75,p-Vec3::Y*2.0)?;
        surface.water.then(||self.depth(world,surface))
    }
    pub(super) fn at_height(&self,world:&mut impl TraceWorld,p:Vec3,plane:f32)->Option<Water>{
        self.at(world,Vec3::new(p.x,plane,p.z))
    }
    pub(super) fn cast_contact(&self,world:&mut impl TraceWorld,from:Vec3,to:Vec3)->Contact{
        let solid=trace(world,from,to,SOLID|BAD_LIQUID);
        let solid_t=if solid.fraction<1.0 && solid.start_solid==0 && solid.all_solid==0 {
            plane_fraction(&solid,from,to).unwrap_or(solid.fraction)
        } else {solid.fraction};
        let eps=(0.25/U)/from.distance(to).max(0.001);
        let mut surface=self.surface(world,from,to);
        if to.y<from.y && solid.fraction<1.0 && solid.start_solid==0 && solid.all_solid==0
            && solid.normal[2]>0.0 && is_water(solid.contents) {
            choose(&mut surface,Surface{fraction:solid_t,point:from.lerp(to,solid_t),source:Source::Brush,water:true});
        }
        if let Some(s)=surface {
            // Some maps mark a liquid brush with additional solid bits. A
            // water trace at the same plane must win, but never a dry wall
            // or deck hit strictly before that crossing.
            let same_wet_brush=is_water(solid.contents) && (s.fraction-solid_t).abs()<=eps;
            if (solid.start_solid==0 && solid.all_solid==0 && s.fraction<=solid_t+eps) || same_wet_brush {
                if s.water {
                    let w=self.depth(world,s);
                    println!("[fishing] water landing {:?} at {:?}, depth {:.2}m, solid mask {:#x}",s.source,native(s.point),w.depth,solid.contents);
                    return Contact::Water(s.point,w);
                }
                println!("[fishing] non-water liquid {:?} at {:?}",s.source,native(s.point));
                return Contact::Ground(s.point);
            }
        }
        // Recover a crossing that began inside a water volume (e.g. the
        // previous step ended exactly on its top). Never move a dry cast
        // through an intervening solid surface to a lower water plane.
        if to.y<from.y && is_water(contents(world,from)) && is_water(contents(world,to))
            && (solid.fraction>=1.0 || is_water(solid.contents)) {
            if let Some(w)=self.at(world,from) {
                if from.y>=w.height-0.05 && to.y<=w.height {
                    let p=Vec3::new(from.x,w.height,from.z);
                    println!("[fishing] recovered wet start at {:?}, depth {:.2}m",native(p),w.depth);
                    return Contact::Water(p,w);
                }
            }
        }
        if solid_t<=1.0 && (solid.fraction<1.0 || solid.start_solid!=0 || solid.all_solid!=0) {
            let a=contents(world,from);let b=contents(world,to);
            println!("[fishing] ground landing from {:?} to {:?}: solid={:#x} fraction={:.4} plane={:.4} startsolid={} allsolid={} normal={:?} contents={:#x}->{:#x} water_candidate={:?} sheets={} promoted={}",native(from),native(to),solid.contents,solid.fraction,solid_t,solid.start_solid,solid.all_solid,solid.normal,a,b,surface.map(|s|(s.source,s.fraction,s.water)),self.sheets.is_some(),self.footprints.len());
            Contact::Ground(hit_point(&solid))
        } else {Contact::Clear}
    }
}
pub(super) enum ReleaseContact {Clear,Ground(Vec3,Vec3),Water(Vec3)}
impl WaterMap<'_> {
    pub(super) fn release_contact(&self,world:&mut impl TraceWorld,from:Vec3,to:Vec3)->ReleaseContact {
        let solid=trace(world,from,to,SOLID|BAD_LIQUID);
        if let Some(surface)=self.surface(world,from,to) {
            if surface.water && surface.fraction<=solid.fraction+0.01{return ReleaseContact::Water(surface.point)}
        }
        if is_water(contents(world,to)) && (solid.fraction>=1.0 || is_water(solid.contents)){return ReleaseContact::Water(to)}
        if solid.fraction<1.0 || solid.start_solid!=0 || solid.all_solid!=0 {
            let normal=Vec3::from_array(scene::render_position(solid.normal)).normalize_or_zero();
            return ReleaseContact::Ground(hit_point(&solid),if normal.length_squared()>0.5{normal}else{Vec3::Y})
        }
        ReleaseContact::Clear
    }
}
