//! Weather cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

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
                "0..10",
                "Fog density/strength multiplier.",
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
                            settings.fog_strength = strength.clamp(0.0, MAX_FOG_STRENGTH);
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
                "A/B rain post optimization: omit rain's linear-depth/full spatial post requirement and depth-aware haze (runtime diagnostic; not persisted).",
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
                "A/B rain vertex optimization: squared compute bounds and early center clip rejection before streak math (runtime diagnostic; not persisted).",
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

    APP_R_SNOWDRIFT {
        runtime: CvarDef::new(
                "r_snowDrift",
                "",
                "0..2",
                "Fluid Ninja snowdust blowing along the ground: 0 off, 1 on snow surfaces, 2 on any ground open to the sky while it snows.",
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

    APP_R_SNOWDUST {
        runtime: CvarDef::new("r_snowDust", "1", "0..2",
            "While it snows, dust in the air: 0 off, 1 the tall Fluid Ninja veil cloud (volumetric), 2 the smoke sprites TaystJK blows past in its fog weather (no volume, much less GPU work). Independent of r_snowSwirls and r_snowHaze.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.snow_dust)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.snow_dust = value.clamp(0, 2) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.snow_dust = v.min(2); }
        }), archive: Some((87, |state| state.video.snow_dust.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWSLOPEDRIFT {
        runtime: CvarDef::new("r_snowSlopeDrift", "1", "0..2",
            "How strongly Fluid Ninja snow drifts downhill on slopes, on top of the wind: the marks in the snow ground and the volumetric swirl clouds (r_snowSwirls 1). 0 is wind only, 1 is the UE Snow level's own slope push.",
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

    APP_R_SNOWSWIRLS {
        runtime: CvarDef::new("r_snowSwirls", "1", "0..2",
            "While it snows, the low snow cloud over the ground around the player: 0 off, 1 the Fluid Ninja swirls (volumetric), 2 a flat ground fog that players push aside (one mesh, much less GPU work). Independent of r_snowDust and r_snowHaze.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.snow_swirls)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.snow_swirls = value.clamp(0, 2) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.snow_swirls = v.min(2); }
        }), archive: Some((87, |state| state.video.snow_swirls.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWGROUND {
        runtime: CvarDef::new(
                "r_snowGround",
                "",
                "0..1",
                "While it snows, ground open to the sky becomes the Fluid Ninja Snow composite (needs the Ninja build).",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowground(app)),
                |app, value| App::cvar_set_r_snowground(app, APP_R_SNOWGROUND.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowground, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.snow_ground = parse_bool(value).unwrap_or(settings.snow_ground)
                }),
                archive: Some((87, |state| u8::from(state.video.snow_ground).to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowground(&self) -> String {
                    bool_value(self.video.snow_ground)
                }
                fn cvar_set_r_snowground(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_ground = Self::parse_cvar_bool(name, value)?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_SNOWGROUNDLIGHT {
        runtime: CvarDef::new(
                "r_snowGroundLight",
                "",
                "0..1",
                "Map light while it snows: 0 as the map has it, 1 overcast: the light takes the sky color and sunlit areas dim, where the sky reaches (r_snowSkyContribution). Works with or without relighting.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowgroundlight(app)),
                |app, value| App::cvar_set_r_snowgroundlight(app, APP_R_SNOWGROUNDLIGHT.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowgroundlight, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(v) = value.trim().parse::<u8>() {
                        settings.snow_ground_light = v.min(1);
                    }
                }),
                archive: Some((87, |state| state.video.snow_ground_light.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowgroundlight(&self) -> String {
                    self.video.snow_ground_light.to_string()
                }
                fn cvar_set_r_snowgroundlight(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_ground_light = value.trim().parse::<u8>().ok()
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
            "How far the snow Overcast follows the sky light each surface receives: 0 tints the whole map alike, 1 leaves rooms the sky does not reach as the map lights them. Traced once per map in the background and cached on disk; vertex-lit surfaces and models use the roof cover above them.",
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
            "Color of the Fluid Ninja snowdust and ground swirls (linear RGB). Replaces the materials' hue and keeps their brightness; white is neutral. The UE cyan is 0.728 1 1.",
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
            "Color of acid rain: its drops and splashes, the fumes and haze, and the water on the lens. The retail drop color is 0.34 0.7 0.34.",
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

    APP_R_ACIDRAINHAZE {
        runtime: CvarDef::new("r_acidRainHaze", "1", "0|1", "Low haze in the acid color over ground open to the sky, while acid rain falls.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.acid_rain_haze)),
            |app, value| {
                app.video.acid_rain_haze = App::parse_cvar_bool("r_acidRainHaze", &value.to_string())?;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            settings.acid_rain_haze = parse_bool(value).unwrap_or(settings.acid_rain_haze);
        }), archive: Some((87, |state| u8::from(state.video.acid_rain_haze).to_string())), ..CvarBinding::NONE },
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
            "Falling snowflake amount for JKA snow weather (1 = the Fluid Ninja blizzard's 50000 flakes per second). Does not change the snow ground, clouds or haze.",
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

    APP_R_SNOWFLAKECULL {
        runtime: CvarDef::new("r_snowFlakeCull", "0", "0..1",
            "Blizzard optimization: 1 draws only the flakes in view (a small compute pass each frame picks them).",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.snow_flake_cull)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.snow_flake_cull = value != 0;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.snow_flake_cull = v != 0; }
        }), archive: Some((87, |state| u8::from(state.video.snow_flake_cull).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SNOWFOG {
        runtime: CvarDef::new("r_snowFog", "0", "0..4", "While it snows, replace map fog with volumetric fog in the snow color. 0 keeps the map's fog, higher is thicker. Thickness also follows r_snowFlakeDensity; r_drawfog and r_fogStrength are not used.",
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

    APP_R_SNOWHAZE {
        runtime: CvarDef::new(
                "r_snowHaze",
                "",
                "0..1",
                "Fluid Ninja Snow level height fog while it snows.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_snowhaze(app)),
                |app, value| App::cvar_set_r_snowhaze(app, APP_R_SNOWHAZE.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_snowhaze, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.snow_haze = parse_bool(value).unwrap_or(settings.snow_haze)
                }),
                archive: Some((87, |state| u8::from(state.video.snow_haze).to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_snowhaze(&self) -> String {
                    bool_value(self.video.snow_haze)
                }
                fn cvar_set_r_snowhaze(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.snow_haze = Self::parse_cvar_bool(name, value)?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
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

    APP_R_SANDGROUNDLIGHT {
        runtime: CvarDef::new("r_sandGroundLight", "0", "0..1",
            "Map light in sand weather: 0 as the map has it, 1 overcast: the light takes the sky color and sunlit areas dim, where the sky reaches (r_sandSkyContribution).",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.sand.ground_light as _),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.ground_light = value.clamp(0, 1) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.ground_light = v.min(1); }
        }), archive: Some((87, |state| state.video.sand.ground_light.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSKYCONTRIBUTION {
        runtime: CvarDef::new("r_sandSkyContribution", "1", "0..1",
            "How far the sand Overcast follows the sky light each surface receives: 0 tints the whole map alike, 1 leaves rooms the sky does not reach as the map lights them. Traced once per map in the background and cached on disk; vertex-lit surfaces and models use the roof cover above them.",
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

    APP_R_SANDGROUNDCOLOR {
        runtime: CvarDef::new("r_sandGroundColor", "0.460 0.253 0.127", "R G B",
            "Sand ground color (linear RGB of undisturbed sand). Trails keep the Fluid Ninja density shading relative to it. Default: the UE sand color.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.sand.ground_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.sand.ground_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.sand.ground_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.sand.ground_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDCLOUDCOLOR {
        runtime: CvarDef::new("r_sandCloudColor", "0.723 0.392 0.180", "R G B",
            "Color of the Fluid Ninja sand dust and ground swirls (linear RGB). The default keeps the materials' own colors; other values scale them.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.sand.cloud_color.map(|x| format!("{x:.3}")).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.sand.cloud_color = color.map(|v| v.clamp(0.0, 1.0));
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.sand.cloud_color = v.map(|x| x.clamp(0.0, 1.0)); }
        }), archive: Some((87, |state| state.video.sand.cloud_color.map(|x| format!("{x:.3}")).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDDUST {
        runtime: CvarDef::new("r_sandDust", "1", "0..2",
            "In sand weather, dust in the air: 0 off, 1 the tall Fluid Ninja veil (volumetric), 2 the smoke sprites TaystJK blows past in its fog weather (no volume, much less GPU work). Independent of r_sandSwirls and r_sandHaze.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.sand.dust)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.dust = value.clamp(0, 2) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.dust = v.min(2); }
        }), archive: Some((87, |state| state.video.sand.dust.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDSLOPEDRIFT {
        runtime: CvarDef::new("r_sandSlopeDrift", "1", "0..2",
            "How strongly Fluid Ninja sand drifts downhill on slopes, on top of the wind: the marks in the sand ground and the volumetric swirl clouds (r_sandSwirls 1). 0 is wind only, 1 is the UE Snow level's slope push scaled to the sand's slower wind.",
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

    APP_R_SANDSWIRLS {
        runtime: CvarDef::new("r_sandSwirls", "1", "0..2",
            "In sand weather, the low sand cloud over the ground around the player: 0 off, 1 the Fluid Ninja swirls (volumetric), 2 a flat ground fog that players push aside (one mesh, much less GPU work). Independent of r_sandDust and r_sandHaze.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.sand.swirls)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.swirls = value.clamp(0, 2) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.swirls = v.min(2); }
        }), archive: Some((87, |state| state.video.sand.swirls.to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDFOG {
        runtime: CvarDef::new("r_sandFog", "0", "0..4", "In sand weather, replace map fog with volumetric fog in the sand color. 0 keeps the map's fog, higher is thicker. Thickness also follows r_sandDensity; r_drawfog and r_fogStrength are not used.",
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

    APP_R_SANDHAZE {
        runtime: CvarDef::new("r_sandHaze", "1", "0..1",
            "Fluid Ninja Sand level height fog in sand weather.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.sand.haze)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.sand.haze = value != 0;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.trim().parse::<u8>() { settings.sand.haze = v != 0; }
        }), archive: Some((87, |state| u8::from(state.video.sand.haze).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_SANDDENSITY {
        runtime: CvarDef::new("r_sandDensity", "1", "0..50",
            "Blowing sand particle amount (1 = the Fluid Ninja sandstorm's 30000 particles per second). Does not change the sand ground, clouds or haze.",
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
        runtime: CvarDef::new("r_sandSkyColor", "0.617 0.651 0.784", "R G B",
            "Sky light color in sand weather (linear RGB), blended in by r_sandLightStrength. It keeps the sky light's brightness. Default: the UE Sand level's sky light.",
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
                "Strength of procedural airborne dust and gust wisps driven by the shared atmospheric wind.",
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

    APP_R_WEATHERWINDCUSTOM {
        runtime: CvarDef::new("r_weatherWindCustom", "0", "0..1",
            "Wind source: 0 the map's authored wind, 1 your own r_weatherWind.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.weather_wind_custom)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.set_weather_wind_custom(value != 0); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.parse::<u8>() { settings.weather_wind_custom = v != 0; }
        }), archive: Some((70, |state| u8::from(state.video.weather_wind_custom).to_string())), ..CvarBinding::NONE },
        implementations: []
    }

    APP_R_WEATHERWIND {
        runtime: CvarDef::new(
                "r_weatherWind",
                "",
                "speed direction gust direction_variation",
                "Your own atmospheric wind for clouds, rain, grass and ocean systems. Setting it selects custom wind (r_weatherWindCustom).",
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
