//! Local-only spear gun, shown in place of the held weapon. The server never sees a shot: attack buttons are kept from
//! it while the gun is out. The spear stays on a line; the visible fish it hits goes through the same sling, records and
//! panel as one from the rod. Everything here is in JKA units and axes.
mod line;
mod model;

use self::line::{facing,wet,Event,Spear};
use self::model::{jka,metres,Model,Pose,MUZZLE,SPEAR_TIP};
use super::fishing::{reel_clip,FishClaims,SpearedFish,CAUGHT_GONE};
use super::{App,OverlayMode,PlayerViewPolicyState,rendering_third_person};
use crate::renderer::{marine_fish::{Alarm,DrawnBy,FishPick},DynamicModelSurface};
use crate::ui::fishing::Hud;
use glam::{Mat3,Vec3};
use std::{collections::HashSet,sync::Arc,time::{Duration,Instant}};

const U:f32=crate::ocean::OCEAN_UNITS_PER_METER;
const STEP:f32=1.0/60.0;

// Seconds into the authored take.
const SWAY:(f32,f32)=(2.0,3.32);
const SWIM:(f32,f32)=(0.0,2.0);
const RELOAD:(f32,f32)=(6.0,8.7);
const SEATED:f32=6.95;
const COCKED:f32=7.4;
const FIRE:(f32,f32)=(9.0,9.34);
/// The put-away, played backwards and faster to draw the gun.
const STOW:(f32,f32)=(13.7,16.0);
const DRAW_RATE:f32=3.0;
/// From one clip to the next.
const FADE:f32=0.14;
/// Seconds the body holds the firing pose.
const BODY_FIRE:f32=0.35;
/// Where the right hand holds the gun.
const GRIP:Vec3=Vec3::new(-0.6,-0.06,-1.0);
/// Seconds in which a landed fish swings round to be looked at, and before a button can settle it, as with the rod.
const SHOW:f32=0.45;
const SETTLE:f32=0.8;
/// Seconds between drops of blood from a fish on the line, and how long it bleeds.
const DRIP:f32=0.45;
/// Widest miss in degrees: with the gun settled, and added to it while moving.
const SPREAD:(f32,f32)=(1.0,5.0);
/// Units per second, in any direction, that unsettle the gun altogether. Slow drifting already does much of it.
const UNSTEADY:f32=150.0;
/// How fast aim is lost and comes back, per second.
const AIM:(f32,f32)=(9.0,2.2);
/// How many times further fish keep away from a diver with a spear gun.
const WARY:f32=2.0;
const BLEEDING:f32=14.0;

const FIRE_SOUNDS:[&str;4]=["sound/japro/fishing/line_snap_01.ogg","sound/japro/fishing/line_snap_02.ogg","sound/japro/fishing/line_snap_03.ogg","sound/japro/fishing/line_snap_04.ogg"];
const FISH_SOUNDS:[&str;3]=["sound/japro/fishing/fish_flop_01.ogg","sound/japro/fishing/fish_flop_02.ogg","sound/japro/fishing/fish_flop_03.ogg"];
const LAUNCH_SOUND:&str="sound/japro/fishing/tenkara_swish_01.ogg";
const LOOSE_SOUND:&str="sound/japro/fishing/bail_click_01.ogg";
const SEAT_SOUND:&str="sound/japro/fishing/bail_click_02.ogg";
const COCK_SOUND:&str="sound/japro/fishing/bail_click_04.ogg";
const DRAW_SOUND:&str="sound/japro/fishing/rod_swish_01.ogg";
const HIT_SOUND:&str="sound/weapons/detpack/stick.wav";
const SPLASH_SOUND:&str="sound/japro/fishing/plop_01.ogg";

#[derive(Clone,Copy,PartialEq,Eq,Default,Debug)]
enum State{#[default] Stowed,Draw,Ready,Fire,
    /// The spear is on its line, away from the gun.
    Out,
    /// It is back with a fish on it.
    Catch,Reload}
enum Cue{Local(&'static str),World(&'static str,Vec3)}
/// A fish at the gun, for the panel.
#[derive(Clone,Copy)]
pub(super) struct Landed{pub(super) fish:SpearedFish,pub(super) best:bool,pub(super) forced:bool}
#[derive(Default)]
pub(super) struct Spearfishing{
    state:State,t:f32,
    /// Time in the ready loops, and how much of the swimming one shows.
    sway:f32,swim:f32,
    /// How unsettled the aim is, 0..1, and what the crosshair last showed of it.
    loose:f32,loose_shown:f32,
    /// Where the gun was in the view when this state began.
    from:Option<Pose>,shown:Option<Pose>,
    /// Held attack and alt attack binds.
    held:HashSet<String>,alt:HashSet<String>,
    /// What a new press asked for while a fish is at the gun: keep it, or let it go.
    settle:Option<bool>,panel_shown:bool,
    shots:usize,since_shot:f32,
    /// Eye and aim of the last shot, JKA world space.
    shot:(Vec3,Vec3),spear:Option<Spear>,claims:FishClaims,pick:Option<FishPick>,
    /// Where the spear was when it came back with its fish.
    landed_from:Option<Pose>,
    /// Seconds since the gun came out.
    out:f32,
    reel_sound:f32,hud_t:f32,notice:&'static str,notice_t:f32,
    cues:Vec<Cue>,model:Option<Model>,draws:Arc<Vec<DynamicModelSurface>>,
    last:Option<Instant>,request:u64,holstered:bool,
}
impl Spearfishing{
    pub(super) fn active(&self)->bool{self.state!=State::Stowed}
    pub(super) fn wariness(&self)->f32{if self.active(){WARY}else{1.0}}
    /// The last shot, for the fish to be frightened of.
    pub(super) fn alarm(&self)->Option<Alarm>{
        (self.active()&&self.shots>0&&self.since_shot<1.0).then(||Alarm{at:metres(self.shot.0)*U,along:metres(self.shot.1)*U,age:self.since_shot})
    }
    /// Widest miss now, as a tangent.
    fn spread(&self)->f32{(SPREAD.0+SPREAD.1*self.loose).to_radians().tan()}
    /// Where a shot along `forward` really goes.
    fn stray(&self,forward:Vec3)->Vec3{
        // The fraction of a golden-ratio step and of the sway: no two shots alike, and no state to keep.
        let turn=(self.shots as f32*0.618_034+self.out*7.31).fract()*std::f32::consts::TAU;
        let out=(self.shots as f32*0.754_878+self.out*13.7).fract().sqrt();
        let miss=out*self.spread();
        let axes=facing(forward);
        (forward+(axes.y_axis*turn.cos()+axes.z_axis*turn.sin())*miss).normalize_or(forward)
    }
    pub(super) fn draws(&self)->&[DynamicModelSurface]{&self.draws}
    pub(super) fn claims(&self)->&FishClaims{&self.claims}
    pub(super) fn accept_fish(&mut self,pick:&FishPick){if self.spear.as_ref().is_some_and(|s|s.claim==pick.id){self.pick=Some(*pick);}}
    /// The spear is away from the gun.
    pub(super) fn line_out(&self)->bool{matches!(self.state,State::Fire|State::Out)}
    pub(super) fn catch(&self)->Option<Landed>{
        if self.state!=State::Catch||self.t<SETTLE{return None}
        self.spear.as_ref()?.fish.as_ref().map(|f|Landed{fish:f.fish,best:f.best,forced:f.forced})
    }
    /// Torso animation of the player while the gun is out.
    pub(super) fn torso(&self)->Option<&'static str>{
        self.active().then(||if self.shots>0&&self.since_shot<BODY_FIRE{"BOTH_ATTACK3"}else{"TORSO_WEAPONREADY3"})
    }
    pub(super) fn hud(&self,hints:bool,key:impl Fn(&str)->String)->Option<Hud>{
        let mut hud=Hud{title:String::new(),detail:String::new(),line:0.0,power:None,warning:false,pulse:0.5+0.5*(self.t*12.0).sin(),opacity:1.0,notes:Vec::new()};
        match (self.state,&self.spear){
            (State::Catch,Some(Spear{fish:Some(f),..})) if self.t>=SETTLE=>{
                hud.title=f.fish.name().into();
                hud.detail=format!("{}   Keep     {}   Release",key("+altattack"),key("+attack"));
            }
            _ if self.notice_t>0.0=>{hud.title=self.notice.into();hud.opacity=(self.notice_t*3.0).min(1.0);}
            (State::Out,Some(spear)) if hints&&spear.settled=>{
                hud.line=spear.line_seen;
                hud.title=if spear.fish.is_some(){"FISH ON"}else{"LINE OUT"}.into();
                if self.t<6.0{hud.detail=format!("{}   Hold to reel in",key("+attack"));}
                hud.opacity=0.82;
            }
            _=>return None,
        }
        Some(hud)
    }
    pub(super) fn drop_held_input(&mut self){self.held.clear();self.alt.clear();}
    fn say(&mut self,notice:&'static str){self.notice=notice;self.notice_t=2.0;}
    /// Puts the gun away, spear and all.
    fn stow(&mut self){
        self.drop_held_input();self.lose_spear();
        self.state=State::Stowed;self.t=0.0;self.from=None;self.shown=None;self.holstered=false;self.notice_t=0.0;
        self.draws=Arc::default();
    }
    /// Takes the spear off the line. Its fish does not go back to the school.
    fn lose_spear(&mut self){
        self.pick=None;self.settle=None;self.landed_from=None;
        if let Some(spear)=self.spear.take(){
            self.claims.release(spear.claim,if spear.fish.is_some(){CAUGHT_GONE}else{Duration::ZERO});
        }
    }
    pub(super) fn reset(&mut self){*self=Self::default();}
    fn set(&mut self,state:State){
        self.state=state;self.t=0.0;self.from=self.shown;
        if matches!(state,State::Ready|State::Out){self.sway=0.0;}
        if state==State::Catch{self.settle=None;self.panel_shown=false;}
    }
    fn button(&mut self,primary:bool,down:bool,source:Option<String>){
        let owners=if primary{&mut self.held}else{&mut self.alt};
        let fresh=down&&owners.is_empty();
        match (down,source){
            (true,source)=>{owners.insert(source.unwrap_or_else(||"@manual".into()));}
            (false,Some(source))=>{owners.remove(&source);}
            (false,None)=>owners.clear(),
        }
        // As with the rod: only a new press settles a catch, not the button that reeled it in.
        if fresh&&self.state==State::Catch&&self.t>=SETTLE{self.settle=Some(!primary);}
    }
    /// Seconds into the take while a single clip plays.
    fn clip(&self)->f32{
        match self.state{
            State::Draw=>(STOW.1-self.t*DRAW_RATE).max(STOW.0),
            State::Fire=>(FIRE.0+self.t).min(FIRE.1),
            State::Reload=>(RELOAD.0+self.t).min(RELOAD.1),
            State::Ready|State::Stowed|State::Out|State::Catch=>FIRE.0,
        }
    }
    /// Advances the gun. True when it fires.
    fn advance(&mut self,dt:f32,speed:f32)->bool{
        let before=self.clip();
        self.t+=dt;self.out+=dt;self.sway+=dt;self.since_shot+=dt;self.notice_t=(self.notice_t-dt).max(0.0);
        let loose=(speed/UNSTEADY).min(1.0).powf(0.6);
        let rate=if loose>self.loose{AIM.0}else{AIM.1};
        self.loose+=(loose-self.loose)*(1.0-(-rate*dt).exp());
        self.swim+=((speed/160.0).min(1.0)-self.swim)*(1.0-(-4.0*dt).exp());
        let now=self.clip();
        match self.state{
            State::Draw if now<=STOW.0=>self.set(State::Ready),
            State::Fire if now>=FIRE.1=>self.set(State::Out),
            State::Reload=>{
                for (at,sound) in [(SEATED,SEAT_SOUND),(COCKED,COCK_SOUND)]{if before<at&&now>=at{self.cues.push(Cue::Local(sound));}}
                if now>=RELOAD.1{self.set(State::Ready);}
            }
            _=>{}
        }
        if self.state!=State::Ready||self.held.is_empty(){return false}
        self.set(State::Fire);
        self.cues.extend([Cue::Local(FIRE_SOUNDS[self.shots%FIRE_SOUNDS.len()]),Cue::Local(LAUNCH_SOUND)]);
        self.shots+=1;self.since_shot=0.0;
        true
    }
    /// The gun in the view, and its band and spear in the gun.
    fn pose(&self,model:&Model)->(Pose,Pose,Option<Pose>){
        let clip=self.clip();
        let mut gun=if matches!(self.state,State::Ready|State::Out|State::Catch){
            let at=|(start,end):(f32,f32),rate:f32|model.tag("tag_weapon",start+(self.sway*rate).rem_euclid(end-start));
            at(SWAY,0.5).lerp(at(SWIM,1.0),self.swim)
        }else{model.tag("tag_weapon",clip)};
        if let Some(from)=self.from.filter(|_|self.t<FADE){let k=self.t/FADE;gun=from.lerp(gun,k*k*(3.0-2.0*k));}
        // The take starts with the band down, although a spear is in the gun.
        let slide=model.tag("tag_slide",match self.state{State::Fire|State::Out|State::Catch=>RELOAD.0,State::Reload=>clip,_=>FIRE.0});
        let spear=match self.state{State::Fire|State::Out|State::Catch=>None,State::Reload=>Some(clip),_=>Some(FIRE.0)};
        (gun,slide,spear.map(|at|model.tag("tag_spear",at)))
    }
    /// The spear comes back to the gun: to be loaded again, or with a fish to decide about.
    fn land(&mut self){
        match self.spear.as_ref().filter(|s|s.fish.is_some()){
            Some(spear)=>{self.landed_from=Some(spear.pose());self.set(State::Catch);self.cues.push(Cue::Local(SEAT_SOUND));}
            None=>{self.lose_spear();self.set(State::Reload);}
        }
    }
}

/// The fish models have their left along X, up along Y and look along Z.
fn fish_axes(pose:&Pose)->Mat3{Mat3::from_cols(metres(pose.basis.y_axis*U),metres(pose.basis.z_axis*U),metres(pose.basis.x_axis*U))}

impl App{
    /// How far a spear may stray from the crosshair, as a fraction of the screen height. 0 without a spear gun.
    pub(super) fn spear_gun_spread(&self)->f32{
        if !self.spearfishing.active(){return 0.0}
        let (w,h)=self.window.as_ref().map_or((16,9),|w|{let size=w.inner_size();(size.width,size.height)});
        0.5*self.spearfishing.spread()/(self.camera.fov_y_for_viewport(w,h)*0.5).tan().max(0.01)
    }
    pub(super) fn stop_spearfishing(&mut self){
        if !self.spearfishing.active(){return}
        self.drop_speared_fish(false);
        self.spearfishing.stow();
        // As with the rod: the weapon comes back in this frame, not after the next snapshot.
        if !self.fishing.active(){self.release_fishing_presentation();}
        self.publish_transient_ui();
    }
    /// Lets the fish on the spear go where it is, or throws it into the water. It is dead.
    fn drop_speared_fish(&mut self,throw:bool){
        let toss=self.spearfishing.spear.as_ref().filter(|s|throw&&s.fish.is_some_and(|f|!f.wet)).and_then(|s|s.fish_pose())
            .and_then(|at|self.toss_velocity(metres(at.origin)));
        let Some(spear)=self.spearfishing.spear.as_mut()else{return};
        let (Some(at),Some(fish))=(spear.fish_pose(),spear.fish.take())else{return};
        let velocity=toss.unwrap_or(metres(spear.velocity));
        self.spearfishing.claims.release(spear.claim,CAUGHT_GONE);
        self.fishing.drop_speared(fish.fish,metres(at.origin),fish_axes(&at),fish.swim,velocity,fish.wet);
    }
    /// The answer to Keep or Release, from a button or the panel.
    pub(super) fn settle_speared_fish(&mut self,keep:bool){
        let Some(landed)=self.spearfishing.catch()else{return};
        if keep{
            if !self.fishing.sling_speared(landed.fish){
                self.spearfishing.say("Fish sling full - open Fish Inventory");self.publish_transient_ui();return
            }
            self.spearfishing.say("Fish slung on back");self.spearfishing.cues.push(Cue::Local(LOOSE_SOUND));
            self.request_userinfo_send();
        }else{
            self.drop_speared_fish(true);self.spearfishing.say("Fish thrown back");
        }
        self.spearfishing.lose_spear();self.spearfishing.set(State::Reload);
        if self.overlay==OverlayMode::FishInventory{self.set_overlay(OverlayMode::None);}
        self.publish_transient_ui();
    }
    pub(super) fn toggle_spearfishing(&mut self){
        if self.spearfishing.active(){self.stop_spearfishing();return}
        if !self.fishing_allowed(){self.push_console_line("Spearfishing requires being in game and alive, not spectating, zoomed or in a vehicle");return}
        if self.live_buttons.contains("+attack")||self.live_buttons.contains("+altattack"){self.push_console_line("Release attack buttons before equipping the spear gun");return}
        if !self.load_spear_gun(){return}
        if self.fishing.active(){self.stop_fishing();}
        if let Err(error)=self.ready_speared_fish(){
            self.push_console_line(format!("^1Fishing assets unavailable:^7 {error}. Update dinurdo-assets.pk4."));return
        }
        crate::emotes::stop_world();
        let gun=&mut self.spearfishing;
        gun.request=self.latest_request_id;gun.last=None;gun.shots=0;gun.out=0.0;gun.loose=1.0;gun.set(State::Draw);gun.cues.push(Cue::Local(DRAW_SOUND));
        if let Some(sound)=self.game_session.as_mut().and_then(|s|s.sound_presenter.as_mut()){
            for clip in FIRE_SOUNDS.into_iter().chain(FISH_SOUNDS).chain([LAUNCH_SOUND,LOOSE_SOUND,SEAT_SOUND,COCK_SOUND,DRAW_SOUND,HIT_SOUND,SPLASH_SOUND]){let _=sound.register_test_sound(clip);}
        }
        self.publish_transient_ui();
    }
    /// `spearfishing test n`: the nth fish of the table on the spear, a few metres out. It does not count as a record.
    pub(super) fn test_speared_fish(&mut self,number:usize){
        if !self.spearfishing.active(){self.toggle_spearfishing();}
        let (eye,forward)=(jka(self.camera.position),jka(self.camera.forward()));
        let gun=&mut self.spearfishing;
        if !matches!(gun.state,State::Draw|State::Ready|State::Reload){return}
        let Some(world)=self.map_collision.as_mut()else{return};
        let fish=SpearedFish::numbered(number);
        let mut spear=Spear::launch(world,eye,forward,eye+forward*160.0,gun.claims.open_strike(),&mut Vec::new());
        gun.claims.release(spear.claim,Duration::ZERO);
        let across=Vec3::Z.cross(forward).normalize_or(Vec3::Y);
        spear.hit(fish,spear.tip(),across);
        if let Some(f)=spear.fish.as_mut(){f.forced=true;}
        gun.spear=Some(spear);gun.set(State::Out);
        self.push_console_line(fish.name());
        self.publish_transient_ui();
    }
    fn load_spear_gun(&mut self)->bool{
        let pbr=self.video.pbr;
        if self.spearfishing.model.as_ref().is_some_and(|m|m.pbr==pbr){return true}
        match Model::load(&self.base,self.game.as_deref(),self.video.allow_asset_overrides,pbr){
            Ok(model)=>{self.spearfishing.model=Some(model);true}
            Err(error)=>{self.push_console_line(format!("^1Spear gun unavailable:^7 {error}. Update dinurdo-assets.pk4."));false}
        }
    }
    /// The attack buttons belong to the spear gun while it is out.
    pub(super) fn spearfishing_button(&mut self,verb:&str,down:bool,source:Option<String>)->bool{
        if !self.spearfishing.active()||!matches!(verb,"+attack"|"+altattack"){return false}
        self.spearfishing.button(verb=="+attack",down,source);
        true
    }
    pub(super) fn tick_spearfishing(&mut self,now:Instant){
        if !self.spearfishing.active(){return}
        // Another map: nothing here belongs to it.
        if self.spearfishing.request!=self.latest_request_id{self.stop_spearfishing();self.spearfishing.reset();return}
        if !self.fishing_allowed(){self.stop_spearfishing();return}
        if self.spearfishing.model.as_ref().is_some_and(|m|m.pbr!=self.video.pbr)&&!self.load_spear_gun(){self.stop_spearfishing();return}
        // The rod's own cleanup may have dropped them.
        if !self.fishing_meshes_loaded()&&self.ready_speared_fish().is_err(){self.stop_spearfishing();return}
        self.holster_for_spear_gun();
        if let Some(keep)=self.spearfishing.settle.take(){self.settle_speared_fish(keep);}
        // A held saber forces third person. The gun does not, here and wherever the view is chosen.
        let view_rule=self.view_rule();
        let player=self.current_player_state().map(|p|(
            rendering_third_person(view_rule.0,view_rule.1,PlayerViewPolicyState::from_player_state(p)),
            crate::app::playerstate_vec3(p,"velocity").map_or(0.0,|v|Vec3::from_array(v).length())));
        let (third,speed)=player.unwrap_or((false,0.0));
        let session=self.game_session.as_ref();
        let hand=session.and_then(|s|s.fishing_attachment).filter(|_|third);
        let (eye,forward)=match &hand{
            Some((eye,angles,_))=>{
                let (sp,cp)=angles[0].to_radians().sin_cos();let (sy,cy)=angles[1].to_radians().sin_cos();
                (jka(Vec3::from_array(*eye)),Vec3::new(cp*cy,cp*sy,-sp))
            }
            // The snapshot raises the first-person eye by the same step and landing offset.
            None=>(jka(self.camera.position)+Vec3::Z*session.map_or(0.0,|s|s.view_offset_z),jka(self.camera.forward())),
        };
        let (settings,fov)=(self.view_weapon,self.camera.cg_fov());
        let Some(world)=self.map_collision.as_mut()else{self.stop_spearfishing();self.spearfishing.reset();return};
        let gun=&mut self.spearfishing;
        let dt=gun.last.replace(now).map_or(0.0,|last|now.saturating_duration_since(last).as_secs_f32()).min(0.1);
        let Some(model)=gun.model.take()else{gun.reset();return};
        let fired=gun.advance(dt,speed);
        let (view,slide,loaded)=gun.pose(&model);
        gun.shown=Some(view);
        // Third person holds the gun like a stock one: *r_hand has the barrel along -Y and up along +Z.
        let held=hand.as_ref().map(|(_,_,grip)|{
            let [x,y,z]=grip.axes.map(|a|jka(Vec3::from_array(a)).normalize_or_zero());
            let basis=Mat3::from_cols(-y,x,z);
            Pose{basis,origin:jka(Vec3::from_array(grip.origin))-basis*GRIP}
        }).filter(|p|p.origin.is_finite()&&p.basis.determinant()>0.5);
        let camera=Pose{basis:facing(forward),origin:eye};
        // The gun as drawn. In first person cg_gunX/Y/Z and cg_fovViewmodel apply, as in CG_AddViewWeapon.
        let drawn=held.unwrap_or_else(||{
            let gun_fov=if settings.fov_viewmodel!=0.0{settings.fov_viewmodel.clamp(1.0,140.0)}else{fov};
            let drop=if settings.fov_viewmodel_adjust&&gun_fov>90.0{-0.2*(gun_fov-90.0)}else{0.0};
            let origin=eye+camera.basis*Vec3::new(settings.gun_x,settings.gun_y,settings.gun_z+drop);
            let squeeze=if settings.fov_viewmodel!=0.0{(gun_fov.to_radians()*0.5).tan()/(fov.clamp(1.0,170.0).to_radians()*0.5).tan()}else{1.0};
            let mut basis=camera.basis;basis.x_axis*=squeeze;
            Pose{basis,origin}.then(view)
        });
        let seat=model.tag("tag_spear",FIRE.0);
        let muzzle=drawn.then(Pose{basis:Mat3::IDENTITY,origin:MUZZLE}).origin;
        let mut events=Vec::new();
        if fired{
            let from=held.unwrap_or(camera.then(view)).then(seat).origin;
            let claim=gun.claims.open_strike();gun.shot=(eye,forward);
            gun.spear=Some(Spear::launch(world,eye,gun.stray(forward),from,claim,&mut events));
        }
        let mut wound=None;let mut drips=Vec::new();let mut report=None;let mut home=false;
        if let Some(spear)=gun.spear.as_mut(){
            if let Some(pick)=gun.pick.take().filter(|_|spear.fish.is_none()){
                if let Some(fish)=SpearedFish::of(&pick){
                    spear.hit(fish,jka(Vec3::from_array(pick.point)),jka(Vec3::from_array(pick.velocity)));
                    // Sprays out the way the spear came.
                    wound=Some((spear.tip()-spear.direction*7.0,-spear.direction,fish.metres()));
                    if let Some(f)=spear.fish.as_mut(){f.best=self.fishing.record_speared(fish);}
                    report=Some(fish.report());
                }
            }
            if matches!(gun.state,State::Fire|State::Out){
                let reel=gun.state==State::Out&&(!gun.held.is_empty()||!gun.alt.is_empty());
                let mut left=dt;
                while left>0.0&&!home{
                    let step=left.min(STEP);left-=step;
                    home=spear.step(world,muzzle,reel,step,&mut events);
                }
                spear.line_seen=spear.tail().distance(muzzle)/U;
                match spear.strike(){
                    Some((from,to))=>gun.claims.strike(spear.claim,metres(from)*U,metres(to)*U),
                    None=>if spear.fish.is_none(){gun.claims.release(spear.claim,Duration::ZERO);}
                }
                // The reel ticks with the line that moves.
                gun.reel_sound=(gun.reel_sound-dt).max(0.0);
                let rate=spear.rate/U;
                if rate.abs()>0.05&&gun.reel_sound<=0.0{gun.reel_sound=0.1;gun.cues.push(Cue::Local(reel_clip(rate<0.0,rate.abs().min(1.6),spear.age)));}
            }
            if gun.state==State::Catch{
                // Held out in front of the muzzle, far enough for the size of the fish.
                let long=spear.fish.map_or(0.0,|f|f.fish.metres()*U);
                let ahead=drawn.basis.x_axis.normalize_or(forward);
                let to=Pose{basis:facing(ahead),origin:drawn.then(seat).origin+ahead*(long*0.5-6.0).max(2.0)};
                let k=(gun.t/SHOW).min(1.0);let k=k*k*(3.0-2.0*k);
                let at=gun.landed_from.map_or(to,|from|from.lerp(to,k));
                spear.position=at.origin;spear.direction=at.basis.x_axis;spear.velocity=Vec3::ZERO;
                if let Some(f)=spear.fish.as_mut(){
                    // The last of its strength, then it hangs still.
                    f.age+=dt;f.swim+=2.5*f.energy*dt;f.bleed-=dt;f.energy=(f.energy-dt*0.4).max(0.0);
                    // Side on, for a good look.
                    let across=Pose{basis:Mat3::from_cols(Vec3::Y,-Vec3::X,Vec3::Z),origin:Vec3::new(SPEAR_TIP-7.0,0.0,0.0)};
                    f.seat=f.seat.lerp(across,1.0-(-7.0*dt).exp());
                }
            }
            if let (Some(at),velocity)=(spear.fish_pose(),spear.velocity){
                if let Some(f)=spear.fish.as_mut(){
                    if f.bleed<=0.0&&f.age<BLEEDING{f.bleed=DRIP*(1.0+f.age*0.35);if f.age>0.0{drips.push((at.origin,velocity));}}
                    let now=wet(world,at.origin);
                    if f.wet!=now{
                        f.wet=now;
                        if let Some(&clip)=self.fishing.splash_speared(f.fish,metres(at.origin),metres(velocity)).first(){events.push(Event::Splash(at.origin));gun.cues.push(Cue::Local(clip));}
                    }
                }
            }
        }
        if home{gun.land();}
        for event in events{gun.cues.push(match event{
            Event::Wall(at)=>Cue::World(HIT_SOUND,at),Event::Splash(at)=>Cue::World(SPLASH_SOUND,at),
            Event::Loose(at)=>Cue::World(LOOSE_SOUND,at),Event::Lost=>Cue::Local(LOOSE_SOUND),
        });}
        let mut draws=Vec::with_capacity(10);
        if held.is_some(){
            // Without the arms of the original there is no hand to bring the spear: show it once it is in the gun.
            let loaded=loaded.filter(|_|gun.state!=State::Reload||gun.clip()>=SEATED);
            model.draw_gun(drawn,slide,loaded,eye,false,&mut draws);
        }else if !third&&settings.draw_gun!=0{model.draw_gun(drawn,slide,loaded,eye,true,&mut draws);}
        if let Some(spear)=&gun.spear{
            model.draw_spear(spear.pose(),&mut draws);
            let camera=self.camera.position/U;
            let (from,to)=(metres(muzzle),metres(spear.tail()));
            let taut=spear.settled&&(spear.rate!=0.0||gun.state==State::Catch);
            let sag=from.distance(to)*if taut{0.004}else{0.05};
            self.fishing.draw_tether(camera,from,to,sag,if taut{0.6}else{0.0},&mut draws);
            if let (Some(at),Some(f))=(spear.fish_pose(),spear.fish){
                // The school goes on drawing it, on the spear, until the close-up model is loaded and can be drawn.
                let ready=self.fishing.speared_ready(f.fish);let point=(metres(at.origin)*U).to_array();
                gun.claims.drawn_by(spear.claim,if ready{DrawnBy::Model(point)}else{DrawnBy::School(Some(point))});
                let axes=fish_axes(&at);
                let flap=0.16*f.energy*(f.age*17.0).sin();
                self.fishing.draw_speared(f.fish,metres(at.origin),axes,flap,f.swim,camera,&mut draws);
            }
        }
        if gun.out<10.0{self.fishing.warm_speared(metres(eye+forward*40.0),self.camera.position/U,&mut draws);}
        gun.draws=Arc::new(draws);gun.model=Some(model);
        if wound.is_some(){gun.cues.push(Cue::Local(FISH_SOUNDS[gun.shots%FISH_SOUNDS.len()]));}
        let cues=std::mem::take(&mut gun.cues);
        gun.hud_t+=dt;
        // The crosshair opens and closes smoothly.
        let opening=gun.hud_t>=1.0/60.0&&(gun.loose-gun.loose_shown).abs()>0.004;
        let publish=opening||gun.hud_t>=1.0/30.0&&(gun.line_out()||gun.state==State::Catch||gun.notice_t>0.0||gun.state==State::Reload&&gun.t<0.1);
        if publish{gun.hud_t=0.0;gun.loose_shown=gun.loose;}
        let panel=gun.catch().is_some()&&!gun.panel_shown;
        if let Some(session)=self.game_session.as_mut(){
            if let Some((at,direction,length))=wound{session.weapon_fx.wound_fish(at.to_array(),direction.to_array(),length);}
            for (at,velocity) in drips{session.weapon_fx.bleed_fish(at.to_array(),velocity.to_array());}
            if let Some(sound)=session.sound_presenter.as_mut(){
                for cue in cues{match cue{
                    Cue::Local(clip)=>{sound.play_local_effect(&[clip]);}
                    Cue::World(clip,at)=>sound.play_fx_sound(clip,at.to_array(),jka_movement::ENTITY_WORLD as u16,0),
                }}
            }
        }
        if let Some(report)=report{self.push_console_line(report);}
        if publish{self.publish_transient_ui();}
        // The same panel that opens for a fish from the rod.
        if panel&&self.overlay==OverlayMode::None&&!self.video.skip_ui{
            self.toggle_fish_inventory();
            self.spearfishing.panel_shown=self.overlay==OverlayMode::FishInventory;
        }
    }
    /// Asks the server once to put the saber away, so that others do not see it lit in an empty hand.
    fn holster_for_spear_gun(&mut self){
        if self.spearfishing.holstered||self.overlay==OverlayMode::Console{return}
        let Some(ready)=self.current_player_state().map(|p|{
            let field=|name:&str|p.field_i32(name).unwrap_or(0);
            if field("weapon")!=3||field("saberHolstered")==2{return None}
            Some(field("weaponTime")<=0&&field("saberInFlight")==0&&field("forceHandExtend")==0)
        })else{return};
        match ready{
            None=>self.spearfishing.holstered=true,
            Some(true)=>{self.live_input.queue_generic_command(jka_movement::GENCMD_SABERSWITCH);self.spearfishing.holstered=true;}
            Some(false)=>{}
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn fired()->Spearfishing{
        let mut gun=Spearfishing::default();gun.set(State::Draw);gun.button(true,true,Some("a".into()));
        for _ in 0..200{if gun.advance(0.01,0.0){return gun}}
        panic!("did not fire");
    }
    #[test]
    fn the_gun_waits_for_its_spear_and_then_reloads(){
        let mut gun=fired();
        for _ in 0..600{assert!(!gun.advance(0.01,0.0));}
        assert!(gun.state==State::Out);
        gun.land();
        let reload=(0..600).take_while(|_|!gun.advance(0.01,0.0)).count() as f32*0.01;
        assert!((reload-(RELOAD.1-RELOAD.0)).abs()<0.05,"{reload}");
    }
    #[test]
    fn only_a_new_press_settles_a_catch(){
        let mut gun=fired();
        gun.set(State::Catch);gun.t=1.0;
        gun.button(true,true,Some("a".into()));
        assert!(gun.settle.is_none());
        gun.button(false,true,Some("b".into()));
        assert!(gun.settle==Some(true));
        gun.button(true,false,Some("a".into()));gun.button(true,true,Some("a".into()));
        assert!(gun.settle==Some(false));
    }
}
