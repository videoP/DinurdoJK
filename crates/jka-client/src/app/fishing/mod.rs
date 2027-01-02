//! Local-only Tidewater fishing. Physics uses metres and render-space Y up.
//! No server entity, weapon ID, persistent inventory, or ocean shader changes.
//! Slung trophies are session-only appearance data; dropped fish are local FX.
mod mechanics;
mod spray;
mod interface;
mod species;
mod visuals;
mod water;
mod tackle;
mod rod;
mod line_cast;
mod whip;
mod blank;
mod remote;
mod trophies;
mod reel_audio;
mod chase_camera;
mod approach;
mod speared;
mod grab;
pub(in crate::app) use chase_camera::shoulder_view as fishing_shoulder_view;
pub(super) use remote::RemoteFishing;
pub(super) use self::{approach::{Claims as FishClaims,CAUGHT_GONE},speared::SpearedFish,reel_audio::clip_path as reel_clip};
pub(super) use visuals::surface as tackle_surface;
use self::approach::{Claims,Visitor};
use self::mechanics::{Bite,Fight,Outcome,Phase,Rng,Move};
use self::line_cast::{Aerial,RodKind};
use self::species::{Food,SPECIES};
use super::{App,OverlayMode,SessionPhase};
use crate::{camera::Camera,cgame::player_presenter::SaberGrip,renderer::DynamicModelSurface,scene};
use glam::{Vec3,Mat3,Quat};
use jka_movement::{TraceQuery,TraceWorld};
use std::{sync::Arc,time::Instant};
const U:f32=crate::ocean::OCEAN_UNITS_PER_METER;
const WATER:i32=4;
const SOLID:i32=1|0x1000;
const BAD_LIQUID:i32=2|0x20000;
const STEP:f32=1.0/60.0;
const REEL_STEP_METRES:f32=0.15;
const STEP_REEL_RATE:f32=0.75;
const HOLD_REEL_RATE:f32=1.3;
const EMPTY_SPOOL_LIMIT:f32=60.0;
// Line contact with the map before it parts; forgives brushing an edge.
const TANGLE_TIME:f32=0.3;
// Effective terminal fall speed of the heavier weighted jig, in metres/sec.
const LURE_SINK_RATE:f32=1.5;
/// Farthest cast of the spinning rod, metres.
const SPIN_REACH:f32=22.0;
/// Seconds the strengths of freshly chosen tackle are shown.
const CARD_SECONDS:f32=9.0;
struct Species {name:&'static str,food:Food,kg:[f32;2],lw:[f32;2],habitat:[f32;5],fight:f32,stamina:f32,time:u8,rarity:f32}
#[derive(Clone,Copy,PartialEq,Eq,Default)]
enum State{#[default] Stowed,Idle,Windup,Flick,Flying,Floating,Fighting,Retrieving,Landing,
    /// The fish is off the hook and has to be finished off by hand.
    Grabbing,Broken}
#[derive(Clone,Copy,PartialEq,Eq,Default)]
enum Tackle{#[default] Bobber,SinkingLure}
impl Tackle{fn name(self)->&'static str{match self{Self::Bobber=>"Surface bobber",Self::SinkingLure=>"Sinking lure"}}
    /// Lure type in a networked cast ID (0..4). Never renumber.
    fn wire(self)->u8{match self{Self::Bobber=>0,Self::SinkingLure=>1}}
    /// Lure types this build does not know are drawn as a bobber.
    fn from_wire(lure:u8)->Self{if lure==1{Self::SinkingLure}else{Self::Bobber}}
}
/// Release velocity toward the aimed point, shared with remote casts.
/// Only the horizontal position of `eye` matters.
fn launch_velocity(eye:Vec3,tip:Vec3,fwd:Vec3,power:f32)->Vec3{
    let reach=SPIN_REACH*(0.35+0.65*power);let h=horizontal(fwd);
    let d=horizontal(eye+h.normalize_or_zero()*reach-tip).normalize_or_zero()*h.length()+Vec3::Y*(fwd.y.max(-0.2)+0.35);
    d.normalize_or_zero()*(7.0+13.0*power)
}
#[derive(Clone,Copy)]
struct Pose {elev:f32,side:f32,hand:Vec3}
fn pose(s:State)->Pose{let (elev,side,hand)=match s{
    State::Broken=>(0.72,0.15,[0.18,-0.12,-0.4]),State::Stowed=>(-0.9,0.35,[0.3,-0.62,-0.25]),State::Idle|State::Grabbing=>(0.46,0.22,[0.21,-0.16,-0.42]),
    State::Windup=>(2.0,0.12,[0.22,-0.08,-0.2]),State::Flick=>(0.16,0.14,[0.18,-0.12,-0.55]),
    State::Flying=>(0.24,0.02,[0.17,-0.1,-0.56]),State::Floating|State::Retrieving=>(0.4,0.18,[0.20,-0.15,-0.44]),
    State::Fighting=>(0.68,0.16,[0.19,-0.14,-0.42]),State::Landing=>(0.85,0.3,[0.16,-0.08,-0.46])};Pose{elev,side,hand:Vec3::from_array(hand)}}
/// Keep the animated grip and a small amount of wrist roll. In weapon-down
/// poses inheriting the complete orientation would point the rod sideways.
#[derive(Clone, Copy)]
struct RodHand { origin: Vec3, wrist: Vec3 }
impl RodHand {
    fn from_saber(grip: SaberGrip) -> Option<Self> {
        let origin = Vec3::from_array(grip.origin) / U;
        if !origin.is_finite() || !grip.axes.iter().all(|axis| Vec3::from_array(*axis).is_finite()) {
            return None;
        }
        Some(Self { origin, wrist:Vec3::from_array(grip.axes[0]).normalize_or_zero() })
    }
}
/// Model axes: +Y along the shaft, -Z toward the hanging reel, +X across
/// the grip. Build a roll-stable fishing pose from player aim, not chase
/// camera or the saber wrist. Rotate the complete frame through vertical
/// during windup; projecting world-up onto the shaft would flip the reel
/// by 180 degrees as the rod passes over the player's head.
fn third_person_rod_basis(yaw: f32, aim_pitch: f32, elev: f32, side: f32) -> Mat3 {
    let idle = pose(State::Idle);
    // Retain the small animated side motion, but centre the neutral rod.
    let (sy, cy) = (yaw + side - idle.side).sin_cos();
    let forward = Vec3::new(cy, 0.0, -sy);
    let right = Vec3::new(sy, 0.0, cy);
    // Follow aim moderately near idle. Fade aim pitch out through the
    // overhead windup so a downward view cannot turn the backswing into
    // a forward lift. Physics still uses the actual player aim for casting.
    let weight = 1.0 - ((elev-idle.elev) / (std::f32::consts::FRAC_PI_2-idle.elev)).clamp(0.0, 1.0);
    let (sp, cp) = (elev + aim_pitch.clamp(-1.20, 1.20)*weight).sin_cos();
    let shaft = forward*cp + Vec3::Y*sp;
    let top = Vec3::Y*cp - forward*sp;
    Mat3::from_cols(right, shaft, top)
}
/// Only animation scalars are interpolated. Never interpolate the hand in
/// world space: its transform must match the current player skin pose exactly.
#[derive(Clone, Copy)]
struct RodMotion {
    state: State, elev: f32, side: f32, hand_offset: Vec3,
    bend: f32, load: f32, bend_dir: Vec3, crank: f32,
    bobber: Vec3, line_out: f32, dip: f32, t: f32,
}
fn lerp(a: f32, b: f32, alpha: f32) -> f32 { a + (b-a)*alpha }
impl RodMotion {
    fn interpolate(self, next: Self, alpha: f32) -> Self {
        let same_state = self.state == next.state;
        let both_out = same_state || self.state.line_out() && next.state.line_out();
        let dir = self.bend_dir.lerp(next.bend_dir, alpha).normalize_or_zero();
        Self {
            state: next.state,
            elev: lerp(self.elev, next.elev, alpha), side: lerp(self.side, next.side, alpha),
            hand_offset: self.hand_offset.lerp(next.hand_offset, alpha),
            bend: lerp(self.bend, next.bend, alpha), load: lerp(self.load, next.load, alpha),
            bend_dir: if dir.length_squared()>0.5 { dir } else { next.bend_dir },
            crank: lerp(self.crank, next.crank, alpha),
            bobber: if both_out { self.bobber.lerp(next.bobber, alpha) } else { next.bobber },
            line_out: if both_out { lerp(self.line_out, next.line_out, alpha) } else { next.line_out },
            dip: lerp(self.dip, next.dip, alpha),
            t: if same_state { lerp(self.t, next.t, alpha) } else { next.t },
        }
    }
    fn transform(self, cam: Camera, hand: Option<RodHand>, grip: Vec3) -> (Vec3, Mat3) {
        if let Some(hand) = hand {
            // Use the live Ghoul2 grip position, with a dedicated fishing
            // pose. Rotating about tag_grip keeps the handle in the hand.
            let basis = third_person_rod_basis(cam.yaw, cam.pitch, self.elev, self.side);
            // Let the reel roll slightly with the wrist, limiting influence
            // from stowed weapon animations and keeping tag_grip seated.
            let roll=hand.wrist.dot(basis.z_axis)*0.18;
            let basis=basis*Mat3::from_rotation_y(roll);
            return (hand.origin-basis*grip, basis);
        }
        let (sy,cy)=cam.yaw.sin_cos();
        let right=Vec3::new(sy,0.0,cy);
        let fwd=cam.forward();
        let cb=Mat3::from_cols(right,right.cross(fwd).normalize_or_zero(),-fwd);
        // Rotate the whole grip through the overhead cast in first person too.
        let basis=cb*Mat3::from_rotation_y(self.side)*Mat3::from_rotation_x(self.elev-std::f32::consts::FRAC_PI_2);
        (cam.position/U+cb*self.hand_offset-basis*grip,basis)
    }
}
#[cfg(test)]
mod rod_orientation_tests {
    use super::*;
    #[test]
    fn neutral_rod_points_forward_with_reel_below() {
        let idle = pose(State::Idle);
        for yaw in [0.0_f32, 0.7, 1.57, 3.14, -2.3] {
            let (sy, cy) = yaw.sin_cos();
            let forward = Vec3::new(cy, 0.0, -sy);
            let basis = third_person_rod_basis(yaw, 0.0, idle.elev, idle.side);
            assert!(basis.y_axis.dot(forward) > 0.89);
            assert!((-basis.z_axis).dot(Vec3::Y) < -0.89);
            assert!(basis.x_axis.dot(Vec3::Y).abs() < 1e-5);
            assert!((basis.determinant()-1.0).abs() < 1e-5);
        }
    }
    #[test]
    fn windup_goes_back_without_roll_flip_even_with_downward_aim() {
        let windup = pose(State::Windup);
        for pitch in [-1.4, 0.0, 1.4] {
            let basis = third_person_rod_basis(0.0, pitch, windup.elev, windup.side);
            assert!(basis.y_axis.x < -0.4 && basis.y_axis.y > 0.9);
        }
        let vertical = std::f32::consts::FRAC_PI_2;
        let a = third_person_rod_basis(0.0, 0.0, vertical-0.001, windup.side);
        let b = third_person_rod_basis(0.0, 0.0, vertical+0.001, windup.side);
        assert!(a.z_axis.dot(b.z_axis) > 0.999);
    }
}
struct RodFrame { motion: RodMotion, origin: Vec3, basis: Mat3, tip: Vec3 }
impl State {
    fn line_out(self) -> bool { matches!(self, Self::Flying|Self::Floating|Self::Fighting|Self::Retrieving|Self::Landing) }
}
/// Splash strength of a fish, by body length: `full` is that of a 90 cm one.
fn fish_splash(species:usize,kg:f32,full:f32)->f32{full*(fish_length_cm(species,kg)/90.0).clamp(0.02,1.1)}
/// The sound of a splash that strong.
fn splash_sound(strength:f32)->Sound{if strength>=0.3{Sound::Splash}else{Sound::Plop}}
fn fish_length_cm(species:usize,kg:f32)->f32{let f=&SPECIES[species];(kg*1000.0/f.lw[0]).powf(1.0/f.lw[1])}
fn easing(rate:f32,dt:f32)->f32{1.0-(-rate*dt).exp()}
fn horizontal(v:Vec3)->Vec3{Vec3::new(v.x,0.0,v.z)}
fn trace(world:&mut impl TraceWorld,a:Vec3,b:Vec3,mask:i32)->jka_movement::TraceResult{
    world.trace(TraceQuery{start:scene::jka_position((a*U).to_array()),end:scene::jka_position((b*U).to_array()),mins:[0.0;3],maxs:[0.0;3],pass_entity:jka_movement::ENTITY_NONE,mask})
}
fn hit_point(r:&jka_movement::TraceResult)->Vec3{Vec3::from_array(scene::render_position(r.end))/U}
fn contents(world:&mut impl TraceWorld,p:Vec3)->i32{world.point_contents(scene::jka_position((p*U).to_array()),jka_movement::ENTITY_NONE)}
/// Straight tip-to-tackle line. The drawn sag is ignored: slack may droop
/// onto a deck or the ground without counting as a tangle.
fn line_blocked(world:&mut impl TraceWorld,tip:Vec3,end:Vec3)->bool{
    // Tackle resting on a surface touches it, so stop just short of the end.
    let length=tip.distance(end);
    if length<0.4{return false}
    let hit=trace(world,tip,end+(tip-end)*(0.15/length),SOLID);
    // Some maps give liquid brushes solid bits; water never cuts the line.
    if hit.start_solid!=0||hit.all_solid!=0{return contents(world,tip)&WATER==0}
    hit.fraction<1.0&&hit.contents&WATER==0
}
#[derive(Clone,Copy)]
struct Water {height:f32,depth:f32}
#[derive(Clone,Copy)]
enum Sound{Ready,Cast,TenkaraCast,FlyCast,Shoot,Lift,Lay,Strip,Out,Plop,Bail,Splash,Flop,Snap,Reel,Drag,Strain,Snapshot,Swing,Punch}
impl Sound{
/// Played when a clip is missing, as with an older asset pack.
fn fallback(self)->&'static [&'static str]{match self{Self::TenkaraCast|Self::FlyCast=>Self::Cast.clips(),Self::Shoot=>Self::Out.clips(),Self::Lift=>Self::Plop.clips(),Self::Snap=>Self::Bail.clips(),_=>&[]}}
fn clips(self)->&'static [&'static str]{match self{
// The stock melee sounds.
Self::Swing=>&["sound/weapons/melee/swing1.wav","sound/weapons/melee/swing2.wav","sound/weapons/melee/swing3.wav","sound/weapons/melee/swing4.wav"],
Self::Punch=>&["sound/weapons/melee/punch1.wav","sound/weapons/melee/punch2.wav","sound/weapons/melee/punch3.wav","sound/weapons/melee/punch4.wav"],
Self::TenkaraCast=>&["sound/japro/fishing/tenkara_swish_01.ogg","sound/japro/fishing/tenkara_swish_02.ogg","sound/japro/fishing/tenkara_swish_03.ogg"],
Self::FlyCast=>&["sound/japro/fishing/fly_swish_01.ogg","sound/japro/fishing/fly_swish_02.ogg","sound/japro/fishing/fly_swish_03.ogg","sound/japro/fishing/fly_swish_04.ogg"],
Self::Shoot=>&["sound/japro/fishing/fly_shoot_01.ogg","sound/japro/fishing/fly_shoot_02.ogg"],
Self::Lift=>&["sound/japro/fishing/fly_lift_01.ogg","sound/japro/fishing/fly_lift_02.ogg"],
Self::Lay=>&["sound/japro/fishing/fly_lay_01.ogg","sound/japro/fishing/fly_lay_02.ogg"],
Self::Strip=>&["sound/japro/fishing/fly_strip_01.ogg","sound/japro/fishing/fly_strip_02.ogg","sound/japro/fishing/fly_strip_03.ogg"],
Self::Ready|Self::Cast=>&["sound/japro/fishing/rod_swish_01.ogg","sound/japro/fishing/rod_swish_02.ogg","sound/japro/fishing/rod_swish_03.ogg","sound/japro/fishing/rod_swish_04.ogg","sound/japro/fishing/rod_swish_05.ogg"],Self::Out=>&["sound/japro/fishing/line_out_01.ogg"],Self::Plop=>&["sound/japro/fishing/plop_01.ogg","sound/japro/fishing/plop_02.ogg"],Self::Bail=>&["sound/japro/fishing/bail_click_01.ogg","sound/japro/fishing/bail_click_02.ogg","sound/japro/fishing/bail_click_03.ogg","sound/japro/fishing/bail_click_04.ogg"],Self::Splash=>&["sound/japro/fishing/fish_splash_01.ogg","sound/japro/fishing/fish_splash_02.ogg","sound/japro/fishing/fish_splash_03.ogg","sound/japro/fishing/fish_splash_04.ogg","sound/japro/fishing/fish_splash_05.ogg"],Self::Flop=>&["sound/japro/fishing/fish_flop_01.ogg","sound/japro/fishing/fish_flop_02.ogg","sound/japro/fishing/fish_flop_03.ogg","sound/japro/fishing/fish_flop_04.ogg"],Self::Snap=>&["sound/japro/fishing/line_snap_01.ogg","sound/japro/fishing/line_snap_02.ogg","sound/japro/fishing/line_snap_03.ogg","sound/japro/fishing/line_snap_04.ogg"],Self::Reel=>&["sound/japro/fishing/reel_wind.ogg"],Self::Drag=>&["sound/japro/fishing/reel_drag.ogg"],Self::Strain=>&["sound/japro/fishing/line_strain.ogg"],Self::Snapshot=>&["sound/interface/zoomstart.wav"]}}}
const SOUNDS:[Sound;20]=[Sound::Ready,Sound::Cast,Sound::TenkaraCast,Sound::FlyCast,Sound::Shoot,Sound::Lift,Sound::Lay,Sound::Strip,Sound::Out,Sound::Plop,Sound::Bail,Sound::Splash,Sound::Flop,Sound::Snap,Sound::Reel,Sound::Drag,Sound::Strain,Sound::Snapshot,Sound::Swing,Sound::Punch];
pub(super) struct Fishing{
    chase_camera:chase_camera::ChaseCamera,
    portrait_hook:Option<Vec3>,catch_popup_shown:bool,shutter_played:bool,
    rod:RodKind,aerial:Aerial,whip:whip::Whip,
    /// How waterlogged a dry fly is, and fly line deliberately left loose.
    wet:f32,slack:f32,tackle:Tackle,cast_id:u32,wave_sample:Option<(crate::ocean::FishingWaveSample,Instant)>,wave_offset:f32,wave_normal:Vec3,
    auto_retrieve:bool,empty_reel_rate:f32,reel_audio_cooldown:f32,holster_wait:Option<Instant>,
    state:State,t:f32,acc:f32,cast_signal:Option<f32>,network_cast_sent:bool,pose:Pose,power:f32,bobber:Vec3,vel:Vec3,tip:Vec3,tip_old:Vec3,origin:Vec3,basis:Mat3,
    bend:f32,bend_vel:f32,bend_dir:Vec3,load:f32,bail:f32,rotor:f32,crank:f32,crank_rate:f32,spool:f32,last_out:f32,line_out:f32,
    dip:f32,tangle:f32,water:Option<Water>,water_poll:f32,wet_target:Vec3,fish_pos:Vec3,land_from:Vec3,view_yaw_deg:f32,catch:Option<(usize,f32)>,bite:Option<Bite>,fight:Option<Fight>,rng:Rng,
    down:bool,wheel_metres:f32,primary_owners:std::collections::HashSet<String>,secondary_owners:std::collections::HashSet<String>,
    trophies:trophies::Trophies,
    /// Unhook (true) or release was chosen; the next step does it, as it needs the map.
    settle:Option<bool>,grab:grab::Grab,
    card_t:f32,
    /// The biting fish on its way in, and what other players are told about it.
    visitor:Option<Visitor>,claims:Claims,fish_signal:Option<u16>,
    /// Tells the player whose line ours caught. The cast's STOP waits for it.
    tangle_signal:Option<u16>,stop_waits:bool,
    pub(in crate::app) force_kg:f32, forced_catch:bool,
    best:[f32;SPECIES.len()], new_best:bool, spray:spray::Spray,
    hints:bool,strain_warned:bool,sounds:Vec<Sound>,sound_t:f32,report:Option<String>,notice:&'static str,notice_t:f32,request:u64,mesh:Option<visuals::Meshes>,draws:Arc<Vec<DynamicModelSurface>>,last:Option<Instant>,previous_motion:Option<RodMotion>,
}
impl Default for Fishing{fn default()->Self{Self{settle:None,grab:Default::default(),card_t:0.0,visitor:None,claims:Default::default(),fish_signal:None,tangle_signal:None,stop_waits:false,force_kg:0.0,forced_catch:false,best:[0.0;SPECIES.len()],new_best:false,spray:Default::default(),chase_camera:Default::default(),portrait_hook:None,catch_popup_shown:false,shutter_played:false,rod:RodKind::default(),aerial:Aerial::default(),whip:Default::default(),wet:0.0,slack:0.0,tackle:Tackle::default(),cast_id:0,wave_sample:None,wave_offset:0.0,wave_normal:Vec3::Y,auto_retrieve:false,empty_reel_rate:0.0,reel_audio_cooldown:0.0,holster_wait:None,state:State::Stowed,t:0.0,acc:0.0,cast_signal:None,network_cast_sent:false,pose:pose(State::Stowed),power:0.0,bobber:Vec3::ZERO,vel:Vec3::ZERO,tip:Vec3::ZERO,tip_old:Vec3::ZERO,origin:Vec3::ZERO,basis:Mat3::IDENTITY,bend:0.0,bend_vel:0.0,bend_dir:-Vec3::Z,load:0.0,bail:0.0,rotor:0.0,crank:0.0,crank_rate:0.0,spool:0.0,last_out:0.0,line_out:0.0,dip:0.0,tangle:0.0,water:None,water_poll:0.0,wet_target:Vec3::ZERO,fish_pos:Vec3::ZERO,land_from:Vec3::ZERO,view_yaw_deg:0.0,catch:None,bite:None,fight:None,rng:Rng(12345),down:false,wheel_metres:0.0,primary_owners:Default::default(),secondary_owners:Default::default(),trophies:Default::default(),hints:true,strain_warned:false,sounds:Vec::new(),sound_t:0.0,report:None,notice:"",notice_t:0.0,request:0,mesh:None,draws:Arc::default(),last:None,previous_motion:None}}}
impl Fishing{
    pub(super) fn active(&self)->bool{self.state!=State::Stowed}
    pub(super) fn draws(&self)->&[DynamicModelSurface]{&self.draws}
    pub(in crate::app) fn portrait_requested(&self)->bool{self.state==State::Landing && self.catch.is_some() && self.chase_camera.settings.enabled && self.t>=0.45}
    fn set(&mut self,state:State){if state!=State::Landing{self.chase_camera.clear_landing();self.portrait_hook=None;self.catch_popup_shown=false;self.shutter_played=false;self.settle=None;}if state!=State::Grabbing{self.grab=Default::default();}self.state=state;self.t=0.0;if state!=State::Retrieving{self.auto_retrieve=false;}}
    fn say(&mut self,s:&'static str){self.notice=s;self.notice_t=2.0;}
    fn out(&self)->bool{self.state.line_out()}
    fn geometry(&self)->rod::Geometry{self.mesh.as_ref().map_or_else(||rod::Geometry::of(self.rod),|m|m.geometry(self.rod))}
    // World-down hanging leader. After the initial lift, evaluate from the
    // *current* deformed tip, not a stored camera/eye-space target.
    fn landed_hook(&self, tip: Vec3, age: f32) -> Vec3 {
        let k=(age/0.6).clamp(0.0,1.0);
        let e=k*k*(3.0-2.0*k);
        // Longer rods hang the fish lower, still in front of the angler.
        let hang=0.55+0.8*(self.geometry().tip.y-rod::Geometry::of(RodKind::Spin).tip.y).max(0.0);
        self.land_from.lerp(tip-Vec3::Y*hang,e)+Vec3::Y*(e*std::f32::consts::PI).sin()*0.35
    }
    // During the portrait the left hand holds the mouth; the right hand
    // retains the rod. Both fish and line use this same endpoint.
    fn presentation_hook(&self,tip:Vec3,age:f32)->Vec3{
        self.portrait_hook.unwrap_or_else(||self.landed_hook(tip,age))
    }
    pub(super) fn stop(&mut self){
        self.end_grab();
        let camera_settings=self.chase_camera.settings;let rng=self.rng;let hints=self.hints;let tackle=self.tackle;let rod=self.rod;let cast_id=self.cast_id.wrapping_add(1);
        let best=self.best;let force_kg=self.force_kg;
        let trophies=std::mem::take(&mut self.trophies);
        let mut claims=std::mem::take(&mut self.claims);claims.release_all();
        let mesh=if trophies.has_local() {self.mesh.take()} else {None};
        *self=Self::default();self.best=best;self.force_kg=force_kg;self.rng=rng;self.hints=hints;self.tackle=tackle;self.rod=rod;self.cast_id=cast_id;self.trophies=trophies;self.claims=claims;self.mesh=mesh;self.chase_camera.settings=camera_settings;
    }
    pub(super) fn wave_request(&self)->Option<crate::ocean::FishingWaveRequest>{
        if !matches!(self.state,State::Floating|State::Fighting|State::Retrieving){return None;}
        let water=self.water?;
        Some(crate::ocean::FishingWaveRequest{map:self.request,cast:self.cast_id,point:(self.bobber*U).to_array(),plane:water.height*U})
    }
    pub(super) fn accept_wave_sample(&mut self,sample:crate::ocean::FishingWaveSample){
        let Some(q)=self.wave_request()else{return};
        if sample.request.map!=q.map||sample.request.cast!=q.cast||(sample.request.plane-q.plane).abs()>2.0{return;}
        if !sample.offset.is_finite()||sample.normal.iter().any(|v|!v.is_finite()){return;}
        let drift=Vec3::new(sample.xz[0]-q.point[0],0.0,sample.xz[1]-q.point[2]).length();
        if drift>3.0*U||!drift.is_finite(){return;}
        self.wave_sample=Some((sample,Instant::now()));
    }
    fn advance_wave(&mut self,dt:f32)->f32{
        let fresh=self.wave_sample.filter(|(s,t)|t.elapsed().as_secs_f32()<=0.35
            && horizontal(self.bobber-Vec3::new(s.xz[0]/U,0.0,s.xz[1]/U)).length()<=3.0);
        let (height,normal)=fresh.map_or((0.0,Vec3::Y),|(s,_)|(s.offset/U,Vec3::from_array(s.normal).normalize_or_zero()));
        let old=self.wave_offset;
        // Follow troughs immediately for submerged tackle; smooth upward
        // motion/readback jitter. Collision is resolved by the caller.
        self.wave_offset=if self.state==State::Fighting && height<old{height}else{old+(height-old)*easing(18.0,dt)};
        self.wave_normal=self.wave_normal.lerp(normal,easing(14.0,dt)).normalize_or_zero();
        // Keep the hooked fish's depth relative to the actual moving surface,
        // including troughs. A sunk lure/fish is not snapped to the surface.
        self.wave_offset-old
    }
    fn reset_wave(&mut self){self.wave_sample=None;self.wave_offset=0.0;self.wave_normal=Vec3::Y;}
    fn free_spool(&self)->bool{!self.auto_retrieve&&!self.secondary_owners.is_empty()}
    fn reel_rate(&mut self,dt:f32)->f32{
        // Only a lost hook triggers automatic winding. Use the normal held
        // reel speed and discard conflicting steps until retrieval is done.
        if self.auto_retrieve {self.wheel_metres=0.0;return self.rod.auto_rate();}
        // The button still belongs to the cast until it is released.
        if self.whip.held && self.state!=State::Fighting {self.wheel_metres=0.0;return 0.0}
        // A fixed line has nothing to wind; in a fight the hand gathers it.
        if self.rod==RodKind::Tenkara && self.state!=State::Fighting {self.wheel_metres=0.0;return 0.0}
        // Released spool wins over winding: free for empty tackle, light drag
        // for a hooked fish. Do not queue stale scroll input
        // during payout or apply it unexpectedly when RMB is released.
        if self.free_spool(){self.wheel_metres=0.0;return 0.0}
        let step=self.wheel_metres.clamp(-STEP_REEL_RATE*dt,STEP_REEL_RATE*dt);
        self.wheel_metres-=step;
        if step.abs()>1e-6{return step/dt}
        if !self.down{return 0.0}
        match (self.rod,self.state){
            // A 1:1 reel against a fish; otherwise line is stripped by hand,
            // with a pause to take a new grip after every pull.
            (RodKind::Fly,State::Fighting)=>0.9,
            (RodKind::Fly,_)=>if self.t%0.65<0.45{0.98}else{0.0},
            _=>HOLD_REEL_RATE,
        }
    }
    fn lure_depth(&self)->f32 {
        if self.tackle!=Tackle::SinkingLure{return 0.0}
        self.water.map_or(0.0,|w|(w.height+self.wave_offset-self.bobber.y).clamp(0.0,(w.depth+self.wave_offset).max(0.0)))
    }
    fn actual_reel_rate(&self)->f32{self.fight.as_ref().map_or(self.empty_reel_rate,|f|f.line_rate)}
    fn cycle_tackle(&mut self){
        let (rod,tackle)=match self.tackle{Tackle::Bobber=>(self.rod,Tackle::SinkingLure),Tackle::SinkingLure=>(self.rod.next(),Tackle::Bobber)};
        self.set_tackle(rod,tackle);
    }
    fn set_tackle(&mut self,rod:RodKind,tackle:Tackle){
        // A short cast line is simply gathered in the hand.
        let gather=self.can_pick_up()&&match self.state{
            State::Floating=>self.bite.as_ref().is_none_or(|b|matches!(b.phase,Phase::Wait|Phase::Approach)),State::Retrieving=>true,_=>false};
        if gather{self.finish_retrieval();}
        if !matches!(self.state,State::Idle|State::Stowed){self.say("Retrieve the line before changing tackle");return;}
        self.rod=rod;self.tackle=tackle;self.bend=0.0;self.bend_vel=0.0;self.previous_motion=None;self.wet=0.0;
        self.card_t=CARD_SECONDS;self.notice_t=0.0;if self.state!=State::Stowed{self.sounds.push(Sound::Bail);}
    }
    fn action(&mut self,primary:bool,down:bool,source:Option<String>){
        let owners=if primary{&mut self.primary_owners}else{&mut self.secondary_owners};
        let was=!owners.is_empty();
        if down{owners.insert(source.unwrap_or_else(||"@manual".into()));}else if let Some(s)=source{owners.remove(&s);}else{owners.clear();}
        let held=!owners.is_empty();if primary{self.down=held;}
        if held==was{return}
        if primary {
            if held {
                match self.state {
                    State::Idle if self.rod.casts_line()=>self.start_back_cast(),
                    State::Flying if self.rod==RodKind::Fly&&!self.aerial.signalled&&self.aerial.e>0.3=>self.start_back_cast(),
                    State::Retrieving if self.can_pick_up()=>self.start_back_cast(),
                    State::Idle=>{self.power=0.0;self.notice_t=0.0;self.set(State::Windup);self.sounds.push(Sound::Bail)},
                    State::Floating=>{
                        self.press_on_water();
                    }
                    // A new press dismisses the catch; holding the reel button cannot dismiss it.
                    State::Landing if self.t>0.8=>self.settle=Some(false),
                    State::Grabbing=>self.grab.press(),
                    _=>{}
                }
                if self.rod.casts_line()&&self.state==State::Windup{self.whip=whip::Whip::press();}
            }else{
                if self.state==State::Windup{self.whip.button_stroke();self.set(State::Flick);}
                self.whip.deliver=self.whip.held&&self.state==State::Flying;
                self.whip.held=false;
            }
        }else if held&&self.state==State::Landing&&self.t>0.8 {
            self.request_unhook();
        }else if held&&self.state==State::Grabbing {
            self.grab.back=true;
        }else if !self.auto_retrieve && matches!(self.state,State::Floating|State::Fighting|State::Retrieving){
            // RMB releases empty tackle or loosens drag during a fight; never retrieves.
            self.wheel_metres=0.0;
            if self.rod!=RodKind::Tenkara{self.sounds.push(Sound::Bail);}
        }
    }
    // Chat and console swallow the physical releases. Drop held input without
    // turning a half-charged windup into a cast.
    pub(super) fn drop_held_input(&mut self){
        self.primary_owners.clear();self.secondary_owners.clear();self.down=false;self.wheel_metres=0.0;
        self.whip.deliver=self.whip.held&&self.state==State::Flying;self.whip.held=false;
        if self.state==State::Windup{self.set(State::Idle);}
    }
    fn contextual_action(&mut self,command:&str,down:bool,source:String,_wheel:bool){
        match command {
            "fish_cast"=>self.action(true,down,Some(source)),
            "fish_retrieve"=>self.action(false,down,Some(source)),
            "fish_cycle"=>{if down&&self.state!=State::Grabbing{self.cycle_tackle();}},
            "fish_camera_reorient"=>{if down{self.chase_camera.reorient();}},
            "fish_camera_toggle"=>{if down{self.chase_camera.settings.enabled=!self.chase_camera.settings.enabled;self.chase_camera.reorient();}},
            "fish_reel"|"fish_payout"=>{
                // Wheel and keyboard presses have identical discrete travel.
                // Existing input ownership consumes OS autorepeat.
                if down && !self.auto_retrieve && !self.free_spool() && matches!(self.state,State::Floating|State::Fighting|State::Retrieving){
                    let delta=if command=="fish_reel"{REEL_STEP_METRES}else{-REEL_STEP_METRES};
                    self.wheel_metres=(self.wheel_metres+delta).clamp(-1.2,1.2);
                }
            },
            _=>{}
        }
    }
    // A lost fish ends the current cast, whether the strike window expired
    // or the fish escaped after being hooked. Keep the paid-out line and
    // water contact so the ordinary retrieval physics/audio can finish it.
    fn begin_auto_retrieval(&mut self,notice:&'static str){
        self.bite=None;self.dip=0.0;self.vel=Vec3::ZERO;self.wheel_metres=0.0;
        self.set(State::Retrieving);self.auto_retrieve=true;
        self.say(notice);self.notice_t=5.0;
    }
    fn advance_bite(&mut self,dt:f32,hour:f32){
        if self.state!=State::Floating{return;}
        let water_depth=self.water.map_or(0.0,|w|w.depth);
        let lure_depth=self.lure_depth();
        let h=mechanics::lure_habitat(water_depth,lure_depth);
        let deep=mechanics::deep_lure_bias(lure_depth,water_depth);
        let Some(b)=self.bite.as_mut()else{return;};
        let was_waiting=b.phase==Phase::Wait;
        let old_dip=self.dip;
        let was_approaching=b.phase==Phase::Approach;
        let (splash,miss)=b.step(dt,h,hour,deep,&mut self.dip,&mut self.rng);
        if was_waiting && b.phase!=Phase::Wait {
            self.forced_catch=self.force_kg>0.0;
            if self.forced_catch {
                b.force_weight(self.force_kg);
            }
        }
        // During the approach `advance_visitor` moves the fish.
        if matches!(b.phase,Phase::Nibble|Phase::Take) {
            let surface=self.water.map_or(self.bobber.y,|w|w.height+self.wave_offset);
            let length=fish_length_cm(b.species,b.kg)*0.01;
            self.fish_pos=approach::orbit(self.bobber,self.t*2.15,1.0-b.approach(),length,surface,water_depth);
            if was_approaching && surface-self.fish_pos.y<0.45 {
                self.spray.emit(horizontal(self.fish_pos)+Vec3::Y*surface,fish_splash(b.species,b.kg,0.3).min(0.12),Vec3::ZERO,self.wave_normal);
            }
            if surface-self.fish_pos.y<0.45 && (splash || (old_dip<0.18 && self.dip>=0.18)) {
                // Never less than the bobber itself going under.
                let strength=if splash{fish_splash(b.species,b.kg,0.65).max(0.16)}else{0.16};
                self.spray.emit(horizontal(self.bobber)+Vec3::Y*surface,strength,Vec3::ZERO,self.wave_normal);
                self.sounds.push(splash_sound(strength));
            }else if splash{self.sounds.push(Sound::Bail);}
        }
        if miss{
            // Bite::step resets its internal timer on a miss. Discard it
            // instead of letting the same cast attract another fish.
            self.begin_auto_retrieval("It took the bait and ran");
            self.report=Some("[fishing] Missed strike - retrieving line".into());
        }
    }
    fn snap_line(&mut self,notice:&'static str){
        self.set(State::Broken);self.bend_vel=-5.6;self.wheel_metres=0.0;self.say(notice);self.notice_t=5.0;
        self.report=Some(format!("[fishing] {notice}"));self.sounds.push(Sound::Snap);
    }
    /// Rod tip and tackle while the line can catch on something. Not during
    /// a fly or tenkara cast, whose line is in the air behind the angler.
    fn open_line(&self)->Option<(Vec3,Vec3)>{
        (self.out()&&self.state!=State::Landing&&!(self.rod.casts_line()&&self.state==State::Flying)).then_some((self.tip,self.bobber))
    }
    /// Our line and another player's went through each other. `tell` is that
    /// player when their client may not have noticed.
    fn snap_on_line(&mut self,tell:Option<u16>){
        self.snap_tangled("Line snapped - tangled with another line");
        self.tangle_signal=tell.and_then(crate::emote_net_codec::fish_tangle_id);
        self.stop_waits=self.tangle_signal.is_some();
    }
    /// The line caught on something, with or without a fish on it.
    fn snap_tangled(&mut self,notice:&'static str){
        self.finish_fight(Outcome::Snapped); // lets a hooked fish swim away
        self.bite=None;self.dip=0.0;self.vel=Vec3::ZERO;self.tangle=0.0;
        if self.state==State::Broken{self.sounds.retain(|s|!matches!(s,Sound::Snap));}
        self.snap_line(notice);
    }
    fn finish_fight(&mut self, outcome:Outcome){
        if outcome==Outcome::Fighting{return}
        let Some(f)=self.fight.take() else{return};
        self.dip=0.0;self.notice_t=0.0;
        let surface=self.water.map_or(self.bobber.y,|w|w.height+self.wave_offset);
        if surface-self.bobber.y<0.5 {
            let strength=fish_splash(f.species,f.kg,0.9);
            self.spray.emit(horizontal(self.bobber)+Vec3::Y*surface,strength,f.velocity,self.wave_normal);
            self.sounds.push(splash_sound(strength));
        }
        if outcome!=Outcome::Caught {
            self.escape_fish(f.species,f.kg,horizontal(self.bobber)+Vec3::Y*self.bobber.y.min(surface),f.velocity);
        }
        match outcome {
            Outcome::Caught=>{
                self.new_best=!self.forced_catch && f.kg>self.best[f.species];
                if self.new_best {self.best[f.species]=f.kg;}
                self.catch=Some((f.species,f.kg));self.land_from=self.bobber;
                self.set(State::Landing);let mut shot_rng=self.rng;self.chase_camera.begin_landing(&mut shot_rng,self.view_yaw_deg,fish_length_cm(f.species,f.kg));self.sounds.push(Sound::Flop);
                self.report=Some(format!("[fishing] Caught {} ({}) - {:.2} kg / {:.1} cm",SPECIES[f.species].name,SPECIES[f.species].food.eater(),f.kg,fish_length_cm(f.species,f.kg)));
            }
            Outcome::Snapped=>self.snap_line("Line snapped - excess tension"),
            Outcome::Escaped=>{
                self.line_out=f.line_length;
                let reason=if f.slack_risk()>=1.0{"Fish escaped - slack line"}else{"Fish escaped - spool empty"};
                self.begin_auto_retrieval(reason);
                self.report=Some(format!("[fishing] {reason}"));
            }
            Outcome::Fighting=>{}
        }
    }
    fn motion(&self) -> RodMotion {
        let mut elev=self.pose.elev+(self.t*1.3).sin()*0.012+self.crank.sin()*0.006*self.crank_rate.min(1.0);
        let mut side=self.pose.side+(self.t*0.9+1.7).sin()*0.01;
        if let Some(f)=&self.fight {
            let contact=(f.tension/0.38).clamp(0.0,1.0);
            elev-=0.09*f.effort*contact;
            side-=0.12*f.pull_side*contact;
        }
        RodMotion { state:self.state,elev,side,hand_offset:self.pose.hand,bend:self.bend,load:self.load,
            bend_dir:self.bend_dir,crank:self.crank,bobber:self.bobber,line_out:self.line_out,dip:self.dip,t:self.t }
    }
    fn render_rod_frame(&self, aim: Camera, hand: Option<RodHand>) -> RodFrame {
        let current = self.motion();
        let mut motion = self.previous_motion.map_or(current, |old| old.interpolate(current, (self.acc/STEP).clamp(0.0,1.0)));
        // Sub-frame elastic tip shiver. Use the same motion for the rendered
        // shaft and line guide. Do not feed cosmetic vibration back into the
        // 60 Hz line solver or move the rigid grip/reel in the hand.
        if let Some(f)=&self.fight {
            let strain=f.strain();
            let phase=motion.t*std::f32::consts::TAU;
            // Short sharp beats travel up the taut line. Deflect just the
            // flexible blank and recompute its guide, leaving the hand still.
            let pulse=f.beat.sin()*f.effort*f.tension.min(1.0);
            let tremor=strain*(0.025*(phase*9.0).sin()+0.014*(phase*13.0).sin());
            motion.bend=(motion.bend+0.036*pulse+0.072*f.shake+tremor).clamp(0.0,0.60);
            let kick=0.43*f.shake+0.12*pulse+0.22*f.pull_side;
            motion.bend_dir=(motion.bend_dir+Vec3::X*kick).normalize_or_zero();
        }
        let geometry = self.geometry();
        let (origin,basis) = motion.transform(aim,hand,geometry.grip);
        let (tip,_) = geometry.bend(geometry.tip,Vec3::Y,motion.bend,motion.load,motion.bend_dir);
        RodFrame { motion,origin,basis,tip:origin+basis*tip }
    }
    fn update(&mut self,world:&mut impl TraceWorld,water_map:&water::WaterMap<'_>,cam:Camera,hand:Option<RodHand>,hour:f32,dt:f32){
        self.spray.cooldown-=dt;
        self.spray.sound_cooldown-=dt;
        if self.state==State::Broken && self.t>=0.78 {
            self.set(State::Idle);self.water=None;self.reset_wave();
        }
        self.t+=dt;if self.state!=State::Retrieving{self.notice_t=(self.notice_t-dt).max(0.0);}self.sound_t-=dt;self.card_t=(self.card_t-dt).max(0.0);
        let wave_delta=self.advance_wave(dt);
        let eye=cam.position/U;let fwd=cam.forward();self.view_yaw_deg=cam.yaw.to_degrees();
        if self.state==State::Grabbing{
            if self.grab.back{self.throw_loose(world,water_map,eye,fwd);}
            if self.state==State::Grabbing{self.step_grab(eye,fwd,dt);}
            return
        }
        self.step_whip(dt);
        if self.whip.deliver{self.deliver_line(eye,fwd);}
        if self.state==State::Windup&&!self.rod.casts_line(){self.power=(self.power+dt/1.1).min(1.0)}
        if self.state==State::Floating {
            self.advance_bite(dt,hour);
            self.advance_visitor(world,dt);
            if self.bite.as_ref().is_some_and(|b|matches!(b.phase,Phase::Nibble|Phase::Take)) {
                // Keep the inspecting fish on the water side of walls and piers.
                let hit=trace(world,self.bobber,self.fish_pos,SOLID|BAD_LIQUID);
                if hit.fraction<1.0 || hit.start_solid!=0 {self.fish_pos=self.bobber;}
            }
        }else if self.fight.is_none(){self.dip=(self.dip-dt*4.0).max(0.0)}

        self.empty_reel_rate=0.0;
        let target=self.rod.pose(if self.state==State::Flick&&self.t<0.06{State::Windup}else{self.state});let k=easing(if self.state==State::Flick{28.0}else if self.state==State::Windup{7.0}else{5.0},dt);
        self.pose.elev+=(target.elev+self.whip.lean-self.pose.elev)*if self.whip.held{k.max(easing(14.0,dt))}else{k};self.pose.side+=(target.side-self.pose.side)*k;self.pose.hand=self.pose.hand.lerp(target.hand,k);
        let geometry=self.geometry();
        (self.origin,self.basis)=self.motion().transform(cam,hand,geometry.grip);
        let(mut bt,mut lt)=(0.0,0.15);match self.state{State::Fighting=>if let Some(f)=&self.fight{bt=f.bend_target();lt=(f.tension*1.25).min(1.0)},State::Retrieving=>bt=0.035,State::Windup=>bt=0.02+0.03*self.power,State::Flick=>{bt=if self.t<0.09{-0.2*(0.4+self.power)}else{0.0};lt=0.55},State::Floating=>bt=0.012+self.dip*0.07,State::Landing=>{bt=0.14;lt=0.5},_=>{}}
        let empty_release=self.free_spool()&&self.fight.is_none()
            &&matches!(self.state,State::Floating|State::Retrieving);
        // Free spool has no line load; allow existing flex to relax naturally.
        if empty_release{bt=0.0;lt=0.0;}
        bt=(bt*self.rod.flex()).min(0.62);
        self.bend_vel+=((bt-self.bend)*250.0-self.bend_vel*18.0)*dt;self.bend+=self.bend_vel*dt;self.load+=(lt-self.load)*easing(6.0,dt);
        let d=if self.out()&&self.state!=State::Flying{let p=self.basis.transpose()*(self.bobber-self.origin);Vec3::new(p.x,0.0,p.z).normalize_or_zero()}else{-Vec3::Z};if d.length_squared()>1e-6{self.bend_dir=self.bend_dir.lerp(d,easing(10.0,dt)).normalize_or_zero()}
        self.tip_old=self.tip;let (tip,_)=geometry.bend(geometry.tip,Vec3::Y,self.bend,self.load,self.bend_dir);self.tip=self.origin+self.basis*tip;
        let bail_target=if matches!(self.state,State::Windup|State::Flick|State::Flying)||empty_release{1.0}else{0.0};let rate=if bail_target>self.bail{6.0}else{16.0};self.bail+=(bail_target-self.bail).clamp(-rate*dt,rate*dt);
        let out=self.fight.as_ref().map_or(self.line_out,|f|f.line_length);let d_out=if self.out(){out-self.last_out}else{0.0};self.last_out=out;
        let mut rate_t=0.0;if matches!(self.state,State::Floating|State::Fighting|State::Retrieving|State::Landing){if d_out<0.0{rate_t=(-d_out/dt/0.8).min(1.6)}else if matches!(self.state,State::Floating|State::Fighting|State::Retrieving){self.spool-=d_out.min(0.5)/0.023}if self.state==State::Landing{rate_t=if self.t<0.5{1.2}else{0.0}}}
        self.crank_rate+=(rate_t-self.crank_rate)*easing(10.0,dt);let dc=self.crank_rate*std::f32::consts::TAU*dt;self.crank+=dc;self.rotor+=(dc*5.2).min(3.1*std::f32::consts::TAU*dt);
        // Reel audio follows signed spool movement, independently of the
        // strain and splash timers. Manual payout and automatic drag use the same
        // ratchet, and wheel notches are audible even without a held button.
        let strain=self.fight.as_ref().map_or(0.0,Fight::strain);

        if strain<0.10 {self.strain_warned=false;}
        if strain>0.28 && !self.strain_warned {
            // First warning bypasses the other cue cooldown.
            self.strain_warned=true;self.sounds.push(Sound::Strain);self.sound_t=0.92-0.58*strain;
        }else if self.sound_t<=0.0 {
            if strain>0.28{self.sounds.push(Sound::Strain);self.sound_t=0.92-0.58*strain;}

        }
        if self.rod.casts_line()&&matches!(self.state,State::Windup|State::Flick){self.step_back_cast(world,fwd,dt);}
        if self.state==State::Flick&&self.t>0.09{
            if self.rod.casts_line(){self.launch_line(eye,fwd);}else{self.bobber=self.tip;self.vel=launch_velocity(eye,self.tip,fwd,self.power);}
            self.cast_id=self.cast_id.wrapping_add(1);self.reset_wave();self.wheel_metres=0.0;self.water=None;self.bite=None;self.dip=0.0;self.water_poll=0.0;self.set(State::Flying);self.sounds.push(self.rod.swish());if self.rod==RodKind::Spin{self.sounds.push(Sound::Out);}
            // A wall between the eye and the rod tip must not be bypassed.
            let r=trace(world,hand.map_or(eye,|hand|hand.origin),self.tip,SOLID|BAD_LIQUID);if r.fraction<1.0||r.start_solid!=0{self.set(State::Idle);self.say("Cast blocked");}else if self.rod!=RodKind::Fly&&!self.whip.held{self.aerial.signalled=true;self.cast_signal=Some(self.power);}
        }
        match self.state{
            State::Flying=>{
                // The first half of a line cast is still behind the angler.
                let (next,down)=if self.rod.casts_line(){self.step_forward_cast(dt)}else{
                    self.vel.y-=9.81*dt; self.vel*=(-dt*0.25).exp();
                    (self.bobber+self.vel*dt,true)
                };
                let contact=if down{water_map.cast_contact(world,self.bobber,next)}else{water::Contact::Clear};
                match contact {
                    water::Contact::Water(point,w)=>{
                        self.bobber=point; self.bobber.y=w.height; self.vel=Vec3::ZERO;
                        self.water=Some(w); self.water_poll=0.15;
                        self.line_out=self.landed_line();
                        self.set(State::Floating);
                        if self.rod.casts_line(){
                            // Well-timed casts set the fly down without a sound.
                            let q=self.aerial.quality;
                            self.bite=Some(Bite::new(&mut self.rng).presented(self.rod.rig(self.tackle),q));
                            self.spray.emit(self.bobber,0.10+0.45*(1.0-q),Vec3::ZERO,Vec3::Y);
                            self.sounds.push(if q<0.6{Sound::Plop}else{Sound::Lay});self.slack=line_cast::FLY_SLACK;
                        }else{
                            let mut bite=Bite::new(&mut self.rng);bite.rig=self.rod.rig(self.tackle);
                            self.bite=Some(bite);self.notice_t=0.0;
                            self.spray.emit(self.bobber,0.88+0.26*self.power,Vec3::ZERO,Vec3::Y);
                            self.sounds.extend([Sound::Plop,Sound::Bail]);
                        }
                    }
                    water::Contact::Ground(point)=>{
                        self.bobber=point; self.vel=Vec3::ZERO;
                        self.line_out=self.landed_line();self.set(State::Retrieving); self.say("Landed on ground - hold reel to retrieve");
                    }
                    water::Contact::Clear=>self.bobber=next,
                }
                // Only now is it certain that this was not a false cast.
                if self.rod.casts_line()&&!self.aerial.signalled&&(self.aerial.e>=line_cast::FALSE_CAST_END&&!self.whip.held||self.state!=State::Flying){
                    self.aerial.signalled=true;self.cast_signal=Some(self.power);
                }
                if self.state==State::Flying {
                    if horizontal(self.bobber-self.tip).length()>SPIN_REACH{self.vel.x*=0.5;self.vel.z*=0.5;}
                    if self.t>8.0{self.line_out=self.landed_line();self.set(State::Retrieving);self.say("No water hit - hold reel to retrieve");}
                }
            },
            State::Floating=>{
                let free=self.free_spool();
                let rate=self.reel_rate(dt);let spool=self.rod.line_limit();
                if let Some(w)=self.water{
                    let old=self.line_out;
                    self.line_out=(old-rate*dt).clamp(0.15,spool);
                    let surface=w.height+self.wave_offset;
                    // The free hand gathers what the rod or a stroke pulled in,
                    // so every lift of the rod moves the fly.
                    if self.rod==RodKind::Fly&&!free{
                        self.slack=(self.slack-rate*dt).clamp(line_cast::FLY_SLACK,spool);
                        let taut=self.tip.distance(self.bobber)+self.slack;
                        self.line_out=self.line_out.min(taut.max(self.line_out-2.0*dt)).max(0.15);
                    }
                    let floor=(w.height-w.depth+0.04).max(surface-self.rod.max_depth());
                    let before=self.bobber;
                    let mut next=before;
                    if self.tackle==Tackle::Bobber{
                        let target=surface+0.012+(self.t*2.1).sin()*0.008-self.dip*0.09-self.wet*0.05;
                        next.y+=(target-next.y)*easing(12.0,dt);
                        // The float stays on the surface. Shorter line pulls
                        // it horizontally toward the rod; extra line is slack.
                        if free{self.line_out=mechanics::free_empty_length(self.line_out,self.tip.distance(next),spool);}
                        let d=horizontal(self.tip-next);let dist=d.length();
                        let dy=self.tip.y-next.y;
                        let reach_line=self.line_out;
                        let reach=(reach_line*reach_line-dy*dy).max(0.0).sqrt();
                        next+=d.normalize_or_zero()*(dist-reach).clamp(0.0,3.0*dt);
                    }else{
                        // Bobberless weighted jig: gravity sinks it until the
                        // seabed or available line arrests it. Reeling raises
                        // it along the line; payout permits a deeper drop.
                        let ceiling=surface-0.06-self.dip*0.04;
                        next.y=(next.y-self.rod.sink_rate()*dt).clamp(floor.min(ceiling),ceiling);
                        let d=next-self.tip;let len=d.length();
                        if free{self.line_out=mechanics::free_empty_length(self.line_out,len,spool);}
                        let reach=self.line_out;
                        if len>reach{next-=d.normalize_or_zero()*(len-reach).min(3.0*dt);}
                        next.y=next.y.clamp(floor.min(ceiling),ceiling);
                    }
                    let hit=trace(world,self.bobber,next,SOLID|BAD_LIQUID);
                    if hit.fraction>=1.0||((hit.contents&WATER)!=0&&(hit.contents&BAD_LIQUID)==0){self.bobber=next;}
                    else if free{self.line_out=mechanics::free_empty_length(old,self.tip.distance(self.bobber),spool);}
                    self.empty_reel_rate=(old-self.line_out)/dt;
                    // Only travel along the line is the player's doing. Waves
                    // move a float vertically, and a jig sinks by itself. The
                    // rod is still settling from the cast in the first second.
                    if self.t>0.6 {
                        let jig=self.tackle==Tackle::SinkingLure;
                        let (moved,line)=(self.bobber-before,self.tip-before);
                        let (along,line)=if jig{(moved,line)}else{(horizontal(moved),horizontal(line))};
                        let pull=(along.dot(line.normalize_or_zero())/dt).min(3.0);
                        self.soak(dt,pull>0.4);
                        let ride=1.0-0.75*self.wet;
                        if let Some(b)=self.bite.as_mut(){b.ride=ride;b.work(dt,pull,-moved.y/dt,jig);}
                    }
                    self.water_poll-=dt;
                    if self.water_poll<=0.0{
                        self.water_poll=0.15;
                        if let Some(w)=water_map.at_height(world,self.bobber,w.height){self.water=Some(w);}
                        else if self.empty_reel_rate>0.03{self.bite=None;self.water=None;self.vel=Vec3::ZERO;self.set(State::Retrieving);}
                    }
                    // The surface constraint cannot lift a float out of water.
                    // Switch to a manual final lift, not an automatic retrieve.
                    let near=horizontal(self.tip-self.bobber).length()<0.85;
                    if rate>0.0 && (self.line_out<0.4 || near&&self.line_out<(self.tip.y-surface).max(0.0)+0.25){
                        self.bite=None;self.vel=Vec3::ZERO;self.set(State::Retrieving);
                    }
                }
            },
            State::Fighting=>{
                let free=self.free_spool();
                let rate=self.reel_rate(dt);
                if let Some(f)=&mut self.fight {
                    let w=self.water.unwrap_or(Water{height:self.bobber.y+0.05,depth:2.0});
                    let surface=w.height+self.wave_offset;
                    let depth=(w.depth+self.wave_offset).max(0.08);
                    f.steer(dt,fwd,self.bobber-hand.map_or(eye,|h|h.origin),rate>0.0);
                    let previous=f.action;
                    let airborne=previous==Move::Air;
                    let wave_fish=if airborne{self.bobber}else{self.bobber+Vec3::Y*wave_delta};
                    let next=f.propose(dt,rate,free,self.tip,wave_fish,surface,depth,&mut self.rng);
                    // Only commit accepted fish positions; collision and visible line
                    // endpoint now use the same position as tension physics.
                    let h=trace(world,self.bobber,next,SOLID|BAD_LIQUID);
                    if h.fraction>=1.0 && h.start_solid==0 && h.all_solid==0 {
                        self.water_poll-=dt;
                        if self.water_poll<=0.0 {
                            self.water_poll=0.10;
                            if let Some(w)=water_map.at_height(world,next,w.height){self.water=Some(w);self.bobber=next;self.wet_target=next;}
                            else{f.velocity=Vec3::ZERO;self.bobber=self.wet_target;}
                        }else{self.bobber=next;}
                    }else{f.velocity=Vec3::ZERO;}
                    self.fish_pos=self.bobber;
                    let outcome=f.resolve(dt,self.tip,self.bobber,hand.map_or(eye,|h|h.origin),&mut self.rng);
                    let breach=airborne!=(f.action==Move::Air);
                    let near=surface-self.bobber.y<f.surface_clearance(depth)+0.09;
                    if breach || (near && !airborne && f.velocity.length()>0.18) {
                        let point=horizontal(self.bobber)+Vec3::Y*surface;
                        if let Some(sound)=self.spray.fight_contact(f,previous,point,self.wave_normal) {
                            self.sounds.push(sound);
                        }
                    }
                    self.finish_fight(outcome);
                }
            },
            State::Landing=>{self.bobber=self.landed_hook(self.tip,self.t);if self.t>=0.75&&!self.shutter_played{self.shutter_played=true;self.sounds.push(Sound::Snapshot);}match self.settle.take(){Some(true)=>self.unhook_catch(world,water_map,eye,fwd),Some(false)=>self.throw_back(world,water_map,eye,fwd),None=>{}}},
            State::Retrieving=>{
                let free=self.free_spool();let rate=self.reel_rate(dt);
                let old=self.line_out;
                // Preserve any additional payout inherited from a long fight.
                let limit=self.rod.line_limit().max(old);
                self.line_out=(old-rate*dt).clamp(0.15,limit);
                // Manual empty retrieval and automatic post-escape retrieval
                // share the same gravity, buoyancy and collision constraints.
                let mut next=self.bobber;
                if let Some(w)=self.water.filter(|w|next.y<=w.height+self.wave_offset+0.08) {
                    self.vel=Vec3::ZERO;
                    let surface=w.height+self.wave_offset;
                    if self.tackle==Tackle::SinkingLure {
                        next.y=(next.y-self.rod.sink_rate()*dt).max((w.height-w.depth+0.04).max(surface-self.rod.max_depth()));
                    }else{next.y+=(surface+0.012-next.y)*easing(12.0,dt);}
                }else{
                    self.vel.y=(self.vel.y-9.81*dt).max(-12.0);
                    next.y+=self.vel.y*dt;
                }
                if free{self.line_out=mechanics::free_empty_length(self.line_out,self.tip.distance(next),limit);}
                let d=self.tip-next;let len=d.length();
                let reach=self.line_out;
                if len>reach{
                    next+=d.normalize_or_zero()*(len-reach).min(3.0*dt);
                    self.vel=Vec3::ZERO;
                }
                let hit=trace(world,self.bobber,next,SOLID|BAD_LIQUID);
                if hit.fraction>=1.0||((hit.contents&WATER)!=0&&(hit.contents&BAD_LIQUID)==0){self.bobber=next;}else{
                    self.vel=Vec3::ZERO;
                    if free{self.line_out=mechanics::free_empty_length(old,self.tip.distance(self.bobber),limit);}
                }
                self.empty_reel_rate=(old-self.line_out)/dt;
                // A snag at the spool stop is recovered, as in the prior
                // collision fallback, once manual or automatic winding ends.
                if rate>0.0 && (self.tip.distance(self.bobber)<0.35 || self.line_out<=0.15){self.finish_retrieval();}
            },_=>{}
        }
        self.settle_visitor();
        let blocked=self.open_line().is_some_and(|(tip,end)|line_blocked(world,tip,end));
        self.tangle=if blocked{self.tangle+dt}else{0.0};
        if self.tangle>=TANGLE_TIME{self.snap_tangled("Line snapped - tangled");}
        if !matches!(self.state,State::Floating|State::Retrieving){self.line_out=if self.out(){self.fight.as_ref().map_or_else(||self.tip.distance(self.bobber),|f|f.line_length)}else{0.0};}
        // Short discrete reel pulses can end between the old 100 ms clock
        // boundaries. Trigger on the first actual spool motion, then pace.
        self.reel_audio_cooldown=(self.reel_audio_cooldown-dt).max(0.0);
        let rate=self.actual_reel_rate();
        let reel=match self.rod{RodKind::Spin=>true,RodKind::Tenkara=>false,RodKind::Fly=>self.state==State::Fighting};
        let strip=self.rod==RodKind::Fly&&self.down&&!self.whip.held&&matches!(self.state,State::Floating|State::Retrieving);
        if strip && rate>0.5 && self.reel_audio_cooldown<=0.0{
            self.sounds.push(Sound::Strip);self.reel_audio_cooldown=0.55;
        }
        if reel && rate.abs()>0.03 && self.reel_audio_cooldown<=0.0{
            self.sounds.push(if rate>0.0{Sound::Reel}else{Sound::Drag});self.reel_audio_cooldown=0.10;
        }
    }
    fn finish_retrieval(&mut self){
        self.set(State::Idle);self.water=None;self.bite=None;self.wheel_metres=0.0;self.line_out=0.0;self.vel=Vec3::ZERO;self.reset_wave();
        if self.notice_t<=0.0{self.say("Empty line - no fish caught")}
        self.notice_t=5.0;
    }
}
fn set_camera_number(dst:&mut f32,value:Option<&str>,min:f32,max:f32)->Result<String,&'static str>{
    if let Some(value)=value{let v=value.parse::<f32>().map_err(|_|"Expected a finite number")?;if !v.is_finite(){return Err("Expected a finite number")}*dst=v.clamp(min,max);}
    Ok(format!("{:.1}",*dst))
}
impl App{
    pub(super) fn fishing_allowed(&self)->bool {
        let offline=self.net.is_none()&&self.local_server.is_some();
        let online=self.fishing_network_allowed();
        (offline||online)&&!self.front_end&&self.loading.is_none()
            &&self.game_session.as_ref().is_some_and(|s|(s.local||online&&s.live)&&s.phase==SessionPhase::Playing)
            &&self.current_player_state().is_some_and(|p|{
                let policy=super::PlayerViewPolicyState::from_player_state(p);
                policy.pm_type==0&&policy.health>0&&policy.team!=3&&policy.vehicle_num==0&&policy.zoom_mode==0
            })
    }
    pub(super) fn stop_fishing(&mut self){
        if self.fishing.network_cast_sent&&self.net.is_some()&&self.live_connected(){self.live_input.queue_emote_stop();}
        if self.fishing.chase_camera.engaged(){self.third_person_camera.reset();}
        // A fish already in the hands is kept.
        let old=self.fishing.sling();
        self.fishing.stop();
        if old!=self.fishing.sling(){self.request_userinfo_send();}
        // Drop the presentation override now; do not leave it latched until
        // another cast or a remote taunt timeout. Keep physical key ownership
        // until release so a held reel button cannot become a weapon attack.
        self.release_fishing_presentation();
    }
    /// `fishing spin|tenkara|fly`: pick a rod, equipping it if needed.
    pub(super) fn select_fishing_rod(&mut self,rod:u8){
        let (rod,tackle)=(RodKind::from_wire(rod),self.fishing.tackle);
        if !self.fishing.active(){self.toggle_fishing();if !self.fishing.active(){return}}
        self.fishing.set_tackle(rod,tackle);
        self.push_console_line(self.fishing.rod.name());
        self.publish_transient_ui();
    }
    /// The third-person setting in effect, and whether a held saber or melee may be seen from first person.
    /// Tackle hides the weapon, so `cg_thirdPerson` alone picks the view, even with `cg_fpls 0`.
    /// Punching a fish on the ground is always first person.
    pub(super) fn view_rule(&self)->(crate::camera::ThirdPersonSettings,bool){
        let mut settings=self.third_person;settings.enabled&=!self.fishing.grabbing();
        (settings,self.fpls_mode!=0||self.fishing.active()||self.spearfishing.active())
    }
    /// Ends what the session shows in place of the held weapon.
    pub(super) fn release_fishing_presentation(&mut self){
        if let Some(session)=self.game_session.as_mut(){
            session.fishing_active=false;session.fishing_grab=false;
            session.fishing_wake=None;
            session.fishing_attachment=None;
            session.player_presenter.set_fishing_owner(None);
            session.player_presenter.set_fishing_portrait(false);
            session.player_presenter.set_fishing_torso(None);
        }
    }
    pub(super) fn toggle_fishing(&mut self){if self.fishing.active(){self.stop_fishing();self.publish_transient_ui();return}if !self.fishing_allowed(){self.push_console_line("Fishing requires being in game and alive, not spectating, zoomed or in a vehicle");return}if self.live_buttons.contains("+attack")||self.live_buttons.contains("+altattack"){self.push_console_line("Release attack buttons before equipping the fishing rod");return}// Load and validate the whole small asset set before taking ownership of input.
        let meshes = match visuals::Meshes::load(&self.base, self.game.as_deref(), self.video.allow_asset_overrides) {
            Ok(meshes) => meshes,
            Err(error) => {
                self.push_console_line(format!("^1Fishing assets unavailable:^7 {error}. Install zzz_tidewater_fishing.pk3 in the active base directory."));
                return;
            }
        };
        self.stop_spearfishing();
        crate::emotes::stop_world();
        if self.fishing.trophies.request!=self.latest_request_id {self.clear_fishing_trophies();self.fishing.reset_trophies();}
        self.fishing.mesh = Some(meshes);
        self.fishing.trophies.request=self.latest_request_id;
        self.fishing.pose = pose(State::Idle);
        self.fishing.card_t=CARD_SECONDS;
        self.fishing.request=self.latest_request_id;self.fishing.set(State::Idle);self.fishing.last=None;self.fishing.rng.0=self.fishing.rng.0.wrapping_add(self.latest_request_id as u32).wrapping_add(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|d|d.subsec_nanos()));if let Some(sound)=self.game_session.as_mut().and_then(|s|s.sound_presenter.as_mut()){for s in SOUNDS{for c in s.clips(){let _=sound.register_test_sound(c);}}sound.play_local_sound(&[Sound::Ready.clips()[0]]);}self.publish_transient_ui();}
    pub(super) fn fishing_context_press(&mut self,key:crate::keybinds::BindKey,source:crate::keybinds::BindKey,repeat:bool)->bool {
        // Consume autorepeat/repress while the original fishing-owned key is
        // still held, even after stow. Its eventual release is consumed too.
        if self.fishing_context_keys.contains_key(&source){return true}
        if !self.fishing.active(){return false}
        let Some(action)=self.bindings.get_fishing(key).map(str::to_owned) else{return false};
        if repeat||self.overlay!=OverlayMode::None{return true}
        self.fishing_context_keys.insert(source,action.clone());
        self.fishing.contextual_action(&action,true,format!("{source:?}"),matches!(key,crate::keybinds::BindKey::WheelUp|crate::keybinds::BindKey::WheelDown));
        self.publish_transient_ui();
        true
    }
    pub(super) fn fishing_context_release(&mut self,source:crate::keybinds::BindKey)->bool {
        let Some(action)=self.fishing_context_keys.remove(&source) else{return false};
        if self.fishing.active(){self.fishing.contextual_action(&action,false,format!("{source:?}"),false);}
        true
    }
    pub(super) fn fishing_button(&mut self,verb:&str,down:bool,source:Option<String>)->bool{if !self.fishing.active()||!matches!(verb,"+attack"|"+altattack"){return false}let _=(down,source);true}
    pub(super) fn tick_fishing(&mut self,now:Instant){if !self.fishing.active(){return}if self.fishing.last.is_none()&&self.overlay==OverlayMode::Console&&self.fishing_allowed()&&!super::lifecycle::headless(){return}if !self.fishing_allowed()||self.fishing.request!=self.latest_request_id||!(matches!(self.overlay,OverlayMode::Chat|OverlayMode::Console|OverlayMode::Vgs|OverlayMode::FishInventory)||self.overlay==OverlayMode::None&&self.captured||super::lifecycle::headless()){self.stop_fishing();self.publish_transient_ui();return}// Generic commands have one usercmd slot. Holster first and wait for
        // the server snapshot before allowing a cast/taunt. Never blindly
        // toggle an already holstered saber back on, or overwrite the toggle
        // with a taunt in the same usercmd.
        let saber=self.game_session.as_ref().and_then(|s|s.current_snapshot.as_ref()).map(|s|&s.player_state)
            .or_else(||self.current_player_state()).and_then(|p|(p.field_i32("weapon")==Some(3)).then(||(
                p.field_i32("saberHolstered").unwrap_or(0),p.field_i32("weaponTime").unwrap_or(0),
                p.field_i32("saberInFlight").unwrap_or(0),p.field_i32("forceHandExtend").unwrap_or(0))));
        match saber{
            Some((holstered,weapon_time,in_flight,hand_extend)) if holstered!=2=>match self.fishing.holster_wait{
                // The server never holstered it: fish anyway, without the cast taunt.
                Some(t) if now.saturating_duration_since(t).as_secs_f32()>2.0=>{}
                wait=>{
                    if wait.is_none()&&weapon_time<=0&&in_flight==0&&hand_extend==0{
                        self.live_input.queue_generic_command(jka_movement::GENCMD_SABERSWITCH);self.fishing.holster_wait=Some(now);
                    }
                    self.fishing.last=Some(now);return;
                }
            },
            // Stock holster imposes a short weapon cooldown. Let it finish
            // before sending the cast taunt (which may otherwise be refused).
            Some((_,weapon_time,..)) if self.fishing.holster_wait.is_some()&&weapon_time>0=>{self.fishing.last=Some(now);return;}
            _=>self.fishing.holster_wait=None,
        }
        let mut aim=self.camera;
        let view_rule=self.view_rule();
        let third=self.current_player_state().is_some_and(|p|super::rendering_third_person(view_rule.0,view_rule.1,super::PlayerViewPolicyState::from_player_state(p)));
        // In third person use the presented player eye/aim, not the chase camera.
        let hand=if third {
            let Some((eye,angles,hand))=self.game_session.as_ref().and_then(|s|s.fishing_attachment) else {self.fishing.draws=Arc::default();self.fishing.last=Some(now);return};
            aim.position=Vec3::from_array(eye);aim.yaw=angles[1].to_radians();aim.pitch=-angles[0].to_radians();
            let Some(hand)=RodHand::from_saber(hand) else {self.fishing.draws=Arc::default();self.fishing.last=Some(now);return};
            Some(hand)
        }else{None};
        self.fishing.grab.hand=self.game_session.as_ref().and_then(|s|s.fishing_attachment)
            .map(|(_,_,grip)|Vec3::from_array(grip.origin)/U).filter(|p|p.is_finite());
        let slung=self.fishing.sling();
        let Some(world)=self.map_collision.as_mut()else{self.stop_fishing();return};
        let f=&mut self.fishing;
        let elapsed=f.last.replace(now).map_or(0.0,|last|now.saturating_duration_since(last).as_secs_f32());
        f.acc=(f.acc+elapsed).min(0.1);
        // Physics, collision, sounds and HUD remain fixed-step. Rebuild only
        // visual geometry against the latest presented player pose every tick.
        if f.acc>=STEP {
            if contents(world,aim.position/U)&(WATER|BAD_LIQUID)!=0{self.stop_fishing();self.publish_transient_ui();return}
            let footprints=self.prepared_map_cache.as_ref()
                .and_then(|cache|cache.map.coastal_bathymetry.as_deref())
                .map_or(&[][..],|job|job.water_footprints());
            let water_map=water::WaterMap{ sheets:self.map_mark_surfaces.as_deref(),oceans:&self.authored_oceans,
                footprints,promoted:&self.promoted_oceans };
            let hour=self.relight_clock_effective.unwrap_or(self.video.relight_time).rem_euclid(24.0);
            // Which fish can bite. Every client asks the map, not its own water settings.
            if let (Some(water),Some(bite))=(f.water,f.bite.as_mut()) {
                if bite.phase==Phase::Wait {
                    let at=f.bobber*U;
                    bite.fresh=self.map_water_bodies.at([at.x,at.z],water.height*U)==crate::ocean::water_kind::WaterKind::Fresh
                        && !self.authored_oceans.iter().any(|ocean|ocean.contains_render_point([at.x,water.height*U,at.z]));
                }
            }
            while f.acc>=STEP {
                f.previous_motion=Some(f.motion());
                f.update(world,&water_map,aim,hand,hour,STEP);
                f.acc-=STEP;
            }
            if let Some(sound)=self.game_session.as_mut().and_then(|s|s.sound_presenter.as_mut()){
                // Coalesce reel events if several fixed steps were processed
                // in one app tick, rather than firing a burst of stale clips.
                let reel=f.sounds.iter().rev().find_map(|s|match s{
                    Sound::Reel=>Some(true),Sound::Drag=>Some(false),_=>None,
                });
                if let Some(inward)=reel {
                    let speed=f.actual_reel_rate().abs();
                    let speed=if speed>0.03{speed}else{0.65};
                    sound.play_local_sound(&[reel_audio::clip_path(inward,speed,f.t)]);
                }
                // Important one-shots (strain, snap, splash, etc.) retain the
                // existing path and are submitted after the reel cue.
                for s in f.sounds.drain(..){
                    if !matches!(&s,Sound::Reel|Sound::Drag){let clips=s.clips();
                        // Vary between the recorded takes of each cue.
                        let take=(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0,|d|d.subsec_nanos()) as usize/1000)%clips.len();
                        // Only clicks share the interface channel, where each
                        // new sound cuts off the one before it.
                        if !matches!(s,Sound::Ready|Sound::Bail|Sound::Snapshot) {
                            if !sound.play_local_effect(&[clips[take]]) && !sound.play_local_effect(clips) {
                                sound.play_local_effect(s.fallback());
                            }
                        }else{sound.play_local_sound(&[clips[take]]);}}
                }
            }else{f.sounds.clear();}
            // With `cg_blood` on, the same blood as from a speared fish.
            if let Some(((at,spray,length),session))=f.grab.wound.take().zip(self.game_session.as_mut()){
                session.weapon_fx.wound_fish(scene::jka_position((at*U).to_array()),scene::jka_position(spray.to_array()),length);
            }
            let cast=f.cast_signal.take();
            if let Some(power)=cast {if self.net.is_some() && matches!(saber,Some((2,..))) && self.live_input.queue_emote_taunt(crate::emote_net_codec::fishing_cast_id(f.rod.wire(),f.tackle.wire(),power)){f.network_cast_sent=true;}}
            // Only players who saw the cast can make use of this.
            if let Some(id)=f.fish_signal.take(){if f.network_cast_sent{self.live_input.queue_aim_signal(id);}}
            if f.tangle_signal.is_some_and(|id|!f.network_cast_sent||self.live_input.queue_aim_signal(id)){f.tangle_signal=None;}
            let report=f.report.take();
            if slung!=self.fishing.sling(){self.request_userinfo_send();}
            if let Some(report)=report{self.push_console_line(report);}
            self.publish_transient_ui();
        }
        if self.fishing.network_cast_sent && (matches!(self.fishing.state,State::Idle|State::Landing)||self.fishing.state==State::Broken&&!self.fishing.stop_waits) {
            self.live_input.queue_emote_stop();self.fishing.network_cast_sent=false;self.fishing.stop_waits=false;
        }
        let frame=self.fishing.render_rod_frame(aim,hand);
        self.fishing.portrait_hook=if third && self.fishing.portrait_requested(){
            self.game_session.as_ref().and_then(|s|s.player_presenter.fishing_portrait_hand())
                .map(|p|Vec3::from_array(p)/U).filter(|p|p.is_finite())
                .map(|p|p+horizontal(aim.forward()).normalize_or_zero()*0.045)
        }else{None};
        self.fishing.rebuild_draws(self.camera,!third,&frame);
        if self.fishing.state==State::Landing && self.fishing.t>=0.8 && !self.fishing.catch_popup_shown
            && self.overlay==OverlayMode::None && !self.video.skip_ui {
            self.toggle_fish_inventory();
            self.fishing.catch_popup_shown=self.overlay==OverlayMode::FishInventory;
        }
    }
    pub(in crate::app) fn fishing_camera_reorient(&mut self){self.fishing.chase_camera.reorient();}
    pub(in crate::app) fn fishing_camera_setting(&mut self, name:&str,value:Option<&str>){
        let settings=&mut self.fishing.chase_camera.settings;
        let label=name.to_ascii_lowercase();
        let result=match label.as_str(){
            "fishing_camera"|"cg_fishingcameralock"=>match value{
                Some("0")=>{settings.enabled=false;Ok("0".to_owned())},
                Some("1")=>{settings.enabled=true;Ok("1".to_owned())},
                None=>Ok(u8::from(settings.enabled).to_string()),_=>Err("Use 0 or 1"),
            },
            "fishing_camera_pitch"|"cg_fishingcamerapitch"=>set_camera_number(&mut settings.pitch,value,0.0,38.0),
            "fishing_camera_range"|"cg_fishingcamerarange"=>set_camera_number(&mut settings.range,value,36.0,280.0),
            "fishing_camera_offset"|"cg_fishingcameraoffset"=>set_camera_number(&mut settings.shoulder,value,-64.0,64.0),
            _=>Err("Unknown fishing camera setting"),
        };
        match result{Ok(v)=>{if value.is_some(){self.fishing.chase_camera.reorient();}self.push_console_line(format!("{name} = {v}"));},Err(e)=>self.push_console_line(e)}
    }
    pub(super) fn set_fishing_hints(&mut self,enabled:bool){
        self.fishing.hints=enabled;
        self.publish_transient_ui();
    }
    pub(in crate::app) fn fishing_presentation_fov(&self)->Option<f32>{
        if self.fishing.state==State::Landing{self.fishing.chase_camera.landing_fov()}else{None}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn floating(phase:Phase)->Fishing {
        let mut fishing=Fishing::default();
        fishing.set(State::Floating);
        fishing.line_out=10.0;
        let mut bite=Bite::new(&mut fishing.rng);
        bite.phase=phase;bite.species=1;bite.kg=1.0;
        fishing.bite=Some(bite);
        fishing
    }
    #[test]
    fn strike_only_hooks_on_take() {
        let mut f=floating(Phase::Nibble);
        f.action(true,true,None);
        assert!(f.state==State::Floating && f.fight.is_none());
        f.action(true,false,None);
        f.bite.as_mut().unwrap().phase=Phase::Take;
        assert!(f.hud(|_|"KEY".into()).unwrap().title=="STRIKE NOW"); // not hidden by nibble hint
        f.action(true,true,None);
        assert!(f.state==State::Fighting && f.down && f.fight.is_some());
        f.action(true,false,None);
        assert!(!f.down && f.state==State::Fighting);
    }
    #[test]
    fn right_click_loosens_drag_without_retrieving_or_cancelling_bite() {
        let mut f=floating(Phase::Wait);
        f.action(false,true,None);
        assert!(f.free_spool() && f.state==State::Floating && f.bite.is_some());
        f.action(false,false,None);
        assert!(!f.free_spool() && f.state==State::Floating);
        f.action(true,true,None);
        assert_eq!(f.reel_rate(STEP),HOLD_REEL_RATE);
        assert!(f.fight.is_none());
        f.finish_retrieval();
        assert!(f.state==State::Idle && f.hud(|_|String::new()).unwrap().title.contains("no fish caught"));
    }
    #[test]
    fn steps_are_fifteen_centimetres_for_wheel_and_keyboard() {
        for wheel in [true,false] {
            for (action,sign) in [("fish_reel",1.0),("fish_payout",-1.0)] {
                let mut f=floating(Phase::Wait);
                f.contextual_action(action,true,"test".into(),wheel);
                f.contextual_action(action,false,"test".into(),wheel);
                let mut total=0.0;
                for _ in 0..30 {let rate=f.reel_rate(STEP);assert!(rate.abs()<=STEP_REEL_RATE+1e-5);total+=rate*STEP;}
                assert!((total-sign*REEL_STEP_METRES).abs()<1e-5);
            }
        }
        assert!(HOLD_REEL_RATE>STEP_REEL_RATE);
    }
    #[test]
    fn free_spool_does_not_queue_reel_input() {
        let mut f=floating(Phase::Wait);
        f.contextual_action("fish_reel",true,"test".into(),true);
        f.action(false,true,None);
        assert_eq!(f.reel_rate(STEP),0.0);
        f.action(false,false,None);
        assert_eq!(f.reel_rate(STEP),0.0);
    }
    #[test]
    fn landed_fish_survives_held_reel_and_early_click() {
        let mut f=floating(Phase::Take);
        f.action(true,true,None);
        f.finish_fight(Outcome::Caught);
        assert!(f.state==State::Landing && f.catch.is_some());
        assert!(f.hud(|_|String::new()).is_none());
        f.action(true,true,None);
        f.action(true,false,None);
        f.action(true,true,None);
        assert!(f.catch.is_some());
        f.t=1.0;f.action(true,false,None);f.action(true,true,None);
        assert!(f.state==State::Idle && f.catch.is_none());
    }
    #[test]
    fn fight_uses_paid_out_line_and_hints_survive_stow() {
        let mut f=floating(Phase::Take);f.action(true,true,None);
        let fight=f.fight.as_mut().unwrap();fight.line_length=12.3;fight.distance=9.0;
        let hud=f.hud(|_|"KEY".into()).unwrap();
        assert_eq!(hud.line,12.3);
        assert_eq!(hud.title,"LINE OUT");
        assert!(hud.detail.is_empty());
        f.hints=false;
        assert!(f.hud(|_|String::new()).is_none());
        f.stop();assert!(!f.hints && f.hud(|_|String::new()).is_none());
    }
    #[test]
    fn both_tackle_types_show_paid_out_line() {
        let mut f=floating(Phase::Wait);
        for tackle in [Tackle::Bobber,Tackle::SinkingLure] {
            f.tackle=tackle;f.line_out=18.7;
            assert_eq!(f.hud(|_|String::new()).unwrap().line,18.7);
        }
        f.set(State::Idle);assert_eq!(f.hud(|_|String::new()).unwrap().line,0.0);
    }
    #[test]
    fn portrait_hook_is_shared_and_cleared_on_release() {
        let mut f=Fishing::default();
        f.catch=Some((1,1.0));f.set(State::Landing);
        let tip=Vec3::new(1.0,3.0,2.0);let hand=Vec3::new(0.2,1.4,0.3);
        f.portrait_hook=Some(hand);
        assert_eq!(f.presentation_hook(tip,1.0),hand);
        f.release_catch(Vec3::ZERO,Vec3::Y);
        assert!(f.portrait_hook.is_none());
        assert!(f.presentation_hook(tip,1.0).distance(tip-Vec3::Y*0.55)<1e-5);
    }
    #[test]
    fn landed_hook_tracks_tip_without_simulation_tick() {
        let mut f=Fishing::default();
        f.land_from=Vec3::new(4.0,0.0,8.0);
        let a=Vec3::new(1.0,3.0,2.0);
        let b=a+Vec3::new(2.0,1.0,-3.0);
        assert_eq!(f.landed_hook(a,0.0),f.land_from);
        assert!((f.landed_hook(b,1.0)-f.landed_hook(a,1.0)-(b-a)).length()<1e-5);
    }
    #[test]
    fn stow_clears_catch_and_input() {
        let mut f=floating(Phase::Take);
        f.action(true,true,None);
        f.finish_fight(Outcome::Caught);
        f.stop();
        assert!(!f.active() && f.catch.is_none() && f.fight.is_none() && !f.down);
        assert!(f.draws().is_empty());
    }
    #[test]
    fn missed_strike_ends_cast_and_retrieves_both_tackle_types(){
        for tackle in [Tackle::Bobber,Tackle::SinkingLure] {
            let mut f=floating(Phase::Take);f.tackle=tackle;
            f.water=Some(Water{height:0.0,depth:30.0});
            f.bobber=Vec3::new(8.0,if tackle==Tackle::Bobber{0.0}else{-8.0},0.0);
            f.wheel_metres=-0.6;
            // Expire the strike window through the actual bite update.
            f.advance_bite(120.0,12.0);
            assert!(f.state==State::Retrieving && f.auto_retrieve);
            assert!(f.bite.is_none() && f.fight.is_none() && f.dip==0.0);
            assert_eq!(f.line_out,10.0);
            assert_eq!(f.wheel_metres,0.0);
            assert!(f.hud(|_|String::new()).unwrap().title.contains("It took the bait and ran"));
            assert_eq!(f.reel_rate(STEP),HOLD_REEL_RATE);
            // Repeated bite updates and attempted strikes cannot hook a fish
            // until retrieval finishes and a new cast contacts water.
            f.advance_bite(120.0,12.0);
            f.action(true,true,None);f.action(true,false,None);
            assert!(f.state==State::Retrieving && f.bite.is_none() && f.fight.is_none());
            f.finish_retrieval();
            assert!(f.state==State::Idle && !f.auto_retrieve && f.bite.is_none());
            f.action(true,true,None);
            assert!(f.state==State::Windup);
        }
    }
    #[test]
    fn escape_automatically_reels_both_tackle_types() {
        for tackle in [Tackle::Bobber,Tackle::SinkingLure] {
            let mut f=floating(Phase::Take);f.tackle=tackle;
            f.action(true,true,None);f.action(true,false,None);
            f.finish_fight(Outcome::Escaped);
            assert!(f.state==State::Retrieving && f.auto_retrieve && !f.down);
            assert!(f.line_out>0.0 && f.hud(|_|String::new()).unwrap().detail.contains("Reeling in"));
            assert_eq!(f.reel_rate(STEP),HOLD_REEL_RATE);
            f.action(false,true,None);
            f.contextual_action("fish_payout",true,"wheel".into(),true);
            assert!(!f.free_spool());
            assert_eq!(f.reel_rate(STEP),HOLD_REEL_RATE);
            f.action(false,false,None);
            f.finish_retrieval();
            assert!(!f.auto_retrieve && f.line_out==0.0 && f.state==State::Idle);
            f.set(State::Retrieving);
            assert_eq!(f.reel_rate(STEP),0.0);
        }
    }
    #[test]
    fn snapped_line_does_not_retrieve() {
        let mut f=floating(Phase::Take);f.action(true,true,None);f.action(true,false,None);
        f.finish_fight(Outcome::Snapped);
        assert!(f.state==State::Broken && !f.auto_retrieve);
    }
    #[test]
    fn line_snaps_only_across_solids() {
        // A wall at x = 5 m that is 3 m high.
        struct Wall;
        impl TraceWorld for Wall {
            fn trace(&mut self,q:TraceQuery)->jka_movement::TraceResult{
                let a=Vec3::from_array(scene::render_position(q.start))/U;let b=Vec3::from_array(scene::render_position(q.end))/U;
                let mut r=jka_movement::TraceResult::clear(q.end);
                let t=(5.0-a.x)/(b.x-a.x);
                if (0.0..1.0).contains(&t)&&a.lerp(b,t).y<3.0{r.fraction=t;r.contents=1;}
                r
            }
            fn point_contents(&mut self,_:[f32;3],_:i32)->i32{0}
        }
        assert!(line_blocked(&mut Wall,Vec3::Y*2.0,Vec3::X*10.0));
        assert!(!line_blocked(&mut Wall,Vec3::Y*8.0,Vec3::X*10.0));
        assert!(!line_blocked(&mut Wall,Vec3::Y*2.0,Vec3::X*5.0)); // resting against it
        for hooked in [false,true] {
            let mut f=floating(Phase::Take);
            if hooked{f.action(true,true,None);}
            f.snap_on_line(Some(3));
            assert!(f.stop_waits && f.tangle_signal.is_some() && f.open_line().is_none());
            assert!(f.state==State::Broken && f.fight.is_none() && f.bite.is_none());
            assert!(f.hud(|_|String::new()).unwrap().title.contains("tangled"));
            assert_eq!(f.sounds.iter().filter(|s|matches!(s,Sound::Snap)).count(),1);
        }
    }
    #[test]
    fn failure_result_survives_retrieval() {
        let mut f=floating(Phase::Take);
        f.action(true,true,None);
        f.finish_fight(Outcome::Escaped);
        assert!(f.state==State::Retrieving && f.hud(|_|String::new()).unwrap().title.contains("Fish escaped"));
        f.finish_retrieval();
        assert!(f.hud(|_|String::new()).unwrap().title.contains("Fish escaped"));
    }
}
