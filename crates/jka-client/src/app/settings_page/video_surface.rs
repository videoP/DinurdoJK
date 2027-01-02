//! Setup > Video > Surface interaction, natively: grass. Footprints are on Environment quality.
use super::video::{act, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;

const GRASS: [&str; 6] = ["Off", "JKA sprites", "Godot grass", "Tesseract", "Fluid Ninja", "Hybrid"];

fn grass_mode(v: &VideoSettings) -> usize {
    if v.grass { match v.grass_style() { 1 => 5, 3 => 4, 2 => 3, _ => 2 } } else { usize::from(v.surface_sprites) }
}

impl App {
    pub(super) fn surface_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        rows.section("Surface interaction");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                let sprites = k != 0;
                if sprites != app.video.surface_sprites {
                    app.set_cv("r_surfaceSprites", if sprites { "1" } else { "0" });
                }
                if k >= 2 {
                    app.set_cv("r_grassStyle", match k { 5 => "1", 4 => "3", 3 => "2", _ => "0" });
                }
                if (k >= 2) != app.video.grass {
                    app.environment_selected = u::ENV_ROW_GRASS;
                    app.change_environment_setting(1);
                }
            }),
            "Grass",
            "Ground vegetation the map marks with surfaceSprites. JKA sprites are the original flat cards; Godot grass promotes them to GPU-generated blades; Tesseract uses crossed textured tufts; Fluid Ninja plants textured clumps that let light through, lean in a live wind simulation and lose blades to strong wind; Hybrid gives evenly spaced Godot blades the Fluid Ninja texture, shading and size. All of them react to wind, players and weapon impacts.",
            "r_grass", &GRASS, grass_mode(v));
        rows.reset_by(GRASS[grass_mode(&d)], VideoId::Reset(R::Environment(u::ENV_ROW_GRASS)));
        rows.pending_key("grass");
        if v.grass {
            rows.cvar_switch("Grass burning", "Rockets, thermal detonators, trip mines, det packs and the flechette's alternate fire set grass on fire. Visual only.", "r_grassBurning", v.grass_burning);
        }
        if v.grass && matches!(v.grass_style(), 1 | 3) {
            rows.cvar_slider("Grass quality", "Lower is faster: grass becomes simpler and sparser nearer to you. The range stays.",
                "r_grassQuality", f32::from(v.grass_quality), 0.0, f32::from(crate::grass::MAX_QUALITY), 1.0);
        }
        if v.grass && !self.applied_grass {
            rows.note("Grass needs Apply: this map was prepared without grass resources.", Tone::Warning);
        }

        ("Surface interaction".to_owned(), "Footprints and procedural ground detail.".to_owned())
    }
}
