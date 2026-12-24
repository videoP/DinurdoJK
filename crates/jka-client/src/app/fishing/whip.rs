//! Casting a line with the mouse. While the cast button is held the mouse
//! moves the rod: towards the player is a back stroke, away is a forward one.
//! Strokes can be repeated (false casts) until the button is released.
use super::*;

/// Travel and speed that count as a stroke, in degrees of ordinary mouse look.
const TRAVEL:f32=8.0;
const SPEED:f32=120.0;
/// A stroke at this speed loads the rod fully.
const FULL_SPEED:f32=420.0;
/// Clean strokes throw water out of a soaked fly.
const DRYING:f32=0.24;
/// Seconds of floating until a dry fly is soaked through.
const SOAK_SECONDS:f32=45.0;

#[derive(Clone,Copy,Default)]
pub(super) struct Whip{
    /// The press that began this cast is still down.
    pub(super) held:bool,
    /// Released with the line in the air: shoot and lay it down.
    pub(super) deliver:bool,
    /// Rod angle added by the mouse, radians; back is positive.
    pub(super) lean:f32,
    moved:f32,speed:f32,travel:f32,back:bool,spent:bool,
    /// Fastest part of the mouse stroke; `None` when the button cast it.
    snap:Option<f32>,
}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
enum Stroke{Back,Forward}
impl Whip{
    pub(super) fn press()->Self{Self{held:true,..Self::default()}}
    /// How well the last stroke loaded the rod. A button release is a clean one.
    pub(super) fn load(&self)->f32{
        self.snap.map_or(1.0,|v|0.6+0.4*((v-SPEED)/(FULL_SPEED-SPEED)).clamp(0.0,1.0))
    }
    pub(super) fn button_stroke(&mut self){self.snap=None;}
    /// One stroke is reported per movement in a direction.
    fn step(&mut self,dt:f32)->Option<Stroke>{
        let moved=std::mem::take(&mut self.moved);
        self.speed+=(moved/dt-self.speed)*easing(30.0,dt);
        self.lean=((self.lean+moved*0.012)*(-3.0*dt).exp()).clamp(-0.6,0.6);
        let back=self.speed>0.0;
        if back!=self.back||self.speed.abs()<25.0{self.back=back;self.travel=0.0;self.spent=false;}
        self.travel+=self.speed.abs()*dt;
        if self.spent{
            // The hand is still speeding up when the stroke is recognised.
            if let Some(v)=self.snap.as_mut(){*v=v.max(self.speed.abs());}
            return None
        }
        if self.travel<TRAVEL||self.speed.abs()<SPEED{return None}
        Some(if back{Stroke::Back}else{Stroke::Forward})
    }
    fn take(&mut self){self.spent=true;self.snap=Some(self.speed.abs());}
}
impl Fishing{
    fn whipping(&self)->bool{
        self.whip.held&&self.rod.casts_line()&&!self.auto_retrieve
            &&matches!(self.state,State::Windup|State::Flick|State::Flying|State::Floating|State::Retrieving)
    }
    /// Takes the vertical part of the mouse while a cast is held. Sideways
    /// movement still turns the player, which is how a false cast changes line.
    pub(in crate::app) fn rod_mouse(&mut self,(x,y):(f64,f64),degrees_per_count:f32)->(f64,f64){
        if !self.whipping(){return (x,y)}
        self.whip.moved+=y as f32*degrees_per_count.abs();
        (if x.abs()>y.abs(){x}else{0.0},0.0)
    }
    pub(super) fn step_whip(&mut self,dt:f32){
        if !self.whipping(){
            let old=self.whip;
            self.whip=Whip{held:old.held,deliver:old.deliver,snap:old.snap,lean:old.lean*(-6.0*dt).exp(),..Whip::default()};
            return
        }
        let Some(stroke)=self.whip.step(dt) else{return};
        match (stroke,self.state){
            (Stroke::Forward,State::Windup)=>{self.whip.take();self.set(State::Flick);}
            (Stroke::Back,State::Flying) if !self.aerial.signalled=>{self.whip.take();self.start_back_cast();}
            // Lifting off the water, or into a fish that has taken the fly.
            (Stroke::Back,State::Floating)=>{self.whip.take();self.press_on_water();}
            (Stroke::Back,State::Retrieving) if self.can_pick_up()=>{self.whip.take();self.start_back_cast();}
            _=>{}
        }
    }
    pub(super) fn dry_fly(&self)->bool{self.rod.casts_line()&&self.tackle==Tackle::Bobber}
    pub(super) fn soak(&mut self,dt:f32,dragged:bool){
        if self.dry_fly(){self.wet=(self.wet+dt/SOAK_SECONDS*if dragged{3.0}else{1.0}).min(1.0);}else{self.wet=0.0;}
    }
    pub(super) fn shake_dry(&mut self,quality:f32){self.wet*=1.0-DRYING*quality.clamp(0.0,1.0);}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn stroke(w:&mut Whip,degrees:f32,seconds:f32)->Option<Stroke>{
        let n=(seconds/STEP) as usize;let mut found=None;
        for _ in 0..n{w.moved=degrees/n as f32;if let Some(s)=w.step(STEP){w.take();assert!(found.is_none());found=Some(s);}}
        found
    }
    #[test]
    fn a_flick_is_one_stroke_and_a_slow_move_is_none(){
        let mut w=Whip::press();
        assert!(stroke(&mut w,60.0,0.2)==Some(Stroke::Back) && w.load()>0.7);
        assert!(stroke(&mut w,-60.0,0.2)==Some(Stroke::Forward));
        assert!(stroke(&mut Whip::press(),30.0,1.0).is_none());
        assert!(stroke(&mut Whip::press(),4.0,0.03).is_none());
    }
    #[test]
    fn only_a_held_line_cast_takes_the_mouse_and_only_up_and_down(){
        let mut f=Fishing{rod:RodKind::Fly,state:State::Windup,..Fishing::default()};
        assert_eq!(f.rod_mouse((1.0,9.0),0.1),(1.0,9.0));
        f.whip.held=true;
        assert_eq!(f.rod_mouse((1.0,9.0),0.1),(0.0,0.0));
        assert_eq!(f.rod_mouse((9.0,1.0),0.1),(9.0,0.0));
        f.rod=RodKind::Spin;
        assert_eq!(f.rod_mouse((1.0,9.0),0.1),(1.0,9.0));
    }
    #[test]
    fn false_casts_dry_the_fly(){
        let mut f=Fishing{rod:RodKind::Fly,..Fishing::default()};
        for _ in 0..3600{f.soak(STEP,false);}
        assert_eq!(f.wet,1.0);
        for _ in 0..6{f.shake_dry(1.0);}
        assert!(f.wet<0.25);
    }
}
