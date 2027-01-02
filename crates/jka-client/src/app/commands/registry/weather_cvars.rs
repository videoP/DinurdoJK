//! Weather cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;
use crate::tornado::TornadoQuality;

fn legacy_tornado(mode: i32) -> TornadoQuality {
    match mode {
        0 => TornadoQuality::OFF,
        1 => TornadoQuality::default(),
        _ => TornadoQuality::REALTIME,
    }
}

fn rain_bead_mode(value: &str) -> Option<u8> {
    match value.trim() {
        "2" => Some(2),
        other => parse_bool(other).map(u8::from),
    }
}

app_cvars! {
    APP_R_DRAWFOG {
        runtime: CvarDef::new("r_drawfog", "", "0|1|2|3", "Fog rendering: 0 off, 1 legacy (authored fog redrawn in post), 2 legacy (per-surface EXP2 fog, JKA default), 3 volumetric.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_r_drawfog(app)), |app, value| App::cvar_set_r_drawfog(app, APP_R_DRAWFOG.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_drawfog, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.fog_mode = FogMode::from_drawfog(value).unwrap_or(settings.fog_mode);
                }),
                archive: Some((54, |state| {
                    let settings = state.video;
                    format!("{}", settings.fog_mode.drawfog_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_drawfog(&self) -> String {
                    self.video.fog_mode.drawfog_value().to_string()
                }
                fn cvar_set_r_drawfog(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.fog_mode = FogMode::from_drawfog(value)
                            .ok_or_else(|| format!("{name}: expected 0|1|2|3"))?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_FOGSTRENGTH {
        runtime: CvarDef::new(
                "r_fogStrength",
                "",
                "-1..10",
                "Fog offset: 0 the map's fog, below 0 thins it (-1 removes it), above 0 adds fog on top. r_drawfog 0 draws none.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_fogstrength(app)),
                |app, value| {
                    App::cvar_set_r_fogstrength(app, APP_R_FOGSTRENGTH.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_fogstrength, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(strength) = value.parse::<f32>() {
                        if strength.is_finite() {
                            settings.fog_strength = strength.clamp(MIN_FOG_STRENGTH, MAX_FOG_STRENGTH);
                        }
                    }
                }),
                archive: Some((55, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.fog_strength)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_fogstrength(&self) -> String {
                    format!("{:.3}", self.video.fog_strength)
                }
                fn cvar_set_r_fogstrength(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let strength = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected a number"))?;
                        self.set_fog_strength(strength);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_FOGCOLORMODE {
        runtime: CvarDef::new("r_fogColorMode", "0", "0|1", "Fog color: 0 the map's, 1 custom r_fogColor. Setting r_fogColor selects custom.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.fog_color_custom)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.set_fog_color(value != 0, app.video.fog_color); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.fog_color_custom = parse_bool(value).unwrap_or(settings.fog_color_custom);
        }), archive: Some((55, |state| u8::from(state.video.fog_color_custom).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_FOGCOLOR {
        runtime: CvarDef::new("r_fogColor", "0.767 0.809 0.854", "R G B",
            "Custom fog color, as in a shader's fogparms. Replaces the color of all map fog; fog distances stay the map's.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.fog_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.set_fog_color(true, color); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.fog_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((55, |state| state.video.fog_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_GRASS {
        runtime: CvarDef::new(
                "r_grass",
                "",
                "0..1",
                "Procedural per-blade grass on surfaceSprites vegetation.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_grass(app)),
                |app, value| App::cvar_set_r_grass(app, APP_R_GRASS.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_grass, None)
            .with_restart_requirement(|app| app.video.grass && !app.applied_grass),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.grass = parse_bool(value).unwrap_or(settings.grass)
                }),
                archive: Some((92, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.grass))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_grass(&self) -> String {
                    bool_value(self.video.grass)
                }
                fn cvar_set_r_grass(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.grass = Self::parse_cvar_bool(name, value)?;
                        self.mark_config_dirty();
                        self.console_status = format!(
                            "PROCEDURAL GRASS: {} (PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART)",
                            if self.video.grass { "ON" } else { "OFF" }
                        );
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSSTYLE {
        runtime: CvarDef::new(
            "r_grassStyle",
            "",
            "0|1|2|3",
            "Promoted grass style: 0 Godot blades, 1 Hybrid (Godot blades with Fluid Ninja texture, shading and size, and its flying grass), 2 Tesseract crossed tufts, 3 Fluid Ninja clumps with interactive wind and flying grass. Updates live.",
            CvarType::String,
            CvarFlags::ARCHIVE,
            LatchScope::None,
            |app: &App| CvarValue::String(app.video.grass_style().to_string()),
            |app, value| App::cvar_set_r_grassstyle(app, APP_R_GRASSSTYLE.entry.name, &value.to_string()),
        )
        .with_text_setter(App::cvar_set_r_grassstyle, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.set_grass_style(value.trim().parse().unwrap_or(0));
            }),
            archive: Some((92, |state| state.video.grass_style().to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_grassstyle(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let style = match value.trim() {
                        "0" => 0,
                        "1" => 1,
                        "2" => 2,
                        "3" => 3,
                        _ => return Err(format!("{name}: expected 0|1|2|3")),
                    };
                    self.video.set_grass_style(style);
                    self.render_command(RenderCommand::SetGrassStyle(style));
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSQUALITY {
        runtime: CvarDef::new(
            "r_grassQuality",
            "",
            "0..4",
            "Fluid Ninja and Hybrid grass: how near the grass becomes simpler and sparser, for speed. 4 full distances; 3, 2, 1, 0 at 85, 70, 55 and 40 % of them. The range does not change. Updates live.",
            CvarType::String,
            CvarFlags::ARCHIVE,
            LatchScope::None,
            |app: &App| CvarValue::String(app.video.grass_quality.to_string()),
            |app, value| App::cvar_set_r_grassquality(app, APP_R_GRASSQUALITY.entry.name, &value.to_string()),
        )
        .with_text_setter(App::cvar_set_r_grassquality, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(quality) = App::parse_grass_quality(value) { settings.grass_quality = quality; }
            }),
            archive: Some((92, |state| state.video.grass_quality.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn parse_grass_quality(value: &str) -> Option<u8> {
                    let value = value.trim().parse::<f32>().ok().filter(|value| value.is_finite())?;
                    Some(value.round().clamp(0.0, f32::from(crate::grass::MAX_QUALITY)) as u8)
                }
                fn cvar_set_r_grassquality(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.grass_quality = Self::parse_grass_quality(value).ok_or_else(|| format!("{name}: expected 0..4"))?;
                    self.render_command(RenderCommand::SetGrassQuality(self.video.grass_quality));
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSBURNING {
        runtime: CvarDef::new(
            "r_grassBurning", "", "0..1",
            "Explosions of rockets, thermals, trip mines, det packs and the flechette's alt fire burn the grass. Presentation only.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.grass_burning)),
            |app, value| App::cvar_set_r_grassburning(app, APP_R_GRASSBURNING.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_grassburning, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.grass_burning = parse_bool(value).unwrap_or(settings.grass_burning)
            }),
            archive: Some((92, |state| bool_value(state.video.grass_burning))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_grassburning(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.grass_burning = Self::parse_cvar_bool(name, value)?;
                    self.render_command(RenderCommand::SetGrassBurning(self.video.grass_burning));
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSFRONTTOBACK {
        runtime: CvarDef::new(
                "r_grassFrontToBack",
                "",
                "0..1",
                "A/B front-to-back opaque grass ordering for early-Z (runtime diagnostic; not persisted).",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_grassfronttoback(app)),
                |app, value| {
                    App::cvar_set_r_grassfronttoback(
                        app,
                        APP_R_GRASSFRONTTOBACK.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_grassfronttoback, None),
        config: CvarBinding {
                default: Some(|state| {
                    bool_value(state.video.grass_front_to_back)
                 }),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_grassfronttoback(&self) -> String {
                    bool_value(self.video.grass_front_to_back)
                }
                fn cvar_set_r_grassfronttoback(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.grass_front_to_back = Self::parse_cvar_bool(name, value)?;
                        self.render_command(RenderCommand::SetGrassFrontToBack(
                            self.video.grass_front_to_back,
                        ));
                        println!(
                            "Grass A/B: front_to_back={}",
                            u8::from(self.video.grass_front_to_back)
                        );
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSMIDLOD {
        runtime: CvarDef::new(
                "r_grassMidLod",
                "",
                "0..1",
                "A/B 5-triangle middle grass blade LOD (runtime diagnostic; not persisted).",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_grassmidlod(app)),
                |app, value| {
                    App::cvar_set_r_grassmidlod(app, APP_R_GRASSMIDLOD.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_grassmidlod, None),
        config: CvarBinding {
                default: Some(|state| {
                    bool_value(state.video.grass_mid_lod)
                 }),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_grassmidlod(&self) -> String {
                    bool_value(self.video.grass_mid_lod)
                }
                fn cvar_set_r_grassmidlod(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.grass_mid_lod = Self::parse_cvar_bool(name, value)?;
                        self.render_command(RenderCommand::SetGrassMidLod(self.video.grass_mid_lod));
                        println!("Grass A/B: mid_lod={}", u8::from(self.video.grass_mid_lod));
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_GRASSPRECOMPUTE {
        runtime: CvarDef::new(
                "r_grassPrecompute",
                "",
                "0..1",
                "A/B grass root wind/clump compute prepass (runtime diagnostic; not persisted).",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_grassprecompute(app)),
                |app, value| {
                    App::cvar_set_r_grassprecompute(
                        app,
                        APP_R_GRASSPRECOMPUTE.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_grassprecompute, None),
        config: CvarBinding {
                default: Some(|state| {
                    bool_value(state.video.grass_precompute)
                 }),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_grassprecompute(&self) -> String {
                    bool_value(self.video.grass_precompute)
                }
                fn cvar_set_r_grassprecompute(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.grass_precompute = Self::parse_cvar_bool(name, value)?;
                        self.render_command(RenderCommand::SetGrassPrecompute(
                            self.video.grass_precompute,
                        ));
                        println!(
                            "Grass A/B: precompute={}",
                            u8::from(self.video.grass_precompute)
                        );
                    }
                    Ok(())
                }
            }
        ]
    }


    APP_R_RAINFASTPOST {
        runtime: CvarDef::new(
                "r_rainFastPost",
                "",
                "0..1",
                "A/B rain post optimization: omit rain's linear-depth/full spatial post requirement (runtime diagnostic; not persisted).",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainfastpost(app)),
                |app, value| App::cvar_set_r_rainfastpost(app, APP_R_RAINFASTPOST.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainfastpost, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_fast_post)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainfastpost(&self) -> String {
                    bool_value(self.video.rain_fast_post)
                }
                fn cvar_set_r_rainfastpost(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_fast_post = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: fast_post={}", u8::from(self.video.rain_fast_post));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINWATERFIELD {
        runtime: CvarDef::new(
                "r_rainWaterField",
                "",
                "0..1",
                "A/B rain water collision: one prebaked water-height texture load instead of per-drop promoted-water outline scans (runtime diagnostic; not persisted).",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainwaterfield(app)),
                |app, value| App::cvar_set_r_rainwaterfield(app, APP_R_RAINWATERFIELD.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainwaterfield, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_water_field)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainwaterfield(&self) -> String {
                    bool_value(self.video.rain_water_field)
                }
                fn cvar_set_r_rainwaterfield(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_water_field = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: water_field={}", u8::from(self.video.rain_water_field));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINFASTVERTEX {
        runtime: CvarDef::new(
                "r_rainFastVertex",
                "",
                "0..1",
                "Reject off-screen rain before computing the streak geometry.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainfastvertex(app)),
                |app, value| App::cvar_set_r_rainfastvertex(app, APP_R_RAINFASTVERTEX.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainfastvertex, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_fast_vertex)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainfastvertex(&self) -> String {
                    bool_value(self.video.rain_fast_vertex)
                }
                fn cvar_set_r_rainfastvertex(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_fast_vertex = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: fast_vertex={}", u8::from(self.video.rain_fast_vertex));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINLEANDEPTH {
        runtime: CvarDef::new(
                "r_rainLeanDepth",
                "",
                "0..1",
                "Rain depth optimization, on by default: when rain is the only linear-depth consumer, write only linear depth + hardware depth instead of motion/reflection MRTs. Dynamic models remain omitted unless r_rainLeanModels 1 is enabled.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainleandepth(app)),
                |app, value| App::cvar_set_r_rainleandepth(app, APP_R_RAINLEANDEPTH.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainleandepth, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_lean_depth)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainleandepth(&self) -> String {
                    bool_value(self.video.rain_lean_depth)
                }
                fn cvar_set_r_rainleandepth(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_lean_depth = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: lean_depth={}", u8::from(self.video.rain_lean_depth));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINSTATICDEPTH {
        runtime: CvarDef::new(
                "r_rainStaticDepth",
                "",
                "0..1",
                "A/B rain depth optimization: skip players/vehicles/dynamic models in a rain-only linear-depth prepass.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainstaticdepth(app)),
                |app, value| App::cvar_set_r_rainstaticdepth(app, APP_R_RAINSTATICDEPTH.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainstaticdepth, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_static_depth)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainstaticdepth(&self) -> String {
                    bool_value(self.video.rain_static_depth)
                }
                fn cvar_set_r_rainstaticdepth(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_static_depth = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: static_depth={}", u8::from(self.video.rain_static_depth));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINOPAQUEDEPTH {
        runtime: CvarDef::new(
                "r_rainOpaqueDepth",
                "",
                "0..1",
                "A/B rain depth optimization: skip alpha-tested BSP surfaces in a rain-only linear-depth prepass.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainopaquedepth(app)),
                |app, value| App::cvar_set_r_rainopaquedepth(app, APP_R_RAINOPAQUEDEPTH.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainopaquedepth, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_opaque_depth)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainopaquedepth(&self) -> String {
                    bool_value(self.video.rain_opaque_depth)
                }
                fn cvar_set_r_rainopaquedepth(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_opaque_depth = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: opaque_depth={}", u8::from(self.video.rain_opaque_depth));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINLEANMODELS {
        runtime: CvarDef::new(
                "r_rainLeanModels",
                "",
                "0..1",
                "A/B rain depth optimization: with r_rainLeanDepth 1, draw dynamic models into the lean R32 linear-depth target instead of omitting them.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainleanmodels(app)),
                |app, value| App::cvar_set_r_rainleanmodels(app, APP_R_RAINLEANMODELS.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainleanmodels, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_lean_models)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainleanmodels(&self) -> String {
                    bool_value(self.video.rain_lean_models)
                }
                fn cvar_set_r_rainleanmodels(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_lean_models = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: lean_models={}", u8::from(self.video.rain_lean_models));
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINLEANPOST {
        runtime: CvarDef::new(
                "r_rainLeanPost",
                "",
                "0..1",
                "A/B rain post optimization: when rain is the only spatial post effect, use the specialized rain-only fullscreen post shader.",
                CvarType::String,
                CvarFlags::NONE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainleanpost(app)),
                |app, value| App::cvar_set_r_rainleanpost(app, APP_R_RAINLEANPOST.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainleanpost, None),
        config: CvarBinding {
                default: Some(|state| bool_value(state.video.rain_lean_post)),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainleanpost(&self) -> String {
                    bool_value(self.video.rain_lean_post)
                }
                fn cvar_set_r_rainleanpost(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_lean_post = Self::parse_cvar_bool(name, value)?;
                    self.sync_rain_optimizations();
                    println!("Rain A/B: lean_post={}", u8::from(self.video.rain_lean_post));
                    Ok(())
                }
            }
        ]
    }

    APP_R_WE {
        runtime: CvarDef::new(
            "r_we", "map", "map|none|clear|lightrain|rain|acidrain|heavyrain|snow|spacedust|sand|fog|heavyrainfog|light_fog",
            "Archived weather type: map shows the map's authored weather, any other value overrides it. Also accepts legacy world-effect arguments such as wind and freeze.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::String(App::cvar_get_r_we(app)),
            |app, value| App::cvar_set_r_we(app, APP_R_WE.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_we, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(choice) = crate::world_effects::WeatherType::choice_from_config(value) {
                    settings.weather_type = choice;
                    settings.rain = choice.is_some_and(crate::world_effects::WeatherType::is_rain);
                }
            }),
            archive: Some((87, |state| crate::world_effects::WeatherType::choice_cvar_value(state.video.weather_type).to_owned())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_we(&self) -> String {
                    crate::world_effects::WeatherType::choice_cvar_value(self.video.weather_type).to_owned()
                }
                fn cvar_set_r_we(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let value = value.trim();
                    if let Some(choice) = crate::world_effects::WeatherType::choice_from_cvar(value) {
                        self.set_weather_choice(choice);
                        return Ok(());
                    }
                    // Keep retail r_we arguments available without archiving transient
                    // server/world-effect controls as the chosen weather type.
                    self.world_effects.apply(value).map_err(|error| format!("{name}: {error}"))?;
                    self.sync_post_effects();
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINGLASS {
        runtime: CvarDef::new(
                "r_rainGlass",
                "",
                "0..1",
                "Rain on the camera lens: refracted droplets and rivulets over the finished scene.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainglass(app)),
                |app, value| App::cvar_set_r_rainglass(app, APP_R_RAINGLASS.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_rainglass, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.rain_glass = parse_bool(value).unwrap_or(settings.rain_glass)
                }),
                archive: Some((416, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.rain_glass))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainglass(&self) -> String {
                    bool_value(self.video.rain_glass)
                }
                fn cvar_set_r_rainglass(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.rain_glass = Self::parse_cvar_bool(name, value)?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINSURFACEBEADS {
        runtime: CvarDef::new(
            "r_rainSurfaceBeads", "", "0..2",
            "Rain beads on exposed opaque walls. 0 off, 1 procedural, 2 tiled normal map. Glass is independent.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.rain_surface_beads.to_string()),
            |app, value| App::cvar_set_r_rainsurfacebeads(app, APP_R_RAINSURFACEBEADS.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_rainsurfacebeads, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.rain_surface_beads = rain_bead_mode(value).unwrap_or(settings.rain_surface_beads)
            }),
            archive: Some((418, |state| state.video.rain_surface_beads.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_rainsurfacebeads(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.set_rain_surface_beads(rain_bead_mode(value)
                        .ok_or_else(|| format!("{name}: expected 0, 1 or 2"))?);
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINSPLASH {
        runtime: CvarDef::new(
            "r_rainSplash", "1", "0|1",
            "Rain splash crowns and spray. Legacy splash styles 2 and 3 also enable them.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.rain_splash.to_string()),
            |app, value| App::cvar_set_r_rainsplash(app, APP_R_RAINSPLASH.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_rainsplash, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.rain_splash = value.trim().parse::<u8>().ok().filter(|v| *v <= 3).map(|v| v.min(1)).unwrap_or(settings.rain_splash)
            }),
            archive: Some((849, |state| state.video.rain_splash.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_rainsplash(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.trim().parse::<u8>().ok().filter(|v| *v <= 3)
                        .ok_or_else(|| format!("{name}: expected 0, 1, 2 or 3"))?;
                    self.set_rain_splash(mode);
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAINWATERRIPPLES {
        runtime: CvarDef::new(
            "r_rainWaterRipples", "1", "0..3",
            "Rain normals on map water, Lakes and Tidewater. 0 off, 1 capillary, 2 damped, 3 spring. Independent of spray and player wakes.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.rain_water_ripples.to_string()),
            |app, value| App::cvar_set_r_rainwaterripples(app, APP_R_RAINWATERRIPPLES.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_rainwaterripples, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.rain_water_ripples = value.trim().parse::<u8>().ok().filter(|v| *v <= 3).unwrap_or(settings.rain_water_ripples)
            }),
            archive: Some((850, |state| state.video.rain_water_ripples.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_rainwaterripples(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.trim().parse::<u8>().ok().filter(|v| *v <= 3)
                        .ok_or_else(|| format!("{name}: expected 0, 1, 2 or 3"))?;
                    self.set_rain_water_ripples(mode);
                    Ok(())
                }
            }
        ]
    }

    APP_R_SNOWDRIFT {
        runtime: CvarDef::new(
                "r_snowDrift",
                "",
                "0..2",
                "Where the ground fog and blowing snowdust of snow weather lie: 0 off, 1 on snow surfaces, 2 on any ground open to the sky while it snows.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowdrift(app)),
                |app, value| App::cvar_set_r_snowdrift(app, APP_R_SNOWDRIFT.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowdrift, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.snow_drift = value.trim().parse::<u8>().ok().filter(|v| *v <= 2).unwrap_or(settings.snow_drift)
                }),
                archive: Some((87, |state| state.video.snow_drift.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowdrift(&self) -> String {
                    self.video.snow_drift.to_string()
                }
                fn cvar_set_r_snowdrift(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_drift = value.trim().parse::<u8>().ok().filter(|v| *v <= 2)
                        .ok_or_else(|| format!("{name}: expected 0, 1 or 2"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_SNOWSLOPEDRIFT {
        runtime: CvarDef::new("r_snowSlopeDrift", "1", "0..2",
            "How strongly Fluid Ninja snow drifts downhill on slopes, on top of the wind: the marks in the snow ground. 0 is wind only, 1 is the UE Snow level's own slope push.",
            CvarType::Float { min: 0.0, max: crate::ui::SLOPE_DRIFT_MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.snow_slope_drift),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.snow_slope_drift = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_slope_drift = v.clamp(0.0, crate::ui::SLOPE_DRIFT_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_slope_drift))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_GROUNDFOGDENSITY {
        runtime: CvarDef::new("r_groundFogDensity", "1", "0..4",
            "Ground fog of snow and sand weather, a low layer that players push aside. 0 off, at 1 the ground still shows through seen from above.",
            CvarType::Float { min: 0.0, max: crate::ui::GROUND_FOG_MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.ground_fog),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.ground_fog = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.ground_fog = v.clamp(0.0, crate::ui::GROUND_FOG_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.ground_fog))), ..CvarBinding::NONE },
        implementations: []
    }


    APP_R_DUSTDENSITY {
        runtime: CvarDef::new("r_dustDensity", "1", "0..4",
            "How thick the blowing dust (smoke sprites) of snow and sand weather is. 0 is off, 1 is OpenJK's fog weather.",
            CvarType::Float { min: 0.0, max: crate::ui::SmokeDustLook::DENSITY_MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.smoke_dust.density),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.smoke_dust.density = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.smoke_dust.density = v.clamp(0.0, crate::ui::SmokeDustLook::DENSITY_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.smoke_dust.density))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWGROUND {
        runtime: CvarDef::new(
                "r_snowGround",
                "",
                "0..2",
                "While it snows, ground open to the sky turns into snow: 0 off, 1 the Fluid Ninja Snow composite, 2 wobble-fx snow: bare crystals and crust (both need the Ninja build).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowground(app)),
                |app, value| App::cvar_set_r_snowground(app, APP_R_SNOWGROUND.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowground, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.snow_ground = value.trim().parse::<u8>().ok().filter(|v| *v <= 2).unwrap_or(settings.snow_ground)
                }),
                archive: Some((87, |state| state.video.snow_ground.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowground(&self) -> String {
                    self.video.snow_ground.to_string()
                }
                fn cvar_set_r_snowground(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_ground = value.trim().parse::<u8>().ok().filter(|v| *v <= 2)
                        .ok_or_else(|| format!("{name}: expected 0, 1 or 2"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_DEEPSNOW {
        runtime: CvarDef::new("r_deepSnow", "1", "0|1",
            "Real snow depth on shaders with q3map_dinurdoSnowDepth <units>: the snow stands that high over the ground and bodies press tracks into it. Movement and collision keep the map's own ground. 0 draws the map as it was built. Reload the map to apply.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |_app| CvarValue::Bool(crate::scene::deep_snow::enabled()),
            |app, value| {
                let CvarValue::Bool(on) = value else { unreachable!() };
                crate::scene::deep_snow::set_enabled(on);
                app.push_console_line(format!("r_deepSnow {}: reload map to apply", u8::from(on)));
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|_settings, _, value, _| {
            if let Some(on) = parse_bool(value) { crate::scene::deep_snow::set_enabled(on); }
        }), archive: Some((87, |_state| u8::from(crate::scene::deep_snow::enabled()).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_DEEPSNOWMATERIAL {
        runtime: CvarDef::new("r_deepSnowMaterial", "1", "0..1",
            "Surface of snow with real depth (r_deepSnow): 0 the map's own texture, 1 Fluid Ninja's color and drifts with the wobble-fx crust, made ahead of time (r_snowGroundColor; needs the Ninja build). Applies live.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.deep_snow_material.into()),
            |app, value| {
                let CvarValue::Int(surface) = value else { unreachable!() };
                app.video.deep_snow_material = surface as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.deep_snow_material = value.trim().parse::<u8>().ok().filter(|v| *v <= 1).unwrap_or(settings.deep_snow_material);
        }), archive: Some((87, |state| state.video.deep_snow_material.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_DEEPSNOWDRIFTS {
        runtime: CvarDef::new("r_deepSnowDrifts", "1", "0..2",
            "Drifts the wind shaped in snow with real depth (r_deepSnow), lower where the snow is thinner. 0 lies flat, 1 as the wobble-fx snow. Reload the map to apply.",
            CvarType::Float { min: 0.0, max: crate::scene::deep_snow::Strength::MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app| CvarValue::Float(crate::scene::deep_snow::DRIFTS.get()),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                crate::scene::deep_snow::DRIFTS.set(value);
                app.push_console_line(format!("r_deepSnowDrifts {value}: reload map to apply"));
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|_settings, _, value, _| {
            if let Ok(value) = value.trim().parse::<f32>() { crate::scene::deep_snow::DRIFTS.set(value); }
        }), archive: Some((87, |_state| format!("{:.3}", crate::scene::deep_snow::DRIFTS.get()))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWGLOW {
        runtime: CvarDef::new("r_snowGlow", "1", "0..2",
            "How deep snow (r_deepSnow) and the snow of snowy weather (r_snowGround) pass light on: brighter toward the sun, and blue in deep tracks where only the sky reaches. 0 is off. Applies live.",
            CvarType::Float { min: 0.0, max: crate::scene::deep_snow::Strength::MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app| CvarValue::Float(crate::scene::deep_snow::GLOW.get()),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                crate::scene::deep_snow::GLOW.set(value);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|_settings, _, value, _| {
            if let Ok(value) = value.trim().parse::<f32>() { crate::scene::deep_snow::GLOW.set(value); }
        }), archive: Some((87, |_state| format!("{:.3}", crate::scene::deep_snow::GLOW.get()))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWGLINTS {
        runtime: CvarDef::new("r_snowGlints", "1", "0..2",
            "Crystals that flash in the sun on deep snow (r_deepSnow) and the snow of snowy weather (r_snowGround). 0 is off. Applies live.",
            CvarType::Float { min: 0.0, max: crate::scene::deep_snow::Strength::MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |_app| CvarValue::Float(crate::scene::deep_snow::GLINTS.get()),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                crate::scene::deep_snow::GLINTS.set(value);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|_settings, _, value, _| {
            if let Ok(value) = value.trim().parse::<f32>() { crate::scene::deep_snow::GLINTS.set(value); }
        }), archive: Some((87, |_state| format!("{:.3}", crate::scene::deep_snow::GLINTS.get()))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWWEATHERLIGHT {
        runtime: CvarDef::new(
                "r_snowWeatherLight",
                "",
                "0..1",
                "Map light while it snows: 0 as the map has it, 1 weather light: the light takes the sky color where the sky reaches (r_snowSkyContribution), and the sun dims with the snow amount (r_snowFlakeDensity). Relighting adds its own sun on top.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowweatherlight(app)),
                |app, value| App::cvar_set_r_snowweatherlight(app, APP_R_SNOWWEATHERLIGHT.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowweatherlight, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(v) = value.trim().parse::<u8>() {
                        settings.snow_weather_light = v.min(1);
                    }
                }),
                archive: Some((87, |state| state.video.snow_weather_light.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowweatherlight(&self) -> String {
                    self.video.snow_weather_light.to_string()
                }
                fn cvar_set_r_snowweatherlight(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_weather_light = value.trim().parse::<u8>().ok()
                        .ok_or_else(|| format!("{name}: expected 0 or 1"))?.min(1);
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_SNOWSKYCONTRIBUTION {
        runtime: CvarDef::new("r_snowSkyContribution", "1", "0..1",
            "How far the snow Weather light follows the sky light each surface receives: 0 tints the whole map alike, 1 leaves rooms the sky does not reach as the map lights them. Traced once per map in the background and cached on disk; vertex-lit surfaces and models use the roof cover above them.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.snow_sky_contribution)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..1".to_owned())?;
                app.video.snow_sky_contribution = v.clamp(0.0, 1.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_sky_contribution = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_sky_contribution))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWMELT {
        runtime: CvarDef::new(
                "r_snowMelt",
                "",
                "0..2",
                "Heat melts the snow ground near lava, light-emitting surfaces, small glowing lights and lit lightsabers; what a saber melted fills in again within three minutes: 0 off (also brings the snow back), 1 clear the snow, 2 clear it and leave a raised rim, slush and meltwater.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowmelt(app)),
                |app, value| App::cvar_set_r_snowmelt(app, APP_R_SNOWMELT.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowmelt, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(v) = value.trim().parse::<u8>().ok().filter(|v| *v <= 2) {
                        settings.snow_melt = v;
                    }
                }),
                archive: Some((87, |state| state.video.snow_melt.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowmelt(&self) -> String {
                    self.video.snow_melt.to_string()
                }
                fn cvar_set_r_snowmelt(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_melt = value.trim().parse::<u8>().ok().filter(|v| *v <= 2)
                        .ok_or_else(|| format!("{name}: expected 0, 1 or 2"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_SNOWGROUNDCOLOR {
        runtime: CvarDef::new("r_snowGroundColor", "0.62 0.66 0.72", "R G B",
            "Snow ground and snowflake color (linear RGB of undisturbed snow). Trails and thin snow keep the Fluid Ninja density shading relative to it. The UE snow color is 0.330 0.579 0.708.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.snow_ground_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.snow_ground_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.snow_ground_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.snow_ground_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWCLOUDCOLOR {
        runtime: CvarDef::new("r_snowCloudColor", "0.86 0.92 1.0", "R G B",
            "Color of the blowing snowdust and ground fog (linear RGB). Replaces the materials' hue and keeps their brightness; white is neutral. The UE cyan is 0.728 1 1.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.snow_cloud_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.snow_cloud_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.snow_cloud_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.snow_cloud_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_ACIDRAINCOLOR {
        runtime: CvarDef::new("r_acidRainColor", "0.45 0.85 0.12", "R G B",
            "Color of acid rain: its drops and splashes, the fumes, and the water on the lens. The retail drop color is 0.34 0.7 0.34.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.acid_rain_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.acid_rain_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.acid_rain_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.acid_rain_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_RAINWEATHERLIGHT {
        runtime: CvarDef::new("r_rainWeatherLight", "1", "0|1", "Rain clouds dim the map's sun with the rain amount and turn its sky and sky light grey, slightly green in acid rain (r_acidRainColor). Rooms the sky does not reach keep the map's light. 0 keeps the map's light and sky.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.rain_weather_light)),
            |app, value| {
                app.video.rain_weather_light = App::parse_cvar_bool("r_rainWeatherLight", &value.to_string())?;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.rain_weather_light = parse_bool(value).unwrap_or(settings.rain_weather_light);
        }), archive: Some((87, |state| u8::from(state.video.rain_weather_light).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_RAINLIGHTGRID {
        runtime: CvarDef::new("r_rainLightGrid", "1", "0|1", "Drops and splashes take the map's light around them: bright under lamps, dark in the dark. 0 lights all rain alike.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.rain_light_grid)),
            |app, value| {
                app.video.rain_light_grid = App::parse_cvar_bool("r_rainLightGrid", &value.to_string())?;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.rain_light_grid = parse_bool(value).unwrap_or(settings.rain_light_grid);
        }), archive: Some((87, |state| u8::from(state.video.rain_light_grid).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_RAINSTREAKS {
        runtime: CvarDef::new("r_rainStreaks", "1", "0..2", "Length of the reflection streaks on wet ground. 0 off. Needs r_reflectionQuality medium or higher and r_puddleQuality high.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.rain_streaks),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.rain_streaks = value.clamp(0.0, 2.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.rain_streaks = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.rain_streaks))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_RAINFOG {
        runtime: CvarDef::new("r_rainFog", "1", "0..4", "In light, regular or heavy rain, replace map fog with outdoor volumetric fog. 0 keeps the map's fog, higher is thicker. r_drawfog and r_fogStrength are not used.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.rain_fog),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.rain_fog = value.clamp(0.0, 4.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.rain_fog = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.rain_fog))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_ACIDRAINFOG {
        runtime: CvarDef::new("r_acidRainFog", "0", "0..4", "In acid rain, replace map fog with volumetric fog in the acid color. 0 keeps the map's fog, higher is thicker. r_drawfog and r_fogStrength are not used.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.acid_rain_fog),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.acid_rain_fog = value.clamp(0.0, 4.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.acid_rain_fog = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.acid_rain_fog))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_ACIDRAINFUMES {
        runtime: CvarDef::new("r_acidRainFumes", "1", "0|1", "Blowing fumes in the acid color (smoke sprites) while acid rain falls.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.acid_rain_fumes)),
            |app, value| {
                app.video.acid_rain_fumes = App::parse_cvar_bool("r_acidRainFumes", &value.to_string())?;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.acid_rain_fumes = parse_bool(value).unwrap_or(settings.acid_rain_fumes);
        }), archive: Some((87, |state| u8::from(state.video.acid_rain_fumes).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_TORNADOQUALITY {
        runtime: CvarDef::new("r_tornadoQuality", "0.4", "0..1",
            "Tornado quality. 0 off, 0.2/0.4/0.6/0.8 bake at 2/4/8/16 Hz, 1 raymarches every frame. Server wind and sound stay active when off.",
            CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_quality.value()),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.tornado_quality = TornadoQuality::from_value(value);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) {
                settings.tornado_quality = TornadoQuality::from_value(v);
            }
        }), archive: Some((87, |state| state.video.tornado_quality.value().to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADO {
        runtime: CvarDef::new("r_tornado", "1", "0..2", "Legacy tornado mode. 0 off, 1 fast (4 Hz), 2 realtime. Use r_tornadoQuality for other bake rates.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(match app.video.tornado_quality {
                TornadoQuality::OFF => 0, TornadoQuality::REALTIME => 2, _ => 1,
            }),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.tornado_quality = legacy_tornado(value);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.tornado_quality = legacy_tornado(i32::from(v)); }
        }), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOWIDTH {
        runtime: CvarDef::new("r_tornadoWidth", "1", "0.25..3", "The tornado's shape: width of the whole column.",
            CvarType::Float { min: 0.25, max: 3.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.width),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.width = value.clamp(0.25, 3.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.width = v.clamp(0.25, 3.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.width))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOHEIGHT {
        runtime: CvarDef::new("r_tornadoHeight", "1", "0.5..2.5", "The tornado's shape: height of its cloud above the foot.",
            CvarType::Float { min: 0.5, max: 2.5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.height),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.height = value.clamp(0.5, 2.5);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.height = v.clamp(0.5, 2.5); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.height))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOTAPER {
        runtime: CvarDef::new("r_tornadoTaper", "0.75", "0..1", "The tornado's shape: how much narrower the foot is than the top.",
            CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.taper),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.taper = value.clamp(0.0, 1.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.taper = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.taper))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOFLARE {
        runtime: CvarDef::new("r_tornadoFlare", "1", "0..3", "The tornado's shape: how far it opens where it meets the cloud.",
            CvarType::Float { min: 0.0, max: 3.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.flare),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.flare = value.clamp(0.0, 3.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.flare = v.clamp(0.0, 3.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.flare))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOFADE {
        runtime: CvarDef::new("r_tornadoFade", "0.5", "0..1", "The tornado's shape: how gradually its cloud ends in the sky.",
            CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.fade),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.fade = value.clamp(0.0, 1.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.fade = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.fade))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOCLOUD {
        runtime: CvarDef::new("r_tornadoCloud", "1", "0.25..2.5", "The tornado's shape: spread of the turning cloud around its top.",
            CvarType::Float { min: 0.25, max: 2.5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.cloud),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.cloud = value.clamp(0.25, 2.5);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.cloud = v.clamp(0.25, 2.5); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.cloud))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOBEND {
        runtime: CvarDef::new("r_tornadoBend", "1", "0..4", "The tornado's shape: how far it winds from side to side.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.bend),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.bend = value.clamp(0.0, 4.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.bend = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.bend))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOBENDLENGTH {
        runtime: CvarDef::new("r_tornadoBendLength", "1", "0.4..2.5", "The tornado's shape: how long those bends are.",
            CvarType::Float { min: 0.4, max: 2.5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.bend_length),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.bend_length = value.clamp(0.4, 2.5);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.bend_length = v.clamp(0.4, 2.5); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.bend_length))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOWANDER {
        runtime: CvarDef::new("r_tornadoWander", "1", "0..3", "The tornado's shape: how far its top drifts about.",
            CvarType::Float { min: 0.0, max: 3.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.wander),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.wander = value.clamp(0.0, 3.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.wander = v.clamp(0.0, 3.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.wander))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOBULGE {
        runtime: CvarDef::new("r_tornadoBulge", "1", "0..3", "The tornado's shape: bulges that travel up it.",
            CvarType::Float { min: 0.0, max: 3.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.bulge),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.bulge = value.clamp(0.0, 3.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.bulge = v.clamp(0.0, 3.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.bulge))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADODUST {
        runtime: CvarDef::new("r_tornadoDust", "1", "0..2", "The tornado's shape: dust or spray around its foot.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.dust),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.dust = value.clamp(0.0, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.dust = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.dust))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOSMOKE {
        runtime: CvarDef::new("r_tornadoSmoke", "1", "0..2", "Smoke that whirls over the ground into the tornado's foot, on land. 0 is off.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.smoke),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.smoke = value.clamp(0.0, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.smoke = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.smoke))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOSMOKEWIDTH {
        runtime: CvarDef::new("r_tornadoSmokeWidth", "1", "0.25..2", "How far the smoke at the tornado's foot, and the debris over it, reach out.",
            CvarType::Float { min: 0.25, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.smoke_width),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.smoke_width = value.clamp(0.25, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.smoke_width = v.clamp(0.25, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.smoke_width))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOSMOKEHEIGHT {
        runtime: CvarDef::new("r_tornadoSmokeHeight", "1", "0.25..2", "How high the smoke at the tornado's foot climbs the column.",
            CvarType::Float { min: 0.25, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.smoke_height),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.smoke_height = value.clamp(0.25, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.smoke_height = v.clamp(0.25, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.smoke_height))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADODEBRIS {
        runtime: CvarDef::new("r_tornadoDebris", "1", "0..2", "Pieces the tornado carries round its foot, on land. 0 is off.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.debris),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.debris = value.clamp(0.0, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.debris = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.debris))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_TORNADOSPEED {
        runtime: CvarDef::new("r_tornadoSpeed", "1", "0.25..2", "The tornado's shape: how fast it turns and moves.",
            CvarType::Float { min: 0.25, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.tornado_look.speed),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.tornado_look.speed = value.clamp(0.25, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.tornado_look.speed = v.clamp(0.25, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.tornado_look.speed))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_THUNDERSTORM {
        runtime: CvarDef::new("r_thunderstorm", "0", "0|1", "Lightning and thunder while any rain falls.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.thunderstorm)),
            |app, value| {
                app.video.thunderstorm = App::parse_cvar_bool("r_thunderstorm", &value.to_string())?;
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.thunderstorm = parse_bool(value).unwrap_or(settings.thunderstorm);
        }), archive: Some((87, |state| u8::from(state.video.thunderstorm).to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_VEHICLEVORTICES {
        runtime: CvarDef::new("r_vehicleVortices", "1", "0..2", "Condensation trails off the wingtips of flying vehicles in turns and pull-ups, strongest in tight ones. The value is how moist the air is: higher makes them thicker and longer. 0 off, no cost. Shitter and Minimal set 0, the other presets 1. Applies live.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.vehicle_vortices),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.vehicle_vortices = value.clamp(0.0, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.vehicle_vortices = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.vehicle_vortices))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_VEHICLEVORTEXSMOKE {
        runtime: CvarDef::new("r_vehicleVortexSmoke", "1", "0/1", "Look of the r_vehicleVortices trails: 0 is thin lines, 1 is smoke that Fluid Ninja simulates behind the three nearest vehicles. Without Fluid Ninja in the build it is always lines. Shitter and Minimal set 0, the other presets 1. Applies live.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.vehicle_vortex_smoke),
            |app, value| {
                app.video.vehicle_vortex_smoke = App::parse_cvar_bool("r_vehicleVortexSmoke", &value.to_string())?;
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.vehicle_vortex_smoke = parse_bool(value).unwrap_or(settings.vehicle_vortex_smoke);
        }), archive: Some((87, |state| u8::from(state.video.vehicle_vortex_smoke).to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_VEHICLEWINGVAPOR {
        runtime: CvarDef::new("r_vehicleWingVapor", "0", "0/1", "Vapor over the wings of the six nearest flying vehicles in hard turns, thicker in harder ones. Only on models with flat wings, such as the X-wing and Z-95. Works without r_vehicleVortices. 0 off, no cost. Applies live.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.vehicle_wing_vapor),
            |app, value| {
                app.video.vehicle_wing_vapor = App::parse_cvar_bool("r_vehicleWingVapor", &value.to_string())?;
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.vehicle_wing_vapor = parse_bool(value).unwrap_or(settings.vehicle_wing_vapor);
        }), archive: Some((87, |state| u8::from(state.video.vehicle_wing_vapor).to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_LIGHTNINGRATE {
        runtime: CvarDef::new("r_lightningRate", "1", "0..4", "How often r_thunderstorm strikes. 1 is about every 3.5 seconds, 2 twice as often.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.lightning_rate),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.lightning_rate = value.clamp(0.0, 4.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.lightning_rate = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.lightning_rate))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_LIGHTNINGDISTANCE {
        runtime: CvarDef::new("r_lightningDistance", "0.35", "0.1..1", "How far off r_thunderstorm strikes. 0.35 is about 1 to 5 km, 1 is 2.5 to 14 km. Thunder follows at the speed of sound.",
            CvarType::Float { min: 0.1, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.lightning_distance),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.lightning_distance = value.clamp(0.1, 1.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.lightning_distance = v.clamp(0.1, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.lightning_distance))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_LIGHTNINGFLASH {
        runtime: CvarDef::new("r_lightningFlash", "1", "0..2", "Brightness of the light r_thunderstorm throws on the map and the clouds. 0 leaves only the bolts.",
            CvarType::Float { min: 0.0, max: 2.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.lightning_flash),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.lightning_flash = value.clamp(0.0, 2.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.lightning_flash = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.lightning_flash))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_S_THUNDERVOLUME {
        runtime: CvarDef::new("s_thunderVolume", "1", "0..1", "Level of the thunder of r_thunderstorm, scaled by s_volume. 0 silences it.",
            CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.thunder_volume),
            |app, value| {
                let value = value.to_string().parse::<f32>().map_err(|_| "Expected a number".to_owned())?;
                if !value.is_finite() { return Err("Expected a number".into()); }
                app.video.thunder_volume = value.clamp(0.0, 1.0);
                app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.thunder_volume = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.thunder_volume))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWLIGHTSTRENGTH {
        runtime: CvarDef::new("r_snowLightStrength", "1", "0..1",
            "How far JKA snow weather shifts the sun and sky toward r_snowSunColor, r_snowSunScale and r_snowSkyColor. Snow ground, flakes and snow clouds use the shifted light; with relighting on, the map does too (Baked recomposes once when snow starts or stops). 0 keeps the scene light.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.snow_light_strength)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..1".to_owned())?;
                app.video.snow_light_strength = v.clamp(0.0, 1.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_light_strength = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_light_strength))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWSUNCOLOR {
        runtime: CvarDef::new("r_snowSunColor", "0.597 0.799 1.0", "R G B",
            "Sun color while it snows (linear RGB), blended in by r_snowLightStrength. Default: the UE Snow level's sun, 203/231/255.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.snow_sun_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.snow_sun_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.snow_sun_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.snow_sun_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWSUNSCALE {
        runtime: CvarDef::new("r_snowSunScale", "1", "0..2",
            "Sun intensity multiplier while it snows, blended in by r_snowLightStrength.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.snow_sun_scale)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..2".to_owned())?;
                app.video.snow_sun_scale = v.clamp(0.0, 2.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_sun_scale = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_sun_scale))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWSKYCOLOR {
        runtime: CvarDef::new("r_snowSkyColor", "0.5 0.75 1.0", "R G B",
            "Sky light color while it snows (linear RGB), blended in by r_snowLightStrength. It keeps the sky light's brightness.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.snow_sky_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.snow_sky_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.snow_sky_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.snow_sky_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWFLAKEDENSITY {
        runtime: CvarDef::new("r_snowFlakeDensity", "1", "0..50",
            "Falling snowflake amount for JKA snow weather (1 = the Fluid Ninja blizzard's 50000 flakes per second). With r_snowWeatherLight 1 also how much sunlight the weather takes: none at 0, half at 1, about nine tenths at 50. Does not change the snow ground or clouds.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.snow_flake_density)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..50".to_owned())?;
                app.video.snow_flake_density = v.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_flake_density = v.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_flake_density))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWFLAKEBATCH {
        runtime: CvarDef::new("r_snowFlakeBatch", "1", "1..16",
            "Blizzard optimization: simulate one flake and draw this many clustered around it (1 = simulate every flake).",
            CvarType::Int { min: 1, max: 16 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.snow_flake_batch as _),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.snow_flake_batch = value.clamp(1, 16) as u32;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u32>() { settings.snow_flake_batch = v.clamp(1, 16); }
        }), archive: Some((87, |state| state.video.snow_flake_batch.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWFOG {
        runtime: CvarDef::new("r_snowFog", "1", "0..4", "While it snows, replace map fog with volumetric fog in the snow color. 0 keeps the map's fog, higher is thicker. Thickness also follows r_snowFlakeDensity; r_drawfog and r_fogStrength are not used.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.snow_fog),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.snow_fog = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.snow_fog = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.snow_fog))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDGROUND {
        runtime: CvarDef::new("r_sandGround", "1", "0..1",
            "In sand weather, ground open to the sky becomes the Fluid Ninja Sand composite (needs the Ninja build).",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.sand.ground)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.ground = value != 0;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.ground = v != 0; }
        }), archive: Some((87, |state| u8::from(state.video.sand.ground).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDWEATHERLIGHT {
        runtime: CvarDef::new("r_sandWeatherLight", "1", "0..1",
            "Map light in sand weather: 0 as the map has it, 1 weather light: the light takes the sky color where the sky reaches (r_sandSkyContribution), and the sun dims with the sand amount (r_sandDensity). Relighting adds its own sun on top.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.sand.weather_light as _),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.weather_light = value.clamp(0, 1) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.weather_light = v.min(1); }
        }), archive: Some((87, |state| state.video.sand.weather_light.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSKYCONTRIBUTION {
        runtime: CvarDef::new("r_sandSkyContribution", "1", "0..1",
            "How far the sand Weather light follows the sky light each surface receives: 0 tints the whole map alike, 1 leaves rooms the sky does not reach as the map lights them. Traced once per map in the background and cached on disk; vertex-lit surfaces and models use the roof cover above them.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.sand.sky_contribution)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..1".to_owned())?;
                app.video.sand.sky_contribution = v.clamp(0.0, 1.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.sky_contribution = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.sky_contribution))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDCOLOR {
        runtime: CvarDef::new("r_sandColor", "0.460 0.253 0.127", "R G B",
            "Sand color (linear RGB): the undisturbed ground, ground fog, dust and sand fog. Trails keep the Fluid Ninja density shading relative to it. Default: the UE sand color.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.sand.color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.sand.color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.sand.color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.sand.color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSLOPEDRIFT {
        runtime: CvarDef::new("r_sandSlopeDrift", "1", "0..2",
            "How strongly Fluid Ninja sand drifts downhill on slopes, on top of the wind: the marks in the sand ground. 0 is wind only, 1 is the UE Snow level's slope push scaled to the sand's slower wind.",
            CvarType::Float { min: 0.0, max: crate::ui::SLOPE_DRIFT_MAX }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.sand.slope_drift),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.sand.slope_drift = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.slope_drift = v.clamp(0.0, crate::ui::SLOPE_DRIFT_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.slope_drift))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDFOG {
        runtime: CvarDef::new("r_sandFog", "1", "0..4", "In sand weather, replace map fog with volumetric fog in the sand color. 0 keeps the map's fog, higher is thicker. Thickness also follows r_sandDensity; r_drawfog and r_fogStrength are not used.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.sand.fog),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.sand.fog = value;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.fog = v.clamp(0.0, 4.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.fog))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDDENSITY {
        runtime: CvarDef::new("r_sandDensity", "1", "0..50",
            "Blowing sand particle amount (1 = the Fluid Ninja sandstorm's 30000 particles per second). With r_sandWeatherLight 1 also how much sunlight the weather takes: none at 0, half at 1, about nine tenths at 50. Does not change the sand ground or clouds.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.sand.density)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..50".to_owned())?;
                app.video.sand.density = v.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.density = v.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.density))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDLIGHTSTRENGTH {
        runtime: CvarDef::new("r_sandLightStrength", "1", "0..1",
            "How far sand weather shifts the sun and sky toward r_sandSunColor, r_sandSunScale and r_sandSkyColor. Sand ground, particles and clouds use the shifted light; with relighting on, the map does too. 0 keeps the scene light.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.sand.light_strength)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..1".to_owned())?;
                app.video.sand.light_strength = v.clamp(0.0, 1.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.light_strength = v.clamp(0.0, 1.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.light_strength))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSUNCOLOR {
        runtime: CvarDef::new("r_sandSunColor", "1.000 1.000 1.000", "R G B",
            "Sun color in sand weather (linear RGB), blended in by r_sandLightStrength. Default: the UE Sand level's white sun.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.sand.sun_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.sand.sun_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.sand.sun_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.sand.sun_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSUNSCALE {
        runtime: CvarDef::new("r_sandSunScale", "1", "0..2",
            "Sun intensity multiplier in sand weather, blended in by r_sandLightStrength.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(format!("{:.3}", app.video.sand.sun_scale)),
            |app, value| {
                let v = value.to_string().trim().parse::<f32>().ok().filter(|v| v.is_finite())
                    .ok_or_else(|| "Expected 0..2".to_owned())?;
                app.video.sand.sun_scale = v.clamp(0.0, 2.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) { settings.sand.sun_scale = v.clamp(0.0, 2.0); }
        }), archive: Some((87, |state| format!("{:.3}", state.video.sand.sun_scale))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSKYCOLOR {
        runtime: CvarDef::new("r_sandSkyColor", "1.000 0.750 0.500", "R G B",
            "Sky light color in sand weather (linear RGB), blended in by r_sandLightStrength. It keeps the sky light's brightness. Default: sandy, the warm counterpart of r_snowSkyColor.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.sand.sky_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.sand.sky_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.sand.sky_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.sand.sky_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_RAINGRADE {
        runtime: CvarDef::new(
                "r_rainGrade",
                "",
                "0..1",
                "Wet-weather colour grade (cool shadows, warm highlights, richer neon) while it rains.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_raingrade(app)),
                |app, value| App::cvar_set_r_raingrade(app, APP_R_RAINGRADE.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_raingrade, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.rain_grade = value
                            .parse::<f32>()
                            .ok()
                            .filter(|strength| strength.is_finite())
                            .map(|strength| strength.clamp(0.0, 1.0))
                            .unwrap_or(settings.rain_grade)
                    }
                }),
                archive: Some((91, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.rain_grade)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_raingrade(&self) -> String {
                    format!("{:.3}", self.video.rain_grade)
                }
                fn cvar_set_r_raingrade(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let strength = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected 0..1"))?;
                        self.set_rain_grade(strength);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_RAININTENSITY {
        runtime: CvarDef::new(
                "r_rainIntensity",
                "",
                "light|rain|heavy",
                "Compatibility rain preset; when rain is active this selects the matching r_we rain type.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_rainintensity(app)),
                |app, value| {
                    App::cvar_set_r_rainintensity(app, APP_R_RAININTENSITY.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_rainintensity, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.rain_intensity =
                            RainIntensity::from_config(value).unwrap_or(settings.rain_intensity)
                    }
                }),
                archive: Some((88, |state| {
                    let settings = state.video;
                    format!("{}", settings.rain_intensity.config_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rainintensity(&self) -> String {
                    self.video.rain_intensity.config_value().to_owned()
                }
                fn cvar_set_r_rainintensity(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let intensity = RainIntensity::from_config(value)
                        .ok_or_else(|| format!("{name}: expected light|rain|heavy"))?;
                    self.video.rain_intensity = intensity;
                    let current = self.effective_weather_type();
                    if current.is_rain() && current != crate::world_effects::WeatherType::AcidRain {
                        let weather = match intensity {
                            RainIntensity::Light => crate::world_effects::WeatherType::LightRain,
                            RainIntensity::Rain => crate::world_effects::WeatherType::Rain,
                            RainIntensity::Heavy => crate::world_effects::WeatherType::HeavyRain,
                        };
                        self.set_weather_choice(Some(weather));
                    } else {
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SUNCOLOR {
        runtime: CvarDef::new(
                "r_sunColor",
                "",
                "R,G,B (0..1)",
                "Custom q3 sun chromaticity; use comma-separated RGB in the console.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_suncolor(app)),
                |app, value| App::cvar_set_r_suncolor(app, APP_R_SUNCOLOR.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_suncolor, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Some(color) = parse_vec3(value) {
                        settings.sun_color = color.map(|channel| channel.clamp(0.0, 1.0));
                    }
                }),
                archive: Some((62, |state| {
                    let settings = state.video;
                    format!(
                        "{:.4} {:.4} {:.4}",
                        settings.sun_color[0], settings.sun_color[1], settings.sun_color[2]
                    )
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_suncolor(&self) -> String {
                    format!(
                        "{:.4} {:.4} {:.4}",
                        self.video.sun_color[0], self.video.sun_color[1], self.video.sun_color[2]
                    )
                }
                fn cvar_set_r_suncolor(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let values = value
                            .split([',', ' '])
                            .filter(|part| !part.is_empty())
                            .map(str::parse::<f32>)
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(|_| format!("{name}: expected R G B in the 0..1 range"))?;
                        if values.len() != 3 || values.iter().any(|v| !v.is_finite()) {
                            return Err(format!("{name}: expected R G B in the 0..1 range"));
                        }
                        self.set_sun_color([
                            values[0].clamp(0.0, 1.0),
                            values[1].clamp(0.0, 1.0),
                            values[2].clamp(0.0, 1.0),
                        ]);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SUNINTENSITY {
        runtime: CvarDef::new(
                "r_sunIntensity",
                "",
                "0..",
                "Custom q3 sun intensity for runtime sun-aware renderer effects.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_sunintensity(app)),
                |app, value| {
                    App::cvar_set_r_sunintensity(app, APP_R_SUNINTENSITY.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_sunintensity, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(intensity) = value.parse::<f32>() {
                        if intensity.is_finite() {
                            settings.sun_intensity = intensity.max(0.0);
                        }
                    }
                }),
                archive: Some((61, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.sun_intensity)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_sunintensity(&self) -> String {
                    format!("{:.3}", self.video.sun_intensity)
                }
                fn cvar_set_r_sunintensity(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let intensity = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected a non-negative number"))?;
                        if !intensity.is_finite() || intensity < 0.0 {
                            return Err(format!("{name}: expected a non-negative finite number"));
                        }
                        self.set_sun_intensity(intensity);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SUNPITCH {
        runtime: CvarDef::new(
                "r_sunPitch",
                "",
                "-90..90",
                "Custom q3 sun elevation above the horizon.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_sunpitch(app)),
                |app, value| App::cvar_set_r_sunpitch(app, APP_R_SUNPITCH.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_sunpitch, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(pitch) = value.parse::<f32>() {
                        if pitch.is_finite() {
                            settings.sun_pitch = pitch.clamp(-90.0, 90.0);
                        }
                    }
                }),
                archive: Some((60, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.sun_pitch)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_sunpitch(&self) -> String {
                    format!("{:.3}", self.video.sun_pitch)
                }
                fn cvar_set_r_sunpitch(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let pitch = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected degrees"))?;
                        if !pitch.is_finite() {
                            return Err(format!("{name}: expected finite degrees"));
                        }
                        self.set_sun_pitch(pitch);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SUNVISIBILITY {
        runtime: CvarDef::new(
                "r_sunVisibility",
                "",
                "custom",
                "Controls r_sunVisibility.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_sunvisibility(app)),
                |app, value| {
                    App::cvar_set_r_sunvisibility(app, APP_R_SUNVISIBILITY.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_sunvisibility, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.sun_visibility =
                        SunVisibilityMode::from_config(value).unwrap_or(settings.sun_visibility);
                }),
                archive: Some((57, |state| {
                    let settings = state.video;
                    format!("{}", settings.sun_visibility.config_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_sunvisibility(&self) -> String {
                    self.video.sun_visibility.config_value().to_owned()
                }
                fn cvar_set_r_sunvisibility(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.sun_visibility = SunVisibilityMode::from_config(value)
                            .ok_or_else(|| format!("{name}: expected legacy|sky|filtered"))?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SUNYAW {
        runtime: CvarDef::new(
                "r_sunYaw",
                "",
                "degrees",
                "Custom q3 sun azimuth: 0 east, 90 north.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_sunyaw(app)),
                |app, value| App::cvar_set_r_sunyaw(app, APP_R_SUNYAW.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_sunyaw, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(yaw) = value.parse::<f32>() {
                        if yaw.is_finite() {
                            settings.sun_yaw = yaw.rem_euclid(360.0);
                        }
                    }
                }),
                archive: Some((59, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.sun_yaw)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_sunyaw(&self) -> String {
                    format!("{:.3}", self.video.sun_yaw)
                }
                fn cvar_set_r_sunyaw(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let yaw = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected degrees"))?;
                        if !yaw.is_finite() {
                            return Err(format!("{name}: expected finite degrees"));
                        }
                        self.set_sun_yaw(yaw);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_WINDVISUALS {
        runtime: CvarDef::new(
                "r_windVisuals",
                "",
                "0..1",
                "Amount of what the wind carries: flying blades of Fluid Ninja and Hybrid grass, and sand, dirt, gravel and leaves off the ground. 0 is off.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_windvisuals(app)),
                |app, value| App::cvar_set_r_windvisuals(app, APP_R_WINDVISUALS.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_windvisuals, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(strength) = value.parse::<f32>() {
                        if strength.is_finite() {
                            settings.wind_visuals = strength.clamp(0.0, 1.0);
                        }
                    }
                }),
                archive: Some((71, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.wind_visuals)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_windvisuals(&self) -> String {
                    format!("{:.3}", self.video.wind_visuals)
                }
                fn cvar_set_r_windvisuals(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let strength = value
                        .trim()
                        .parse::<f32>()
                        .map_err(|_| format!("{name}: expected 0..1"))?;
                    if !strength.is_finite() {
                        return Err(format!("{name}: expected finite 0..1"));
                    }
                    self.set_wind_visuals(strength);
                    Ok(())
                }
            }
        ]
    }

    APP_R_WEATHERWINDSOURCE {
        runtime: CvarDef::new("r_weatherWindSource", "0", "0..2",
            "Wind source: 0 automatic from the precipitation, or the map's constant wind under map weather; 2 your own r_weatherWind (1 is 0). A jaPRO map's own wind overrides both.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.weather_wind_source as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.set_weather_wind_source(crate::ui::WindSource::from_index(value)); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.parse::<i32>() { settings.weather_wind_source = crate::ui::WindSource::from_index(v); }
        }), archive: Some((70, |state| (state.video.weather_wind_source as u8).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_WEATHERWIND {
        runtime: CvarDef::new(
                "r_weatherWind",
                "",
                "speed direction gust direction_variation",
                "Your own atmospheric wind for clouds, rain, grass and ocean systems. Setting it selects custom wind (r_weatherWindSource 2).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_weatherwind(app)),
                |app, value| {
                    App::cvar_set_r_weatherwind(app, APP_R_WEATHERWIND.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_weatherwind, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    let v: Option<Vec<f32>> = value.split_whitespace().map(|s| s.parse().ok()).collect();
                    if let Some(v) = v.filter(|v| v.len() == 4) {
                        settings.weather_wind = crate::ocean::AtmosphericWind {
                            speed: v[0],
                            direction: v[1],
                            gust: v[2],
                            shift: v[3],
                        }
                        .sanitize();
                    }
                }),
                archive: Some((70, |state| {
                    let settings = state.video;
                    format!(
                        "{:.2} {:.1} {:.3} {:.1}",
                        settings.weather_wind.speed,
                        settings.weather_wind.direction,
                        settings.weather_wind.gust,
                        settings.weather_wind.shift
                    )
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_weatherwind(&self) -> String {
                    format!(
                        "{:.2} {:.1} {:.3} {:.1}",
                        self.video.weather_wind.speed,
                        self.video.weather_wind.direction,
                        self.video.weather_wind.gust,
                        self.video.weather_wind.shift,
                    )
                }
                fn cvar_set_r_weatherwind(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let values = value
                            .split_whitespace()
                            .map(str::parse::<f32>)
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(|_| {
                                format!("{name}: expected speed direction gust direction_variation")
                            })?;
                        if values.len() != 4 || !values.iter().all(|v| v.is_finite()) {
                            return Err(format!("{name}: expected four finite numbers"));
                        }
                        self.set_weather_wind(crate::ocean::AtmosphericWind {
                            speed: values[0],
                            direction: values[1],
                            gust: values[2],
                            shift: values[3],
                        });
                    }
                    Ok(())
                }
            }
        ]
    }
}
