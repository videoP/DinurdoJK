//! Original Tidewater procedural meshes exported offline; CPU deformation through
//! the existing dynamic model route. Tackle retains the upstream material
//! channels; fish retain their exported palette pending the fish skin port.
use super::{Fishing,RodFrame,State,Species,Tackle,U,SPECIES};
use crate::{camera::Camera,renderer::{DynamicModelSurface,DynamicModelVertex,DynamicModelAlphaMode,DynamicWireframeClass,ModelGeometrySource}};
use glam::{Mat3,Quat,Vec3};
use std::{path::Path,sync::Arc};
use jka_assets::pk3::AssetSearchPath;
#[derive(Clone,Copy)]
pub(super) struct Vertex{pub(super) p:Vec3,pub(super) n:Vec3,pub(super) color:[f32;3],part:f32,pub(super) rough:f32,metal:f32,pub(super) pattern:f32}
struct Mesh{verts:Vec<Vertex>,indices:Arc<Vec<u32>>}
fn u32_at(b:&[u8],i:usize)->u32{u32::from_le_bytes(b[i..i+4].try_into().unwrap())}
// The external payload is untrusted. Bound the VFS read, validate the exact
// layout and reject invalid vertices/indices before constructing a draw.
const MAX_MESH_BYTES: usize = 8 * 1024 * 1024;
fn read_mesh(b: &[u8], tackle: bool) -> Result<Mesh, &'static str> {
    if b.len() < 8 { return Err("truncated header"); }
    let nv = u32_at(b, 0) as usize;
    let ni = u32_at(b, 4) as usize;
    if nv == 0 || ni == 0 || ni % 3 != 0 { return Err("invalid mesh counts"); }
    let stride = if tackle {52} else {40};
    let end = nv.checked_mul(stride).and_then(|n| n.checked_add(8)).ok_or("vertex size overflow")?;
    let size = ni.checked_mul(4).and_then(|n| n.checked_add(end)).ok_or("index size overflow")?;
    if size != b.len() { return Err("invalid mesh length"); }
    let mut verts = Vec::with_capacity(nv);
    for v in b[8..end].chunks_exact(stride) {
        let f: [f32;10] = std::array::from_fn(|i| f32::from_bits(u32_at(v, 4*i)));
        if f.iter().any(|x| !x.is_finite()) { return Err("non-finite vertex"); }
        let [rough,metal,pattern]=if tackle {std::array::from_fn(|i|f32::from_bits(u32_at(v,40+4*i)))}else{[0.5,0.0,0.0]};
        if !rough.is_finite() || !metal.is_finite() || !pattern.is_finite() || !(0.0..=1.0).contains(&rough) || !(0.0..=1.0).contains(&metal) || !(0.0..=14.0).contains(&pattern) {return Err("invalid tackle material");}
        verts.push(Vertex { p:Vec3::new(f[0],f[1],f[2]), n:Vec3::new(f[3],f[4],f[5]), color:[f[6],f[7],f[8]], part:f[9],rough,metal,pattern });
    }
    let mut indices = Vec::with_capacity(ni);
    for i in b[end..].chunks_exact(4) {
        let index = u32_at(i,0);
        if index as usize >= nv { return Err("index out of bounds"); }
        indices.push(index);
    }
    if tackle { super::tackle::bake_patterns(&mut verts,&indices); }
    Ok(Mesh { verts, indices: Arc::new(indices) })
}
fn load_mesh(vfs: &mut AssetSearchPath, path: &str, tackle: bool) -> Result<Mesh, String> {
    let asset = vfs.read(path, MAX_MESH_BYTES).map_err(|e| format!("{path}: {e}"))?
        .ok_or_else(|| format!("missing {path}"))?;
    read_mesh(&asset.bytes,tackle).map_err(|e| format!("{path}: {e}"))
}
pub(super) struct Meshes { pub(super) rod:super::rod::Rod, bobber:Mesh, lure:Mesh, fish:Vec<Mesh>, line:Arc<Vec<u32>> }
fn sinking_lure()->Mesh{
    // Faceted 12 cm weighted jig hanging from its top eye. Small geometry,
    // cached with tackle meshes, using the existing dynamic model material.
    let p=[Vec3::ZERO,Vec3::new(0.0,-0.12,0.0),Vec3::new(0.022,-0.045,0.0),Vec3::new(0.0,-0.045,0.012),Vec3::new(-0.022,-0.045,0.0),Vec3::new(0.0,-0.045,-0.012)];
    let mut verts=Vec::with_capacity(24);
    for i in 0..4{
        let a=2+i;let b=2+(i+1)%4;
        for tri in [[0,b,a],[1,a,b]]{
            let n=(p[tri[1]]-p[tri[0]]).cross(p[tri[2]]-p[tri[0]]).normalize_or_zero();
            for j in tri{verts.push(Vertex{p:p[j],n,color:if j==0{[0.8,0.08,0.03]}else{[0.64,0.70,0.74]},part:0.0,rough:0.25,metal:0.85,pattern:0.0});}
        }
    }
    let indices=Arc::new((0..verts.len() as u32).collect());Mesh{verts,indices}
}
impl Meshes {
    pub(super) fn load(base: &Path, game: Option<&Path>, allow_overrides: bool) -> Result<Self, String> {
        let mut vfs = AssetSearchPath::open_game(base, game).map_err(|e| e.to_string())?;
        vfs.set_allow_asset_overrides(allow_overrides);
        let rod = super::rod::Rod::load(&mut vfs)?;
        let bobber = load_mesh(&mut vfs, "models/japro/fishing/tidewater/bobber.bin",true)?;
        let fish = SPECIES.iter().map(|species| load_mesh(&mut vfs, species.mesh,false)).collect::<Result<Vec<_>, _>>()?;
        let line = Arc::new((0..48u32).flat_map(|i| {let a=i*2;[a,a+1,a+2,a+1,a+3,a+2,a+2,a+1,a,a+2,a+3,a+1]}).collect());
        Ok(Self { rod, bobber, lure:sinking_lure(), fish, line })
    }
}
pub(super) fn vertex(p:Vec3,n:Vec3,c:[f32;3],depth:bool)->DynamicModelVertex{
    // Tidewater Color and the opaque model fragment path both use linear RGB.
    // Do not apply an sRGB OETF to vertex colors before the fragment shader.
    DynamicModelVertex{position:(p*U).to_array(),normal:n.normalize_or_zero().to_array(),uv:[0.0;2],color:[c[0],c[1],c[2],1.0],depth_hack:if depth{1.0}else{0.0},water_wetness:0.0,foliage_wind:0.0}
}
fn tackle_vertex(p:Vec3,n:Vec3,v:&Vertex,depth:bool)->DynamicModelVertex{
    let mut out=vertex(p,n,v.color,depth);
    // No base texture: the white fallback is constant at any UV. Use these
    // two unused channels exclusively for the tagged tackle CPU BRDF path.
    // Encode clearcoat class above the ordinary metalness range.
    let coat=if v.pattern==8.0{2.0}else if v.pattern==9.0{4.0}else{0.0};
    out.uv=[v.rough,v.metal+coat];out
}
pub(super) fn surface(vertices:Vec<DynamicModelVertex>,indices:Arc<Vec<u32>>,label:&'static str,unlit:bool,origin:Vec3)->DynamicModelSurface{
    DynamicModelSurface{geometry_source:ModelGeometrySource::Other,authored_lighting:!unlit,material_trace:Some(Arc::from(label)),entity_num:u16::MAX,wireframe_class:DynamicWireframeClass::Effect,raster_visible:true,portal_only:false,vertices:Arc::new(vertices),indices,lighting_origin:(!unlit).then(||crate::scene::jka_position((origin*U).to_array())),rt_rigid:None,ao_glm:None,rt_skinned_key:None,ghoul2_gpu:None,cloth_gpu:None,fx_gpu_sprites:None,authored_glow:false,texture:None,alpha_mode:if unlit{DynamicModelAlphaMode::BlendUnlitDepthWrite}else{DynamicModelAlphaMode::Opaque}}
}
fn fish_mesh(mesh:&Mesh,f:&Species,kg:f32,t:f32,eye:Vec3,hook:Vec3)->Vec<DynamicModelVertex>{
    let length=(kg.max(0.001)*1000.0/f.lw[0]).powf(1.0/f.lw[1])/100.0;let yaw=(eye.x-hook.x).atan2(eye.z-hook.z)+(t*2.6).sin()*0.25*(-t*0.4).exp();let basis=Mat3::from_quat(Quat::from_rotation_y(yaw))*Mat3::from_cols(Vec3::Z,Vec3::X,Vec3::Y);let anchor=Vec3::from_array(f.anchor);let flap=(t*11.0).sin()*0.9*(-t*0.5).exp();
    mesh.verts.iter().map(|v|{let mut p=v.p-anchor;let u=v.part.clamp(0.0,1.0);p.x+=flap*u*u*0.15;vertex(hook+basis*p*length,basis*v.n,v.color,false)}).collect()
}
// The upstream fish meshes face +Z. Anchor the animated mouth to the same
// world position used by the line solver. The tail, not the mouth, wiggles.
fn fighting_fish_mesh(mesh:&Mesh,f:&Species,kg:f32,beat:f32,velocity:Vec3,stamina:f32,surge:f32,shake:f32,bank:f32,hook:Vec3,tip:Vec3)->Vec<DynamicModelVertex>{
    let length=(kg.max(0.001)*1000.0/f.lw[0]).powf(1.0/f.lw[1])/100.0;
    let horizontal=Vec3::new(velocity.x,0.0,velocity.z);
    let fallback=Vec3::new(hook.x-tip.x,0.0,hook.z-tip.z).normalize_or_zero();
    let forward=if horizontal.length_squared()>0.0025{horizontal.normalize_or_zero()}else if fallback.length_squared()>0.5{fallback}else{Vec3::Z};
    let yaw=forward.x.atan2(forward.z)+shake*0.38*(beat*0.58).sin();
    let basis=Mat3::from_quat(Quat::from_rotation_y(yaw)*Quat::from_rotation_x((-velocity.y*0.30).clamp(-1.0,1.0))*
        Quat::from_rotation_z(bank+0.85*(1.0-stamina*3.0).max(0.0)+shake*0.23*beat.sin()));
    let anchor=Vec3::from_array(f.anchor);
    let energy=stamina.clamp(0.0,1.0);
    let amp=0.035+0.10*energy+0.082*surge+0.078*shake;
    mesh.verts.iter().map(|v|{
        let mut p=v.p-anchor;
        let tail=(-p.z).clamp(0.0,1.0);
        let phase=beat-tail*5.0;
        p.x+=phase.sin()*amp*tail*tail;
        p.y+=phase.cos()*0.045*tail*surge;
        vertex(hook+basis*p*length,basis*v.n,v.color,false)
    }).collect()
}
impl Fishing{
    pub(super) fn rebuild_draws(&mut self,cam:Camera,first_person:bool,frame:&RodFrame){
        let motion=&frame.motion;
        let Some(meshes)=self.mesh.take() else { self.draws=Arc::default(); return; };let eye=cam.position/U;let mut draws=Vec::with_capacity(3);
        meshes.rod.draw(frame,first_person,&mut draws);
        if self.state==State::Broken {
            // The fragment still attached to the tip recoils, then hangs loose.
            let t=motion.t;
            let spring=(-t*11.0).exp();
            let end=frame.tip.lerp(motion.bobber,0.74*spring)
                -Vec3::Y*(0.46*(1.0-spring))+frame.basis.x_axis*(t*24.0).sin()*(-t*6.0).exp()*0.65;
            let mut line=Vec::with_capacity(98);
            for i in 0..=48 {
                let u=i as f32/48.0;
                let wave=(t*35.0-u*7.0).sin()*(-t*5.0).exp()*0.26;
                let p=frame.tip.lerp(end,u)+frame.basis.x_axis*wave*(u*std::f32::consts::PI).sin();
                let w=(eye-p).cross(end-frame.tip).normalize_or_zero()*0.0015*eye.distance(p).max(1.0);
                for sign in [-1.0,1.0] {
                    let mut vert=vertex(p+w*sign,eye-p,[0.86,0.91,0.97],false);
                    vert.color[3]=((0.78-t)*4.0).clamp(0.0,1.0);
                    line.push(vert);
                }
            }
            draws.push(surface(line,Arc::clone(&meshes.line),"Fishing line recoil",true,frame.tip));
        }
        if self.out(){
            // Landed fish attaches to the left hand in the portrait, otherwise the tip. Compute
            // once here so the line and mouth share the same per-frame endpoint.
            let bobber=if self.state==State::Landing{self.presentation_hook(frame.tip,motion.t)}else{motion.bobber};
            if let Some(bite)=self.bite.as_ref().filter(|b|b.phase!=super::Phase::Wait) {
                if let Some(mesh)=meshes.fish.get(bite.species) {
                    let angle=self.t*2.15;
                    let velocity=super::horizontal(bobber-self.fish_pos)*2.0
                        +Vec3::new(-angle.sin(),0.0,angle.cos())*0.35;
                    let verts=fighting_fish_mesh(mesh,&SPECIES[bite.species],bite.kg,motion.t*14.0,
                        velocity,0.65,0.0,0.0,0.18,self.fish_pos,frame.tip);
                    draws.push(surface(verts,Arc::clone(&mesh.indices),"Fishing approach",false,self.fish_pos));
                }
            }
            let fight=self.fight.as_ref();
            let chord=frame.tip.distance(bobber);
            let direction=(bobber-frame.tip).normalize_or_zero();
            let sideways=direction.cross(Vec3::Y).normalize_or_zero();
            let strain=fight.map_or(0.0,super::mechanics::Fight::strain);
            let sag=if let Some(f)=fight{
                let extra=(motion.line_out-chord).max(0.0);
                // Quadratic control-point sag (the midpoint deflects half this
                // amount). Deliberately readable slack, almost straight at load.
                (extra*(chord+extra)*1.5).sqrt().min(5.0)+0.08*(1.0-f.tension/0.3).clamp(0.0,1.0)
            }else if self.state==State::Landing{if self.portrait_hook.is_some(){0.16}else{0.0}}else if self.state==State::Floating{let extra=(motion.line_out-chord).max(0.0);(extra*(chord+extra)*1.5).sqrt().min(5.0)+0.02}else{motion.line_out*if self.state==State::Flying{0.03}else if self.state==State::Retrieving{0.028}else{0.07}+0.02};
            // Gravity projected normal to the line avoids doubling back along
            // a vertical leader; near vertical, slack bows slightly sideways.
            let gravity=-Vec3::Y+direction*direction.y;
            let slack_dir=if gravity.length_squared()>0.01{gravity.normalize_or_zero()}else{Vec3::X};
            let mut c=(frame.tip+bobber)*0.5+slack_dir*sag;if self.state==State::Flying{c-=(self.tip-self.tip_old)*2.0;}
            let mut line=Vec::with_capacity(98);
            for i in 0..=48{
                let t=i as f32/48.0;let s=1.0-t;
                let vibration=(motion.t*std::f32::consts::TAU*10.0-t*18.0).sin()*strain*0.054*(std::f32::consts::PI*t).sin();
                let p=frame.tip*s*s+c*2.0*s*t+bobber*t*t+sideways*vibration;
                let tangent=(c-frame.tip)*2.0*s+(bobber-c)*2.0*t+Vec3::X*1e-6;
                let to=eye-p;
                let thickness:f32=if fight.is_some(){0.00120}else{0.0008};
                let w=(tangent.normalize_or_zero().cross(to)+Vec3::Y*1e-6).normalize_or_zero()*thickness.max(to.length()*thickness);
                // A shaded edge and glint keep monofilament legible against pale sky reflections.
                line.push(vertex(p-w,to,[0.095,0.145,0.16],false));
                line.push(vertex(p+w,to,[0.70+strain*0.28,0.76+strain*0.16,0.78+strain*0.1],false));
            }
            draws.push(surface(line,Arc::clone(&meshes.line),"Tidewater line",true,frame.origin));
            if self.state==State::Landing{if let Some((i,kg))=self.catch{if let Some(mesh)=meshes.fish.get(i){draws.push(surface(fish_mesh(mesh,&SPECIES[i],kg,motion.t,eye,bobber),Arc::clone(&mesh.indices),"Tidewater landed fish",false,bobber));}}}
            else if let Some(f)=fight {
                if let Some(mesh)=meshes.fish.get(f.species){
                    let verts=fighting_fish_mesh(mesh,&SPECIES[f.species],f.kg,f.beat,f.facing+Vec3::Y*f.velocity.y,f.stamina,f.surge,
                        if f.action==super::Move::Shake{1.0}else{f.slack_risk()},f.bank,bobber,frame.tip);
                    draws.push(surface(verts,Arc::clone(&mesh.indices),"Tidewater hooked fish",false,bobber));
                }
            }
            else if self.tackle==Tackle::SinkingLure{
                let q=Quat::from_rotation_y(motion.t*2.0)*Quat::from_rotation_z((motion.t*4.0).sin()*0.18);
                let jig=meshes.lure.verts.iter().map(|v|tackle_vertex(bobber+q*v.p,q*v.n,v,false)).collect();
                draws.push(surface(jig,Arc::clone(&meshes.lure.indices),"Tidewater lure",false,bobber));
            }else{
                let n=self.wave_normal.normalize_or_zero();
                let tilt=if n.length_squared()>0.5{Quat::from_rotation_arc(Vec3::Y,n)}else{Quat::IDENTITY};
                let q=tilt*Quat::from_rotation_x(motion.dip*0.4);
                let scale=(eye.distance(bobber)/7.0).max(1.0);
                let bob=meshes.bobber.verts.iter().map(|v|tackle_vertex(bobber+q*v.p*scale,q*v.n,v,false)).collect();
                draws.push(surface(bob,Arc::clone(&meshes.bobber.indices),"Tidewater bobber",false,bobber));
            }
        }
        self.draws=Arc::new(draws);self.mesh=Some(meshes);
    }
}

impl Meshes {
    pub(super) fn draw_remote_line(&self,eye:Vec3,tip:Vec3,bobber:Vec3,draws:&mut Vec<DynamicModelSurface>){
        let sag=tip.distance(bobber)*0.04+0.02;
        let c=(tip+bobber)*0.5-Vec3::Y*sag;
        let mut line=Vec::with_capacity(98);
        for i in 0..=48{let t=i as f32/48.0;let s=1.0-t;let p=tip*s*s+c*2.0*s*t+bobber*t*t;let tangent=(c-tip)*2.0*s+(bobber-c)*2.0*t+Vec3::X*1e-6;let to=eye-p;let w=(tangent.normalize_or_zero().cross(to)+Vec3::Y*1e-6).normalize_or_zero()*0.0006_f32.max(to.length()*0.0006);for sign in [-1.0,1.0]{line.push(vertex(p+w*sign,to,[0.69,0.72,0.75],false));}}
        draws.push(surface(line,Arc::clone(&self.line),"Tidewater remote line",true,tip));
        let scale=(eye.distance(bobber)/7.0).clamp(1.0,3.0);
        let verts=self.bobber.verts.iter().map(|v|tackle_vertex(bobber+v.p*scale,v.n,v,false)).collect();
        draws.push(surface(verts,Arc::clone(&self.bobber.indices),"Tidewater remote bobber",false,bobber));
    }
}

impl Meshes {
    pub(super) fn draw_trophy(&self,species:usize,kg:f32,position:Vec3,basis:Mat3,hanging:bool,flap:f32,alpha:f32,draws:&mut Vec<DynamicModelSurface>){
        let (Some(mesh),Some(spec))=(self.fish.get(species),SPECIES.get(species))else{return};
        let length=super::fish_length_cm(species,kg)*0.01;
        // Preserve species/relative size but prevent the largest offshore fish
        // from dragging through the floor when carried on a humanoid back.
        let length=if hanging{length.min(1.05)}else{length};
        let anchor=if hanging{Vec3::from_array(spec.anchor)}else{Vec3::ZERO};
        let verts=mesh.verts.iter().map(|v|{
            let mut p=v.p-anchor;
            p.x+=flap*v.part.clamp(0.0,1.0).powi(2);
            let mut vert=vertex(position+basis*p*length,basis*v.n,v.color,false);
            vert.color[3]=alpha;vert
        }).collect();
        let mut draw=surface(verts,Arc::clone(&mesh.indices),if hanging{"Tidewater slung fish"}else{"Tidewater released fish"},false,position);
        if alpha<0.999 {draw.alpha_mode=DynamicModelAlphaMode::Blend;}
        draws.push(draw);
    }
}
