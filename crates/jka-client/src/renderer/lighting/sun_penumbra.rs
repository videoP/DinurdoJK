//! Bake-only, blocker-distance-driven approximation of a uniform celestial disc.
//! One hard ray per receiver; a sparse set of locally reconstructed contours
//! supplies a continuous circular-segment profile in projected light space.
use super::{continuous_neighbors, StaticAoTexelSample, Vec3};
use crate::renderer::StaticAoLightmapTriangle;
use std::{collections::HashMap, sync::atomic::{AtomicBool, Ordering}};

const TILE: usize = 8;
const MAX_REACH: f32 = 32.0; // coarse luxels; bound lookup and grazing-angle work
const BISECTIONS: usize = 4;

#[derive(Clone, Copy)]
struct Crossing { position: Vec3, blocker: f32 }

#[derive(Clone, Copy)]
struct Edge {
    a: Vec3, b: Vec3, lit: Vec3, normal: Vec3, owner: u32, patch_group: u32, radius_a: f32, radius_b: f32, blocker_a: f32, blocker_b: f32,
}

#[derive(Default)]
pub(super) struct Page {
    width: usize,
    toward: Vec3,
    edges: Vec<Edge>,
    bins: HashMap<(usize, usize), Vec<usize>>,
    probes: usize,
    capped: usize,
}

pub(super) struct GridResolve {
    pub(super) flux:[f32;64],
    pub(super) hard_rays:usize,
    pub(super) analytic:bool,
    pub(super) mean_visibility:f32,
}

#[derive(Clone, Copy)]
pub(super) enum Estimate {
    Profile(f32),
    Ambiguous,
}

// Fraction of a uniform circular disc on the lit side of a straight edge.
// x is signed perpendicular distance divided by the projected disc radius.
fn disc_profile(x: f32) -> f32 {
    let x = x.clamp(-1.0, 1.0);
    0.5 + (x.asin() + x * (1.0 - x*x).max(0.0).sqrt()) / std::f32::consts::PI
}

fn projected(v: Vec3, toward: Vec3) -> Vec3 { v - toward * v.dot(toward) }

fn binary(flux: f32, sample: StaticAoTexelSample, toward: Vec3) -> Option<bool> {
    let cosine = Vec3::from_array(sample.normal).dot(toward);
    if cosine <= 0.03 || flux < 0.0 { return None; }
    let v = (flux / cosine).clamp(0.0, 1.0);
    if v <= 0.05 { Some(false) } else if v >= 0.95 { Some(true) } else { None }
}

impl Page {
    /// Construct segments with marching squares. Only continuous, same-owner
    /// receiver quads are accepted. Saddle cases and transmissive boundaries
    /// are intentionally left to the hard-shadow fallback rather than inventing
    /// a contour. At most four extra hard rays per unique crossing.
    pub(super) fn build(
        receivers: &[StaticAoLightmapTriangle], ids: &[usize], size: [u32; 2],
        samples: &[Option<StaticAoTexelSample>], flux: &[f32], blockers: &[f32],
        toward: Vec3, half_tangent: f32, cancel: &AtomicBool,
        hard: impl Fn(StaticAoTexelSample) -> (f32, f32),
    ) -> Self {
        let [w,h] = size.map(|v| v as usize);
        let mut out = Self { width:w, toward, ..Self::default() };
        if w < 2 || h < 2 || blockers.len() != samples.len() { return out; }
        let mut crossings = HashMap::<(usize,usize), Option<Crossing>>::new();
        for y in 0..h-1 {
            if cancel.load(Ordering::Relaxed) { break; }
            for x in 0..w-1 {
                let quad = [y*w+x, y*w+x+1, (y+1)*w+x+1, (y+1)*w+x];
                let [Some(s0),Some(s1),Some(s2),Some(s3)] = quad.map(|i| samples[i]) else { continue; };
                let s = [s0,s1,s2,s3];
                let [Some(b0),Some(b1),Some(b2),Some(b3)] = std::array::from_fn::<_,4,_>(|k| binary(flux[quad[k]],s[k],toward)) else { continue; };
                let lit = [b0,b1,b2,b3];
                if lit.iter().all(|v| *v==lit[0]) { continue; }
                let pairs = [(0,1),(1,2),(2,3),(3,0)];
                if !pairs.iter().all(|&(a,b)| continuous_neighbors(receivers,ids,samples,quad[a],quad[b])) { continue; }
                if pairs.iter().filter(|&&(a,b)| lit[a]!=lit[b]).count()!=2 { continue; }
                let Some(owner)=receivers.get(ids[quad[0]]).map(|t|t.owner) else { continue; };
                let p=s.map(|s| Vec3::from_array(s.position));
                let normal=Vec3::from_array(s[0].normal);
                // Lower bound on projected world units / atlas luxel. The
                // projected Jacobian is essential at non-normal incidence.
                let dx=projected(((p[1]-p[0])+(p[2]-p[3]))*0.5,toward);
                let dy=projected(((p[3]-p[0])+(p[2]-p[1]))*0.5,toward);
                let min_scale=dx.cross(dy).length()/(dx.length()+dy.length()).max(1e-6);
                if !min_scale.is_finite() || min_scale<1e-4 { continue; }
                let mut endpoints = [None;2];
                let mut n=0;
                for (a,b) in pairs {
                    if lit[a]==lit[b] { continue; }
                    let (dark,bright)=if lit[a] {(b,a)} else {(a,b)};
                    let i=quad[dark]; let j=quad[bright];
                    let key=(i.min(j),i.max(j));
                    let c = *crossings.entry(key).or_insert_with(|| {
                        let mut blocker=blockers[i];
                        if !blocker.is_finite() || blocker<=0.0 { return None; }
                        let mut lo=0.0; let mut hi=1.0;
                        for _ in 0..BISECTIONS {
                            if cancel.load(Ordering::Relaxed) { return None; }
                            let t=(lo+hi)*0.5;
                            let mid=StaticAoTexelSample {
                                patch_group: if s[dark].patch_group == s[bright].patch_group { s[dark].patch_group } else { 0 },
                                position:p[dark].lerp(p[bright],t).to_array(),
                                normal:Vec3::from_array(s[dark].normal).lerp(Vec3::from_array(s[bright].normal),t).normalize_or_zero().to_array(),
                            };
                            let (f,d)=hard(mid); out.probes+=1;
                            match binary(f,mid,toward) {
                                Some(true)=>hi=t,
                                Some(false) if d.is_finite() && d>0.0=>{lo=t; blocker=d;},
                                _=>return None,
                            }
                        }
                        Some(Crossing {position:p[dark].lerp(p[bright],(lo+hi)*0.5),blocker})
                    });
                    endpoints[n]=c; n+=1;
                }
                let [Some(a),Some(b)]=endpoints else { continue; };
                // Large depth jumps usually indicate different casters, not
                // one straight silhouette. Avoid inventing a blended radius.
                if a.blocker.max(b.blocker)>4.0*a.blocker.min(b.blocker) { continue; }
                let tangent=projected(b.position-a.position,toward);
                let mut lit_dir=toward.cross(tangent).normalize_or_zero();
                if lit_dir.length_squared()<0.5 { continue; }
                let mut center=Vec3::ZERO; let mut count=0.0;
                for k in 0..4 { if lit[k] { center+=p[k]; count+=1.0; } }
                center/=count;
                if lit_dir.dot(center-(a.position+b.position)*0.5)<0.0 { lit_dir=-lit_dir; }
                let raw_a=a.blocker*half_tangent;
                let raw_b=b.blocker*half_tangent;
                let raw_radius=raw_a.max(raw_b);
                if !raw_radius.is_finite() { continue; }
                let radius_a=raw_a.min(MAX_REACH*min_scale);
                let radius_b=raw_b.min(MAX_REACH*min_scale);
                let radius=radius_a.max(radius_b);
                if radius<raw_radius { out.capped+=1; }
                let reach=(radius/min_scale).ceil() as usize+2;
                let index=out.edges.len();
                out.edges.push(Edge {a:a.position,b:b.position,lit:lit_dir,normal,owner,patch_group:s[0].patch_group,radius_a,radius_b,blocker_a:a.blocker,blocker_b:b.blocker});
                for by in y.saturating_sub(reach)/TILE..=(y+1+reach).min(h-1)/TILE {
                    for bx in x.saturating_sub(reach)/TILE..=(x+1+reach).min(w-1)/TILE {
                        out.bins.entry((bx,by)).or_default().push(index);
                    }
                }
            }
        }
        out
    }

    pub(super) fn stats(&self) -> (usize,usize,usize) { (self.edges.len(),self.probes,self.capped) }

    /// Resolve an AA lattice using the very same contour index as the disc
    /// profile. Only locally straight, planar, same-owner silhouettes qualify.
    /// Validate a distributed subset of the actual lattice, not interpolated
    /// probe positions. Failed validation reuses traced values and evaluates
    /// all remaining samples exactly. Missing/ambiguous contours return None
    /// before tracing anything so the caller retains its ordinary AA path.
    /// `sample_at` must reconstruct real chart geometry (NO gutter clamping).
    pub(super) fn resolve_grid(
        &self, i:usize, owner:u32, grid:usize, cancel:&AtomicBool,
        sample_at:impl Fn(usize,usize)->Option<StaticAoTexelSample>,
        hard:impl Fn(StaticAoTexelSample)->(f32,f32),
        soften:impl Fn(StaticAoTexelSample,f32)->f32,
    )->Option<GridResolve> {
        if self.width==0 || !matches!(grid,4|8) {return None;}
        let bucket=self.bins.get(&((i%self.width)/TILE,(i/self.width)/TILE))?;
        let count=grid*grid;
        let first=sample_at(0,0)?;
        let mut samples=[first;64];
        for k in 1..count {samples[k]=sample_at(k%grid,k/grid)?;}
        let n=Vec3::from_array(first.normal);
        let p0=Vec3::from_array(first.position);
        let mut center=Vec3::ZERO;
        let mut span=0.0f32;
        for sample in &samples[..count] {
            let p=Vec3::from_array(sample.position);
            if sample.patch_group != first.patch_group || n.dot(Vec3::from_array(sample.normal))<0.995 || n.dot(p-p0).abs()>0.1
                || Vec3::from_array(sample.normal).dot(self.toward)<=0.03 {return None;}
            center+=p;
            span=span.max(projected(p-p0,self.toward).length());
        }
        if span<1e-5 || !span.is_finite() {return None;}
        center/=count as f32;
        let segment_distance=|e:&Edge| {
            let ab=projected(e.b-e.a,self.toward);
            let ap=projected(center-e.a,self.toward);
            let t=(ap.dot(ab)/ab.length_squared().max(1e-12)).clamp(0.0,1.0);
            (ap-ab*t).length()
        };
        let compatible=|e:&Edge| e.owner==owner && e.patch_group==first.patch_group && n.dot(e.normal)>0.995
            && e.normal.dot(center-e.a).abs()<=0.1;
        let mut nearest=None::<(&Edge,f32)>;
        for &idx in bucket {
            let e=&self.edges[idx];
            if !compatible(e) {continue;}
            let d=segment_distance(e);
            if d<=span*1.25 && nearest.as_ref().map_or(true,|(_,old)|d<*old) {nearest=Some((e,d));}
        }
        let (edge,_)=nearest?;
        // Reject corners, parallel competing edges, depth jumps, and
        // overlapping penumbrae. A continuation must lie on the same line.
        for &idx in bucket {
            let e=&self.edges[idx];
            if !compatible(e) || segment_distance(e)>span*1.25+e.radius_a.max(e.radius_b) {continue;}
            if edge.lit.dot(e.lit)<0.995
                || edge.lit.dot(e.a-edge.a).abs()>span*0.04
                || edge.lit.dot(e.b-edge.a).abs()>span*0.04 {return None;}
        }
        let mut result=GridResolve {flux:[0.0;64],hard_rays:0,analytic:true,mean_visibility:0.0};
        let mut predicted=[false;64];
        let mut probe=[false;64];
        // 4x4 stratified actual lattice locations for 8x8, 3x3 for 4x4.
        let axis:&[usize]=if grid==8 {&[0,2,5,7]} else {&[0,1,3]};
        for &y in axis {for &x in axis {probe[y*grid+x]=true;}}
        for k in 0..count {
            let sample=samples[k];
            let signed=edge.lit.dot(Vec3::from_array(sample.position)-edge.a);
            predicted[k]=signed>=0.0;
            // Exact rays around the uncertain contour itself. This protects
            // near-contact crispness at the actual fine-lattice resolution.
            if signed.abs()<=span*0.04 {probe[k]=true;}
            let cosine=Vec3::from_array(sample.normal).dot(self.toward).max(0.0);
            let visibility=if predicted[k] {1.0} else {0.0};
            result.flux[k]=match self.estimate(i,owner,sample,visibility) {
                Some(Estimate::Profile(v))=>cosine*v,
                Some(Estimate::Ambiguous)=>return None,
                None=>cosine*visibility,
            };
        }
        let mut traced=[None;64];
        let mut valid=true;
        for k in 0..count {
            if !probe[k] {continue;}
            if cancel.load(Ordering::Relaxed) {return None;}
            let (f,d)=hard(samples[k]); result.hard_rays+=1;
            traced[k]=Some(f);
            let min_depth=edge.blocker_a.min(edge.blocker_b)*0.5;
            let max_depth=edge.blocker_a.max(edge.blocker_b)*2.0;
            if binary(f,samples[k],self.toward)!=Some(predicted[k])
                || (!predicted[k] && (!d.is_finite() || d<min_depth || d>max_depth)) {valid=false;}
        }
        if !valid {
            result.analytic=false;
            for k in 0..count {
                if cancel.load(Ordering::Relaxed) {return None;}
                let f=traced[k].unwrap_or_else(|| {result.hard_rays+=1; hard(samples[k]).0});
                result.flux[k]=soften(samples[k],f);
            }
        } else {
            // Use the real visibility on every sampled location, including
            // those near the boundary. The remaining lattice is analytic.
            for k in 0..count {if let Some(f)=traced[k] {result.flux[k]=soften(samples[k],f);}}
        }
        result.mean_visibility=(0..count).map(|k| {
            let f=Vec3::from_array(samples[k].normal).dot(self.toward).max(0.0);
            if f>0.0 {result.flux[k]/f} else {0.0}
        }).sum::<f32>()/count as f32;
        Some(result)
    }

    /// Estimate visibility only inside a geometric penumbra. Caller supplies
    /// the exact hard visibility (already computed at coarse centers), so
    /// unrelated occlusion and alpha transmission are not blindly overwritten.
    pub(super) fn estimate(&self, i:usize, owner:u32, sample:StaticAoTexelSample, hard:f32) -> Option<Estimate> {
        if self.width==0 || !(hard<=0.05 || hard>=0.95) { return None; }
        let bucket=self.bins.get(&((i%self.width)/TILE,(i/self.width)/TILE))?;
        let p=Vec3::from_array(sample.position);
        let n=Vec3::from_array(sample.normal);
        let mut best: Option<(f32,f32,Vec3,f32)>=None;
        let mut second: Option<(f32,f32,Vec3,f32)>=None;
        for &idx in bucket {
            let e=&self.edges[idx];
            if e.owner!=owner || e.patch_group!=sample.patch_group || n.dot(e.normal)<0.975 || e.normal.dot(p-e.a).abs()>0.75 { continue; }
            let ab=projected(e.b-e.a,self.toward);
            let ap=projected(p-e.a,self.toward);
            let t=(ap.dot(ab)/ab.length_squared().max(1e-12)).clamp(0.0,1.0);
            let delta=ap-ab*t;
            let dist=delta.length();
            let radius=e.radius_a+(e.radius_b-e.radius_a)*t;
            if dist>=radius || radius<=1e-5 { continue; }
            let signed=if e.lit.dot(delta)>=0.0 {dist/radius} else {-dist/radius};
            let candidate=(dist,signed,e.lit,radius);
            if best.as_ref().map_or(true,|v|dist<v.0) { second=best; best=Some(candidate); }
            else if second.as_ref().map_or(true,|v|dist<v.0) { second=Some(candidate); }
        }
        let (distance,x,dir,radius)=best?;
        if ((hard>=0.95)!=(x>=0.0)) && x.abs()>0.25 { return Some(Estimate::Ambiguous); }
        if let Some((other,_,other_dir,other_radius))=second {
            if other-distance<0.25*radius && (dir.dot(other_dir)<0.5 || radius.max(other_radius)>2.0*radius.min(other_radius)) {
                return Some(Estimate::Ambiguous);
            }
        }
        Some(Estimate::Profile(disc_profile(x)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn straight_page(radius:f32)->Page {
        let mut p=Page {width:8,toward:Vec3::Z,..Page::default()};
        p.edges.push(Edge {a:Vec3::new(0.0,-2.0,0.0),b:Vec3::new(0.0,2.0,0.0),
            lit:Vec3::X,normal:Vec3::Z,owner:7,patch_group:0,radius_a:radius,radius_b:radius,
            blocker_a:100.0,blocker_b:100.0});
        p.bins.insert((0,0),vec![0]);
        p
    }
    fn sample_at(x:usize,y:usize)->Option<StaticAoTexelSample> {
        Some(StaticAoTexelSample {patch_group:0,position:[(x as f32+0.5)/8.0-0.5,(y as f32+0.5)/8.0-0.5,0.0],normal:[0.0,0.0,1.0]})
    }
    #[test]
    fn straight_shadow_shares_aa_and_disc() {
        for radius in [0.0,0.25] {
            let page=straight_page(radius);
            let hard=|s:StaticAoTexelSample| if s.position[0]>=0.0 {(1.0,-1.0)} else {(0.0,100.0)};
            let soften=|s:StaticAoTexelSample,f:f32| match page.estimate(0,7,s,f) {
                Some(Estimate::Profile(v))=>v,_=>f,
            };
            let r=page.resolve_grid(0,7,8,&AtomicBool::new(false),sample_at,hard,soften).unwrap();
            assert!(r.analytic); assert_eq!(r.hard_rays,16);
            for k in 0..64 {let s=sample_at(k%8,k/8).unwrap(); assert!((r.flux[k]-soften(s,hard(s).0)).abs()<1e-6);}
        }
    }
    #[test]
    fn inconsistent_probe_reuses_rays_and_falls_back() {
        let page=straight_page(0.0);
        let hard=|s:StaticAoTexelSample| if s.position[0]>=0.0 && s.position[1]>-0.4 {(1.0,-1.0)} else {(0.0,100.0)};
        let r=page.resolve_grid(0,7,8,&AtomicBool::new(false),sample_at,hard,|_,f|f).unwrap();
        assert!(!r.analytic); assert_eq!(r.hard_rays,64);
        for k in 0..64 {assert_eq!(r.flux[k],hard(sample_at(k%8,k/8).unwrap()).0);}
    }
    #[test]
    fn uniform_disk_profile() {
        assert!(disc_profile(-1.0).abs()<1e-6);
        assert!((disc_profile(0.0)-0.5).abs()<1e-6);
        assert!((disc_profile(1.0)-1.0).abs()<1e-6);
        for i in 0..=100 {
            let x=i as f32/100.0;
            assert!((disc_profile(x)+disc_profile(-x)-1.0).abs()<1e-6);
            if i>0 { assert!(disc_profile(x)>=disc_profile(x-0.01)); }
        }
    }
}
