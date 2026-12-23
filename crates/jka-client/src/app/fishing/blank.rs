//! Tenkara and fly rods, and their flies, built as geometry. They use the
//! same tackle material as the bobber and lure and need no extra assets.
use super::{RodFrame,rod::Geometry,line_cast::RodKind,visuals::{Mesh,Vertex,surface,tackle_vertex}};
use crate::renderer::DynamicModelSurface;
use glam::{Mat3,Vec3};
use std::sync::Arc;

const SIDES:u32=10;
const RIGID:f32=0.0;
const FLEX:f32=1.0;
const CRANK:f32=2.0;
const REEL:Vec3=Vec3::new(0.0,0.05,-0.058);
#[derive(Clone,Copy)]
struct Finish{color:[f32;3],rough:f32,metal:f32}
const CORK:Finish=Finish{color:[0.52,0.33,0.17],rough:0.85,metal:0.0};
const NICKEL:Finish=Finish{color:[0.62,0.62,0.60],rough:0.25,metal:0.9};
const DARK:Finish=Finish{color:[0.03,0.03,0.035],rough:0.35,metal:0.6};
#[derive(Default)]
struct Builder{verts:Vec<Vertex>,indices:Vec<u32>}
impl Builder{
    /// Surface of revolution about the local Y axis of `basis`.
    fn lathe(&mut self,origin:Vec3,basis:Mat3,profile:&[[f32;2]],f:Finish,part:f32){
        for s in profile.windows(2){
            let ([y0,r0],[y1,r1])=(s[0],s[1]);
            let base=self.verts.len() as u32;
            for (y,r) in [(y0,r0),(y1,r1)]{for i in 0..=SIDES{
                let (sin,cos)=(i as f32/SIDES as f32*std::f32::consts::TAU).sin_cos();
                let n=Vec3::new(cos*(y1-y0),r0-r1,sin*(y1-y0)).normalize_or_zero();
                self.verts.push(Vertex{p:origin+basis*Vec3::new(cos*r,y,sin*r),n:basis*n,color:f.color,part,rough:f.rough,metal:f.metal,pattern:0.0});
            }}
            for i in 0..SIDES{let a=base+i;let b=a+SIDES+1;self.indices.extend([a,b,a+1,b,b+1,a+1]);}
        }
    }
    fn shaft(&mut self,profile:&[[f32;2]],f:Finish,part:f32){self.lathe(Vec3::ZERO,Mat3::IDENTITY,profile,f,part);}
    /// Tapered blank with enough rings to bend smoothly.
    fn blank(&mut self,y:[f32;2],r:[f32;2],f:Finish){
        let rings:Vec<_>=(0..=36).map(|i|{let t=i as f32/36.0;[y[0]+(y[1]-y[0])*t,r[0]+(r[1]-r[0])*t]}).collect();
        self.shaft(&rings,f,FLEX);
    }
    /// Two-sided flat triangle, for hackle fibres and wings.
    fn fibre(&mut self,p:[Vec3;3],color:[f32;3]){
        let n=(p[1]-p[0]).cross(p[2]-p[0]).normalize_or_zero();
        for (q,n) in [([p[0],p[1],p[2]],n),([p[0],p[2],p[1]],-n)]{
            let base=self.verts.len() as u32;
            self.verts.extend(q.map(|p|Vertex{p,n,color,part:RIGID,rough:0.8,metal:0.0,pattern:0.0}));
            self.indices.extend([base,base+1,base+2]);
        }
    }
    fn finish(self)->Mesh{Mesh{verts:self.verts,indices:Arc::new(self.indices)}}
}
pub(super) struct Blank{mesh:Mesh,geometry:Geometry}
impl Blank{
    /// 3.6 m telescopic rod: long cork grip, no reel, line tied to the tip.
    pub(super) fn tenkara()->Self{
        let g=Geometry::of(RodKind::Tenkara);let end=g.tip.y;let mut b=Builder::default();
        b.shaft(&[[0.0,0.0],[0.0,0.012],[0.012,0.012],[0.012,0.0]],NICKEL,RIGID);
        b.shaft(&[[0.012,0.012],[0.05,0.0155],[0.11,0.0125],[0.18,0.0130],[0.24,0.0155],[0.29,0.010],[0.30,0.007]],CORK,RIGID);
        let lacquer=Finish{color:[0.035,0.012,0.012],rough:0.22,metal:0.1};
        b.blank([0.29,end],[0.0072,0.0012],lacquer);
        for (i,y) in [0.33_f32,0.72,1.12,1.52,1.92,2.32,2.72,3.12].into_iter().enumerate(){
            let r=0.0072-0.0060*(y-0.29)/(end-0.29)+0.0006;
            b.shaft(&[[y,r*0.8],[y,r],[y+0.018,r],[y+0.018,r*0.8]],Finish{color:if i%2==0{[0.50,0.04,0.03]}else{[0.50,0.34,0.08]},rough:0.3,metal:0.3},FLEX);
        }
        Self{mesh:b.finish(),geometry:g}
    }
    /// 2.74 m (nine foot) rod with the reel under the butt, behind the hand.
    pub(super) fn fly()->Self{
        let g=Geometry::of(RodKind::Fly);let end=g.tip.y;let mut b=Builder::default();
        b.shaft(&[[0.0,0.0],[0.0,0.010],[0.105,0.010]],NICKEL,RIGID);
        b.shaft(&[[0.105,0.0125],[0.15,0.0150],[0.20,0.0140],[0.25,0.0125],[0.285,0.0075]],CORK,RIGID);
        // The reel turns about the axis across the grip.
        let across=Mat3::from_cols(-Vec3::Y,Vec3::X,Vec3::Z);
        b.lathe(Vec3::new(0.0,0.05,-0.012),Mat3::from_cols(Vec3::X,-Vec3::Z,Vec3::Y),&[[-0.004,0.006],[0.012,0.006]],NICKEL,RIGID);
        b.lathe(REEL,across,&[[-0.016,0.0],[-0.016,0.044],[-0.013,0.044],[-0.013,0.036]],DARK,RIGID);
        b.lathe(REEL,across,&[[-0.013,0.034],[0.011,0.034]],Finish{color:[0.55,0.68,0.18],rough:0.6,metal:0.0},RIGID);
        b.lathe(REEL,across,&[[0.011,0.036],[0.011,0.044],[0.015,0.044],[0.015,0.012],[0.017,0.0]],DARK,CRANK);
        b.lathe(REEL+Vec3::Y*0.031,across,&[[0.015,0.0045],[0.034,0.0060],[0.034,0.0]],CORK,CRANK);
        let green=Finish{color:[0.018,0.055,0.030],rough:0.25,metal:0.15};
        b.blank([0.28,end],[0.0060,0.0012],green);
        for y in [0.62_f32,0.92,1.20,1.46,1.70,1.92,2.12,2.30,2.46,2.60]{
            let r=0.0060-0.0048*(y-0.28)/(end-0.28);
            b.shaft(&[[y-0.014,r*0.9],[y-0.014,r+0.0006],[y+0.014,r+0.0006],[y+0.014,r*0.9]],Finish{color:[0.30,0.05,0.02],rough:0.3,metal:0.1},FLEX);
            let eye=Vec3::new(0.0,y,-r-0.0045);
            b.lathe(eye,Mat3::IDENTITY,&[[-0.004,0.0],[0.0,0.0032],[0.004,0.0]],NICKEL,FLEX);
        }
        Self{mesh:b.finish(),geometry:g}
    }
    pub(super) fn geometry(&self)->Geometry{self.geometry}
    pub(super) fn draw(&self,frame:&RodFrame,first_person:bool,draws:&mut Vec<DynamicModelSurface>){
        let f=&frame.motion;let turn=Mat3::from_rotation_x(-f.crank);
        let verts=self.mesh.verts.iter().map(|v|{
            let (p,n)=if v.part==FLEX{self.geometry.bend(v.p,v.n,f.bend,f.load,f.bend_dir)}
                else if v.part==CRANK{(REEL+turn*(v.p-REEL),turn*v.n)}else{(v.p,v.n)};
            tackle_vertex(frame.origin+frame.basis*p,frame.basis*n,v,first_person)
        }).collect();
        draws.push(surface(verts,Arc::clone(&self.mesh.indices),"Tidewater lure",false,frame.origin));
    }
}
/// Upright hackle and a white wing keep a dry fly up and easy to follow. A
/// kebari's soft hackle is swept forward and pulses in the water.
pub(super) fn fly_mesh(dry:bool)->Mesh{
    let mut b=Builder::default();
    let along=Mat3::from_cols(Vec3::X,Vec3::Z,-Vec3::Y);
    let body=if dry{[0.42,0.30,0.12]}else{[0.05,0.09,0.06]};
    b.lathe(Vec3::ZERO,along,&[[-0.013,0.0],[-0.008,0.0014],[0.003,0.0026],[0.006,0.0]],Finish{color:body,rough:0.8,metal:0.0},RIGID);
    b.lathe(Vec3::ZERO,along,&[[0.006,0.0],[0.007,0.0016],[0.009,0.0]],Finish{color:[0.45,0.03,0.02],rough:0.3,metal:0.1},RIGID);
    let (tint,sweep)=if dry{([0.38,0.17,0.05],0.001)}else{([0.30,0.22,0.14],0.008)};
    for i in 0..18 {
        let a=i as f32/18.0*std::f32::consts::TAU;let (s,c)=a.sin_cos();
        let out=Vec3::new(c,s,0.0);let side=Vec3::new(-s,c,0.0)*0.0006;let root=Vec3::Z*0.004;
        b.fibre([root-side,root+side,root+out*0.0095+Vec3::Z*sweep],tint);
    }
    if dry{for x in [-1.0_f32,1.0]{
        b.fibre([Vec3::new(0.0,0.001,0.002),Vec3::new(0.0,0.001,0.006),Vec3::new(x*0.005,0.014,0.004)],[0.85,0.85,0.80]);
    }}
    b.finish()
}
