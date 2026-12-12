//! Jiggle cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

app_cvars! {
    APP_R_JIGGLEBREASTSTRENGTH {
        runtime: CvarDef::new(
                "r_jiggleBreastStrength",
                "",
                "0..2",
                "Chest-region soft-tissue displacement multiplier.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jigglebreaststrength(app)),
                |app, value| {
                    App::cvar_set_r_jigglebreaststrength(
                        app,
                        APP_R_JIGGLEBREASTSTRENGTH.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_jigglebreaststrength, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_breast_strength = v.clamp(0.0, 2.0);
                    }
                }),
                archive: Some((185, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_breast_strength)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jigglebreaststrength(&self) -> String {
                    format!("{:.3}", self.video.jiggle_breast_strength)
                }
                fn cvar_set_r_jigglebreaststrength(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_breast_strength = amount.clamp(0.0, 2.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_JIGGLEDAMPING {
        runtime: CvarDef::new(
                "r_jiggleDamping",
                "",
                "0..3",
                "Multiplier for KawaiiPhysics-style velocity damping.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jiggledamping(app)),
                |app, value| {
                    App::cvar_set_r_jiggledamping(app, APP_R_JIGGLEDAMPING.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_jiggledamping, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_damping = v.clamp(0.0, 3.0);
                    }
                }),
                archive: Some((188, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_damping)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jiggledamping(&self) -> String {
                    format!("{:.3}", self.video.jiggle_damping)
                }
                fn cvar_set_r_jiggledamping(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_damping = amount.clamp(0.0, 3.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_JIGGLEGLUTECOVERAGEHEIGHT {
        runtime: CvarDef::new(
                "r_jiggleGluteCoverageHeight",
                "",
                "0..1",
                "Deprecated normalized remesh control retained for config compatibility; use the explicit breast/glute remesh Z bounds.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jiggleglutecoverageheight(app)),
                |app, value| {
                    App::cvar_set_r_jiggleglutecoverageheight(
                        app,
                        APP_R_JIGGLEGLUTECOVERAGEHEIGHT.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_jiggleglutecoverageheight, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_glute_coverage_height = v.clamp(0.0, 1.0);
                    }
                }),
                archive: Some((418, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_glute_coverage_height)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jiggleglutecoverageheight(&self) -> String {
                    format!("{:.3}", self.video.jiggle_glute_coverage_height)
                }
                fn cvar_set_r_jiggleglutecoverageheight(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    let amount = value
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("{name}: expected a finite number"))?;
                    if !amount.is_finite() {
                        return Err(format!("{name}: expected a finite number"));
                    }
                    self.video.jiggle_glute_coverage_height = amount.clamp(0.0, 1.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_JIGGLEGLUTELIFT {
        runtime: CvarDef::new(
                "r_jiggleGluteLift",
                "",
                "-0.4..0.6",
                "Deprecated normalized glute trim retained for config compatibility; use r_jiggleGluteJiggleBottomZ/r_jiggleGluteJiggleTopZ.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jiggleglutelift(app)),
                |app, value| {
                    App::cvar_set_r_jiggleglutelift(
                        app,
                        APP_R_JIGGLEGLUTELIFT.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_jiggleglutelift, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_glute_lift = v.clamp(-0.4, 0.6);
                    }
                }),
                archive: Some((189, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_glute_lift)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jiggleglutelift(&self) -> String {
                    format!("{:.3}", self.video.jiggle_glute_lift)
                }
                fn cvar_set_r_jiggleglutelift(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_glute_lift = amount.clamp(-0.4, 0.6);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_JIGGLEGLUTESTRENGTH {
        runtime: CvarDef::new(
                "r_jiggleGluteStrength",
                "",
                "0..2",
                "Glute-region soft-tissue displacement multiplier.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jiggleglutestrength(app)),
                |app, value| {
                    App::cvar_set_r_jiggleglutestrength(
                        app,
                        APP_R_JIGGLEGLUTESTRENGTH.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_jiggleglutestrength, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_glute_strength = v.clamp(0.0, 2.0);
                    }
                }),
                archive: Some((186, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_glute_strength)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jiggleglutestrength(&self) -> String {
                    format!("{:.3}", self.video.jiggle_glute_strength)
                }
                fn cvar_set_r_jiggleglutestrength(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_glute_strength = amount.clamp(0.0, 2.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }







    APP_R_JIGGLEPHYSICS {
        runtime: CvarDef::new("r_jigglePhysics", "", "0|1|2|3", "Soft-tissue targets by reported player sex: 0 Off, 1 Female, 2 Male, 3 Both.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_r_jigglephysics(app)), |app, value| App::cvar_set_r_jigglephysics(app, APP_R_JIGGLEPHYSICS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_jigglephysics, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.jiggle_physics = VideoSettings::parse_jiggle_mode(value).unwrap_or(settings.jiggle_physics);
                }),
                archive: Some((213, |state| {
                    let settings = state.video;
                    settings.jiggle_physics.to_string()
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jigglephysics(&self) -> String {
                    self.video.jiggle_physics.to_string()
                }
                fn cvar_set_r_jigglephysics(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.jiggle_physics = VideoSettings::parse_jiggle_mode(value)
                        .ok_or_else(|| format!("{name}: expected 0 Off, 1 Female, 2 Male, or 3 Both"))?;
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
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


    APP_R_JIGGLESTIFFNESS {
        runtime: CvarDef::new(
                "r_jiggleStiffness",
                "",
                "0..3",
                "Multiplier for KawaiiPhysics-style pose stiffness.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jigglestiffness(app)),
                |app, value| {
                    App::cvar_set_r_jigglestiffness(
                        app,
                        APP_R_JIGGLESTIFFNESS.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_jigglestiffness, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_stiffness = v.clamp(0.0, 3.0);
                    }
                }),
                archive: Some((187, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_stiffness)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jigglestiffness(&self) -> String {
                    format!("{:.3}", self.video.jiggle_stiffness)
                }
                fn cvar_set_r_jigglestiffness(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_stiffness = amount.clamp(0.0, 3.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_JIGGLESTRENGTH {
        runtime: CvarDef::new(
                "r_jiggleStrength",
                "",
                "0..2",
                "Overall soft-tissue displacement multiplier.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_jigglestrength(app)),
                |app, value| {
                    App::cvar_set_r_jigglestrength(app, APP_R_JIGGLESTRENGTH.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_jigglestrength, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.parse::<f32>().ok().filter(|v| v.is_finite()) {
                        settings.jiggle_strength = v.clamp(0.0, 2.0);
                    }
                }),
                archive: Some((184, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.jiggle_strength)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_jigglestrength(&self) -> String {
                    format!("{:.3}", self.video.jiggle_strength)
                }
                fn cvar_set_r_jigglestrength(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let amount = Self::parse_cvar_finite(name, value)?;
                    self.video.jiggle_strength = amount.clamp(0.0, 2.0);
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
}
