//! The Profile character in the live world: on the menu map's authored
//! player spot (`MenuStage::player_feet`), or at the player's own position
//! in game. The character is still presented in the isolated preview's local
//! frame (camera, focus targets, anchors and studio lighting unchanged);
//! its finished surfaces and the camera are then moved to the world spot by
//! one rigid transform, and the normal world frame draws them.
use super::{App, Camera, FrontendPage};
use crate::renderer::{DynamicModelSurface, ModelGeometrySource};
use crate::scene::{jka_position, render_position};
use std::sync::Arc;

/// Entity origin and facing (JKA degrees) of the character in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct ProfileScene {
    pub feet: [f32; 3],
    pub yaw: f32,
}

fn rotate_z(angle: f32, p: [f32; 3]) -> [f32; 3] {
    let (s, c) = angle.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}

impl App {
    /// The world spot for the Profile character, when there is a world.
    pub(in crate::app) fn profile_scene_spot(&self) -> Option<ProfileScene> {
        if self.frontend_page == FrontendPage::RenderStudio && self.front_end {
            return None;
        }
        if self.front_end {
            let cinematic = self.frontend_cinematic?;
            cinematic.world_ready_at?;
            if let Some(stage) = cinematic.stage.filter(|stage| stage.player) {
                return Some(ProfileScene { feet: stage.player_feet, yaw: stage.player_yaw });
            }
            // No authored spot: stand a little ahead of the menu camera, on
            // its floor (menu cameras are standing view positions, the eye
            // 37 units above the entity origin), facing it.
            let (eye, yaw) = match cinematic.stage {
                Some(stage) => (stage.camera, stage.camera_yaw),
                None => (jka_position(self.camera.position.to_array()), self.camera.yaw.to_degrees()),
            };
            let (sin, cos) = yaw.to_radians().sin_cos();
            const AHEAD: f32 = 110.0;
            return Some(ProfileScene { feet: [eye[0] + cos * AHEAD, eye[1] + sin * AHEAD, eye[2] - 37.0], yaw: yaw + 180.0 });
        }
        let session = self.game_session.as_ref()?;
        let feet = jka_position(session.player_position?.to_array());
        // Face the way the player looks: the camera stands in front of them.
        let forward = jka_position(self.camera.forward().to_array());
        let yaw = if forward[0].abs() + forward[1].abs() > 1e-4 { forward[1].atan2(forward[0]).to_degrees() } else { 0.0 };
        Some(ProfileScene { feet, yaw })
    }

    /// Rotation about Z and translation (JKA) from the preview's local frame
    /// to the world. The local character origin (`88 * zoom` ahead of the
    /// local camera) lands on the spot; the default turntable yaw (180,
    /// facing the camera) becomes the spot's facing.
    fn profile_scene_xform(&self) -> Option<(f32, [f32; 3])> {
        let scene = self.profile_page.scene?;
        let alpha = (scene.yaw - 180.0).to_radians();
        let zoom = self.profile_preview_zoom.clamp(0.45, 2.5);
        let local = rotate_z(alpha, [88.0 * zoom, 0.0, -22.0]);
        Some((alpha, [scene.feet[0] - local[0], scene.feet[1] - local[1], scene.feet[2] - local[2]]))
    }

    /// A local-frame JKA point in the world.
    pub(in crate::app) fn profile_local_to_world(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        let (alpha, t) = self.profile_scene_xform()?;
        let r = rotate_z(alpha, p);
        Some([r[0] + t[0], r[1] + t[1], r[2] + t[2]])
    }

    /// A world JKA point (or, with `direction`, a vector) in the local frame.
    pub(in crate::app) fn profile_world_to_local(&self, p: [f32; 3], direction: bool) -> Option<[f32; 3]> {
        let (alpha, t) = self.profile_scene_xform()?;
        let q = if direction { p } else { [p[0] - t[0], p[1] - t[1], p[2] - t[2]] };
        Some(rotate_z(-alpha, q))
    }

    /// The world camera: the local preview camera moved to the spot, turned
    /// so the character sits in the middle of the Profile stage rather than
    /// behind the control card.
    pub(in crate::app) fn profile_world_camera(&self, local: Camera) -> Option<Camera> {
        let (alpha, _) = self.profile_scene_xform()?;
        let position = self.profile_local_to_world(jka_position(local.position.to_array()))?;
        let mut camera = local;
        camera.position = glam::Vec3::from_array(render_position(position));
        camera.yaw = local.yaw + alpha;
        if let Some(size) = self.window.as_ref().map(|w| w.inner_size()) {
            let stage = self.profile_page.stage_bounds();
            if stage[2] > 1.0 && stage[3] > 1.0 && size.width > 0 && size.height > 0 {
                let (w, h) = (size.width as f32, size.height as f32);
                // The isolated preview framed the character in the stage; the
                // window is taller, so step back by the same ratio.
                let zoom = self.profile_preview_zoom.clamp(0.45, 2.5);
                let back = 88.0 * zoom * (h / stage[3] - 1.0).max(0.0);
                camera.position -= camera.forward() * back;
                let projection = camera.projection_for_viewport(size.width, size.height, 1.0, 1000.0);
                let (scale_x, scale_y) = (projection.x_axis.x, projection.y_axis.y);
                let ndc_x = 2.0 * (stage[0] + stage[2] * 0.5) / w - 1.0;
                let ndc_y = 1.0 - 2.0 * (stage[1] + stage[3] * 0.5) / h;
                if scale_x > 0.0 && scale_y > 0.0 {
                    // Turning left (positive yaw) moves the subject right;
                    // looking up moves it down.
                    camera.yaw += (ndc_x / scale_x).atan();
                    camera.pitch -= (ndc_y / scale_y).atan();
                }
            }
        }
        Some(camera)
    }

    /// The view that sprites of the preview face, in its local frame: the real
    /// camera, also while Profile stands in the world.
    pub(in crate::app) fn profile_fx_view(&self) -> crate::fx::draw::FxView {
        let mut view = crate::fx::draw::FxView::from_camera(&self.asset_preview_camera());
        if self.frontend_page != FrontendPage::RenderStudio && self.profile_preview_active {
            if let Some(origin) = self.profile_world_to_local(view.origin, false) {
                view.origin = origin;
                view.axis = view.axis.map(|axis| self.profile_world_to_local(axis, true).unwrap_or(axis));
            }
        }
        view
    }

    /// Move freshly presented local-frame surfaces into the world.
    pub(in crate::app) fn transform_profile_draws(&self, draws: &mut [DynamicModelSurface]) {
        let Some((alpha, t)) = self.profile_scene_xform() else { return };
        let to_world = |p: [f32; 3], translate: bool| {
            let r = rotate_z(alpha, jka_position(p));
            render_position(if translate { [r[0] + t[0], r[1] + t[1], r[2] + t[2]] } else { r })
        };
        for surface in draws.iter_mut() {
            // Translated FX keep local vertices around `lighting_origin`.
            let translated = surface.geometry_source == ModelGeometrySource::TranslatedFx;
            if !surface.vertices.is_empty() {
                for vertex in Arc::make_mut(&mut surface.vertices).iter_mut() {
                    vertex.position = to_world(vertex.position, !translated);
                    vertex.normal = to_world(vertex.normal, false);
                }
            }
            // Saber blades and other sprites have no CPU vertices, only instances.
            if let Some(sprites) = surface.fx_gpu_sprites.as_mut() {
                let beam = sprites.saber;
                for sprite in Arc::make_mut(&mut sprites.instances).iter_mut() {
                    let turn = |v: &mut [f32; 4], translate: bool| {
                        let p = to_world([v[0], v[1], v[2]], translate);
                        v[..3].copy_from_slice(&p);
                    };
                    turn(&mut sprite.origin, true);
                    turn(&mut sprite.left, false);
                    // A saber beam keeps its radii here, not a direction.
                    if !beam { turn(&mut sprite.up, false); }
                }
            }
            if let Some(origin) = surface.lighting_origin.as_mut() {
                let r = rotate_z(alpha, *origin);
                *origin = [r[0] + t[0], r[1] + t[1], r[2] + t[2]];
            }
        }
    }
}
