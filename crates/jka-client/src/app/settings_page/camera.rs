//! Setup > Camera, natively. Rows carry literal label, help and cvar text
//! for the build-time Settings search index (`settings_search_codegen.rs`).
//! Slider ranges follow the in-game camera editor's clamps.
use super::{Id, Rows, Value};
use crate::app::App;
use crate::ui::kit::Tone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum CameraId {
    Adjust,
    ResetView,
    ThirdPerson,
    FirstPersonSaber,
    Range,
    Angle,
    VertOffset,
    HorzOffset,
    PitchOffset,
    CameraDamp,
    TargetDamp,
    Alpha,
    SpecialCam,
    Fov,
    Projection,
    ProjectionStrength,
    ZoomFov,
    DrawGun,
    GunX,
    GunY,
    GunZ,
    GunFov,
    GunFovAdjust,
    GunAlpha,
}

impl From<CameraId> for Id {
    fn from(id: CameraId) -> Self {
        Id::Camera(id)
    }
}

impl App {
    pub(super) fn camera_rows(&self, rows: &mut Rows) -> (String, String) {
        use CameraId::*;
        let in_game = !self.front_end && self.game_session.is_some();
        rows.section("Adjust in game");
        rows.buttons("Frame the shot with the mouse against the live game, then save it. Scroll to zoom, drag to move the camera, hold the right mouse button to aim it.", &[
            (Id::from(ResetView), "Reset camera", false),
            (Id::from(Adjust), "Adjust camera", true),
        ]);
        rows.button_enabled(1, in_game);
        if !in_game {
            rows.note("Adjusting is available once you are in a game or Solo Game.", Tone::Faint);
        }

        let tp = &self.third_person;
        rows.section("Third person");
        rows.switch(ThirdPerson, "Third person",
            "Show your player from behind. With First-person saber / melee on, turning this off keeps saber and melee in first person too; special forced-camera states stay separate.",
            "cg_thirdPerson", tp.enabled);
        rows.dropdown(FirstPersonSaber, "First-person saber / melee",
            "Stay in first person with saber and melee when Third person is off. The first two styles move the camera with your animated head; the steady one keeps the normal first-person camera.",
            "cg_fpls", &["Off", "Body, no head", "Saber only", "Saber only, steady camera"],
            self.fpls_mode.clamp(0, 3) as usize);
        rows.slider(Range, "Range",
            "Distance behind the player.",
            "cg_thirdPersonRange", tp.range, 20.0, 500.0, 1.0);
        rows.slider(Angle, "Orbit angle",
            "Yaw around the player, in degrees.",
            "cg_thirdPersonAngle", tp.angle, -180.0, 180.0, 1.0);
        rows.slider(VertOffset, "Vertical offset",
            "Camera target height above the player.",
            "cg_thirdPersonVertOffset", tp.vert_offset, -80.0, 200.0, 0.5);
        rows.slider(HorzOffset, "Horizontal offset",
            "Shift the camera left or right.",
            "cg_thirdPersonHorzOffset", tp.horz_offset, -200.0, 200.0, 0.5);
        rows.slider(PitchOffset, "Pitch offset",
            "Tilt the camera up or down, in degrees.",
            "cg_thirdPersonPitchOffset", tp.pitch_offset, -80.0, 60.0, 0.5);
        rows.slider(CameraDamp, "Camera damping",
            "How smoothly the camera position follows. OpenJK camera-position smoothing factor.",
            "cg_thirdPersonCameraDamp", tp.camera_damp, 0.0, 1.0, 0.01);
        rows.slider(TargetDamp, "Target damping",
            "How smoothly the camera aim follows. OpenJK camera-target smoothing factor.",
            "cg_thirdPersonTargetDamp", tp.target_damp, 0.0, 1.0, 0.01);
        rows.slider(Alpha, "Player alpha",
            "Third-person player opacity. Stock cvar, kept for the OpenJK player-rendering path.",
            "cg_thirdPersonAlpha", tp.alpha, 0.0, 1.0, 0.01);
        rows.switch(SpecialCam, "Special camera",
            "Action camera during saber special moves. Not implemented yet: this switch currently has no effect.",
            "cg_thirdPersonSpecialCam", tp.special_cam);

        rows.section("Field of view");
        rows.slider(Fov, "FOV",
            "Field of view while walking. Horizontal, on the 4:3 baseline.",
            "cg_fov", self.camera.cg_fov(), crate::camera::MIN_CG_FOV, crate::camera::MAX_CG_FOV, 0.5);
        rows.dropdown(Projection, "View projection",
            "Regular perspective or a single-camera wide-angle lens. Standard advanced screenshots inherit this; 360 panoramas use their own projection.",
            "r_viewProjection", &["Regular", "Panini", "Fisheye", "Equirectangular"], usize::from(self.video.view_projection.min(3)));
        if self.video.view_projection != 0 {
            rows.slider(ProjectionStrength, "Projection strength",
                "0 is regular perspective; 1 is the full selected projection. Raise FOV to compensate for cropping.",
                "r_viewProjectionStrength", self.video.view_projection_strength, 0.0, 1.0, 0.05);
        }
        rows.slider(ZoomFov, "Zoom FOV",
            "Field of view while the zoom bind is held.",
            "cg_zoomFov", self.japro_zoom_fov, 10.0, 90.0, 0.5);

        let gun = &self.view_weapon;
        rows.section("First-person weapon");
        rows.dropdown(DrawGun, "Draw gun",
            "Show and steady your first-person weapon. The levels are cumulative: no bob, then no landing dip, then no idle sway.",
            "cg_drawGun", &["Off", "Normal", "No bob", "No bob / landing", "No weapon movement"],
            usize::from(gun.draw_gun.min(4)));
        rows.slider(GunX, "Gun X",
            "Move the gun forward or back along the aim.",
            "cg_gunX", gun.gun_x, -20.0, 20.0, 0.25);
        rows.slider(GunY, "Gun Y",
            "Move the gun left or right.",
            "cg_gunY", gun.gun_y, -20.0, 20.0, 0.25);
        rows.slider(GunZ, "Gun Z",
            "Raise or lower the gun.",
            "cg_gunZ", gun.gun_z, -20.0, 20.0, 0.25);
        rows.slider(GunFov, "Gun FOV",
            "Separate field of view for the weapon. 0 follows FOV; the default is 80.",
            "cg_fovViewmodel", gun.fov_viewmodel, 0.0, 140.0, 0.5);
        rows.switch(GunFovAdjust, "Lower at high FOV",
            "Lower the gun when its FOV exceeds 90 degrees.",
            "cg_fovViewmodelAdjust", gun.fov_viewmodel_adjust);
        rows.slider(GunAlpha, "Gun alpha",
            "Weapon opacity. 0 and 1 are opaque; values between are translucent.",
            "cg_gunAlpha", gun.gun_alpha, 0.0, 1.0, 0.01);

        ("Camera".to_owned(), "Third-person camera, field of view and your first-person weapon.".to_owned())
    }

    pub(super) fn apply_camera_setting(&mut self, id: CameraId, value: Value) {
        use CameraId::*;
        let cvar = match id {
            ThirdPerson => "cg_thirdPerson",
            FirstPersonSaber => "cg_fpls",
            Range => "cg_thirdPersonRange",
            Angle => "cg_thirdPersonAngle",
            VertOffset => "cg_thirdPersonVertOffset",
            HorzOffset => "cg_thirdPersonHorzOffset",
            PitchOffset => "cg_thirdPersonPitchOffset",
            CameraDamp => "cg_thirdPersonCameraDamp",
            TargetDamp => "cg_thirdPersonTargetDamp",
            Alpha => "cg_thirdPersonAlpha",
            SpecialCam => "cg_thirdPersonSpecialCam",
            Fov => "cg_fov",
            Projection => "r_viewProjection",
            ProjectionStrength => "r_viewProjectionStrength",
            ZoomFov => "cg_zoomFov",
            DrawGun => "cg_drawGun",
            GunX => "cg_gunX",
            GunY => "cg_gunY",
            GunZ => "cg_gunZ",
            GunFov => "cg_fovViewmodel",
            GunFovAdjust => "cg_fovViewmodelAdjust",
            GunAlpha => "cg_gunAlpha",
            Adjust => {
                if !self.front_end && self.game_session.is_some() {
                    self.start_camera_edit();
                }
                return;
            }
            ResetView => {
                self.reset_camera_view();
                return;
            }
        };
        let text = match value {
            Value::Bool(on) => if on { "1" } else { "0" }.to_owned(),
            Value::Index(k) => k.to_string(),
            Value::Number(n) => format!("{}", (n * 1000.0).round() / 1000.0),
            Value::Color(_) | Value::Press => return,
        };
        let _ = self.set_console_cvar(cvar, &text);
    }
}
