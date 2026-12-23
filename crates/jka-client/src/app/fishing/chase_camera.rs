//! Fishing-only camera orientation. Aim and usercmd angles remain authoritative
//! for the rod and player. Only the presentation camera receives these angles.
use super::{Fishing, State, Tackle, U, mechanics::Rng};
use crate::{app::DemoCameraSample, camera::{ThirdPersonSettings, ThirdPersonViewOutput, angle_vectors}};
use glam::Vec3;
use jka_movement::{TraceQuery, TraceWorld};

#[derive(Clone, Copy)]
pub(super) struct Settings {
    pub enabled: bool,
    pub pitch: f32,
    pub range: f32,
    pub shoulder: f32,
}
impl Default for Settings {
    fn default() -> Self { Self { enabled: true, pitch: 21.0, range: 54.0, shoulder: 22.0 } }
}
#[derive(Clone, Copy)]
struct Tracking { anchor: f32, yaw: f32, pitch: f32, time: f64 }
#[derive(Clone, Copy)]
struct LandingShot { yaw: f32, pitch: f32, range: f32, shoulder: f32, vert: f32, fov: f32 }
#[derive(Default)]
pub(super) struct ChaseCamera {
    pub settings: Settings,
    tracking: Option<Tracking>,
    landing: Option<LandingShot>,
    landing_engaged: bool,
    engaged: bool,
}
fn angle_delta(a: f32, b: f32) -> f32 { (a-b+180.0).rem_euclid(360.0)-180.0 }
fn approach(current: f32, desired: f32, dead_zone: f32, speed: f32, dt: f32) -> f32 {
    let error=desired-current;
    let outside=error.signum()*(error.abs()-dead_zone).max(0.0);
    current+(outside*(1.0-(-3.25*dt).exp())).clamp(-speed*dt,speed*dt)
}
impl ChaseCamera {
    pub(super) fn reorient(&mut self) { self.tracking=None; }
    pub(super) fn engaged(&self)->bool { self.engaged }
    pub(super) fn clear_landing(&mut self) { self.landing=None; }
    pub(super) fn landing_fov(&self)->Option<f32>{if self.landing_engaged {self.landing.map(|s|s.fov)}else{None}}
    pub(super) fn begin_landing(&mut self,rng:&mut Rng,view_yaw:f32,fish_cm:f32){
        // Near the extended left hand, with modest randomized angle/height.
        // A large fish gets more room without shrinking the actual mesh.
        let large=((fish_cm-65.0).max(0.0)*0.20).min(38.0);
        let yaw_bias=12.0+24.0*rng.next();
        let pitch=-3.0+7.0*rng.next();
        let range=42.0+6.0*rng.next()+large;
        let vert=-3.0+5.0*rng.next();
        let fov=94.0+8.0*rng.next();
        self.tracking=None;
        self.landing=Some(LandingShot{yaw:(view_yaw+180.0+yaw_bias).rem_euclid(360.0),pitch,range,shoulder:0.0,vert,fov});
    }
    fn angles(&mut self,sample:&DemoCameraSample,target:Option<Vec3>)->([f32;3],bool) {
        let time=sample.damp_time_ms;
        let reset=self.tracking.is_none_or(|t|sample.teleported || time<t.time);
        let state=self.tracking.get_or_insert(Tracking{anchor:sample.view_angles[1],yaw:0.0,pitch:self.settings.pitch,time});
        if reset {*state=Tracking{anchor:sample.view_angles[1],yaw:0.0,pitch:self.settings.pitch,time};}
        let dt=((time-state.time)*0.001).clamp(0.0,0.1) as f32;
        state.time=time;
        if let Some(target)=target {
            // target and eye in render units; camera yaw uses native JKA degrees.
            let delta=target*U-Vec3::from_array(sample.eye_position);
            let horizontal=Vec3::new(delta.x,0.0,delta.z).length();
            // Very close targets should not spin the camera when they cross
            // the player. Let the user reorient explicitly if needed.
            if delta.is_finite() && horizontal>0.65*U {
                let desired_yaw=angle_delta((-delta.z).atan2(delta.x).to_degrees(),state.anchor).clamp(-68.0,68.0);
                state.yaw=approach(state.yaw,desired_yaw,4.0,45.0,dt);
                // Aim from the elevated focus point. As the fish comes under
                // the rod, pitch down smoothly to keep the near water visible.
                let water_pitch=(23.0-delta.y).atan2(horizontal).to_degrees();
                let near=1.0-(horizontal/(10.0*U)).min(1.0);
                let desired_pitch=(self.settings.pitch+(water_pitch-21.0)*(0.55+near*0.22))
                    .clamp(5.0,53.0);
                state.pitch=approach(state.pitch,desired_pitch,1.8,30.0,dt);
            }
        }
        // Recover the cast framing after tracking a fish alongside the pier.
        if target.is_none() {
            state.pitch=approach(state.pitch,self.settings.pitch,0.25,32.0,dt);
        }
        ([state.pitch,state.anchor+state.yaw,0.0],reset)
    }
}
impl Fishing {
    fn camera_target(&self)->Option<Vec3>{
        if self.state==State::Flying {
            // Follow where the cast is going, not the loop behind the angler.
            return Some(if self.rod.casts_line(){self.aerial.target()}else{self.bobber});
        }
        if !matches!(self.state,State::Floating|State::Fighting|State::Retrieving){return None;}
        let Some(water)=self.water else{return Some(self.bobber)};
        // Approximate the surface intersection from the chord; the existing
        // wave query samples at the tackle, not at the intersection. Use the
        // mean plane for stable tracking rather than following FFT ripples.
        let h=water.height;
        let tip=self.tip;
        let endpoint=self.bobber;
        if let Some(f)=&self.fight {
            // Modest lead keeps lateral cuts in view without steering the rod.
            let lead=super::horizontal(f.velocity)*0.28;
            return Some(super::horizontal(endpoint)+Vec3::Y*endpoint.y.max(h-0.22)+lead);
        }
        if self.tackle==Tackle::Bobber && self.state==State::Floating {
            Some(Vec3::new(endpoint.x,h,endpoint.z))
        }else if tip.y>h && endpoint.y<h {
            let t=((tip.y-h)/(tip.y-endpoint.y)).clamp(0.0,1.0);
            Some(tip.lerp(endpoint,t))
        }else{Some(Vec3::new(endpoint.x,h,endpoint.z))}
    }
    // After the existing collision solver and shoulder trace, frame the
    // player and the settled catch together. Coordinates are renderer Y-up.
    pub(in crate::app) fn aim_landing_view(&self,sample:&DemoCameraSample,view:&mut ThirdPersonViewOutput){
        if !self.chase_camera.landing_engaged || self.state!=State::Landing{return;}
        let Some((species,kg))=self.catch else{return;};
        let head=Vec3::from_array(sample.eye_position);
        let hook=self.presentation_hook(self.tip,1.0);
        let fish=(hook-Vec3::Y*(super::fish_length_cm(species,kg)*0.005))*U;
        let target=(head-Vec3::Y*(0.12*U)).lerp(fish,0.46);
        let origin=Vec3::from_array(crate::scene::render_position(view.origin));
        let d=target-origin;
        let h=Vec3::new(d.x,0.0,d.z).length();
        if d.is_finite() && h>1.0 {
            // Look slightly toward screen-right, leaving the face and fish
            // on the left of the inventory panel.
            view.angles=[(-d.y).atan2(h).to_degrees(),(-d.z).atan2(d.x).to_degrees()-9.0,0.0];
        }
    }
    /// Returns the optional fishing-only view parameters and whether the
    /// ordinary chase damping state should be reset at the mode boundary.
    pub(in crate::app) fn camera_params(&mut self, sample:&DemoCameraSample, allowed:bool, mut settings:ThirdPersonSettings)->(Option<(ThirdPersonSettings,[f32;3],f32)>,bool){
        let enabled=allowed && self.active() && self.chase_camera.settings.enabled;
        let changed=self.chase_camera.engaged!=enabled;
        self.chase_camera.engaged=enabled;
        let landing=enabled && self.portrait_requested();
        let landing_changed=landing!=self.chase_camera.landing_engaged;
        self.chase_camera.landing_engaged=landing;
        if !enabled {self.chase_camera.reorient();return (None,changed||landing_changed);}
        if landing {
            if self.chase_camera.landing.is_none(){
                let mut rng=self.rng;
                let length=self.catch.map_or(0.0,|(i,kg)|super::fish_length_cm(i,kg));
                self.chase_camera.begin_landing(&mut rng,sample.view_angles[1],length);
            }
            if let Some(shot)=self.chase_camera.landing {
                settings.angle=0.0;settings.pitch_offset=0.0;settings.range=shot.range;
                settings.horz_offset=0.0;settings.vert_offset=shot.vert;
                settings.camera_damp=1.0;settings.target_damp=1.0;settings.special_cam=false;
                return (Some((settings,[shot.pitch,shot.yaw,0.0],shot.shoulder)),changed||landing_changed||sample.teleported);
            }
        }
        let target=self.camera_target();
        let (angles,reset)=self.chase_camera.angles(sample,target);
        let config=self.chase_camera.settings;
        settings.angle=0.0;settings.pitch_offset=0.0;settings.range=config.range;
        settings.horz_offset=0.0; // shoulder is collision-traced separately
        settings.vert_offset=23.0;settings.camera_damp=1.0;settings.target_damp=1.0;
        settings.special_cam=false;
        (Some((settings,angles,config.shoulder)),changed||landing_changed||reset)
    }
}
/// The stock horizontal offset is applied after collision. Trace the fishing
/// shoulder offset too, with the same box and contents mask as the stock cam.
/// Keep the look direction unchanged so the rod is framed off-centre.
pub(in crate::app) fn shoulder_view<W:TraceWorld>(world:Option<&mut W>,view:&mut ThirdPersonViewOutput,offset:f32,client_num:i32){
    view.late_latch=None;
    if offset.abs()<0.001{return;}
    let (_,right,_)=angle_vectors(view.angles);
    let end=(Vec3::from_array(view.origin)+Vec3::from_array(right)*offset).to_array();
    if let Some(world)=world {
        let tr=world.trace(TraceQuery{start:view.origin,end,mins:[-4.0;3],maxs:[4.0;3],pass_entity:client_num,mask:0x0000_1011});
        if tr.start_solid==0 && tr.all_solid==0 {view.origin=tr.end;}
    }else{view.origin=end;}
}
