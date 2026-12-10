//! Setup > Video > Surface interaction, natively: footprints, foliage wind
//! and grass (egui `egui_surface`).
use super::video::{act, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;

const GRASS: [&str; 4] = ["Off", "JKA sprites", "Godot grass", "Tesseract"];

fn grass_mode(v: &VideoSettings) -> usize {
    if v.grass { if v.grass_tesseract_style { 3 } else { 2 } } else { usize::from(v.surface_sprites) }
}

impl App {
    pub(super) fn surface_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        rows.section("Surface interaction");
        self.footprint_row(rows, &d);
        rows.cvar_switch("Foliage wind",
            "Plants sway in the weather wind. Tree leaves, plants and grass cards; applies immediately. Procedural Godot grass keeps its own wind animation.",
            "r_foliageWind", v.foliage_wind);
        rows.preset_key(R::FoliageWind);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                let sprites = k != 0;
                if sprites != app.video.surface_sprites {
                    app.set_cv("r_surfaceSprites", if sprites { "1" } else { "0" });
                }
                if k >= 2 {
                    app.set_cv("r_grassStyle", if k == 3 { "2" } else { "0" });
                }
                if (k >= 2) != app.video.grass {
                    app.environment_selected = u::ENV_ROW_GRASS;
                    app.change_environment_setting(1);
                }
            }),
            "Grass",
            "Ground vegetation the map marks with surfaceSprites. JKA sprites are the original flat cards; Godot grass promotes them to GPU-generated blades; Tesseract uses crossed textured tufts. Both react to wind, players and weapon impacts.",
            "r_grass", &GRASS, grass_mode(v));
        rows.reset_by(GRASS[grass_mode(&d)], VideoId::Reset(R::Environment(u::ENV_ROW_GRASS)));
        rows.pending_key("grass");
        if v.grass {
            rows.cvar_switch("Grass burning", "Explosion marks propagate, char and recover in both Godot and Tesseract grass. Visual only.", "r_grassBurning", v.grass_burning);
        }
        if v.grass && !self.applied_grass {
            rows.note("Grass needs Apply: this map was prepared without grass resources.", Tone::Warning);
        }
        ("Surface interaction".to_owned(), "Footprints and procedural ground detail.".to_owned())
    }
}
