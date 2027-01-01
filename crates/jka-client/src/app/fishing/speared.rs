//! What the spear gun shares with the rod: the fish and line drawing, the sling, dropped fish, records and the panel.
use super::*;

/// The weight of a fish this long. Not held to the table's range, which is for the rod: the size drawn comes from the
/// weight, and a speared fish must keep the size it swam with.
fn weight(species:usize,metres:f32)->f32{
    let f=&SPECIES[species];
    f.lw[0]*(metres*100.0).powf(f.lw[1])/1000.0
}
/// A fish on a spear. Its traits come from the table the rod uses.
#[derive(Clone,Copy)]
pub(in crate::app) struct SpearedFish{pub(in crate::app) species:usize,pub(in crate::app) kg:f32}
impl SpearedFish{
    /// The visible fish a spear hit.
    pub(in crate::app) fn of(pick:&crate::renderer::marine_fish::FishPick)->Option<Self>{
        let species=approach::species_of(pick.species)?;
        Some(Self{species,kg:weight(species,pick.length)})
    }
    /// `spearfishing test n`: the nth fish of the table at its middle weight.
    pub(in crate::app) fn numbered(number:usize)->Self{
        let species=number.clamp(1,SPECIES.len())-1;let [a,b]=SPECIES[species].kg;
        Self{species,kg:(a+b)*0.5}
    }
    pub(in crate::app) fn name(self)->&'static str{SPECIES[self.species].name}
    pub(in crate::app) fn metres(self)->f32{fish_length_cm(self.species,self.kg)*0.01}
    /// Pull (0..1) and seconds until it is spent.
    pub(in crate::app) fn fight(self)->(f32,f32){let f=&SPECIES[self.species];(f.fight.min(1.0),f.stamina)}
    pub(in crate::app) fn report(self)->String{
        format!("[spearfishing] Speared {} - {:.2} kg / {:.1} cm",self.name(),self.kg,self.metres()*100.0)
    }
}
impl Fishing{
    pub(in crate::app) fn hints(&self)->bool{self.hints}
    /// Counts a catch. True for a personal best.
    pub(in crate::app) fn record_speared(&mut self,fish:SpearedFish)->bool{
        let best=fish.kg>self.best[fish.species];
        if best{self.best[fish.species]=fish.kg;}
        best
    }
    /// False when the sling is full.
    pub(in crate::app) fn sling_speared(&mut self,fish:SpearedFish)->bool{self.sling_fish(fish.species,fish.kg)}
    /// Lets go of a dead fish: it sinks, or falls to the ground. Metres, render axes.
    pub(in crate::app) fn drop_speared(&mut self,fish:SpearedFish,at:Vec3,basis:Mat3,swim:f32,velocity:Vec3,wet:bool){
        self.drop_limp(fish.species,fish.kg,at,basis,swim,velocity,wet);
    }
    /// A fish coming out of the water.
    pub(in crate::app) fn splash_speared(&mut self,fish:SpearedFish,at:Vec3,velocity:Vec3)->&'static [&'static str]{
        let strength=fish_splash(fish.species,fish.kg,0.9);
        self.spray.emit(at,strength,velocity,Vec3::Y);
        splash_sound(strength).clips()
    }
    /// `basis` holds the images of the fish's left, up and forward. `flap` bends the tail, `swim` is in seconds.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn draw_speared(&self,fish:SpearedFish,at:Vec3,basis:Mat3,flap:f32,swim:f32,eye:Vec3,draws:&mut Vec<DynamicModelSurface>){
        if let Some(mesh)=&self.mesh{mesh.draw_trophy(fish.species,fish.kg,at,basis,false,flap,swim,1.0,eye,draws);}
    }
    /// Whether `draw_speared` has the model. It is read when first drawn, which takes some frames.
    pub(in crate::app) fn speared_ready(&self,fish:SpearedFish)->bool{crate::renderer::marine_fish::models::ready(fish.species)}
    /// A fish too small to see: has the shaders of the close-up fish ready before the first hit.
    pub(in crate::app) fn warm_speared(&self,at:Vec3,eye:Vec3,draws:&mut Vec<DynamicModelSurface>){
        if let Some(mesh)=&self.mesh{mesh.draw_trophy(0,SPECIES[0].kg[0],at,Mat3::from_diagonal(Vec3::splat(0.001)),false,0.0,0.0,1.0,eye,draws);}
    }
    pub(in crate::app) fn draw_tether(&self,eye:Vec3,from:Vec3,to:Vec3,sag:f32,strain:f32,draws:&mut Vec<DynamicModelSurface>){
        if let Some(mesh)=&self.mesh{mesh.draw_tether(eye,from,to,sag,strain,draws);}
    }
}
impl App{
    /// Loads what the functions above draw with. The rod may never have been out.
    pub(in crate::app) fn ready_speared_fish(&mut self)->Result<(),String>{
        if self.fishing.trophies.request!=self.latest_request_id{self.clear_fishing_trophies();self.fishing.reset_trophies();}
        self.fishing.trophies.request=self.latest_request_id;
        if self.fishing.mesh.is_none(){
            self.fishing.mesh=Some(visuals::Meshes::load(&self.base,self.game.as_deref(),self.video.allow_asset_overrides)?);
        }
        Ok(())
    }
    pub(in crate::app) fn fishing_meshes_loaded(&self)->bool{self.fishing.mesh.is_some()}
}
