//! Tenkara and fly rods. The line is the casting weight, so distance comes
//! from letting each loop straighten before the next stroke, not from charge.
use super::*;
use super::{mechanics::{Gear,Rig},species::FOODS};

/// Tenkara has no reel: one line, tied to the tip.
pub(super) const TENKARA_LINE:f32=5.5;
/// Longest fly line that can be lifted off the water into a back cast.
const FLY_PICKUP:f32=10.0;
const FLY_START_CARRY:f32=5.0;
/// Fly line that can be kept airborne; the rest has to be shot.
const FLY_MAX_CARRY:f32=14.0;
/// Slack left in hand while the fly is fished; more only when paid out.
pub(super) const FLY_SLACK:f32=0.08;
const FLY_REACH:[f32;2]=[4.0,18.0];
const TENKARA_REACH:f32=7.2;
/// Terminal fall of a laid-out line, m/s.
pub(super) const LINE_FALL:f32=1.5;
/// After this the forward loop is committed and cannot become a false cast.
pub(super) const FALSE_CAST_END:f32=1.15;

#[derive(Clone,Copy,PartialEq,Eq,Default,Debug)]
pub(super) enum RodKind{#[default] Spin,Tenkara,Fly}
impl RodKind{
    pub(super) fn name(self)->&'static str{match self{Self::Spin=>"Spinning rod",Self::Tenkara=>"Tenkara rod",Self::Fly=>"Fly rod"}}
    pub(super) fn setup(self,tackle:Tackle)->&'static str{match (self,tackle){
        (Self::Spin,t)=>t.name(),
        (Self::Tenkara,Tackle::Bobber)=>"Tenkara - dry fly",(Self::Tenkara,Tackle::SinkingLure)=>"Tenkara - wet kebari",
        (Self::Fly,Tackle::Bobber)=>"Fly rod - dry fly",(Self::Fly,Tackle::SinkingLure)=>"Fly rod - wet fly",
    }}
    /// Rod type in a networked cast ID (0..4). Never renumber.
    pub(super) fn wire(self)->u8{match self{Self::Spin=>0,Self::Tenkara=>1,Self::Fly=>2}}
    /// Rod types this build does not know are shown as the spinning rod.
    pub(super) fn from_wire(rod:u8)->Self{match rod{1=>Self::Tenkara,2=>Self::Fly,_=>Self::Spin}}
    pub(super) fn swish(self)->Sound{match self{Self::Spin=>Sound::Cast,Self::Tenkara=>Sound::TenkaraCast,Self::Fly=>Sound::FlyCast}}
    pub(super) fn casts_line(self)->bool{self!=Self::Spin}
    pub(super) fn next(self)->Self{match self{Self::Spin=>Self::Tenkara,Self::Tenkara=>Self::Fly,Self::Fly=>Self::Spin}}
    pub(super) fn pose(self,state:State)->Pose{
        let mut p=pose(state);
        let elev=match (self,state){
            // A short stroke stopping just past vertical, then the tip stays
            // high to hold the line off the water.
            (Self::Tenkara,State::Windup)=>1.72,(Self::Tenkara,State::Flick)=>0.30,(Self::Tenkara,State::Flying)=>0.42,
            (Self::Tenkara,State::Floating|State::Retrieving)=>0.62,(Self::Tenkara,State::Fighting)=>1.0,
            // Stop high going forward, then lower the tip to the water to
            // stay in touch with the line lying on it.
            (Self::Fly,State::Windup)=>1.95,(Self::Fly,State::Flick)=>0.62,(Self::Fly,State::Flying)=>0.30,
            (Self::Fly,State::Floating|State::Retrieving)=>0.16,(Self::Fly,State::Fighting)=>0.80,
            _=>p.elev,
        };
        p.elev=elev;p
    }
    /// Extra bend of the softer rods.
    pub(super) fn flex(self)->f32{match self{Self::Spin=>1.0,Self::Tenkara=>1.35,Self::Fly=>1.2}}
    pub(super) fn line_limit(self)->f32{match self{Self::Spin=>EMPTY_SPOOL_LIMIT,Self::Tenkara=>TENKARA_LINE,Self::Fly=>30.0}}
    /// Line that can go straight from the water into the next cast.
    pub(super) fn pickup(self)->f32{match self{Self::Spin=>0.0,Self::Tenkara=>f32::INFINITY,Self::Fly=>FLY_PICKUP}}
    pub(super) fn auto_rate(self)->f32{match self{Self::Spin=>HOLD_REEL_RATE,Self::Tenkara=>3.0,Self::Fly=>2.0}}
    pub(super) fn sink_rate(self)->f32{if self==Self::Spin{LURE_SINK_RATE}else{0.35}}
    /// A floating line and leader hold a wet fly near the surface.
    pub(super) fn max_depth(self)->f32{match self{Self::Spin=>f32::INFINITY,Self::Tenkara=>1.2,Self::Fly=>2.2}}
    pub(super) fn gear(self)->Gear{match self{
        Self::Spin=>Gear::default(),
        Self::Tenkara=>Gear{compliance:0.9,traction:0.65,land_reach:3.7,fixed:Some(TENKARA_LINE),..Gear::default()},
        // A click-pawl reel gives line early. Winding also palms the rim.
        Self::Fly=>Gear{compliance:0.70,traction:0.85,brake:0.52,slip:1.9,land_reach:2.95,..Gear::default()},
    }}
    pub(super) fn rig(self,tackle:Tackle)->Rig{
        // For drift feeders, reef grazers, hunters and bottom feeders.
        let taste=match (self,tackle){
            // Bait under a float: nearly everything, but only near the surface.
            (Self::Spin,Tackle::Bobber)=>[1.0,1.3,0.7,0.4],
            // Metal that flashes like a small fish, down to the seabed.
            (Self::Spin,Tackle::SinkingLure)=>[0.5,0.35,1.8,1.3],
            (Self::Tenkara,Tackle::Bobber)=>[2.0,0.7,0.15,0.1],
            (Self::Tenkara,Tackle::SinkingLure)=>[1.5,1.3,0.3,0.5],
            (Self::Fly,Tackle::Bobber)=>[2.0,0.6,0.5,0.1],
            // Stripped in, a wet fly passes for a small fish.
            (Self::Fly,Tackle::SinkingLure)=>[1.3,0.8,1.3,0.5],
        };
        match self{
            Self::Spin=>Rig{taste,..Rig::default()},
            // Bare hooks and feathers: one take, spat out quickly.
            Self::Tenkara=>Rig{window:0.62,settle:0.8,single_take:true,light:1.0,taste},
            Self::Fly=>Rig{window:0.78,settle:0.8,single_take:true,light:0.45,taste},
        }
    }
    /// What this tackle is good and bad at, read from the numbers that decide the bites.
    pub(super) fn card(self,tackle:Tackle)->[String;3]{
        let rig=self.rig(tackle);
        let eaters=|wanted:fn(f32)->bool|FOODS.iter().filter(|&&f|wanted(rig.taste[f as usize])).map(|f|format!("{}s",f.eater())).collect::<Vec<_>>();
        let (mut good,mut poor)=(eaters(|t|t>=1.25),eaters(|t|t<=0.5));
        if rig.light>0.0{good.push("small fish".into());poor.push("big fish".into());}
        else if tackle==Tackle::SinkingLure{good.push("big fish".into());}
        let reach=match self{Self::Spin=>SPIN_REACH,_=>self.reach(1.0)};
        let depth=match (tackle,self.max_depth()){
            (Tackle::Bobber,_)=>"Stays on the surface".into(),
            (_,d) if d.is_finite()=>format!("Sinks to {d:.1} m"),
            _=>"Sinks to the bottom".to_owned(),
        };
        [format!("Good: {}",good.join(", ")),format!("Poor: {}",poor.join(", ")),format!("Reach {reach:.0} m     {depth}")]
    }
    /// Laid-out distance from the angler for a networked 0..1 strength.
    pub(super) fn reach(self,power:f32)->f32{
        let p=power.clamp(0.0,1.0);
        if self==Self::Tenkara{TENKARA_REACH*(0.35+0.65*p)}else{lerp(FLY_REACH[0],FLY_REACH[1],p)}
    }
}

/// How well a stroke uses a loop that has unrolled by `e` (1 = straight).
/// Early strokes waste the line's weight; late ones let it fall.
pub(super) fn timing(e:f32)->f32{
    let s=|a:f32,b:f32|{let t=((e-a)/(b-a)).clamp(0.0,1.0);t*t*(3.0-2.0*t)};
    s(0.35,0.92)*(1.0-0.75*s(1.35,2.4))
}
/// Point the line is laid out to, in the air, along the angler's aim.
pub(super) fn layout_target(eye:Vec3,fwd:Vec3,reach:f32)->Vec3{
    let dir=Vec3::new(fwd.x,fwd.y.clamp(-0.9,0.06),fwd.z).normalize_or_zero();
    eye+dir*reach
}
/// One loop travelling down the line. The end of the line runs along the top
/// leg at twice the loop's speed, from one side of the rod to the other.
#[derive(Clone,Copy)]
pub(super) struct Aerial{
    axis:Vec3,from:f32,to:f32,time:f32,residual:Vec3,target:Vec3,goal:Vec3,
    pub(super) e:f32,
    /// Line held in the air by the false casts so far.
    pub(super) carry:f32,
    /// Share of the back cast that fits behind the angler.
    pub(super) room:f32,
    pub(super) quality:f32,
    pub(super) signalled:bool,
    fresh:bool,
}
impl Default for Aerial{fn default()->Self{Self{axis:Vec3::ZERO,from:0.0,to:0.0,time:1.0,residual:Vec3::ZERO,target:Vec3::ZERO,goal:Vec3::ZERO,
    e:0.0,carry:0.0,room:1.0,quality:1.0,signalled:false,fresh:false}}}
impl Aerial{
    fn begin(&mut self,tip:Vec3,fly:Vec3,axis:Vec3,from:f32,to:f32,time:f32){
        self.axis=axis.normalize_or_zero();self.from=from;self.to=to;self.time=time.max(0.1);self.e=0.0;self.residual=Vec3::ZERO;
        self.residual=fly-self.fly(tip);
    }
    /// Start the forward loop from wherever the fly is now.
    pub(super) fn cast(&mut self,tip:Vec3,fly:Vec3,target:Vec3,reach:f32){
        self.target=target;self.goal=target;
        self.begin(tip,fly,target-tip,self.carry,target.distance(tip),0.28+0.045*reach);
    }
    /// The rod is still moving: keep the loop aimed at the same spot.
    pub(super) fn follow(&mut self,tip:Vec3){
        let d=self.target-tip;self.axis=d.normalize_or_zero();self.to=d.length();
    }
    pub(super) fn target(&self)->Vec3{self.target}
    /// Send the rest of the loop somewhere else.
    pub(super) fn redirect(&mut self,goal:Vec3){self.goal=goal;}
    pub(super) fn advance(&mut self,dt:f32){self.e+=dt/self.time;self.residual*=(-dt*5.0).exp();}
    fn length(&self)->f32{lerp(self.from,self.to,self.e.clamp(0.0,1.0))}
    fn height(&self)->f32{let e=self.e.clamp(0.0,1.0);(0.25+0.03*self.length())*4.0*e*(1.0-e)}
    pub(super) fn fly(&self,tip:Vec3)->Vec3{
        let e=self.e.clamp(0.0,1.0);
        // A straight line with nothing pulling on it starts to drop.
        let late=(self.e-1.0).max(0.0)*self.time;
        tip+self.axis*(self.length()*(2.0*e-1.0))+Vec3::Y*(self.height()-(1.2*late+1.5*late*late).min(2.5))+self.residual
    }
    /// Point at `t` (0 rod tip, 1 fly) of the drawn line, ending on `fly`.
    pub(super) fn curve(&self,tip:Vec3,fly:Vec3,t:f32)->Vec3{
        let len=self.length();let nose=len*self.e.clamp(0.0,1.0);let r=(len*0.06).max(0.3);
        let at=|t:f32|{
            let u=t*len-nose;let k=((u+r)/(2.0*r)).clamp(0.0,1.0);
            tip+self.axis*(nose-u.abs())+Vec3::Y*(self.height()*k*k*(3.0-2.0*k))
        };
        // Pin both ends; the loop itself keeps its shape in between.
        at(t)+(tip-at(0.0))*(1.0-t)+(fly-at(1.0))*t*t
    }
}
impl Fishing{
    pub(super) fn can_pick_up(&self)->bool{self.rod.casts_line()&&!self.auto_retrieve&&self.line_out<=self.rod.pickup()}
    /// Bite on the water: strike, or lift the line into the next cast.
    pub(super) fn press_on_water(&mut self){
        match self.bite.as_ref().map(|b| (b.phase,b.species,b.kg)) {
            Some((Phase::Take,species,kg))=>{
                let mut fight=Fight::new(species,kg,self.tip.distance(self.bobber),&mut self.rng);
                fight.gear=self.rod.gear();
                fight.start_line(self.tip,self.bobber);
                fight.retain_paid_line(self.line_out,self.tip,self.bobber);
                if let Some(w)=self.water{fight.preferred_depth=(w.height+self.wave_offset-self.bobber.y).max(0.12);}
                self.fight=Some(fight);self.wheel_metres=0.0;
                self.bite=None;self.fish_pos=self.bobber;self.wet_target=self.bobber;self.water_poll=0.0;
                self.set(State::Fighting);self.notice_t=0.0;
                self.report=None;
            }
            Some((Phase::Nibble,_,_))=>self.say(if self.rod.casts_line(){"Not yet - wait for the take"}else{"Not yet - wait for it to pull under"}),
            _ if self.can_pick_up()=>self.start_back_cast(),
            _=>{}, // holding cast now winds the empty line normally
        }
    }
    /// Line out once the tackle touches down.
    pub(super) fn landed_line(&self)->f32{
        let d=self.tip.distance(self.bobber);
        match self.rod{RodKind::Spin=>d,RodKind::Tenkara=>TENKARA_LINE,RodKind::Fly=>d+FLY_SLACK}.clamp(0.15,self.rod.line_limit())
    }
    /// From the hand, off the water, or out of a forward loop (false cast).
    pub(super) fn start_back_cast(&mut self){
        let old=self.aerial;
        let carry=match self.state{
            State::Flying=>{
                let front=timing(old.e);
                self.shake_dry(front*old.quality);
                (old.carry*(0.7+0.3*front)+2.6*old.quality*front).clamp(FLY_REACH[0],FLY_MAX_CARRY)
            }
            State::Idle=>{self.bobber=self.tip;FLY_START_CARRY}
            _=>{if self.water.is_some(){self.spray.emit(self.bobber,0.16,Vec3::ZERO,Vec3::Y);self.sounds.push(Sound::Lift);}self.line_out.clamp(FLY_REACH[0],FLY_PICKUP)}
        };
        let carry=if self.rod==RodKind::Tenkara{TENKARA_LINE}else{carry};
        self.aerial=Aerial{carry,fresh:true,..Aerial::default()};
        self.bite=None;self.water=None;self.dip=0.0;self.vel=Vec3::ZERO;self.wheel_metres=0.0;self.power=0.0;self.notice_t=0.0;
        self.set(State::Windup);self.sounds.push(self.rod.swish());
    }
    pub(super) fn step_back_cast(&mut self,world:&mut impl TraceWorld,fwd:Vec3,dt:f32){
        let tip=self.tip;let a=&mut self.aerial;
        if a.fresh {
            a.fresh=false;
            let axis=(Vec3::Y*0.22-horizontal(fwd).normalize_or_zero()).normalize_or_zero();
            let hit=trace(world,tip,tip+axis*a.carry,SOLID);
            let free=if hit.start_solid!=0||hit.all_solid!=0{0.0}else{hit.fraction*a.carry};
            a.room=(free/a.carry).clamp(0.35,1.0);
            let back=if free<a.carry{(free-0.2).max(1.0)}else{a.carry};
            let time=if self.rod==RodKind::Tenkara{0.50}else{0.32+0.05*a.carry};
            a.begin(tip,self.bobber,axis,back,back,time);
        }
        if self.state==State::Windup{a.advance(dt);}
        self.bobber=a.fly(tip);self.power=timing(a.e);
    }
    pub(super) fn launch_line(&mut self,eye:Vec3,fwd:Vec3){
        let e=self.aerial.e;
        let q=timing(e)*self.aerial.room*self.whip.load();
        self.shake_dry(q);
        // A held button keeps the loop up in the air for another stroke.
        let kept=self.whip.held;
        self.power=self.cast_power(q,if kept{0.0}else{1.0});
        let reach=self.rod.reach(self.power);
        self.aerial.quality=q;self.vel=Vec3::ZERO;self.whip.deliver=false;
        let target=if kept{eye+(horizontal(fwd).normalize_or_zero()+Vec3::Y*0.05)*reach}else{layout_target(eye,fwd,reach)};
        self.aerial.cast(self.tip,self.bobber,target,reach);
        if kept{return}
        if self.rod==RodKind::Fly&&q>0.4{self.sounds.push(Sound::Shoot);}
        if e<0.55{self.say("Too early - the line never straightened");}
        else if e>1.8{self.say("Too late - the line fell behind you");}
        else if self.aerial.room<0.99{self.say("No room behind for a full back cast");}
    }
    /// Strength of a stroke of quality `q`. `shoot` is how much of the slack in
    /// hand gets to run: it needs a loaded rod and a loop still unrolling.
    fn cast_power(&self,q:f32,shoot:f32)->f32{
        if self.rod==RodKind::Tenkara{return q}
        let len=self.aerial.carry*(0.55+0.45*q)+6.0*(q-0.3).max(0.0)*shoot;
        ((len-FLY_REACH[0])/(FLY_REACH[1]-FLY_REACH[0])).clamp(0.0,1.0)
    }
    /// The button came up during a forward stroke: let the line go.
    pub(super) fn deliver_line(&mut self,eye:Vec3,fwd:Vec3){
        self.whip.deliver=false;
        let e=self.aerial.e;
        // A straight line has no pull left; it just settles where it is.
        if self.state!=State::Flying||self.aerial.signalled||e>=1.0{return}
        let q=self.aerial.quality;let t=((e-0.6)/0.4).clamp(0.0,1.0);
        let shoot=1.0-t*t*(3.0-2.0*t);
        self.power=self.cast_power(q,shoot);
        self.aerial.redirect(layout_target(eye,fwd,self.rod.reach(self.power)));
        if self.rod==RodKind::Fly&&q>0.4&&shoot>0.2{self.sounds.push(Sound::Shoot);}
    }
    /// Next fly position on a forward cast, and whether it can touch down.
    pub(super) fn step_forward_cast(&mut self,dt:f32)->(Vec3,bool){forward_step(&mut self.aerial,self.tip,self.bobber,dt)}
}
pub(super) fn forward_step(a:&mut Aerial,tip:Vec3,fly:Vec3,dt:f32)->(Vec3,bool){
    let shift=(a.goal-a.target)*easing(9.0,dt);a.target+=shift;
    a.follow(tip);a.advance(dt);
    if a.e<1.0{(a.fly(tip),a.e>0.5)}else{(fly-Vec3::Y*LINE_FALL*dt,true)}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn the_card_says_what_the_bites_do(){
        let lure=RodKind::Spin.card(Tackle::SinkingLure);
        assert!(lure[0].contains("hunters")&&lure[1].contains("grazers")&&lure[2].contains("bottom"));
        let dry=RodKind::Tenkara.card(Tackle::Bobber);
        assert!(dry[0].contains("drift")&&dry[1].contains("hunters")&&dry[1].contains("big fish")&&dry[2].contains("surface"));
    }
    #[test]
    fn waiting_for_the_loop_beats_rushing_or_stalling(){
        assert!(timing(1.1)>0.99 && timing(0.3)==0.0 && timing(0.6)<0.6 && timing(2.4)<0.3);
    }
    #[test]
    fn loop_runs_from_behind_the_tip_to_the_target(){
        let tip=Vec3::new(0.0,3.0,0.0);let behind=Vec3::new(-5.0,4.0,0.0);let target=Vec3::new(9.0,1.5,0.0);
        let mut a=Aerial{carry:5.0,..Aerial::default()};a.cast(tip,behind,target,9.0);
        assert!(a.fly(tip).distance(behind)<1e-4);
        let mut fly=behind;
        while a.e<1.0{let (next,_)=forward_step(&mut a,tip,fly,STEP);assert!(next.distance(fly)<1.0);fly=next;}
        assert!(fly.distance(target)<0.6);
        assert!(a.curve(tip,fly,0.0).distance(tip)<1e-4 && a.curve(tip,fly,1.0).distance(fly)<1e-4);
    }
    #[test]
    fn releasing_a_held_cast_shoots_line_without_a_jump(){
        let mut f=Fishing{rod:RodKind::Fly,state:State::Flick,tip:Vec3::new(0.0,3.0,0.0),bobber:Vec3::new(-10.0,4.0,0.0),..Fishing::default()};
        f.aerial=Aerial{carry:10.0,e:1.05,..Aerial::default()};f.whip.held=true;
        let (eye,fwd)=(Vec3::new(0.0,1.7,0.0),Vec3::new(1.0,-0.15,0.0));
        f.launch_line(eye,fwd);f.set(State::Flying);
        let kept=f.power;
        for i in 0..200{
            if i==15{f.whip.held=false;f.deliver_line(eye,fwd);}
            if f.aerial.e>=1.0{break}
            let (next,_)=f.step_forward_cast(STEP);assert!(next.distance(f.bobber)<1.2);f.bobber=next;
        }
        assert!(f.power>kept+0.2 && f.bobber.x>10.5 && f.bobber.y<2.0);
    }
    #[test]
    fn good_false_casts_add_line_and_bad_ones_do_not(){
        let carry_after=|e:f32|{
            let mut f=Fishing{rod:RodKind::Fly,state:State::Flying,..Fishing::default()};
            f.aerial=Aerial{carry:8.0,e,quality:1.0,..Aerial::default()};
            f.start_back_cast();f.aerial.carry
        };
        assert!(carry_after(1.05)>10.0 && carry_after(0.35)<8.0);
    }
    #[test]
    fn tenkara_picks_up_from_the_water_but_never_reels(){
        let mut f=Fishing{rod:RodKind::Tenkara,state:State::Floating,line_out:TENKARA_LINE,..Fishing::default()};
        f.down=true;assert_eq!(f.reel_rate(STEP),0.0);
        f.down=false;f.action(true,true,None);
        assert!(f.state==State::Windup);
    }
}
