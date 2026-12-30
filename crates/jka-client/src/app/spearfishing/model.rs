//! The spear gun as drawn: rigid parts of one MD3, placed by the tags of an animated `_hand.md3` like a stock
//! view weapon. `import_speargun.py` writes the files.
use crate::{app::fishing::tackle_surface,materials::{self,TextureData},scene};
use crate::renderer::{DynamicModelSurface,Ghoul2GpuBone,Ghoul2GpuSkinning,Ghoul2GpuVertex,MeshKey,ModelGeometrySource,SourceMaterialParams};
use glam::{Mat3,Quat,Vec3};
use jka_assets::{md3,pk3::AssetSearchPath};
use std::{path::Path,sync::Arc};

const ROOT:&str="models/japro/spearfishing/";
/// The static MD3 is stored larger than life for precision.
const SCALE:f32=8.0;
/// Animation frames per second.
const RATE:f32=30.0;
/// The spear reaches this far ahead of its origin, in JKA units.
pub(super) const SPEAR_TIP:f32=22.8;
/// And this far behind it, where the line is tied.
pub(super) const SPEAR_TAIL:f32=13.7;
/// Where the line leaves the gun, under the muzzle.
pub(super) const MUZZLE:Vec3=Vec3::new(26.4,0.0,1.6);

/// A rotation and position. Columns are the images of JKA forward, left and up.
#[derive(Clone,Copy)]
pub(super) struct Pose{pub(super) basis:Mat3,pub(super) origin:Vec3}
impl Pose{
    /// `child`, given in this pose's space, in the space of this pose.
    pub(super) fn then(self,child:Self)->Self{Self{basis:self.basis*child.basis,origin:self.origin+self.basis*child.origin}}
    pub(super) fn lerp(self,to:Self,t:f32)->Self{
        let turn=Quat::from_mat3(&self.basis).slerp(Quat::from_mat3(&to.basis),t);
        Self{basis:Mat3::from_quat(turn),origin:self.origin.lerp(to.origin,t)}
    }
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Part{Gun,Slide,Spear}
struct Piece{part:Part,key:MeshKey,vertices:Arc<Vec<Ghoul2GpuVertex>>,indices:Arc<Vec<u32>>,texture:Arc<TextureData>,material:Option<SourceMaterialParams>}
pub(super) struct Model{pieces:Vec<Piece>,hand:md3::Model,bones:Arc<Vec<Ghoul2GpuBone>>,
    /// Loaded with its normal, roughness and metalness maps (`r_pbr`).
    pub(super) pbr:bool}

fn texture(vfs:&mut AssetSearchPath,stem:&str,srgb:bool)->Result<TextureData,String>{
    for ext in ["jpg","png","tga"]{
        let path=format!("{stem}.{ext}");
        if let Some(asset)=vfs.read(&path,16*1024*1024).map_err(|e|format!("{path}: {e}"))?{
            let mut image=materials::decode_texture_data_with_color_space(&path,&asset.bytes,true,true,srgb)?;
            image.source=Some(asset.source);
            return Ok(image)
        }
    }
    Err(format!("missing {stem}"))
}
/// The usual `_n` and `_rmo` companions in the one texture that `metal_rough` materials read.
fn pack_metal_rough(vfs:&mut AssetSearchPath,stem:&str)->Result<SourceMaterialParams,String>{
    let mut normal=texture(vfs,&format!("{stem}_n"),false)?;
    let rmo=texture(vfs,&format!("{stem}_rmo"),false)?;
    if normal.rgba.len()!=rmo.rgba.len()||normal.width!=rmo.width{return Err(format!("{stem}: _n and _rmo differ in size"))}
    // The model shader's tangent runs against u, so x is mirrored; see unpack_normal of the fishing fish.
    normal.rgba=normal.rgba.chunks_exact(4).zip(rmo.rgba.chunks_exact(4)).flat_map(|(n,r)|[255-n[0],n[1],r[0],r[1]]).collect::<Vec<u8>>().into();
    normal.label=format!("{stem}_n+rmo");
    Ok(SourceMaterialParams{normal_map:Some(Arc::new(normal)),phong_boost:0.0,phong_exponent:1.0,phong_fresnel:[0.0;3],
        rimlight_boost:0.0,rimlight_exponent:1.0,half_lambert:false,volume_bump:false,metal_rough:true,pbr:None})
}
impl Model{
    pub(super) fn load(base:&Path,game:Option<&Path>,overrides:bool,pbr:bool)->Result<Self,String>{
        let mut vfs=AssetSearchPath::open_game(base,game).map_err(|e|e.to_string())?;
        vfs.set_allow_asset_overrides(overrides);
        let mut load=|name:&str|{
            let path=format!("{ROOT}{name}");
            let asset=vfs.read(&path,8*1024*1024).map_err(|e|format!("{path}: {e}"))?.ok_or_else(||format!("missing {path}"))?;
            md3::parse(&asset.bytes).map_err(|e|format!("{path}: {e}"))
        };
        let (gun,hand)=(load("speargun.md3")?,load("speargun_hand.md3")?);
        if hand.tags.iter().any(|tags|["tag_weapon","tag_slide","tag_spear"].iter().any(|n|!tags.iter().any(|t|t.name==*n))){
            return Err(format!("{ROOT}speargun_hand.md3 lacks a tag"))
        }
        let pieces=gun.surfaces.iter().map(|s|{
            let part=match s.name.split('_').next(){Some("gun")=>Part::Gun,Some("slide")=>Part::Slide,Some("spear")=>Part::Spear,_=>return Err(format!("unknown spear gun surface {}",s.name))};
            let vertices=s.vertices.iter().map(|v|Ghoul2GpuVertex{position:v.position,normal:v.normal,uv:v.uv,bone_indices:[0;4],weights:[1.0,0.0,0.0,0.0],
                weight_count:1,jiggle_region:u32::MAX,jiggle_weight:0.0,jiggle_slope:0}).collect();
            // MD3 winds its triangles the other way.
            let indices=s.indices.chunks_exact(3).flat_map(|t|[t[0],t[2],t[1]]).collect();
            Ok(Piece{part,key:MeshKey::new(format!("{ROOT}speargun.md3#{}",s.name)),vertices:Arc::new(vertices),indices:Arc::new(indices),
                texture:Arc::new(texture(&mut vfs,&s.shader,true)?),material:if pbr{Some(pack_metal_rough(&mut vfs,&s.shader)?)}else{None}})
        }).collect::<Result<Vec<_>,String>>()?;
        let bones=Arc::new(vec![Ghoul2GpuBone{row0:[1.0,0.0,0.0,0.0],row1:[0.0,1.0,0.0,0.0],row2:[0.0,0.0,1.0,0.0]}]);
        Ok(Self{pieces,hand,bones,pbr})
    }
    /// A tag `time` seconds into the take.
    pub(super) fn tag(&self,name:&str,time:f32)->Pose{
        let at=(time*RATE).clamp(0.0,(self.hand.tags.len()-1) as f32);
        let first=at as usize;
        let pose=|frame:usize|self.hand.tags[frame].iter().find(|t|t.name==name).map_or(Pose{basis:Mat3::IDENTITY,origin:Vec3::ZERO},|t|
            Pose{basis:Mat3::from_cols_array_2d(&t.axis),origin:Vec3::from_array(t.origin)});
        pose(first).lerp(pose((first+1).min(self.hand.tags.len()-1)),at.fract())
    }
    fn draw(&self,part:Part,pose:Pose,light:Vec3,view_model:bool,draws:&mut Vec<DynamicModelSurface>){
        for piece in self.pieces.iter().filter(|p|p.part==part){
            let mut draw=tackle_surface(Vec::new(),Arc::clone(&piece.indices),"Spear gun",false,Vec3::ZERO);
            draw.lighting_origin=Some(light.to_array());
            draw.geometry_source=ModelGeometrySource::Md3;
            draw.texture=Some(Arc::clone(&piece.texture));
            draw.ghoul2_gpu=Some(Ghoul2GpuSkinning{capsule_proxy:None,skin_gore:None,speed_smear:None,view_model,foliage_wind:false,mesh_key:piece.key.clone(),
                vertices:Arc::clone(&piece.vertices),indices:Arc::clone(&piece.indices),bones:Arc::clone(&self.bones),heat_bone:0,
                axis:(pose.basis*(1.0/SCALE)).to_cols_array_2d(),origin:pose.origin.to_array(),color:[1.0;4],
                uv_xform:[1.0,1.0,0.0,0.0],uv_cross:[0.0;4],specular:None,deform:Default::default(),env_map:false,
                jiggle_offsets:Default::default(),source_material:piece.material.clone()});
            draws.push(draw);
        }
    }
    /// The gun at `gun` (JKA world space), its band and, if there is one, the loaded spear.
    pub(super) fn draw_gun(&self,gun:Pose,slide:Pose,spear:Option<Pose>,light:Vec3,view_model:bool,draws:&mut Vec<DynamicModelSurface>){
        self.draw(Part::Gun,gun,light,view_model,draws);
        self.draw(Part::Slide,gun.then(slide),light,view_model,draws);
        if let Some(spear)=spear{self.draw(Part::Spear,gun.then(spear),light,view_model,draws);}
    }
    pub(super) fn draw_spear(&self,pose:Pose,draws:&mut Vec<DynamicModelSurface>){
        // Light it from its tail: a stuck tip is inside a wall.
        self.draw(Part::Spear,pose,pose.origin-pose.basis.x_axis*8.0,false,draws);
    }
}
/// Render-space metres of a point in JKA world space.
pub(super) fn metres(v:Vec3)->Vec3{Vec3::from_array(scene::render_position(v.to_array()))/crate::ocean::OCEAN_UNITS_PER_METER}
/// JKA world space of a render-space vector.
pub(super) fn jka(v:Vec3)->Vec3{Vec3::from_array(scene::jka_position(v.to_array()))}
