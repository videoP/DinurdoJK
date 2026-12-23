//! User-supplied textured MD3 rod, animated in the local fishing coordinate
//! system. Keep the native mesh/UV data and existing model pipelines.
use super::{RodFrame,U,line_cast::RodKind,visuals::{surface,vertex}};
use crate::{materials::{self,TextureData},renderer::{DynamicModelSurface,ModelGeometrySource,RayTracedRigidInstance},scene};
use glam::{Mat3,Quat,Vec2,Vec3};
use jka_assets::{md3,pk3::AssetSearchPath};
use std::sync::Arc;

const MODEL: &str = "models/japro/fishing/custom/rod.md3";
const BEND_START: f32 = 0.65;
const ROD_LENGTH: f32 = 2.13;
/// Where a rod is held, where its line leaves, and how it flexes.
#[derive(Clone,Copy)]
pub(super) struct Geometry { pub(super) tip: Vec3, pub(super) grip: Vec3, length: f32, bend_start: f32 }
impl Geometry {
    pub(super) fn of(kind: RodKind) -> Self {
        match kind {
            RodKind::Spin => Self{tip:Vec3::Y*ROD_LENGTH,grip:Vec3::Y*0.405,length:ROD_LENGTH,bend_start:BEND_START},
            RodKind::Tenkara => Self{tip:Vec3::Y*3.6,grip:Vec3::Y*0.17,length:3.6,bend_start:0.30},
            RodKind::Fly => Self{tip:Vec3::Y*2.74,grip:Vec3::Y*0.20,length:2.74,bend_start:0.30},
        }
    }
    // Identical deformation for render vertices and the line guide.
    pub(super) fn bend(self,mut p:Vec3,n:Vec3,bend:f32,load:f32,bend_dir:Vec3)->(Vec3,Vec3){
        let span=self.length-self.bend_start;
        let s=((p.y-self.bend_start)/span).clamp(0.0,1.0);
        if s<=0.0{return (p,n);}
        let exp=3.4+(1.7-3.4)*load.clamp(0.0,1.0);
        let lat=bend*self.length*s.powf(exp);
        let slope=bend*self.length*exp*s.max(1e-4).powf(exp-1.0)/span;
        p+=bend_dir*lat-Vec3::Y*(0.5*lat*lat/((p.y-self.bend_start).max(0.0)+0.06));
        (p,(n-Vec3::Y*(slope*n.dot(bend_dir))).normalize_or_zero())
    }
}
struct RodVertex { p: Vec3, n: Vec3, uv: [f32;2], rough: f32, metal: f32 }
#[derive(Clone,Copy,PartialEq,Eq)]
enum Part { Rigid, Flex, Crank, Spool }
struct RodSurface { verts: Vec<RodVertex>, indices: Arc<Vec<u32>>, part: Part }
pub(super) struct Rod {
    model: Arc<md3::Model>,
    texture: Arc<TextureData>,
    surfaces: Vec<RodSurface>,
    pub(super) geometry: Geometry,
    pivot: Vec3,
}
fn render(v: [f32;3]) -> Vec3 { Vec3::from_array(scene::render_position(v)) }
fn read(vfs: &mut AssetSearchPath, path: &str) -> Result<jka_assets::pk3::Asset,String> {
    vfs.read(path,8*1024*1024).map_err(|e|format!("{path}: {e}"))?.ok_or_else(||format!("missing {path}"))
}
fn texture(vfs: &mut AssetSearchPath,path:&str,srgb:bool) -> Result<TextureData,String> {
    let asset=read(vfs,path)?;
    let mut image=materials::decode_texture_data_with_color_space(path,&asset.bytes,true,srgb,srgb)?;
    image.source=Some(asset.source);
    Ok(image)
}
// These data maps are sampled only at equip time. The albedo remains a real
// mipmapped GPU texture; no new fragment/PSO variants are introduced.
fn sample(t:&TextureData,uv:[f32;2])->Vec3 {
    let x=(uv[0]*t.width as f32-0.5).clamp(0.0,(t.width-1) as f32);
    let y=(uv[1]*t.height as f32-0.5).clamp(0.0,(t.height-1) as f32);
    let (x0,y0)=(x.floor() as u32,y.floor() as u32);
    let (x1,y1)=((x0+1).min(t.width-1),(y0+1).min(t.height-1));
    let pixel=|x:u32,y:u32|{let i=((y*t.width+x)*4) as usize;Vec3::new(t.rgba[i] as f32,t.rgba[i+1] as f32,t.rgba[i+2] as f32)/255.0};
    pixel(x0,y0).lerp(pixel(x1,y0),x.fract()).lerp(pixel(x0,y1).lerp(pixel(x1,y1),x.fract()),y.fract())
}
impl Rod {
    pub(super) fn load(vfs:&mut AssetSearchPath)->Result<Self,String> {
        let model=Arc::new(md3::parse(&read(vfs,MODEL)?.bytes).map_err(|e|format!("{MODEL}: {e}"))?);
        if model.frames.len()!=1 || model.surfaces.is_empty() {return Err("expected a single-frame fishing rod MD3".into());}
        let tag=|name:&str|model.tags.first().and_then(|tags|tags.iter().find(|t|t.name==name)).map(|t|render(t.origin)/U).ok_or_else(||format!("rod MD3 missing {name}"));
        let tip=tag("tag_line")?;let grip=tag("tag_grip")?;let pivot=tag("tag_crank")?;
        let albedo=Arc::new(texture(vfs,"models/japro/fishing/custom/rod.jpg",true)?);
        let normal=texture(vfs,"models/japro/fishing/custom/rod_normal.png",false)?;
        let rough=texture(vfs,"models/japro/fishing/custom/rod_roughness.png",false)?;
        let metal=texture(vfs,"models/japro/fishing/custom/rod_metallic.png",false)?;
        let mut surfaces=Vec::with_capacity(model.surfaces.len());
        for src in &model.surfaces {
            let part=if src.name.starts_with("rigid_"){Part::Rigid}else if src.name.starts_with("flex_"){Part::Flex}else if src.name.starts_with("crank_"){Part::Crank}else if src.name.starts_with("spool_"){Part::Spool}else{return Err(format!("unknown rod surface {}",src.name));};
            let mut tangents=vec![Vec3::ZERO;src.vertices.len()];let mut bitangents=tangents.clone();
            let mut indices=src.indices.clone();
            for tri in indices.chunks_exact_mut(3) {
                // Match EntityPresenter's native MD3 winding conversion.
                tri.swap(1,2);
                let [a,b,c]=[tri[0] as usize,tri[1] as usize,tri[2] as usize];
                let [va,vb,vc]=[src.vertices[a],src.vertices[b],src.vertices[c]];
                let e1=render(vb.position)-render(va.position);let e2=render(vc.position)-render(va.position);
                let d1=Vec2::from_array(vb.uv)-Vec2::from_array(va.uv);let d2=Vec2::from_array(vc.uv)-Vec2::from_array(va.uv);
                let det=d1.x*d2.y-d1.y*d2.x;
                if det.abs()<1e-9 {continue;}
                let t=(e1*d2.y-e2*d1.y)/det;let bt=(e2*d1.x-e1*d2.x)/det;
                for i in [a,b,c] {tangents[i]+=t;bitangents[i]+=bt;}
            }
            let verts=src.vertices.iter().enumerate().map(|(i,v)|{
                let p=render(v.position)/U;let mut n=render(v.normal).normalize_or_zero();
                let t=(tangents[i]-n*n.dot(tangents[i])).normalize_or_zero();
                if t.length_squared()>0.5 && bitangents[i].length_squared()>1e-9 {
                    let b=n.cross(t)*if n.cross(t).dot(bitangents[i])<0.0 {-1.0}else{1.0};
                    let q=sample(&normal,v.uv)*2.0-Vec3::ONE;
                    // OBJ V was flipped for native top-left MD3 UVs. The
                    // source normal map uses the original +V tangent axis.
                    let mapped=(t*q.x-b*q.y+n*q.z).normalize_or_zero();
                    if mapped.length_squared()>0.5 {n=mapped;}
                }
                RodVertex{p,n,uv:v.uv,rough:sample(&rough,v.uv).x,metal:sample(&metal,v.uv).x}
            }).collect::<Vec<_>>();
            if part!=Part::Flex && verts.iter().any(|v|v.p.y>BEND_START+0.001) {return Err("rod rigid surface crosses bend region".into());}
            surfaces.push(RodSurface{verts,indices:Arc::new(indices),part});
        }
        Ok(Self{model,texture:albedo,surfaces,geometry:Geometry{tip,grip,..Geometry::of(RodKind::Spin)},pivot})
    }
    pub(super) fn draw(&self,frame:&RodFrame,first_person:bool,draws:&mut Vec<DynamicModelSurface>) {
        let f = &frame.motion;
        // Native MD3 local [x,y,z] -> fishing local [x,z,-y] -> render world.
        for (i,mesh) in self.surfaces.iter().enumerate(){
            let angle=match mesh.part {Part::Crank=>-f.crank,Part::Spool=>-f.line_out/0.023,_=>0.0};
            let rotation=Mat3::from_quat(Quat::from_rotation_x(angle));
            let local_offset=self.pivot-rotation*self.pivot;
            let basis=frame.basis*rotation;
            let world_origin=frame.origin+frame.basis*local_offset;
            let axis=[basis.x_axis,-basis.z_axis,basis.y_axis].map(|v|scene::jka_position(v.to_array()));
            let origin=scene::jka_position((world_origin*U).to_array());
            let verts=mesh.verts.iter().map(|v|{
                let (p,n)=if mesh.part==Part::Flex{self.geometry.bend(v.p,v.n,f.bend,f.load,f.bend_dir)}else{(v.p,v.n)};
                // Tagged CPU material route resolves these two coefficients
                // before upload. UV remains the real albedo texture coordinate.
                let mut out=vertex(world_origin+basis*p,basis*n,[v.rough,v.metal,0.0],first_person);
                out.uv=v.uv;out
            }).collect();
            let mut draw=surface(verts,Arc::clone(&mesh.indices),"Fishing textured MD3 rod",false,frame.origin);
            draw.texture=Some(Arc::clone(&self.texture));
            draw.geometry_source=ModelGeometrySource::Md3;
            // The rigid reel/grip can use the existing native model AO and RT
            // metadata. Never submit the bent blank as a falsely rigid caster,
            // or the depth-hacked viewmodel as a world-space shadow caster.
            if mesh.part!=Part::Flex && !first_person {
                draw.rt_rigid=Some(RayTracedRigidInstance::md3(Arc::from(MODEL),Arc::clone(&self.model),i,0,axis,origin,1.0));
            }
            draws.push(draw);
        }
    }
}
