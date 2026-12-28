//! Reversible A/B experiments for saber split/full-body animation boundaries.
use jka_movement::PlayerAngleResult;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

// Mode 2 was confirmed visually on the supplied swing. Keep the alternatives
// session-only for reference comparisons.
static MODE: AtomicU8 = AtomicU8::new(2);
static ANIM_BLEND: AtomicBool = AtomicBool::new(true);
pub fn saber_swing_fix() -> u8 { MODE.load(Ordering::Relaxed) }
pub fn set_saber_swing_fix(mode: u8) { MODE.store(mode.min(2), Ordering::Relaxed); }
pub fn animation_blend_enabled() -> bool { ANIM_BLEND.load(Ordering::Relaxed) }
pub fn set_animation_blend(enabled: bool) { ANIM_BLEND.store(enabled, Ordering::Relaxed); }
// 0 = OpenJK matrix lerp, 1 = smooth, 2 = no blend (see jka_assets ArmBlend).
static ARM_BLEND: AtomicU8 = AtomicU8::new(1);
pub fn arm_blend_mode() -> u8 { ARM_BLEND.load(Ordering::Relaxed) }
pub fn set_arm_blend_mode(mode: u8) { ARM_BLEND.store(mode.min(2), Ordering::Relaxed); }
pub(super) fn arm_blend() -> jka_assets::ghoul2::ArmBlend {
    use jka_assets::ghoul2::ArmBlend;
    match arm_blend_mode() { 0 => ArmBlend::OpenJk, 1 => ArmBlend::Smooth, _ => ArmBlend::Snap }
}
// Off = OpenJK: an animation that replaces a running blend drops the old pose,
// and the spine jumps when its Motion correction switches without a swing.
static JUMP_BLEND: AtomicBool = AtomicBool::new(true);
pub fn jump_blend_fix() -> bool { JUMP_BLEND.load(Ordering::Relaxed) }
pub fn set_jump_blend_fix(enabled: bool) { JUMP_BLEND.store(enabled, Ordering::Relaxed); }
// Diagnostic: log JK2 CG_G2PlayerAngles inputs/outputs every frame.
static JK2_ANGLE_DEBUG: AtomicBool = AtomicBool::new(false);
pub fn jk2_angle_debug() -> bool { JK2_ANGLE_DEBUG.load(Ordering::Relaxed) }
pub fn set_jk2_angle_debug(enabled: bool) { JK2_ANGLE_DEBUG.store(enabled, Ordering::Relaxed); }

/// Whether BG_G2ClientSpineAngles removes the Motion bolt's lean from the
/// spine this frame. It needs both the installed and the entity's (legs, torso)
/// animations to be split, so it turns on one frame after a swing starts.
pub(super) fn spine_corrected(installed: (i32, i32), entity: (i32, i32)) -> bool {
    installed.0 >= 0 && installed.1 >= 0
        && installed.0 != installed.1 && entity.0 != entity.1
}

const SPINE: [&str; 3] = ["lower_lumbar", "upper_lumbar", "thoracic"];
fn angle_delta(from: f32, to: f32) -> f32 {
    crate::cgame::signed_angle_delta(to, from)
}

#[derive(Clone, Default)]
pub(super) struct SpineTransition {
    previous: [Option<[f32; 3]>; 3],
    residual: [[f32; 3]; 3],
    started: i32,
    duration: i32,
    last_time: Option<i32>,
    mode: u8,
    corrected: bool,
    anims: [(i32, i32); 2],
}

impl SpineTransition {
    /// Record this frame's `spine_corrected`; true when it switched, which is
    /// the frame the spine angles jump.
    pub(super) fn correction_switched(&mut self, corrected: bool) -> bool {
        std::mem::replace(&mut self.corrected, corrected) != corrected
    }

    /// Whether the installed or the entity's (legs, torso) animations differ
    /// from last frame. BG_G2ClientSpineAngles decides from these two pairs
    /// (flips, special jumps, split legs/torso, ...) whether to correct the
    /// spine, so it can only switch on such a frame.
    pub(super) fn anims_changed(&mut self, installed: (i32, i32), entity: (i32, i32)) -> bool {
        std::mem::replace(&mut self.anims, [installed, entity]) != [installed, entity]
    }

    /// Candidate B carries only the procedural spine-angle discontinuity into
    /// the new animation's blend window. Aim and native angle state still
    /// advance normally; the residual reaches exactly zero at the blend end.
    pub(super) fn apply(&mut self, result: &mut PlayerAngleResult, time: i32,
        mode: u8, eligible: bool, boundary: bool, duration: i32) {
        if !eligible || self.mode != mode || self.last_time.is_some_and(|last|
            time < last || time.saturating_sub(last) > 250) {
            *self = Self { mode, corrected: self.corrected, anims: self.anims, ..Self::default() };
        }
        if !eligible { return; }
        let count = result.commands().len();
        if mode == 2 && boundary && self.last_time.is_some() {
            self.started = time;
            self.duration = duration.max(1);
            self.residual = [[0.0; 3]; 3];
            for command in &result.commands[..count] {
                if let Some(i) = SPINE.iter().position(|name| *name == command.bone_name()) {
                    if let Some(previous) = self.previous[i] {
                        self.residual[i] = std::array::from_fn(|axis|
                            angle_delta(previous[axis], command.angles[axis]));
                    }
                }
            }
        }
        let weight = if mode == 2 && self.duration > 0 {
            1.0 - (time.saturating_sub(self.started) as f32 / self.duration as f32).clamp(0.0, 1.0)
        } else { 0.0 };
        self.previous = [None; 3];
        for command in &mut result.commands[..count] {
            if let Some(i) = SPINE.iter().position(|name| *name == command.bone_name()) {
                for axis in 0..3 { command.angles[axis] += self.residual[i][axis] * weight; }
                self.previous[i] = Some(command.angles);
            }
        }
        self.last_time = Some(time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn result(angle: f32) -> PlayerAngleResult {
        let mut result = PlayerAngleResult::default();
        result.command_count = 1;
        result.commands[0].bone_name[..12].copy_from_slice(b"lower_lumbar");
        result.commands[0].angles = [0.0, angle, 0.0];
        result
    }
    #[test]
    fn fires_on_the_frame_the_spine_correction_switches() {
        let mut state = SpineTransition::default();
        // (installed, entity): the installed pair lags one frame.
        for (installed, entity, expected) in [
            ((1103,1103),(1103,1103),false),
            ((1103,1103),(1103,330),false), // swing starts, not corrected yet
            ((1103,330),(1103,330),true),
            ((1103,330),(1103,281),false),
            ((1103,281),(281,281),true),    // full body: correction drops at once
            ((281,281),(281,281),false),
        ] {
            assert_eq!(state.correction_switched(spine_corrected(installed, entity)), expected);
        }
        assert!(!spine_corrected((-1,-1),(851,330)));
    }
    #[test]
    fn preserves_start_and_reaches_native_angles_at_blend_end() {
        let mut state = SpineTransition::default();
        state.apply(&mut result(50.0), 1000, 2, true, false, 100);
        for (time, expected) in [(1001,50.0),(1051,25.0),(1101,0.0),(1102,0.0)] {
            let mut frame = result(0.0);
            state.apply(&mut frame, time, 2, true, time == 1001, 100);
            assert!((frame.commands[0].angles[1] - expected).abs() < 0.001);
        }
    }
    #[test]
    fn uses_source_time_and_keeps_new_aim_changes() {
        let mut state = SpineTransition::default();
        state.apply(&mut result(50.0), 1000, 2, true, false, 100);
        state.apply(&mut result(0.0), 1001, 2, true, true, 100);
        let mut frame = result(10.0);
        state.apply(&mut frame, 1051, 2, true, false, 100);
        assert_eq!(frame.commands[0].angles[1], 35.0);
        let mut repeated = result(10.0);
        state.apply(&mut repeated, 1051, 2, true, false, 100);
        assert_eq!(frame, repeated);
    }
    #[test]
    fn resets_on_rewind_gap_ineligible_and_mode_switch() {
        for (time, mode, eligible) in [(999,2,true),(1300,2,true),(1001,0,true),(1001,2,false)] {
            let mut state = SpineTransition::default();
            state.apply(&mut result(50.0), 1000, 2, true, false, 100);
            let mut frame = result(0.0);
            state.apply(&mut frame, time, mode, eligible, true, 100);
            assert_eq!(frame.commands[0].angles[1], 0.0);
        }
    }
    #[test]
    fn short_arc_and_interrupted_blends_stay_continuous() {
        let mut state = SpineTransition::default();
        state.apply(&mut result(179.0), 1000, 2, true, false, 100);
        let mut frame = result(-179.0);
        state.apply(&mut frame, 1001, 2, true, true, 100);
        assert_eq!(frame.commands[0].angles[1], -181.0);
        let mut next = result(0.0);
        state.apply(&mut next, 1002, 2, true, true, 100);
        assert_eq!(angle_delta(next.commands[0].angles[1], frame.commands[0].angles[1]), 0.0);
    }
}
