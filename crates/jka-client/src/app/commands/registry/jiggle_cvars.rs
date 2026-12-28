//! Jiggle cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;
use crate::ui::settings::video::RemoteBodyCustomization;

app_cvars! {
    APP_R_JIGGLEPHYSICS {
        runtime: CvarDef::new(
            "r_jigglePhysics", "0", "0..63",
            "Jiggle by reported player sex, added up: 1 female breasts, 2 male breasts, 4 female glutes, 8 male glutes, 16 female stomach, 32 male stomach. 0 turns all jiggle off.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.jiggle_physics.to_string()),
            |app, value| App::set_jiggle_physics(app, APP_R_JIGGLEPHYSICS.entry.name, &value.to_string()),
        ).with_text_setter(App::set_jiggle_physics, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.jiggle_physics = VideoSettings::parse_jiggle_mask(value).unwrap_or(settings.jiggle_physics);
            }),
            archive: Some((213, |state| state.video.jiggle_physics.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_JIGGLEOTHERPLAYERS {
        runtime: CvarDef::new(
            "r_jiggleOtherPlayers", "1", "0|1|2",
            "Jiggle of other players: 0 Off, 1 Inherit your on/off choices at natural strength and firmness, 2 Inherit your strength and firmness too.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.jiggle_others.to_string()),
            |app, value| App::set_jiggle_others(app, APP_R_JIGGLEOTHERPLAYERS.entry.name, &value.to_string()),
        ).with_text_setter(App::set_jiggle_others, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(mode) = value.trim().parse::<u8>().ok().filter(|&mode| mode <= 2) {
                    settings.jiggle_others = mode;
                }
            }),
            archive: Some((10454, |state| state.video.jiggle_others.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_BODYOTHERPLAYERS {
        runtime: CvarDef::new(
            "r_bodyOtherPlayers", "1", "0|1|2",
            "Body customization of other players: 0 Off, 1 All except Height, 2 All.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.remote_body_customization as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!("validated cvar type") };
                app.video.remote_body_customization = RemoteBodyCustomization::from_cvar(value)
                    .expect("validated body customization mode");
                app.mark_config_dirty();
                app.publish_ui();
                Ok(())
            },
        ),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(mode) = value.trim().parse().ok().and_then(RemoteBodyCustomization::from_cvar) {
                    settings.remote_body_customization = mode;
                }
            }),
            archive: Some((10455, |state| (state.video.remote_body_customization as i32).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_CG_HAIRPHYSICS {
        runtime: CvarDef::new(
            "cg_hairPhysics", "", "0|1|2|3",
            "Procedural hair: 0 Off; 1 authored Source jigglebones; 2 authored + auto hair* springs on native GLMs; 3 authored + native hair* as remeshed CPU cloth (needs r_clothPhysics 1, r_clothSolver 0; else as 2).",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.hair_physics.to_string()),
            |app, value| App::cvar_set_cg_hairphysics(app, APP_CG_HAIRPHYSICS.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_cg_hairphysics, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(mode) = value.trim().parse::<u8>().ok().filter(|&mode| mode <= 3) {
                    settings.hair_physics = mode;
                }
            }),
            archive: Some((28100, |state| state.video.hair_physics.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_cg_hairphysics(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.trim().parse::<u8>()
                        .ok().filter(|&mode| mode <= 3)
                        .ok_or_else(|| format!("{name}: expected 0 Off, 1 Authored, 2 Authored + GLM Hair, or 3 Hair Cloth"))?;
                    if self.video.hair_physics != mode {
                        self.video.hair_physics = mode;
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_CG_HAIRSELFCOLLISION {
        runtime: CvarDef::new(
            "cg_hairSelfCollision", "", "0..1",
            "cg_hairPhysics 3 (CPU cloth hair): keep hair strands and layers from passing through each other, and through garment fabric when r_clothSelfCollision is also on.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.hair_self_collision)),
            |app, value| App::cvar_set_cg_hairselfcollision(app, APP_CG_HAIRSELFCOLLISION.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_cg_hairselfcollision, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.hair_self_collision =
                    parse_bool(value).unwrap_or(settings.hair_self_collision);
            }),
            archive: Some((28101, |state| format!("{}", u8::from(state.video.hair_self_collision)))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_cg_hairselfcollision(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.hair_self_collision = Self::parse_cvar_bool(name, value)?;
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
}

impl App {
    fn set_jiggle_others(&mut self, name: &str, value: &str) -> Result<(), String> {
        self.video.jiggle_others = value.trim().parse::<u8>().ok().filter(|&mode| mode <= 2)
            .ok_or_else(|| format!("{name}: expected 0 Off, 1 Inherit, or 2 Inherit (full)"))?;
        self.mark_config_dirty();
        self.publish_ui();
        Ok(())
    }

    fn set_jiggle_physics(&mut self, name: &str, value: &str) -> Result<(), String> {
        self.video.jiggle_physics = VideoSettings::parse_jiggle_mask(value)
            .ok_or_else(|| format!("{name}: expected 0..63"))?;
        self.mark_config_dirty();
        self.publish_ui();
        Ok(())
    }
}
