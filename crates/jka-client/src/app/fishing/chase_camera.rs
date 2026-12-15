//! Fishing-only camera orientation. Aim and usercmd angles remain authoritative
//! for the rod and player. Only the presentation camera receives these angles.
use super::{Fishing, State, Tackle, U};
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
    fn default() -> Self { Self { enabled: true, pitch: 15.0, range: 120.0, shoulder: 24.0 } }
}
#[derive(Clone, Copy)]
struct Tracking { anchor: f32, yaw: f32, pitch: f32, time: f64 }
#[derive(Default)]
pub(super) struct ChaseCamera {
    pub settings: Settings,
    tracking: Option<Tracking>,
    engaged: bool,
}
fn angle_delta(a: f32, b: f32) -> f32 { (a-b+180.0).rem_euclid(360.0)-180.0 }
fn approach(current: f32, desired: f32, dead_zone: f32, speed: f32, dt: f32) -> f32 {
    let error=desired-current;
    let outside=error.signum()*(error.abs()-dead_zone).max(0.0);
    current+(outside*(1.0-(-2.0*dt).exp())).clamp(-speed*dt,speed*dt)
}
impl ChaseCamera {
    pub(super) fn reorient(&mut self) { self.tracking=None; }
    pub(super) fn engaged(&self)->bool { self.engaged }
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
                let desired_yaw=angle_delta((-delta.z).atan2(delta.x).to_degrees(),state.anchor).clamp(-50.0,50.0);
                state.yaw=approach(state.yaw,desired_yaw,12.0,28.0,dt);
                let target_pitch=(-delta.y).atan2(horizontal).to_degrees();
                let desired_pitch=(self.settings.pitch+0.55*(target_pitch-self.settings.pitch)).clamp((self.settings.pitch-10.0).max(0.0),(self.settings.pitch+12.0).min(50.0));
                state.pitch=approach(state.pitch,desired_pitch,4.0,14.0,dt);
            }
        }
        // With no target (idle/windup/flick/flight), retain the last framing.
        ([state.pitch,state.anchor+state.yaw,0.0],reset)
    }
}
impl Fishing {
    fn camera_target(&self)->Option<Vec3>{
        if self.state==State::Landing {return Some(self.landed_hook(self.tip,self.t));}
        if !matches!(self.state,State::Floating|State::Fighting|State::Retrieving){return None;}
        let Some(water)=self.water else{return Some(self.bobber)};
        // Approximate the surface intersection from the chord; the existing
        // wave query samples at the tackle, not at the intersection. Use the
        // mean plane for stable tracking rather than following FFT ripples.
        let h=water.height;
        let tip=self.tip;
        let endpoint=self.bobber;
        if self.tackle==Tackle::Bobber && self.state==State::Floating {
            Some(Vec3::new(endpoint.x,h,endpoint.z))
        }else if tip.y>h && endpoint.y<h {
            let t=((tip.y-h)/(tip.y-endpoint.y)).clamp(0.0,1.0);
            Some(tip.lerp(endpoint,t))
        }else{Some(Vec3::new(endpoint.x,h,endpoint.z))}
    }
    /// Returns the optional fishing-only view parameters and whether the
    /// ordinary chase damping state should be reset at the mode boundary.
    pub(in crate::app) fn camera_params(&mut self, sample:&DemoCameraSample, allowed:bool, mut settings:ThirdPersonSettings)->(Option<(ThirdPersonSettings,[f32;3],f32)>,bool){
        let enabled=allowed && self.active() && self.chase_camera.settings.enabled;
        let changed=self.chase_camera.engaged!=enabled;
        self.chase_camera.engaged=enabled;
        if !enabled {self.chase_camera.reorient();return (None,changed);}
        let target=self.camera_target();
        let (angles,reset)=self.chase_camera.angles(sample,target);
        let config=self.chase_camera.settings;
        settings.angle=0.0;settings.pitch_offset=0.0;settings.range=config.range;
        settings.horz_offset=0.0; // shoulder is collision-traced separately
        settings.vert_offset=8.0;settings.camera_damp=1.0;settings.target_damp=1.0;
        settings.special_cam=false;
        (Some((settings,angles,config.shoulder)),changed||reset)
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
