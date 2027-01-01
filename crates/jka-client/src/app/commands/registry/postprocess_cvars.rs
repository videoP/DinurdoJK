//! Postprocess cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

// Normalized post strength. Accept the historical boolean spellings as
// endpoints when loading older user configs, but retain fractional values.
fn normalized_post_strength(value: &str) -> Option<f32> {
    if let Ok(number) = value.trim().parse::<f32>() {
        return number.is_finite().then_some(number.clamp(0.0, 1.0));
    }
    parse_bool(value).map(f32::from)
}

#[cfg(test)]
mod strength_tests {
    use super::normalized_post_strength;

    #[test]
    fn legacy_boolean_endpoints_and_fractional_strengths() {
        assert_eq!(normalized_post_strength("0"), Some(0.0));
        assert_eq!(normalized_post_strength("1"), Some(1.0));
        assert_eq!(normalized_post_strength("0.35"), Some(0.35));
        assert_eq!(normalized_post_strength("off"), Some(0.0));
        assert_eq!(normalized_post_strength("on"), Some(1.0));
        assert_eq!(normalized_post_strength("2"), Some(1.0));
        assert_eq!(normalized_post_strength("-1"), Some(0.0));
        assert_eq!(normalized_post_strength("NaN"), None);
    }
}

app_cvars! {
    APP_R_VIEWPROJECTION {
        runtime: CvarDef::new(
            "r_viewProjection", "0", "0..3",
            "0 regular, 1 Panini, 2 equidistant fisheye, 3 partial equirectangular. Single-camera, presentation-only lens.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.view_projection.to_string()),
            |app, value| App::cvar_set_r_viewprojection(app, APP_R_VIEWPROJECTION.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_viewprojection, None),
        config: CvarBinding {
            load_video: Some(|settings, _, value, _| {
                if let Ok(mode) = value.trim().parse::<u8>() { settings.view_projection = mode.min(3); }
            }),
            archive: Some((19980, |state| state.video.view_projection.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_viewprojection(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.trim().parse::<u8>().ok().filter(|v| *v <= 3)
                        .ok_or_else(|| format!("{name}: expected integer 0..3"))?;
                    self.video.view_projection = mode;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
    APP_R_VIEWPROJECTIONSTRENGTH {
        runtime: CvarDef::new(
            "r_viewProjectionStrength", "0.5", "0..1", "Projection strength for every non-regular lens; 0 is regular perspective, 1 is full correction.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.view_projection_strength.to_string()),
            |app, value| App::cvar_set_r_viewprojectionstrength(app, APP_R_VIEWPROJECTIONSTRENGTH.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_viewprojectionstrength, None),
        config: CvarBinding {
            load_video: Some(|settings, _, value, _| {
                if let Some(v) = normalized_post_strength(value) { settings.view_projection_strength = v; }
            }),
            archive: Some((19981, |state| state.video.view_projection_strength.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_viewprojectionstrength(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.view_projection_strength = normalized_post_strength(value)
                        .ok_or_else(|| format!("{name}: expected number 0..1"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
    APP_R_DLSS {
        runtime: CvarDef::new(
            "r_dlss", "0", "0..1",
            "NVIDIA DLSS anti-aliasing/upscaling (see r_dlssMode, r_dlssModel). Vulkan/DX12 nvidia-dlss builds only.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::String(App::cvar_get_r_dlaa(app)),
            |app, value| App::cvar_set_r_dlaa(app, APP_R_DLSS.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_dlaa, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.dlss = parse_bool(value).unwrap_or(settings.dlss);
            }),
            archive: Some((432, |state| u8::from(state.video.dlss).to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_dlaa(&self) -> String {
                    bool_value(self.video.dlss)
                }
                fn cvar_set_r_dlaa(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    if enabled && !cfg!(feature = "nvidia-dlss") {
                        return Err("r_dlss requires the nvidia-dlss Cargo feature".into());
                    }
                    self.video.dlss = enabled;
                    if enabled {
                        self.video.taa = false;
                        self.video.smaa = false;
                        self.video.fxaa = false;
                        if self.video.msaa_samples > 1 {
                            self.video.msaa_samples = 1;
                            self.render_command(RenderCommand::SetMsaa(1));
                        }
                    }
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
    APP_R_DLSSMODE {
        runtime: CvarDef::new(
            "r_dlssMode", "dlaa", "ultraperformance|performance|balanced|quality|dlaa",
            "DLSS quality mode. dlaa renders at native resolution; the others render lower and upscale.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::String(App::cvar_get_r_dlssmode(app)),
            |app, value| App::cvar_set_r_dlssmode(app, APP_R_DLSSMODE.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_dlssmode, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.dlss_mode = DlssMode::from_config(value).unwrap_or(settings.dlss_mode);
            }),
            archive: Some((433, |state| state.video.dlss_mode.config_value().to_owned())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_dlssmode(&self) -> String {
                    self.video.dlss_mode.config_value().to_owned()
                }
                fn cvar_set_r_dlssmode(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = DlssMode::from_config(value).ok_or_else(|| {
                        format!("{name} expects ultraperformance, performance, balanced, quality or dlaa")
                    })?;
                    self.set_dlss_mode(mode);
                    Ok(())
                }
            }
        ]
    }
    APP_R_DLSSMODEL {
        runtime: CvarDef::new(
            "r_dlssModel", "transformer", "cnn|transformer|transformer2",
            "DLSS model: cnn (DLSS 2/3), transformer (DLSS 4) or transformer2 (DLSS 4.5).",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::String(App::cvar_get_r_dlssmodel(app)),
            |app, value| App::cvar_set_r_dlssmodel(app, APP_R_DLSSMODEL.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_dlssmodel, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.dlss_model = DlssModel::from_config(value).unwrap_or(settings.dlss_model);
            }),
            archive: Some((434, |state| state.video.dlss_model.config_value().to_owned())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_dlssmodel(&self) -> String {
                    self.video.dlss_model.config_value().to_owned()
                }
                fn cvar_set_r_dlssmodel(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let model = DlssModel::from_config(value)
                        .ok_or_else(|| format!("{name} expects cnn, transformer or transformer2"))?;
                    self.set_dlss_model(model);
                    Ok(())
                }
            }
        ]
    }
    APP_R_THERMALVISION {
        runtime: CvarDef::new(
            "r_thermalVision", "", "0..6",
            "Vision mode: 0 off, 1 Predator, 2 white-hot, 3 black-hot, 4 ironbow, 5 heat debug, 6 photographic near-IR (Dune-style reflected light, NOT heat). Lazily compiled; no vision-specific rendering when off.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::String(App::cvar_get_r_thermalvision(app)),
            |app, value| App::cvar_set_r_thermalvision(app, APP_R_THERMALVISION.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_r_thermalvision, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() { settings.thermal_vision = mode.min(6); }
            }),
            archive: Some((900, |state| format!("{}", state.video.thermal_vision))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_thermalvision(&self) -> String { self.video.thermal_vision.to_string() }
                fn cvar_set_r_thermalvision(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.trim().parse::<u8>()
                        .map_err(|_| format!("{name}: expected integer 0..6"))?;
                    if mode > 6 { return Err(format!("{name}: expected integer 0..6")); }
                    self.video.thermal_vision = mode;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_AUTOEXPOSURE {
        runtime: CvarDef::new(
                "r_autoExposure",
                "",
                "0..1",
                "Auto exposure strength 0..1 (0 disabled); 1 preserves existing adaptation.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_autoexposure(app)),
                |app, value| {
                    App::cvar_set_r_autoexposure(app, APP_R_AUTOEXPOSURE.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_autoexposure, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.auto_exposure = normalized_post_strength(value).unwrap_or(settings.auto_exposure)
                    }
                }),
                archive: Some((40, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.auto_exposure)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_autoexposure(&self) -> String {
                    format!("{:.3}", self.video.auto_exposure)
                }
                fn cvar_set_r_autoexposure(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.auto_exposure = normalized_post_strength(value)
                        .ok_or_else(|| format!("{name}: expected strength 0..1"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_CHROMATICABERRATION {
        runtime: CvarDef::new(
                "r_chromaticAberration",
                "",
                "0..1",
                "Photographic purple-fringing strength on bright high-contrast edges.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_chromaticaberration(app)),
                |app, value| {
                    App::cvar_set_r_chromaticaberration(
                        app,
                        APP_R_CHROMATICABERRATION.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_chromaticaberration, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.chromatic_aberration = value
                            .parse::<f32>()
                            .ok()
                            .filter(|strength| strength.is_finite())
                            .map(|strength| strength.max(0.0))
                            .or_else(|| parse_bool(value).map(|enabled| if enabled { 1.0 } else { 0.0 }))
                            .unwrap_or(settings.chromatic_aberration)
                    }
                }),
                archive: Some((108, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.chromatic_aberration)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_chromaticaberration(&self) -> String {
                    format!("{:.3}", self.video.chromatic_aberration)
                }
                fn cvar_set_r_chromaticaberration(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        let strength = value
                            .trim()
                            .parse::<f32>()
                            .map_err(|_| format!("{name}: expected a non-negative number"))?;
                        self.set_chromatic_aberration_strength(strength);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_CONTACTSHADOWDEBUG {
        runtime: CvarDef::new("r_contactShadowDebug", "", "0..1", "Show why the contact-shadow pass returned per pixel: grey=factor, blue=faces away from sun, red=ray sub-pixel/off screen, yellow=origin behind camera, magenta=no depth (runtime diagnostic; not persisted).", CvarType::String, CvarFlags::NONE, LatchScope::None,
         |app| CvarValue::String(App::cvar_get_r_contactshadowdebug(app)),
         |app, value| App::cvar_set_r_contactshadowdebug(app, APP_R_CONTACTSHADOWDEBUG.entry.name, &value.to_string())
        ).with_text_setter(App::cvar_set_r_contactshadowdebug, None),
        config: CvarBinding {
                default: Some(|state| {
                    state.video.contact_shadow_debug.to_string()
                 }),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_contactshadowdebug(&self) -> String {
                    self.video.contact_shadow_debug.to_string()
                }
                fn cvar_set_r_contactshadowdebug(
                    &mut self,
                    _name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        self.video.contact_shadow_debug = value
                            .trim()
                            .parse::<u8>()
                            .map_err(|_| "r_contactShadowDebug takes 0 or 1".to_owned())?
                            .min(1);
                        self.render_command(RenderCommand::SetContactShadowDebug(
                            self.video.contact_shadow_debug,
                        ));
                        println!("Contact shadow debug={}", self.video.contact_shadow_debug);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_SSRDEBUG {
        runtime: CvarDef::new("r_ssrDebug", "", "0..9", "Isolate the screen-space reflection pass: 0 off, 1 resolved SSR radiance alone, 2 blend weight as greyscale, 3 raw half-resolution history ahead of every gate, 4 the full-res gates (red=not a receiver, blue=frontmost rejected, green=allowed), 5 the SSR pass's stored depth (red=erased before tracing, green=traced), 6 normal view with temporal accumulation disabled, 7 why each ray ended (grey=not a receiver, white=planar won the slot, dark red=not glossy enough, dark blue=no strength, red=no crossing, brown=ray walked off screen, orange=sky fallback, magenta=refined off screen, cyan=no depth there, yellow=rejected as too deep, green=accepted), 8 normal view with the per-pixel step jitter pinned to its midpoint, 9 the reconstructed geometric normal as RGB (runtime diagnostic; not persisted).", CvarType::String, CvarFlags::NONE, LatchScope::None,
         |app| CvarValue::String(App::cvar_get_r_ssrdebug(app)),
         |app, value| App::cvar_set_r_ssrdebug(app, APP_R_SSRDEBUG.entry.name, &value.to_string())
        ).with_text_setter(App::cvar_set_r_ssrdebug, None),
        config: CvarBinding {
                default: Some(|state| {
                    state.video.ssr_debug.to_string()
                 }),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_ssrdebug(&self) -> String {
                    self.video.ssr_debug.to_string()
                }
                fn cvar_set_r_ssrdebug(
                    &mut self,
                    _name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        self.video.ssr_debug = value
                            .trim()
                            .parse::<u8>()
                            .map_err(|_| "r_ssrDebug takes 0..9".to_owned())?
                            .min(9);
                        self.render_command(RenderCommand::SetSsrDebug(self.video.ssr_debug));
                        println!("SSR debug={}", self.video.ssr_debug);
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_CONTACTSHADOWS {
        runtime: CvarDef::new(
                "r_contactShadows",
                "",
                "0..1",
                "Short-range screen-space contact shadows toward the map sun.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_contactshadows(app)),
                |app, value| {
                    App::cvar_set_r_contactshadows(app, APP_R_CONTACTSHADOWS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_contactshadows, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.contact_shadows = parse_bool(value).unwrap_or(settings.contact_shadows)
                    }
                }),
                archive: Some((53, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.contact_shadows))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_contactshadows(&self) -> String {
                    bool_value(self.video.contact_shadows)
                }
                fn cvar_set_r_contactshadows(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.video.contact_shadows = enabled;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_DOFMODE {
        runtime: CvarDef::new(
                "r_dofMode",
                "",
                "off|underwater|on (0|1|2)",
                "Depth of field: off, fixed-distance underwater only, or on with the usual focus behavior.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_dofmode(app)),
                |app, value| App::cvar_set_r_dofmode(app, APP_R_DOFMODE.entry.name, &value.to_string()),
            ).with_text_setter(App::cvar_set_r_dofmode, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, context| {
                    if let Some(mode) = DofMode::from_config(value) {
                        settings.dof_mode = mode;
                        context.dof_mode_seen = true;
                    }
                }),
                archive: Some((115, |state| state.video.dof_mode.config_value().to_owned())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_dofmode(&self) -> String {
                    self.video.dof_mode.config_value().to_owned()
                }
                fn cvar_set_r_dofmode(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = DofMode::from_config(value)
                        .ok_or_else(|| format!("{name}: expected off|underwater|on (0|1|2)"))?;
                    self.set_dof_mode(mode);
                    Ok(())
                }
            }
        ]
    }

    APP_R_DOFAUTOFOCUS {
        runtime: CvarDef::new("r_dofAutoFocus", "", "0..1", "Autofocus depth of field on the surface under the crosshair. Uses the same BSP/entity trace as the crosshair and works in remote play and demos, not only Solo.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_r_dofautofocus(app)), |app, value| App::cvar_set_r_dofautofocus(app, APP_R_DOFAUTOFOCUS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_dofautofocus, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.dof_autofocus = parse_bool(value).unwrap_or(settings.dof_autofocus)
                    }
                }),
                archive: Some((113, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.dof_autofocus))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_dofautofocus(&self) -> String {
                    bool_value(self.video.dof_autofocus)
                }
                fn cvar_set_r_dofautofocus(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.dof_autofocus = Self::parse_cvar_bool(name, value)?;
                        self.crosshair_scan_at = Instant::now() - Duration::from_secs(1);
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_DOFQUALITY {
        runtime: CvarDef::new(
                "r_dofQuality",
                "",
                "performance|adaptive|high",
                "DOF Gaussian sampling quality. Adaptive spends extra samples only on large blur radii.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_dofquality(app)),
                |app, value| {
                    App::cvar_set_r_dofquality(app, APP_R_DOFQUALITY.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_dofquality, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.dof_quality =
                            DofQuality::from_config(value).unwrap_or(settings.dof_quality)
                    }
                }),
                archive: Some((114, |state| {
                    let settings = state.video;
                    format!("{}", settings.dof_quality.config_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_dofquality(&self) -> String {
                    self.video.dof_quality.config_value().to_owned()
                }
                fn cvar_set_r_dofquality(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.dof_quality = DofQuality::from_config(value)
                            .ok_or_else(|| format!("{name}: expected performance|adaptive|high"))?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_GLOW {
        runtime: CvarDef::new(
                "r_glow",
                "",
                "off|authored|bloom|combined",
                "Glow source: off, JKA-authored shader glow, modern HDR bloom, or both.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_glow(app)),
                |app, value| App::cvar_set_r_glow(app, APP_R_GLOW.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_glow, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.glow = GlowMode::from_config(value).unwrap_or(settings.glow)
                }),
                archive: Some((41, |state| {
                    let settings = state.video;
                    format!("{}", settings.glow.config_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_glow(&self) -> String {
                    self.video.glow.config_value().to_owned()
                }
                fn cvar_set_r_glow(&mut self, _name: &str, value: &str) -> Result<(), String> {
                    {
                        let Some(mode) = GlowMode::from_config(value) else {
                            return Err("usage: r_glow <off|authored|bloom|combined>".into());
                        };
                        self.video.glow = mode;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                        return Ok(());
                    }
                }
            }
        ]
    }

    APP_R_HALATION {
        runtime: CvarDef::new(
                "r_halation",
                "",
                "0..1",
                "Halation post-processing.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_halation(app)),
                |app, value| App::cvar_set_r_halation(app, APP_R_HALATION.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_halation, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.halation = parse_bool(value).unwrap_or(settings.halation)
                }),
                archive: Some((42, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.halation))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_halation(&self) -> String {
                    bool_value(self.video.halation)
                }
                fn cvar_set_r_halation(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.video.halation = enabled;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_HDR {
        runtime: CvarDef::new(
                "r_hdr",
                "",
                "0..2",
                "HDR mode: 0 Off, 1 HDR Math Only (SDR output), 2 Full HDR Output (r_hdrStyle). Apply Video Settings when switching native output.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_hdr(app)),
                |app, value| App::cvar_set_r_hdr(app, APP_R_HDR.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_hdr, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(mode @ 0..=2) = value.trim().parse::<u32>() {
                        settings.set_hdr_mode(mode);
                    }
                }),
                archive: Some((37, |state| {
                    let settings = state.video;
                    settings.hdr_mode().to_string()
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_hdr(&self) -> String {
                    self.video.hdr_mode().to_string()
                }
                pub(in crate::app) fn cvar_set_r_hdr(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode: u32 = value.trim().parse().map_err(|_| format!("{name}: expected 0, 1, or 2"))?;
                    if mode > 2 { return Err(format!("{name}: expected 0, 1, or 2")); }
                    if mode == 2 && self.hdr_modes_known
                        && self.video.renderer_backend == self.applied_renderer_backend
                        && self.video.gpu_adapter == self.applied_gpu_adapter
                        && (self.hdr_available_modes & (1 << (self.video.hdr_style + 1))) == 0
                    {
                        return Err("Full HDR output unavailable for this display/backend".to_owned());
                    }
                    self.video.set_hdr_mode(mode);
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }

            }
        ]
    }

    APP_R_RTTRACERATE {
        runtime: CvarDef::new("r_rtTraceRate", "", "1|2|4", "RT ray budget: 1 Full, 2 Half, 4 Quarter. Solari importance resampling selects one local shadow ray per 1/2/4 candidates. Lower budgets add noise, without a visibility-history pass.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app: &App| CvarValue::String(app.video.rt_trace_rate.to_string()), |app, value| App::cvar_set_r_rttracerate(app, APP_R_RTTRACERATE.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_rttracerate, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(rate @ (1 | 2 | 4)) = value.parse::<u32>() { settings.rt_trace_rate = rate; }
            }),
            archive: Some((165, |state| state.video.rt_trace_rate.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_rttracerate(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let rate = value.parse::<u32>().ok().filter(|n| matches!(n, 1 | 2 | 4))
                        .ok_or_else(|| format!("{name}: expected 1|2|4"))?;
                    self.video.rt_trace_rate = rate;
                    self.render_command(RenderCommand::SetRtTraceRate(rate));
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    // Preserve old configs: historical "half" actually retraced one quarter per frame.
    APP_R_RTRESOLUTION {
        runtime: CvarDef::new("r_rtResolution", "", "full|half", "Legacy alias: full selects r_rtTraceRate 1; half selects 4. Prefer r_rtTraceRate 1|2|4.", CvarType::String, CvarFlags::NONE, LatchScope::None, |app: &App| CvarValue::String(if app.video.rt_trace_rate == 1 { "full" } else { "half" }.to_owned()), |app, value| App::cvar_set_r_rtresolution(app, APP_R_RTRESOLUTION.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_rtresolution, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                match value.to_ascii_lowercase().as_str() {
                    "full" | "1" => settings.rt_trace_rate = 1,
                    "half" | "0.5" => settings.rt_trace_rate = 4,
                    _ => {}
                }
            }),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_rtresolution(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let rate = match value.to_ascii_lowercase().as_str() {
                        "full" | "1" => "1",
                        "half" | "0.5" => "4",
                        _ => return Err(format!("{name}: expected full|half (prefer r_rtTraceRate 1|2|4)")),
                    };
                    self.cvar_set_r_rttracerate("r_rtTraceRate", rate)
                }
            }
        ]
    }

    APP_R_RTSAMPLES {
        runtime: CvarDef::new("r_rtSamples", "", "1|2|4", "Samples per finite-emitter RT dynamic light. 1 is stochastic (best with TAA); 2/4 reduce noise at proportional ray cost; hard point lights use one ray.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_r_rtsamples(app)), |app, value| App::cvar_set_r_rtsamples(app, APP_R_RTSAMPLES.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_rtsamples, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(samples @ (1 | 2 | 4)) = value.parse::<u32>() {
                        settings.rt_samples = samples;
                    }
                }),
                archive: Some((163, |state| {
                    let settings = state.video;
                    format!("{}", settings.rt_samples)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_rtsamples(&self) -> String {
                    self.video.rt_samples.to_string()
                }
                fn cvar_set_r_rtsamples(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let samples = value
                            .parse::<u32>()
                            .ok()
                            .filter(|n| matches!(n, 1 | 2 | 4))
                            .ok_or_else(|| format!("{name}: expected 1|2|4"))?;
                        self.video.rt_samples = samples;
                        self.render_command(RenderCommand::SetRtSamples(samples));
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_RT_TAA {
        runtime: CvarDef::new("r_rtTaa", "", "0..2", "Regional RT dynamic-light temporal resolve: 0 Off, 1 On, 2 influence mask. Keeps MSAA and an unjittered camera; reuses existing forward RT samples. Enabling disables global TAA. The mask is a conservative light volume, including shadowed surfaces.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None, |app| CvarValue::String(App::cvar_get_r_rttaa(app)), |app, value| App::cvar_set_r_rttaa(app, APP_R_RT_TAA.entry.name, &value.to_string())).with_text_setter(App::cvar_set_r_rttaa, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode @ (0..=2)) = value.parse::<u32>() { settings.rt_taa = mode; }
            }),
            archive: Some((421, |state| format!("{}", state.video.rt_taa))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_get_r_rttaa(&self) -> String { self.video.rt_taa.to_string() }
                fn cvar_set_r_rttaa(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let mode = value.parse::<u32>().ok().filter(|m| *m <= 2)
                        .ok_or_else(|| format!("{name}: expected 0..2"))?;
                    self.video.rt_taa = mode;
                    if mode != 0 {
                        self.video.taa = false;
                        self.video.fxaa = false;
                        self.video.smaa = false;
                    }
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }



    APP_R_SMAA {
        runtime: CvarDef::new(
                "r_smaa",
                "",
                "0..1",
                "SMAA anti-aliasing.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_smaa(app)),
                |app, value| App::cvar_set_r_smaa(app, APP_R_SMAA.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_smaa, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.smaa = parse_bool(value).unwrap_or(settings.smaa)
                }),
                archive: Some((51, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.smaa))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_smaa(&self) -> String {
                    bool_value(self.video.smaa)
                }
                fn cvar_set_r_smaa(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.video.smaa = enabled;
                    if enabled {
                        self.video.dlss = false;
                        self.video.fxaa = false;
                        self.video.taa = false;
                        self.video.msaa_samples = 1;
                        self.render_command(RenderCommand::SetMsaa(1));
                    }
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }


    // Legacy command/config adapter. No independently archived direct-shadow bit.
    APP_R_PLAYERSHADOWMAXLIGHTS {
        runtime: CvarDef::new(
            "r_playerShadowMaxLights", "2", "1..4",
            "Realistic shadows: maximum lights casting a shadow per character. 1 selects the strongest; 2-4 retain sunlight and additional local sources.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.capsule_shadow_max_lights.to_string()),
            |app, value| App::cvar_set_playershadowmaxlights(app, APP_R_PLAYERSHADOWMAXLIGHTS.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowmaxlights, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode @ 1..=4) = value.parse::<u8>() { settings.capsule_shadow_max_lights = mode; }
            }),
            archive: Some((916, |state| state.video.capsule_shadow_max_lights.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowmaxlights(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let Ok(mode @ 1..=4) = value.parse::<u8>() else { return Err(format!("{name}: expected 1, 2, 3 or 4")); };
                    self.video.capsule_shadow_max_lights = mode;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_PLAYERSHADOWMAPSIZE {
        runtime: CvarDef::new(
            "r_playerShadowMapSize", "256", "32..1024",
            "Realistic shadows: tile resolution for the nearest characters (any size; farther ones step down to 1/2 and 1/4). The atlas is this times the tile grid from r_playerShadowMaxTiles.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.character_shadow_map_size.to_string()),
            |app, value| App::cvar_set_playershadowmapsize(app, APP_R_PLAYERSHADOWMAPSIZE.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowmapsize, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(size @ 32..=1024) = value.trim().parse::<u16>() { settings.character_shadow_map_size = size; }
            }),
            archive: Some((917, |state| state.video.character_shadow_map_size.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowmapsize(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let Ok(size @ 32..=1024) = value.trim().parse::<u16>() else { return Err(format!("{name}: expected 32 to 1024")); };
                    self.video.character_shadow_map_size = size;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_SHADOWMAPSIZE {
        runtime: CvarDef::new(
            "r_shadowMapSize", "2048", "512|1024|2048|4096",
            "Sun cascaded shadow map resolution per cascade (4 cascades, 150 m). Used by Realtime relighting and the cascade shadow modes; GPU memory is about 224 MiB at 2048, 56 MiB at 1024, 900 MiB at 4096. Recaptures shadows on change.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.shadow_map_size.to_string()),
            |app, value| App::cvar_set_shadowmapsize(app, APP_R_SHADOWMAPSIZE.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_shadowmapsize, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(size @ (512 | 1024 | 2048 | 4096)) = value.trim().parse::<u32>() { settings.shadow_map_size = size; }
            }),
            archive: Some((9170, |state| state.video.shadow_map_size.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_shadowmapsize(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let Ok(size @ (512 | 1024 | 2048 | 4096)) = value.trim().parse::<u32>() else {
                        return Err(format!("{name}: expected 512, 1024, 2048 or 4096"));
                    };
                    self.video.shadow_map_size = size;
                    self.render_command(RenderCommand::SetShadowMapSize(size));
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_PLAYERSHADOWSOFTNESS {
        runtime: CvarDef::new(
            "r_playerShadowSoftness", "1", "0..4",
            "Realistic shadows: penumbra width multiplier. 0 = hard edges, 1 = default growth with occluder distance, 2 = twice as soft.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.character_shadow_softness.to_string()),
            |app, value| App::cvar_set_playershadowsoftness(app, APP_R_PLAYERSHADOWSOFTNESS.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowsoftness, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.trim().parse::<f32>() {
                    if v.is_finite() { settings.character_shadow_softness = v.clamp(0.0, 4.0); }
                }
            }),
            archive: Some((918, |state| state.video.character_shadow_softness.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowsoftness(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let v = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{name}: expected a number from 0 to 4"))?;
                    self.video.character_shadow_softness = v.clamp(0.0, 4.0);
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_PLAYERSHADOWMAXTILES {
        runtime: CvarDef::new(
            "r_playerShadowMaxTiles", "64", "1..64",
            "Realistic shadows: full-size atlas slots. A slot holds one near tile, four 1/2 tiles or sixteen 1/4 tiles (one per character and light, nearest first); characters that do not fit cast no shadow. Sizes the atlas once, so joins never reallocate it.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.character_shadow_max_tiles.to_string()),
            |app, value| App::cvar_set_playershadowmaxtiles(app, APP_R_PLAYERSHADOWMAXTILES.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowmaxtiles, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(count @ 1..=64) = value.trim().parse::<u8>() { settings.character_shadow_max_tiles = count; }
            }),
            archive: Some((919, |state| state.video.character_shadow_max_tiles.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowmaxtiles(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let Ok(count @ 1..=64) = value.trim().parse::<u8>() else { return Err(format!("{name}: expected 1 to 64")); };
                    self.video.character_shadow_max_tiles = count;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_PLAYERSHADOWBLURQUALITY {
        runtime: CvarDef::new(
            "r_playerShadowBlurQuality", "0", "0..2",
            "Realistic shadows: penumbra gather taps. 0 = low (9 search, 16 gather), 1 = medium (16, 25), 2 = high (16, 36).",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.character_shadow_blur_quality.to_string()),
            |app, value| App::cvar_set_playershadowblurquality(app, APP_R_PLAYERSHADOWBLURQUALITY.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowblurquality, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(q @ 0..=2) = value.trim().parse::<u8>() { settings.character_shadow_blur_quality = q; }
            }),
            archive: Some((920, |state| state.video.character_shadow_blur_quality.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowblurquality(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let Ok(q @ 0..=2) = value.trim().parse::<u8>() else { return Err(format!("{name}: expected 0, 1 or 2")); };
                    self.video.character_shadow_blur_quality = q;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_PLAYERSHADOWSTRENGTH {
        runtime: CvarDef::new(
            "r_playerShadowStrength", "1.25", "0..3",
            "Player shadow strength multiplier. 1 restores original strength; 0 disables direct contribution.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.capsule_shadow_direct_strength.to_string()),
            |app, value| App::cvar_set_playershadowstrength(app, APP_R_PLAYERSHADOWSTRENGTH.entry.name, &value.to_string()),
        ).with_text_setter(App::cvar_set_playershadowstrength, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.capsule_shadow_direct_strength = v.clamp(0.0, 3.0); }
                }
            }),
            archive: Some((907, |state| state.video.capsule_shadow_direct_strength.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_playershadowstrength(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let v = value.parse::<f32>().ok().filter(|v| v.is_finite())
                        .ok_or_else(|| format!("{name}: expected a finite number"))?;
                    self.video.capsule_shadow_direct_strength = v.clamp(0.0, 3.0);
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_AMBIENTOCCLUSION {
        runtime: CvarDef::new("r_ambientOcclusion", "0", "0..6",
            "0 off, 1 baked BSP only, 2 baked BSP and model AO fields, 3 like 2 but MD3 models do not shade themselves, 4 like 3 but players do not shade themselves either, 5 like 4 but only the feet and shins of upright players shade the ground (corpses and knocked down players shade it whole), 6 realtime screen-space AO. r_aoHalfRes sets the resolution of 2 to 6.",
            CvarType::Int { min: 0, max: 6 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.ambient_occlusion_mode() as i32),
            |app, value| {
                let CvarValue::Int(mode) = value else { unreachable!() };
                app.video.set_ambient_occlusion_mode(mode as u8);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() {
                    if mode <= 6 { settings.set_ambient_occlusion_mode(mode); }
                }
            }),
            archive: Some((43, |state| state.video.ambient_occlusion_mode().to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AOHALFRES {
        runtime: CvarDef::new("r_aoHalfRes", "1", "0|1",
            "Resolution of r_ambientOcclusion 2 to 6: 0 full, 1 half the width and height, upsampled along depth edges (cheaper, softer in fine detail). The baked map AO and the coral reef's AO are not affected.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ao_half_res),
            |app, value| {
                let CvarValue::Bool(half) = value else { unreachable!() };
                app.video.ao_half_res = half;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.ao_half_res = parse_bool(value).unwrap_or(settings.ao_half_res);
            }),
            archive: Some((27400, |state| u8::from(state.video.ao_half_res).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AODEBUG {
        runtime: CvarDef::new("r_aoDebug", "0", "0..3",
            "Show ambient occlusion alone, for the current r_ambientOcclusion: 0 normal, 1 white scene darkened only by AO, on the same scale for every mode, 2 how many AO field boxes are worked on at each pixel (brighter is more; red is full work, blue stopped early), 3 like 1 but with the AO painted into the PBR textures of the map and of MD3 models as well (needs r_pbr 1; the game applies that part to ambient light and reflections only). Session-only.",
            CvarType::Int { min: 0, max: 3 }, CvarFlags::NONE, LatchScope::None,
            |_app| CvarValue::Int(crate::renderer::ao_fields::ao_debug() as i32),
            |_app, value| {
                if let CvarValue::Int(view) = value { crate::renderer::ao_fields::set_ao_debug(view as u32); }
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }

    APP_R_STATICBSPAOCURRENTCELL {
        runtime: CvarDef::new(
                "r_staticBspAoCurrentCell",
                "",
                "custom",
                "Controls r_staticBspAoCurrentCell.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_staticbspaocurrentcell(app)),
                |app, value| {
                    App::cvar_set_r_staticbspaocurrentcell(
                        app,
                        APP_R_STATICBSPAOCURRENTCELL.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_staticbspaocurrentcell, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.static_bsp_ao_current_cell =
                        parse_bool(value).unwrap_or(settings.static_bsp_ao_current_cell);
                }),
                archive: Some((49, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.static_bsp_ao_current_cell))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_staticbspaocurrentcell(&self) -> String {
                    bool_value(self.video.static_bsp_ao_current_cell)
                }
                fn cvar_set_r_staticbspaocurrentcell(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        self.video.static_bsp_ao_current_cell = Self::parse_cvar_bool(name, value)?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                        return Ok(());
                    }
                }
            }
        ]
    }

    APP_R_STATICBSPAOTEXEL {
        runtime: CvarDef::new(
                "r_staticBspAoTexel",
                "",
                "custom",
                "World units per baked AO texel in r_staticBspAoMode atlas (1, 2, 4 or 8). Absolute density, independent of the map's lightmap scale; smaller is sharper and bakes longer.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_staticbspaotexel(app)),
                |app, value| {
                    App::cvar_set_r_staticbspaotexel(
                        app,
                        APP_R_STATICBSPAOTEXEL.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_staticbspaotexel, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(value) = value.parse::<u32>() {
                        settings.static_bsp_ao_texel = crate::ui::static_bsp_ao_texel_value(value);
                    }
                }),
                archive: Some((915, |state| state.video.static_bsp_ao_texel.to_string())),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_staticbspaotexel(&self) -> String {
                    self.video.static_bsp_ao_texel.to_string()
                }
                fn cvar_set_r_staticbspaotexel(&mut self, _name: &str, value: &str) -> Result<(), String> {
                    let requested = value
                        .parse::<u32>()
                        .map_err(|_| "usage: r_staticBspAoTexel <1|2|4|8>".to_string())?;
                    if !crate::ui::STATIC_BSP_AO_TEXELS.contains(&requested) {
                        return Err("usage: r_staticBspAoTexel <1|2|4|8>".into());
                    }
                    self.video.static_bsp_ao_texel = requested;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_STATICBSPAORANGE {
        runtime: CvarDef::new(
                "r_staticBspAoRange",
                "",
                "custom",
                "Controls r_staticBspAoRange.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_staticbspaorange(app)),
                |app, value| {
                    App::cvar_set_r_staticbspaorange(
                        app,
                        APP_R_STATICBSPAORANGE.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_staticbspaorange, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(value) = value.parse::<u32>() {
                        const VALUES: [u32; 4] = [50, 100, 150, 200];
                        settings.static_bsp_ao_range = *VALUES
                            .iter()
                            .min_by_key(|&&candidate| candidate.abs_diff(value))
                            .unwrap_or(&100);
                    }
                }),
                archive: Some((48, |state| {
                    let settings = state.video;
                    format!("{}", settings.static_bsp_ao_range)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_staticbspaorange(&self) -> String {
                    self.video.static_bsp_ao_range.to_string()
                }
                fn cvar_set_r_staticbspaorange(&mut self, _name: &str, value: &str) -> Result<(), String> {
                    {
                        let requested = value
                            .parse::<u32>()
                            .map_err(|_| "usage: r_staticBspAoRange <50|100|150|200>".to_string())?;
                        let Some(&range) = [50_u32, 100, 150, 200].iter().find(|&&v| v == requested) else {
                            return Err("usage: r_staticBspAoRange <50|100|150|200>".into());
                        };
                        self.video.static_bsp_ao_range = range;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                        return Ok(());
                    }
                }
            }
        ]
    }

    APP_R_STATICBSPAOSAMPLES {
        runtime: CvarDef::new(
                "r_staticBspAoSamples",
                "",
                "custom",
                "Controls r_staticBspAoSamples.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_staticbspaosamples(app)),
                |app, value| {
                    App::cvar_set_r_staticbspaosamples(
                        app,
                        APP_R_STATICBSPAOSAMPLES.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_staticbspaosamples, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(samples) = value.parse::<u32>() {
                        const VALUES: [u32; 5] = [8, 16, 32, 64, 128];
                        settings.static_bsp_ao_samples = *VALUES
                            .iter()
                            .min_by_key(|&&candidate| candidate.abs_diff(samples))
                            .unwrap_or(&8);
                    }
                }),
                archive: Some((45, |state| {
                    let settings = state.video;
                    format!("{}", settings.static_bsp_ao_samples)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_staticbspaosamples(&self) -> String {
                    self.video.static_bsp_ao_samples.to_string()
                }
                fn cvar_set_r_staticbspaosamples(
                    &mut self,
                    _name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        let requested = value
                            .parse::<u32>()
                            .map_err(|_| "usage: r_staticBspAoSamples <8|16|32|64|128>".to_string())?;
                        const VALUES: [u32; 5] = [8, 16, 32, 64, 128];
                        let Some(&samples) = VALUES.iter().find(|&&samples| samples == requested) else {
                            return Err("usage: r_staticBspAoSamples <8|16|32|64|128>".into());
                        };
                        self.video.static_bsp_ao_samples = samples;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                        return Ok(());
                    }
                }
            }
        ]
    }

    APP_R_TAA {
        runtime: CvarDef::new(
                "r_taa",
                "",
                "0..1",
                "Temporal anti-aliasing.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_taa(app)),
                |app, value| App::cvar_set_r_taa(app, APP_R_TAA.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_taa, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.taa = parse_bool(value).unwrap_or(settings.taa)
                }),
                archive: Some((52, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.taa))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_taa(&self) -> String {
                    bool_value(self.video.taa)
                }
                fn cvar_set_r_taa(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.video.taa = enabled;
                    if enabled {
                        self.video.dlss = false;
                        self.video.fxaa = false;
                        self.video.smaa = false;
                        self.video.msaa_samples = 1;
                        self.render_command(RenderCommand::SetMsaa(1));
                    }
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }

    APP_R_TONEMAPCURVE {
        runtime: CvarDef::new("r_tonemapCurve", "1", "0|1", "Curve of r_tonemap. 0: the short ACES fit, each colour channel by itself, so a very bright pure colour stays that colour. 1: the Unreal film curve, where very bright colours turn toward yellow and white (needs the private Ninja provider, else 0). HDR output keeps its own curve.", CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app| CvarValue::Int(i32::from(app.video.tone_curve)),
            |app, value| {
                if let CvarValue::Int(v) = value { app.video.tone_curve = v.clamp(0, 1) as u8; }
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() { settings.tone_curve = v.min(1); }
            }),
            archive: Some((56026, |state| state.video.tone_curve.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_TONEMAP {
        runtime: CvarDef::new(
                "r_tonemap",
                "",
                "custom",
                "Tone mapping strength 0..1 (0 disabled, 1 full). r_tonemapCurve picks the curve.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_tonemap(app)),
                |app, value| App::cvar_set_r_tonemap(app, APP_R_TONEMAP.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_tonemap, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.tone_mapping = normalized_post_strength(value).unwrap_or(settings.tone_mapping);
                }),
                archive: Some((39, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.tone_mapping)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_tonemap(&self) -> String {
                    format!("{:.3}", self.video.tone_mapping)
                }
                fn cvar_set_r_tonemap(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.tone_mapping = normalized_post_strength(value)
                        .ok_or_else(|| format!("{name}: expected strength 0..1"))?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
}
