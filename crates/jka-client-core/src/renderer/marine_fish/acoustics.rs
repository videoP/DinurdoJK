//! Sample the existing population without a second simulation or a per-fish audio voice.
use super::{population::Fish, Species, U};
use glam::Vec3;
use jka_render_core::draw::{MarineCue as Cue, MarineSound};

pub(super) fn ink_cue(name: &str) -> Option<Cue> {
    match name {
        "Octopus" | "SevenArmOctopus" => Some(Cue::Octopus),
        "DanaOctopusSquid" => Some(Cue::SquidSpray),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Sounds {
    last_scan: Option<f64>,
    next_call: f64,
    next_move: f64,
    pub pending: Option<MarineSound>,
}

#[derive(Default)]
pub(super) struct Scan {
    calls: bool,
    movement: bool,
    call: Option<(f32, MarineSound)>,
    action: Option<(f32, MarineSound)>,
    whale: Option<(Vec3, f32)>,
    squid: Option<(Vec3, f32)>,
}

impl Sounds {
    pub fn scan(&mut self, time: f64) -> Option<Scan> {
        if let Some(last) = self.last_scan {
            if time < last { *self = Self::default(); }
            else if time - last < 0.15 { return None; }
        }
        self.last_scan = Some(time);
        let calls = time >= self.next_call;
        let movement = time >= self.next_move;
        (self.pending.is_none() && (calls || movement)).then(|| Scan {
            calls, movement, ..Default::default()
        })
    }

    pub fn finish(&mut self, scan: Scan, time: f64) {
        // Use the contact recording only when the two animals actually meet.
        if let (Some((whale, wl)), Some((squid, sl))) = (scan.whale, scan.squid) {
            if whale.distance(squid) < (wl + sl) * 0.3 * U {
                self.pending = Some(event(Cue::WhaleSquid, (whale + squid) * 0.5, 0.9));
                self.next_move = time + 15.0;
                return;
            }
        }
        let jitter = time.fract();
        if let Some((_, sound)) = scan.action {
            self.pending = Some(sound);
            self.next_move = time + match sound.cue {
                Cue::GiantSquid => 26.0,
                Cue::Splash => 3.0,
                _ => 6.8 + 3.0 * jitter,
            };
        } else if let Some((_, sound)) = scan.call {
            self.pending = Some(sound);
            self.next_call = time + 19.0 + 9.0 * jitter;
        }
    }
}

fn event(cue: Cue, at: Vec3, strength: f32) -> MarineSound {
    MarineSound { cue, origin: crate::scene::jka_position(at.to_array()), strength }
}

impl Scan {
    pub fn consider(&mut self, sp: Species, fish: &Fish, at: Vec3, metres: f32,
        depth: f32, submerged: bool, velocity: impl Fn() -> Vec3) {
        let length = fish.length;
        let calf = sp.name == "SpermWhaleJuvenile";
        let mut speed = None;
        if self.calls && submerged {
            let cue = match sp.name {
                "BottlenoseDolphin" => Some(Cue::Dolphin),
                "HumpbackWhale" => Some(Cue::Humpback),
                "Orca" => Some(Cue::Orca),
                "SpermWhale" => Some(Cue::SpermWhale),
                "SpermWhaleJuvenile" => {
                    let v = velocity();
                    speed = Some(v);
                    Some(if v.y < -0.05 { Cue::CalfDive } else { Cue::SpermWhale })
                }
                _ => None,
            };
            if let Some(cue) = cue {
                if self.call.is_none_or(|(d, _)| metres < d) {
                    self.call = Some((metres, event(cue, at, 1.0)));
                }
            }
        }
        if !self.movement || metres > 14.0 || sp.mode == "bed" { return; }
        if submerged {
            if sp.name == "GiantSquid" { self.squid = Some((at, length)); }
            if sp.name == "SpermWhale" || calf { self.whale = Some((at, length)); }
        }
        let reach = (2.0 + 2.0 * length).min(14.0);
        if metres >= reach || length < 0.2 { return; }
        let v = speed.unwrap_or_else(velocity);
        let burst = fish.rush.length() / (U * length);
        let (cue, priority) = if depth < 0.38 + 0.22 * length && (v.y > 0.06 || burst > 0.7) {
            (Cue::Splash, 3.0)
        } else if !submerged { return; }
        else if let Some(cue) = ink_cue(sp.name).filter(|_| burst > super::INK_SPEED) {
            (cue, 4.0)
        } else if sp.name == "GiantSquid" && metres < 6.0 && v.length() > 0.5 {
            (Cue::GiantSquid, 3.0)
        } else if sp.mode == "turtle" && (v.y.abs() > 0.06 || burst > 0.35) {
            (Cue::Turtle, 2.0)
        } else if burst > 0.65 && v.length() > 0.5 {
            (Cue::Dash, 1.5)
        } else if length >= 0.65 && v.length() > 0.35 {
            (Cue::Wake, 1.0)
        } else { return; };
        let strength = (1.0 - metres / reach) * (0.5 + v.length() * 0.3).min(1.0);
        let score = strength * priority;
        if strength > 0.12 && self.action.is_none_or(|(best, _)| score > best) {
            self.action = Some((score, event(cue, at, strength)));
        }
    }
}
