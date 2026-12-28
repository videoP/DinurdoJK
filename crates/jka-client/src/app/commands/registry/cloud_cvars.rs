//! Cloud cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

app_cvars! {
    APP_R_BLUECLOUDIMPOSTORS {
        runtime: CvarDef::new("r_blueCloudImpostors", "1", "0..1",
            "Blue Water only: 0 native temporal raymarch; 1 cached HDR cloud panorama (default) on BSP sky, incremental five-second target, animated sampling. No regional billboards or warm-up fallback.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_impostors as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_impostors = value != 0;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() { settings.blue_water_environment.cloud_impostors = v != 0; }
            }),
            archive: Some((36379, |state| i32::from(state.video.blue_water_environment.cloud_impostors).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDPANORAMASIZE {
        runtime: CvarDef::new("r_blueCloudPanoramaSize", "2048", "1024,2048,4096",
            "HDR cubemap face resolution for the cached panorama, independent of picmip and native render scale. 4096 uses about 1.5 GiB for the two RGBA16F cubes alone.",
            CvarType::Int { min: 1024, max: 4096 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_panorama_size as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                if !matches!(value, 1024 | 2048 | 4096) { return Err("Use 1024, 2048 or 4096".into()); }
                app.video.blue_water_environment.cloud_panorama_size = value as u32;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u32>() { if matches!(v, 1024 | 2048 | 4096) { settings.blue_water_environment.cloud_panorama_size = v; } }
            }),
            archive: Some((36380, |state| state.video.blue_water_environment.cloud_panorama_size.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDPANORAMARAYS {
        runtime: CvarDef::new("r_blueCloudPanoramaRays", "8192", "0..32768",
            "Blue Water: hard ray cap per frame (GPU profiler may reduce it). Ponlai: a motion capture is spread over 4 to 24 seconds (stronger wind = sooner); this caps one submission at 4x this many cloud trace rays (lower = smoother frames, slower cloud refresh at low FPS). 0 stops periodic refreshes after the initial cache. Lower values extend capture time, not resolution.",
            CvarType::Int { min: 0, max: 32768 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_panorama_rays as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_panorama_rays = value as u32 / 64 * 64;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u32>() { settings.blue_water_environment.cloud_panorama_rays = v.min(32768) / 64 * 64; }
            }),
            archive: Some((36381, |state| state.video.blue_water_environment.cloud_panorama_rays.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDPANORAMAWIND {
        runtime: CvarDef::new("r_blueCloudPanoramaWind", "1", "0..4",
            "Cached cloud wind scale for both models. Blue Water: between-capture reprojection; Ponlai: integrated native wind displacement at the next capture. 0 disables wind translation, not native shape evolution.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.blue_water_environment.cloud_panorama_wind),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_panorama_wind = value.clamp(0.0, 4.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.blue_water_environment.cloud_panorama_wind = v.clamp(0.0, 4.0); } }
            }),
            archive: Some((36383, |state| state.video.blue_water_environment.cloud_panorama_wind.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDPANORAMAHEIGHT {
        runtime: CvarDef::new("r_blueCloudPanoramaHeight", "0.25", "0..1",
            "Parallax layer height for cached cloud panoramas as a fraction of the cloud deck (0 base, 1 top). Lower makes apparent cloud motion faster; applies from the next capture.",
            CvarType::Float { min: 0.0, max: 1.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.blue_water_environment.cloud_panorama_height),
            |app, value| {
                let CvarValue::Float(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_panorama_height = value.clamp(0.0, 1.0);
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.blue_water_environment.cloud_panorama_height = v.clamp(0.0, 1.0); } }
            }),
            archive: Some((36384, |state| state.video.blue_water_environment.cloud_panorama_height.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDDEBUG {
        runtime: CvarDef::new("r_blueCloudDebug", "0", "0..5",
            "0 normal; 1 cloud opacity without lighting/air; 2 sun transmittance; 3 selected Beer cascade; 4 Beer UV coverage (green valid, red outside); 5 copied scene depth. Diagnostics are not performance comparisons.",
            CvarType::Int { min: 0, max: 5 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_debug as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_debug = value as u8;
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUECLOUDFREEZE {
        runtime: CvarDef::new("r_blueCloudFreeze", "0", "0..1",
            "Freeze native atmosphere wind/time and weather simulation, including Ponlai cached cloud motion and crossfade. Camera remains movable. Blue Water still-frame convergence makes this unsuitable for FPS comparisons.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_freeze as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_freeze = value != 0;
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUECLOUDSHADOWMODE {
        runtime: CvarDef::new("r_blueCloudShadowMode", "0", "0..1",
            "0 native; 1 no distant Beer self-shadowing in cloud lighting/shafts (keeps low-sun and night clouds lit; skips the cascade passes). Ground shadows continue.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_shadow_mode as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_shadow_mode = value as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() { settings.blue_water_environment.cloud_shadow_mode = v.min(1); }
            }),
            archive: Some((36367, |state| state.video.blue_water_environment.cloud_shadow_mode.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUECLOUDSUNSTEPS {
        runtime: CvarDef::new("r_blueCloudSunSteps", "-1", "-1..8",
            "Local sunlight march samples: -1 native tier; 0..8 override. Lower values trade small cloud lighting detail for speed; Beer shadows remain.",
            CvarType::Int { min: -1, max: 8 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_sun_steps as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_sun_steps = value;
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUECLOUDCOMPOSITE {
        runtime: CvarDef::new("r_blueCloudComposite", "1", "0..1",
            "0 hide the cloud overlay while retaining cloud march, environment and shadows; 1 normal. Isolates ocean capture/order; not an ocean-order fix or full cloud-cost benchmark.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_composite as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_composite = value != 0;
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUECLOUDALTITUDEREBASE {
        runtime: CvarDef::new("r_blueCloudAltitudeRebase", "0", "0..1",
            "Experimental negative-altitude A/B: 0 current placement; 1 translate all resolved cloud layers once into the lowered reference. Haze and weather particles are unchanged; not a complete atmosphere fix.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.cloud_altitude_rebase as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.cloud_altitude_rebase = value != 0;
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUECLOUDSHADOWFAR {
        runtime: CvarDef::new("r_blueCloudShadowFar", "0", "0..200000",
            "Beer cascade fitting distance in metres: 0 native 30 km (independent of distancecull); try 10000/60000/200000. Independent fitting projection preserves scene depth. Larger ranges reduce shadow texel density.", CvarType::String, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.blue_water_environment.cloud_shadow_far.to_string()),
            |app, value| App::cvar_set_bluecloud_shadow_far(app, APP_R_BLUECLOUDSHADOWFAR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_bluecloud_shadow_far, None),
        config: CvarBinding::NONE,
        implementations: [impl App {
            fn cvar_set_bluecloud_shadow_far(app: &mut Self, name: &str, value: &str) -> Result<(), String> {
                app.video.blue_water_environment.cloud_shadow_far = App::parse_cvar_finite(name, value)?.clamp(0.0, 200000.0);
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }
        }]
    }
    APP_R_BLUECLOUDFARSTEPSCALE {
        runtime: CvarDef::new("r_blueCloudFarStepScale", "1", "1..4",
            "Distant primary-ray step multiplier. 1 native; try 1.5/2. Ramps for cloud entry 1500..5000m away, preserves near-ray steps, max distance and iteration limit. May miss thin distant wisps.", CvarType::String, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.blue_water_environment.cloud_far_step_scale.to_string()),
            |app, value| App::cvar_set_bluecloud_far_step_scale(app, APP_R_BLUECLOUDFARSTEPSCALE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_bluecloud_far_step_scale, None),
        config: CvarBinding::NONE,
        implementations: [impl App {
            fn cvar_set_bluecloud_far_step_scale(app: &mut Self, name: &str, value: &str) -> Result<(), String> {
                app.video.blue_water_environment.cloud_far_step_scale = App::parse_cvar_finite(name, value)?.clamp(1.0, 4.0);
                app.sync_post_effects(); app.publish_ui(); Ok(())
            }
        }]
    }
    APP_R_BLUESKYALTITUDE {
        runtime:CvarDef::new("r_blueSkyAltitude","","-1000.0..15000.0","Cloud base (m)",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.altitude.to_string()),|app,value|App::cvar_set_bluesky_altitude(app,APP_R_BLUESKYALTITUDE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_altitude,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.altitude=v.clamp(-1000.0, 15000.0) as f32;}}}),archive:Some((27300,|state|state.video.blue_water_environment.altitude.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_altitude(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.altitude=App::parse_cvar_finite(name,value)?.clamp(-1000.0,15000.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYTHICKNESS {
        runtime:CvarDef::new("r_blueSkyThickness","","50.0..12000.0","Cloud thickness (m)",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.thickness.to_string()),|app,value|App::cvar_set_bluesky_thickness(app,APP_R_BLUESKYTHICKNESS.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_thickness,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.thickness=v.clamp(50.0, 12000.0) as f32;}}}),archive:Some((27301,|state|state.video.blue_water_environment.thickness.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_thickness(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.thickness=App::parse_cvar_finite(name,value)?.clamp(50.0,12000.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYHORIZON {
        runtime:CvarDef::new("r_blueSkyHorizon","","0.0..1.0","Horizon coverage",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.horizon.to_string()),|app,value|App::cvar_set_bluesky_horizon(app,APP_R_BLUESKYHORIZON.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_horizon,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.horizon=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27302,|state|state.video.blue_water_environment.horizon.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_horizon(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.horizon=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYAMBIENT {
        runtime:CvarDef::new("r_blueSkyAmbient","","0.0..3.0","Cloud ambient light",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ambient.to_string()),|app,value|App::cvar_set_bluesky_ambient(app,APP_R_BLUESKYAMBIENT.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_ambient,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.ambient=v.clamp(0.0, 3.0) as f32;}}}),archive:Some((27303,|state|state.video.blue_water_environment.ambient.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_ambient(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.ambient=App::parse_cvar_finite(name,value)?.clamp(0.0,3.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYBASESHADOW {
        runtime:CvarDef::new("r_blueSkyBaseShadow","","0.0..1.0","Cloud base shadow",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.base_shadow.to_string()),|app,value|App::cvar_set_bluesky_base_shadow(app,APP_R_BLUESKYBASESHADOW.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_base_shadow,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.base_shadow=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27304,|state|state.video.blue_water_environment.base_shadow.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_base_shadow(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.base_shadow=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYHIGHAMOUNT {
        runtime:CvarDef::new("r_blueSkyHighAmount","","0.0..1.0","High cloud amount",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.high_amount.to_string()),|app,value|App::cvar_set_bluesky_high_amount(app,APP_R_BLUESKYHIGHAMOUNT.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_high_amount,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.high_amount=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27305,|state|state.video.blue_water_environment.high_amount.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_high_amount(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.high_amount=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYHIGHALTITUDE {
        runtime:CvarDef::new("r_blueSkyHighAltitude","","2000.0..20000.0","High cloud altitude (m)",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.high_altitude.to_string()),|app,value|App::cvar_set_bluesky_high_altitude(app,APP_R_BLUESKYHIGHALTITUDE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_high_altitude,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.high_altitude=v.clamp(2000.0, 20000.0) as f32;}}}),archive:Some((27306,|state|state.video.blue_water_environment.high_altitude.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_high_altitude(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.high_altitude=App::parse_cvar_finite(name,value)?.clamp(2000.0,20000.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONPHASE {
        runtime:CvarDef::new("r_blueSkyMoonPhase","","0.0..1.0","Moon phase",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_phase.to_string()),|app,value|App::cvar_set_bluesky_moon_phase(app,APP_R_BLUESKYMOONPHASE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_phase,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_phase=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27307,|state|state.video.blue_water_environment.moon_phase.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_phase(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_phase=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONINTENSITY {
        runtime:CvarDef::new("r_blueSkyMoonIntensity","0.8","0..16","Authored Blue Water world moon intensity. Effective only when r_blueSkyMoonIntensityCustom is 1; otherwise the lunar phase controls illumination.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_intensity.to_string()),|app,value|App::cvar_set_bluesky_moon_intensity(app,APP_R_BLUESKYMOONINTENSITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_intensity,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_intensity=v.clamp(0.0,16.0);}}}),archive:Some((27332,|state|state.video.blue_water_environment.moon_intensity.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_intensity(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_intensity=App::parse_cvar_finite(name,value)?.clamp(0.0,16.0); app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONINTENSITYCUSTOM {
        runtime:CvarDef::new("r_blueSkyMoonIntensityCustom","0","0|1","0 automatic intensity from moon phase; 1 use r_blueSkyMoonIntensity (independent of moon position lock).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_intensity_custom.to_string()),|app,value|App::cvar_set_bluesky_moon_intensity_custom(app,APP_R_BLUESKYMOONINTENSITYCUSTOM.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_intensity_custom,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {settings.blue_water_environment.moon_intensity_custom=parse_bool(value).unwrap_or(settings.blue_water_environment.moon_intensity_custom);}),archive:Some((27333,|state|state.video.blue_water_environment.moon_intensity_custom.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_intensity_custom(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_intensity_custom=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONELEVATION {
        runtime:CvarDef::new("r_blueSkyMoonElevation","","-90.0..90.0","Moon elevation",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_elevation.to_string()),|app,value|App::cvar_set_bluesky_moon_elevation(app,APP_R_BLUESKYMOONELEVATION.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_elevation,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_elevation=v.clamp(-90.0, 90.0) as f32;}}}),archive:Some((27308,|state|state.video.blue_water_environment.moon_elevation.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_elevation(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_elevation=App::parse_cvar_finite(name,value)?.clamp(-90.0,90.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONAZIMUTH {
        runtime:CvarDef::new("r_blueSkyMoonAzimuth","","0.0..360.0","Moon azimuth",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_azimuth.to_string()),|app,value|App::cvar_set_bluesky_moon_azimuth(app,APP_R_BLUESKYMOONAZIMUTH.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_azimuth,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_azimuth=v.clamp(0.0, 360.0) as f32;}}}),archive:Some((27309,|state|state.video.blue_water_environment.moon_azimuth.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_azimuth(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_azimuth=App::parse_cvar_finite(name,value)?.clamp(0.0,360.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAINIGHTTINT {
        runtime: CvarDef::new("r_ponlaiNightTint", "", "r g b (0..1)",
            "Ponlai night display white balance. RGB ratios, not light intensity; white is neutral.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(ponlai_night_tint_text(app.video.blue_water_environment.ponlai_night_tint)),
            |app, value| App::cvar_set_ponlai_night_tint(app, "r_ponlaiNightTint", &value.to_string()),
        ).with_text_setter(App::cvar_set_ponlai_night_tint, None),
        config: CvarBinding {
            load_video: Some(|settings, _, value, _| {
                if let Some(rgb) = parse_vec3(value).filter(|rgb| rgb.iter().all(|v| v.is_finite())) {
                    settings.blue_water_environment.ponlai_night_tint = rgb.map(|v| v.clamp(0.0, 1.0));
                }
            }),
            archive: Some((37400, |state| ponlai_night_tint_text(state.video.blue_water_environment.ponlai_night_tint))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ponlai_night_tint(&mut self, name: &str, value: &str) -> Result<(), String> {
                let rgb: [f32; 3] = Self::parse_cvar_floats(name, value)?;
                self.video.blue_water_environment.ponlai_night_tint = rgb.map(|v| v.clamp(0.0, 1.0));
                self.sync_post_effects(); self.mark_config_dirty(); self.publish_ui(); Ok(())
            }
        }]
    }
    APP_R_PONLAINIGHTTINTSTRENGTH {
        runtime: CvarDef::new("r_ponlaiNightTintStrength", "1", "0..1",
            "Blend neutral to selected Ponlai night white balance. Does not change exposure or illumination.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.blue_water_environment.ponlai_night_tint_strength.to_string()),
            |app, value| App::cvar_set_ponlai_night_tint_strength(app, "r_ponlaiNightTintStrength", &value.to_string()),
        ).with_text_setter(App::cvar_set_ponlai_night_tint_strength, None),
        config: CvarBinding {
            load_video: Some(|settings, _, value, _| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.blue_water_environment.ponlai_night_tint_strength = v.clamp(0.0, 1.0); } }
            }),
            archive: Some((37401, |state| state.video.blue_water_environment.ponlai_night_tint_strength.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ponlai_night_tint_strength(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.blue_water_environment.ponlai_night_tint_strength = Self::parse_cvar_finite(name, value)?.clamp(0.0, 1.0);
                self.sync_post_effects(); self.mark_config_dirty(); self.publish_ui(); Ok(())
            }
        }]
    }
    APP_R_PONLAIWEATHER {
        runtime:CvarDef::new("r_ponlaiWeather","","0..6","Ponlai cached sky weather: 0 clear, 1 fair, 2 cloudy, 3 overcast, 4 rain, 5 storm, 6 fog. Local precipitation is set on Weather.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ponlai_weather.to_string()),|app,value|App::cvar_set_ponlai_weather(app,APP_R_PONLAIWEATHER.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_weather,None),
        config:CvarBinding {load_video:Some(|settings,name,value,_context| {let s=&mut settings.blue_water_environment;if let Ok(v)=value.trim().parse::<u8>().ok().filter(|v|*v<=6).ok_or_else(||format!("{name} expects 0..6")) {s.ponlai_weather=v;}}),archive:Some((27334,|state|{let s=state.video.blue_water_environment;s.ponlai_weather.to_string()})),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_weather(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;s.ponlai_weather=value.trim().parse::<u8>().ok().filter(|v|*v<=6).ok_or_else(||format!("{name} expects 0..6"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDCOVER {
        runtime:CvarDef::new("r_ponlaiCloudCover","","1, 4 or 7 numbers","Ponlai coverage per weather (clear fair cloudy overcast rain storm fog); one number edits the selected weather. -1 resets to native coverage.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_cloud_cover)),|app,value|App::cvar_set_ponlai_cloud_cover(app,APP_R_PONLAICLOUDCOVER.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_cloud_cover,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;if let Some(v)=parse_ponlai_cover(value,s.ponlai_cloud_cover,None) {s.ponlai_cloud_cover=v;}}),archive:Some((27337,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_cloud_cover))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_cloud_cover(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_cloud_cover=parse_ponlai_cover(value,s.ponlai_cloud_cover,Some(w)).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIDAYFOG {
        runtime:CvarDef::new("r_ponlaiDayFog","","0|1","Ponlai day fog layer under a clear or fair sky (upstream dayFog).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(u8::from(app.video.blue_water_environment.ponlai_day_fog).to_string()),|app,value|App::cvar_set_ponlai_day_fog(app,APP_R_PONLAIDAYFOG.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_day_fog,None),
        config:CvarBinding {load_video:Some(|settings,name,value,_context| {let s=&mut settings.blue_water_environment;if let Ok(v)=parse_bool(value).ok_or_else(||format!("{name} expects 0/1")) {s.ponlai_day_fog=v;}}),archive:Some((27338,|state|{let s=state.video.blue_water_environment;u8::from(s.ponlai_day_fog).to_string()})),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_day_fog(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;s.ponlai_day_fog=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAISEAFOG {
        runtime:CvarDef::new("r_ponlaiSeaFog","","0|1","Ponlai deep sea fog (upstream seaFog).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(u8::from(app.video.blue_water_environment.ponlai_sea_fog).to_string()),|app,value|App::cvar_set_ponlai_sea_fog(app,APP_R_PONLAISEAFOG.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_sea_fog,None),
        config:CvarBinding {load_video:Some(|settings,name,value,_context| {let s=&mut settings.blue_water_environment;if let Ok(v)=parse_bool(value).ok_or_else(||format!("{name} expects 0/1")) {s.ponlai_sea_fog=v;}}),archive:Some((27339,|state|{let s=state.video.blue_water_environment;u8::from(s.ponlai_sea_fog).to_string()})),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_sea_fog(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;s.ponlai_sea_fog=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDDENSITY {
        runtime:CvarDef::new("r_ponlaiCloudDensity","","0.05..4.0","Cloud extinction multiplier per weather. One value edits the selected preset, seven edit all.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.density)),|app,value|App::cvar_set_ponlai_density(app,APP_R_PONLAICLOUDDENSITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_density,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.density,w) {s.ponlai_tune.density=v.map(|x|x.clamp(0.05,4.0));}}),archive:Some((37411,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.density))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_density(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.density=parse_ponlai_tune(value,s.ponlai_tune.density,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?.map(|x|x.clamp(0.05,4.0));app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICIRRUS {
        runtime:CvarDef::new("r_ponlaiCirrus","","0.0..1.0","High cirrus amount per weather. One value edits the selected preset, seven edit all.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.cirrus)),|app,value|App::cvar_set_ponlai_cirrus(app,APP_R_PONLAICIRRUS.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_cirrus,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.cirrus,w) {s.ponlai_tune.cirrus=v.map(|x|x.clamp(0.0,1.0));}}),archive:Some((37412,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.cirrus))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_cirrus(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.cirrus=parse_ponlai_tune(value,s.ponlai_tune.cirrus,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?.map(|x|x.clamp(0.0,1.0));app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDBASE {
        runtime:CvarDef::new("r_ponlaiCloudBase","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Cloud base (m).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.base)),|app,value|App::cvar_set_ponlai_base(app,APP_R_PONLAICLOUDBASE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_base,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.base,w) {s.ponlai_tune.base=v;}}),archive:Some((27335,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.base))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_base(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.base=parse_ponlai_tune(value,s.ponlai_tune.base,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDTOP {
        runtime:CvarDef::new("r_ponlaiCloudTop","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Cloud top (m).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.top)),|app,value|App::cvar_set_ponlai_top(app,APP_R_PONLAICLOUDTOP.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_top,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.top,w) {s.ponlai_tune.top=v;}}),archive:Some((27336,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.top))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_top(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.top=parse_ponlai_tune(value,s.ponlai_tune.top,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDTYPE {
        runtime:CvarDef::new("r_ponlaiCloudType","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Cloud type 0..1.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.kind)),|app,value|App::cvar_set_ponlai_kind(app,APP_R_PONLAICLOUDTYPE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_kind,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.kind,w) {s.ponlai_tune.kind=v;}}),archive:Some((27340,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.kind))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_kind(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.kind=parse_ponlai_tune(value,s.ponlai_tune.kind,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDSPREAD {
        runtime:CvarDef::new("r_ponlaiCloudSpread","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Cloud type spread 0..1.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.spread)),|app,value|App::cvar_set_ponlai_spread(app,APP_R_PONLAICLOUDSPREAD.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_spread,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.spread,w) {s.ponlai_tune.spread=v;}}),archive:Some((27341,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.spread))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_spread(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.spread=parse_ponlai_tune(value,s.ponlai_tune.spread,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDFARFADE {
        runtime:CvarDef::new("r_ponlaiCloudFarFade","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Legacy normalized cloud draw distance: 1 = 45 km, 0 = 200 km (capped legacy mapping). Prefer r_ponlaiCloudDrawDistance.",CvarType::String,CvarFlags::NONE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.far_fade)),|app,value|App::cvar_set_ponlai_far_fade(app,APP_R_PONLAICLOUDFARFADE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_far_fade,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.far_fade,w) {s.ponlai_tune.far_fade=v;}}),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_far_fade(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.far_fade=parse_ponlai_tune(value,s.ponlai_tune.far_fade,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDDRAWDISTANCE {
        runtime:CvarDef::new("r_ponlaiCloudDrawDistance","","45..200 km","Ponlai cloud raymarch distance in kilometres. One value edits selected weather, seven values edit all presets.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.draw_distance_km())),|app,value|App::cvar_set_ponlai_draw_distance(app,APP_R_PONLAICLOUDDRAWDISTANCE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_draw_distance,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.draw_distance_km(),w) {s.ponlai_tune.set_draw_distance_km(v);}}),archive:Some((27342,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.draw_distance_km()))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_draw_distance(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));let v=parse_ponlai_tune(value,s.ponlai_tune.draw_distance_km(),w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;s.ponlai_tune.set_draw_distance_km(v);app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHORIZONCLOUD {
        runtime:CvarDef::new("r_ponlaiHorizonCloud","","0..1","Additive distant cloud coloration per weather; does not attenuate celestial glow. 0 disables it.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.horizon_cloud)),|app,value|App::cvar_set_ponlai_horizon_cloud(app,APP_R_PONLAIHORIZONCLOUD.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_horizon_cloud,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.horizon_cloud,w) {s.ponlai_tune.horizon_cloud=v.map(|x|x.clamp(0.0,1.0));}}),archive:Some((36499,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.horizon_cloud))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_horizon_cloud(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.horizon_cloud=parse_ponlai_tune(value,s.ponlai_tune.horizon_cloud,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?.map(|x|x.clamp(0.0,1.0));app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAISHADOWDENSITY {
        runtime:CvarDef::new("r_ponlaiShadowDensity","","1, 4 or 7 numbers","Upstream sky tunable per weather (clear fair cloudy overcast rain storm fog), or one value for the selected weather. Cloud shadow density (cloudy through fog).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.shadow_density)),|app,value|App::cvar_set_ponlai_shadow_density(app,APP_R_PONLAISHADOWDENSITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_shadow_density,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.shadow_density,w) {s.ponlai_tune.shadow_density=v;}}),archive:Some((27343,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.shadow_density))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_shadow_density(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(6));s.ponlai_tune.shadow_density=parse_ponlai_tune(value,s.ponlai_tune.shadow_density,w).ok_or_else(||format!("{name} expects 1, 4 or 7 numbers"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHAZE {
        runtime:CvarDef::new("r_ponlaiHaze","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Weather haze amount (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.haze)),|app,value|App::cvar_set_ponlai_haze(app,APP_R_PONLAIHAZE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_haze,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.haze,w) {s.ponlai_tune.haze=v;}}),archive:Some((27344,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.haze))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_haze(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.haze=parse_ponlai_tune(value,s.ponlai_tune.haze,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHAZESIGMARED {
        runtime:CvarDef::new("r_ponlaiHazeSigmaRed","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Haze red extinction scale (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.sigma_red)),|app,value|App::cvar_set_ponlai_sigma_red(app,APP_R_PONLAIHAZESIGMARED.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_sigma_red,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.sigma_red,w) {s.ponlai_tune.sigma_red=v;}}),archive:Some((27345,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.sigma_red))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_sigma_red(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.sigma_red=parse_ponlai_tune(value,s.ponlai_tune.sigma_red,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHAZESIGMABLUE {
        runtime:CvarDef::new("r_ponlaiHazeSigmaBlue","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Haze blue extinction scale (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.sigma_blue)),|app,value|App::cvar_set_ponlai_sigma_blue(app,APP_R_PONLAIHAZESIGMABLUE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_sigma_blue,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.sigma_blue,w) {s.ponlai_tune.sigma_blue=v;}}),archive:Some((27346,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.sigma_blue))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_sigma_blue(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.sigma_blue=parse_ponlai_tune(value,s.ponlai_tune.sigma_blue,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIAEROSOLSCALE {
        runtime:CvarDef::new("r_ponlaiAerosolScale","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Aerosol share scale (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.aerosol_scale)),|app,value|App::cvar_set_ponlai_aerosol_scale(app,APP_R_PONLAIAEROSOLSCALE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_aerosol_scale,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.aerosol_scale,w) {s.ponlai_tune.aerosol_scale=v;}}),archive:Some((27358,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.aerosol_scale))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_aerosol_scale(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.aerosol_scale=parse_ponlai_tune(value,s.ponlai_tune.aerosol_scale,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIAEROSOLHEIGHT {
        runtime:CvarDef::new("r_ponlaiAerosolHeight","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Aerosol scale height (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.aerosol_height)),|app,value|App::cvar_set_ponlai_aerosol_height(app,APP_R_PONLAIAEROSOLHEIGHT.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_aerosol_height,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.aerosol_height,w) {s.ponlai_tune.aerosol_height=v;}}),archive:Some((27360,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.aerosol_height))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_aerosol_height(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.aerosol_height=parse_ponlai_tune(value,s.ponlai_tune.aerosol_height,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHAZETOPSCALE {
        runtime:CvarDef::new("r_ponlaiHazeTopScale","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Haze ground layer top scale (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.top_scale)),|app,value|App::cvar_set_ponlai_top_scale(app,APP_R_PONLAIHAZETOPSCALE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_top_scale,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.top_scale,w) {s.ponlai_tune.top_scale=v;}}),archive:Some((27362,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.top_scale))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_top_scale(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.top_scale=parse_ponlai_tune(value,s.ponlai_tune.top_scale,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIHAZEWIDTHSCALE {
        runtime:CvarDef::new("r_ponlaiHazeWidthScale","","4 numbers","Upstream sky tunable per weather (clear fair cloudy overcast), or one value for the selected weather. Haze ground layer width scale (cloudy/overcast).",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(ponlai_tune_text(&app.video.blue_water_environment.ponlai_tune.width_scale)),|app,value|App::cvar_set_ponlai_width_scale(app,APP_R_PONLAIHAZEWIDTHSCALE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_width_scale,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {let s=&mut settings.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));if let Some(v)=parse_ponlai_tune(value,s.ponlai_tune.width_scale,w) {s.ponlai_tune.width_scale=v;}}),archive:Some((27363,|state|ponlai_tune_text(&state.video.blue_water_environment.ponlai_tune.width_scale))),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_width_scale(app:&mut Self,name:&str,value:&str)->Result<(),String>{let s=&mut app.video.blue_water_environment;let w=usize::from(s.ponlai_weather.min(3));s.ponlai_tune.width_scale=parse_ponlai_tune(value,s.ponlai_tune.width_scale,w).ok_or_else(||format!("{name} expects 4 numbers or 1"))?;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYRAYLEIGH {
        runtime:CvarDef::new("r_blueSkyRayleigh","","0.0..1.5","Rayleigh / blue scattering",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.rayleigh.to_string()),|app,value|App::cvar_set_bluesky_rayleigh(app,APP_R_BLUESKYRAYLEIGH.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_rayleigh,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.rayleigh=v.clamp(0.0, 1.5) as f32;}}}),archive:Some((27310,|state|state.video.blue_water_environment.rayleigh.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_rayleigh(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.rayleigh=App::parse_cvar_finite(name,value)?.clamp(0.0,1.5) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYTURBIDITY {
        runtime:CvarDef::new("r_blueSkyTurbidity","","1.0..10.0","Atmospheric turbidity",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.turbidity.to_string()),|app,value|App::cvar_set_bluesky_turbidity(app,APP_R_BLUESKYTURBIDITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_turbidity,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.turbidity=v.clamp(1.0, 10.0) as f32;}}}),archive:Some((27311,|state|state.video.blue_water_environment.turbidity.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_turbidity(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.turbidity=App::parse_cvar_finite(name,value)?.clamp(1.0,10.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMIE {
        runtime:CvarDef::new("r_blueSkyMie","","0.0..2.0","Mie / sun aureole",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.mie.to_string()),|app,value|App::cvar_set_bluesky_mie(app,APP_R_BLUESKYMIE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_mie,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.mie=v.clamp(0.0, 2.0) as f32;}}}),archive:Some((27312,|state|state.video.blue_water_environment.mie.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_mie(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.mie=App::parse_cvar_finite(name,value)?.clamp(0.0,2.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMIEG {
        runtime:CvarDef::new("r_blueSkyMieG","","0.0..0.95","Mie directionality",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.mie_g.to_string()),|app,value|App::cvar_set_bluesky_mie_g(app,APP_R_BLUESKYMIEG.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_mie_g,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.mie_g=v.clamp(0.0, 0.95) as f32;}}}),archive:Some((27313,|state|state.video.blue_water_environment.mie_g.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_mie_g(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.mie_g=App::parse_cvar_finite(name,value)?.clamp(0.0,0.95) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMULTIPLE {
        runtime:CvarDef::new("r_blueSkyMultiple","","0.0..3.0","Multiple scattering",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.multiple.to_string()),|app,value|App::cvar_set_bluesky_multiple(app,APP_R_BLUESKYMULTIPLE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_multiple,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.multiple=v.clamp(0.0, 3.0) as f32;}}}),archive:Some((27314,|state|state.video.blue_water_environment.multiple.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_multiple(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.multiple=App::parse_cvar_finite(name,value)?.clamp(0.0,3.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYVISIBILITY {
        runtime:CvarDef::new("r_blueSkyVisibility","","200.0..100000.0","Haze visibility (m)",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.visibility.to_string()),|app,value|App::cvar_set_bluesky_visibility(app,APP_R_BLUESKYVISIBILITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_visibility,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.visibility=v.clamp(200.0, 100000.0) as f32;}}}),archive:Some((27318,|state|state.video.blue_water_environment.visibility.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_visibility(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.visibility=App::parse_cvar_finite(name,value)?.clamp(200.0,100000.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUECLOUDQUALITY {
        runtime:CvarDef::new("r_blueCloudQuality","4","0..4","Blue Water clouds: 0 Low, 1 Medium, 2 High, 3 Ultra, 4 match sky quality. Controls march detail, lighting and cloud shadow budgets independently of the sky.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.cloud_quality.to_string()),|app,value|App::cvar_set_bluecloud_quality(app,APP_R_BLUECLOUDQUALITY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluecloud_quality,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.cloud_quality=v.clamp(0.0, 4.0) as u8;}}}),archive:Some((27328,|state|state.video.blue_water_environment.cloud_quality.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluecloud_quality(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.cloud_quality=App::parse_cvar_finite(name,value)?.clamp(0.0,4.0) as u8; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYGENUS {
        runtime:CvarDef::new("r_blueSkyGenus","","0..7","Native cloud type",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.genus.to_string()),|app,value|App::cvar_set_bluesky_genus(app,APP_R_BLUESKYGENUS.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_genus,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.genus=v.clamp(0.0, 7.0) as u8;}}}),archive:Some((27320,|state|state.video.blue_water_environment.genus.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_genus(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.genus=App::parse_cvar_finite(name,value)?.clamp(0.0,7.0) as u8; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYHIGHGENUS {
        runtime:CvarDef::new("r_blueSkyHighGenus","","0..3","High clouds",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.high_genus.to_string()),|app,value|App::cvar_set_bluesky_high_genus(app,APP_R_BLUESKYHIGHGENUS.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_high_genus,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.high_genus=v.clamp(0.0, 3.0) as u8;}}}),archive:Some((27321,|state|state.video.blue_water_environment.high_genus.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_high_genus(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.high_genus=App::parse_cvar_finite(name,value)?.clamp(0.0,3.0) as u8; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONCUSTOM {
        runtime:CvarDef::new("r_blueSkyMoonCustom","","0..1","Manual moon position",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_custom.to_string()),|app,value|App::cvar_set_bluesky_moon_custom(app,APP_R_BLUESKYMOONCUSTOM.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_custom,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {settings.blue_water_environment.moon_custom=parse_bool(value).unwrap_or(settings.blue_water_environment.moon_custom);}),archive:Some((27323,|state|state.video.blue_water_environment.moon_custom.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_custom(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_custom=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    // One saved strength, routed to the bake or live pass by the relighting mode.
    APP_R_RELIGHTSUNCOLORMODE {
        runtime: CvarDef::new("r_relightSunColorMode", "1", "0..2", "Sun color source: 0 automatic (sky-driven), 1 authored map q3map_sun, 2 custom r_sunColor. Setting r_sunColor selects custom.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.relight_sun_color_mode as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.relight_sun_color_mode = value as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.parse::<u8>() { settings.relight_sun_color_mode = v.min(2); }
        }), archive: Some((37000, |state| state.video.relight_sun_color_mode.to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_RELIGHTSKYCOLORMODE {
        runtime: CvarDef::new("r_relightSkyColorMode", "0", "0..2", "Relight sky color source: 0 automatic, 1 authored map, 2 custom.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.relight_sky_color_mode as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.relight_sky_color_mode = value as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.parse::<u8>() { settings.relight_sky_color_mode = v.min(2); }
        }), archive: Some((37002, |state| state.video.relight_sky_color_mode.to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_RELIGHTSKYCOLOR {
        runtime: CvarDef::new("r_relightSkyColor", "1 1 1", "R G B", "Custom relight sky RGB; independent of sky display.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.relight_sky_color.map(|x| x.to_string()).join(" ")),
            |app, value| {
                let color = parse_vec3(&value.to_string()).ok_or_else(|| "Expected R G B".to_owned())?;
                if color.iter().any(|v| !v.is_finite()) { return Err("Expected finite RGB".into()); }
                app.video.relight_sky_color = color.map(|v| v.clamp(0.0,1.0));
                app.video.relight_sky_color_mode = 2;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Some(v) = parse_vec3(value).filter(|v| v.iter().all(|c| c.is_finite())) { settings.relight_sky_color = v.map(|x| x.clamp(0.0,1.0)); }
        }), archive: Some((37003, |state| state.video.relight_sky_color.map(|x| x.to_string()).join(" "))), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_BAKEDLIVEWORLDSHADOWS {
        runtime: CvarDef::new("r_bakedLiveWorldShadows", "0", "0..1", "Baked relighting with Realistic shadows: 0 world shadows stay baked, only players/models cast live shadows; 1 world shadows within 150 m are drawn live by the shadow maps (slower).",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.baked_live_world_shadows)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.baked_live_world_shadows = value != 0;
                app.sync_cascaded_shadows(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding { load_video: Some(|settings, _, value, _| {
            if let Ok(v) = value.parse::<u8>() { settings.baked_live_world_shadows = v != 0; }
        }), archive: Some((37004, |state| u8::from(state.video.baked_live_world_shadows).to_string())), ..CvarBinding::NONE },
        implementations: []
    }
    APP_R_BLUESKYWORLDLIGHTING {
        runtime:CvarDef::new("r_blueSkyWorldLighting","1","0..1","World day/night sky lighting strength: 0 off, 1 full. Baked composes the adjustment into cached lighting; Realtime uses live sky shading and CSM shadows. Lighting is independent of the visible sky and r_fastsky.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.sky_world_lighting_strength.to_string()),|app,value|App::cvar_set_bluesky_world_lighting(app,APP_R_BLUESKYWORLDLIGHTING.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_world_lighting,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.sky_world_lighting_strength=v.clamp(0.0,1.0);}}}),archive:Some((27324,|state|state.video.sky_world_lighting_strength.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_world_lighting(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.sky_world_lighting_strength=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0);app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYFILMIC {
        runtime:CvarDef::new("r_blueSkyFilmic","1","0|1","Sky-referenced exposure (eye adaptation, AgX, night readability); active only under the Blue Water sky",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.filmic.to_string()),|app,value|App::cvar_set_bluesky_filmic(app,APP_R_BLUESKYFILMIC.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_filmic,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {settings.blue_water_environment.filmic=parse_bool(value).unwrap_or(settings.blue_water_environment.filmic);}),archive:Some((27326,|state|state.video.blue_water_environment.filmic.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_filmic(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.filmic=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYNIGHTSKY {
        runtime:CvarDef::new("r_blueSkyNightSky","0","0.0..1.0","Night glow for the selected procedural sky, environment lighting and water reflections; direct moonlight unchanged",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.night_sky.to_string()),|app,value|App::cvar_set_bluesky_night_sky(app,APP_R_BLUESKYNIGHTSKY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_night_sky,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.night_sky=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27327,|state|state.video.blue_water_environment.night_sky.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_night_sky(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.night_sky=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAISUNSETHAZEAB {
        runtime:CvarDef::new("r_ponlaiSunsetHazeAB","0","0|1|2|3","Ponlai sunset (bits): 1 experimental low-sun haze balance (warm haze, luminous solar disc); 2 low-sun exposure hold (the sky darkens up to 4.5 stops as the sun nears the horizon, so the sun and the glow round it stay visible; the map is unchanged); 3 both.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ponlai_sunset_haze_ab.to_string()),|app,value|App::cvar_set_ponlai_sunset_haze_ab(app,APP_R_PONLAISUNSETHAZEAB.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_sunset_haze_ab,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.trim().parse::<u8>() {settings.blue_water_environment.ponlai_sunset_haze_ab=v.min(3);}}),archive:Some((27379,|state|state.video.blue_water_environment.ponlai_sunset_haze_ab.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_sunset_haze_ab(app:&mut Self,name:&str,value:&str)->Result<(),String>{let v=match value.trim(){"true"=>1,"false"=>0,v=>v.parse::<u8>().ok().filter(|v|*v<=3).ok_or_else(||format!("{name} expects 0..3"))?};app.video.blue_water_environment.ponlai_sunset_haze_ab=v;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIEXPOSURE {
        runtime:CvarDef::new("r_ponlaiExposure","0","-8..8","Ponlai: upstream's exposure offset in stops, added to the sky's metered exposure (negative = darker sky, ocean reflections and sun). The map is not exposed by Ponlai and is unchanged.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ponlai_exposure.to_string()),|app,value|App::cvar_set_ponlai_exposure(app,APP_R_PONLAIEXPOSURE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_exposure,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.trim().parse::<f32>() {if v.is_finite() {settings.blue_water_environment.ponlai_exposure=v.clamp(-8.0,8.0);}}}),archive:Some((27378,|state|state.video.blue_water_environment.ponlai_exposure.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_exposure(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.ponlai_exposure=App::parse_cvar_finite(name,value)?.clamp(-8.0,8.0) as f32;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAICLOUDREFRESHPASSES {
        runtime: CvarDef::new("r_ponlaiCloudRefreshPasses", "4", "1..12",
            "Ponlai: samples per pixel when drifting clouds are captured again in the background. GPU cost is proportional; fewer = more grain. 12 matches a still sky. Captures for changed settings always use 12.",
            CvarType::Int { min: 1, max: 12 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.blue_water_environment.ponlai_motion_cycles)),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_water_environment.ponlai_motion_cycles = value.clamp(1, 12) as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.trim().parse::<u8>() { settings.blue_water_environment.ponlai_motion_cycles = v.clamp(1, 12); }
            }),
            archive: Some((27383, |state| state.video.blue_water_environment.ponlai_motion_cycles.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_PONLAISUNMIRAGE {
        runtime:CvarDef::new("r_ponlaiSunMirage","1","0..2","Ponlai: how strongly the air near the horizon distorts a low sun (flattened disc, shimmering stepped edges, mirrored foot at the horizon). Starts at 10 degrees and grows as the sun sets; 0 off. Display only: no sky recapture.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ponlai_sun_mirage.to_string()),|app,value|App::cvar_set_ponlai_sun_mirage(app,APP_R_PONLAISUNMIRAGE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_sun_mirage,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.trim().parse::<f32>() {if v.is_finite() {settings.blue_water_environment.ponlai_sun_mirage=v.clamp(0.0,2.0);}}}),archive:Some((27381,|state|state.video.blue_water_environment.ponlai_sun_mirage.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_sun_mirage(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.ponlai_sun_mirage=App::parse_cvar_finite(name,value)?.clamp(0.0,2.0) as f32;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_PONLAIMAPGRADE {
        runtime:CvarDef::new("r_ponlaiMapGrade","1","0..1","Ponlai: the sky's display grade in the light on the map, models and players, so they match the sky and the ocean. Fades out where no daylight reaches; no work per pixel. 0 off, 1 full, between them a blend. Effects are not graded.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.ponlai_map_grade.to_string()),|app,value|App::cvar_set_ponlai_map_grade(app,APP_R_PONLAIMAPGRADE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_ponlai_map_grade,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.trim().parse::<f32>() {if v.is_finite() {settings.blue_water_environment.ponlai_map_grade=v.clamp(0.0,1.0);}}}),archive:Some((27382,|state|state.video.blue_water_environment.ponlai_map_grade.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_ponlai_map_grade(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.ponlai_map_grade=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32;app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYSUNSIZE {
        runtime:CvarDef::new("r_blueSkySunSize","1","0.1..30","Apparent size of the Blue Water sun disc and corona (1 upstream); sunlight unchanged",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.sun_size.to_string()),|app,value|App::cvar_set_bluesky_sun_size(app,APP_R_BLUESKYSUNSIZE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_sun_size,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.sun_size=v.clamp(0.1, 30.0);}}}),archive:Some((36368,|state|state.video.blue_water_environment.sun_size.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_sun_size(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.sun_size=App::parse_cvar_finite(name,value)?.clamp(0.1,30.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONSIZE {
        runtime:CvarDef::new("r_blueSkyMoonSize","1","0.1..30","Apparent size of the Blue Water moon disc and halo (1 upstream); moonlight unchanged",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_size.to_string()),|app,value|App::cvar_set_bluesky_moon_size(app,APP_R_BLUESKYMOONSIZE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_size,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_size=v.clamp(0.1, 30.0);}}}),archive:Some((36369,|state|state.video.blue_water_environment.moon_size.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_size(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_size=App::parse_cvar_finite(name,value)?.clamp(0.1,30.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }

    APP_R_BLUESKYAERIAL {
        runtime: CvarDef::new("r_blueSkyAerial", "1", "0|1",
            "Blue Water aerial perspective (haze) on opaque map geometry. 0 skips GPU aerial-volume generation AND fullscreen scene compositing; sky dome, cloud shading, authored fog and relighting remain independent.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_water_environment.aerial_perspective as i32),
            |app, value| {
                let CvarValue::Int(enabled) = value else { unreachable!() };
                app.video.blue_water_environment.aerial_perspective = enabled != 0;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.blue_water_environment.aerial_perspective = parse_bool(value)
                    .unwrap_or(settings.blue_water_environment.aerial_perspective);
            }),
            archive: Some((36842, |state| (state.video.blue_water_environment.aerial_perspective as u8).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_BLUESKYDIAG {
        runtime: CvarDef::new("r_blueSkyDiag", "0", "0..15",
            "Session-only Blue Water performance isolation, independent of Relighting: bit 1 skip visible sky pixels, bit 2 skip aerial volume build AND composite, bit 4 skip aerial composite ONLY, bit 8 skip Blue Water scene-light/cloud pass. Combine bits; 0 restores all. Use r_gpuTimings 1 and render_perf_capture for timings. Visually destructive, diagnostic only.",
            CvarType::Int { min: 0, max: 15 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.blue_sky_diag as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                app.video.blue_sky_diag = value as u8;
                app.render_command(RenderCommand::SetBlueSkyDiag(value as u8));
                app.push_console_line(format!("^3BLUE SKY DIAG:^7 {} (1=no BSP sky pixels, 2=no aerial build/composite, 4=no aerial composite, 8=no native scene-light/cloud pass; 0=normal). Use r_gpuTimings 1 and render_perf_capture.", value));
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_SKYBACKEND {
        runtime: CvarDef::new("r_skyBackend", "0", "0|1|2",
            "0 authored JKA sky; 1 Blue Water; 2 cached Ponlai sky. HDR and cloud model are independent. JKA relighting remains separate.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.sky_backend as i32),
            |app, value| {
                let CvarValue::Int(backend) = value else { unreachable!() };
                app.video.sky_backend = backend as u8;
                if backend == 2 { app.video.sky_fractal_override = false; app.video.fast_sky = 0; }
                app.reapply_relighting_sun_for_sky();
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() { settings.sky_backend = mode.min(2); }
            }),
            archive: Some((36370, |state| state.video.sky_backend.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_CLOUDPORTALDEPTH {
        runtime: CvarDef::new("r_cloudPortalDepth", "0", "0|1|2",
            "Sky-portal geometry vs volumetric clouds. 0 clouds draw over portal geometry; 1 depth-only redraw of the portal view; 2 reuse the portal pass depth (no extra draw, needs MSAA off).",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.cloud_portal_depth as i32),
            |app, value| {
                let CvarValue::Int(mode) = value else { unreachable!() };
                app.video.cloud_portal_depth = mode as u8;
                app.sync_post_effects(); app.mark_config_dirty(); app.publish_ui(); Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() { settings.cloud_portal_depth = mode.min(2); }
            }),
            archive: Some((36372, |state| state.video.cloud_portal_depth.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_RELIGHTTIME {
        runtime: CvarDef::new("r_relightTime", "15", "3..27",
            "Simulated time of day for the Relighting slider; 3 = 3 AM, 15 = 3 PM, 27 = next 3 AM. Updates sun and moon positions, not moon phase, baked lighting, sky mode or shadow mode.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.relight_time.to_string()),
            |app, value| App::cvar_set_relighttime(app, APP_R_RELIGHTTIME.entry.name, &value.to_string())
        ).with_text_setter(App::cvar_set_relighttime, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(hour) = value.trim().parse::<f32>() {
                    if hour.is_finite() { settings.relight_time = hour.clamp(3.0, 27.0); }
                }
            }),
            archive: Some((36373, |state| state.video.relight_time.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_relighttime(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let hour = Self::parse_cvar_finite(name, value)? as f32;
                    if !(3.0..=27.0).contains(&hour) { return Err(format!("{name}: expected 3..27")); }
                    self.set_relighting_time(hour);
                    Ok(())
                }
            }
        ]
    }
    APP_R_RELIGHTMATCHSYSTEMTIME {
        runtime: CvarDef::new("r_relightMatchSystemTime", "0", "0|1",
            "Use OS local time for Relighting. Realtime follows the clock (minute resolution); Baked samples it only when the next map loads. 0 uses the saved manual r_relightTime.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.relight_match_system_time)),
            |app, value| {
                let CvarValue::Int(enabled) = value else { unreachable!() };
                app.set_relighting_match_system_time(enabled != 0);
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(enabled) = parse_bool(value) { settings.relight_match_system_time = enabled; }
            }),
            archive: Some((36376, |state| i32::from(state.video.relight_match_system_time).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_SKYTIMESCALE {
        runtime: CvarDef::new("r_skyTimeScale", "0", "0..10000",
            "Realtime Relighting only: plays the time of day at this rate (1 = real time, 10 = 10x, 60 = one hour per minute), moving the sun and moon along the r_relightTime arc and wrapping 27 -> 3. 0 stops and holds the current hour. Not archived.",
            CvarType::Float { min: 0.0, max: 10000.0 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Float(app.sky_time_scale),
            |app, value| {
                let CvarValue::Float(scale) = value else { unreachable!() };
                app.sky_time_scale = if scale.is_finite() { scale.clamp(0.0, 10000.0) } else { 0.0 };
                app.sky_time_play_pending = 0.0;
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }


    APP_R_CLOUDCOVERAGE {
        runtime: CvarDef::new(
                "r_cloudCoverage",
                "",
                "custom",
                "Controls r_cloudCoverage.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_cloudcoverage(app)),
                |app, value| {
                    App::cvar_set_r_cloudcoverage(app, APP_R_CLOUDCOVERAGE.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_cloudcoverage, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.cloud_coverage = value
                            .parse::<f32>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .map(|v| v.clamp(0.0, 1.0))
                            .unwrap_or(settings.cloud_coverage)
                    }
                }),
                archive: Some((67, |state| {
                    let settings = state.video;
                    format!("{:.3}", settings.cloud_coverage)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_cloudcoverage(&self) -> String {
                    format!("{:.3}", self.video.cloud_coverage)
                }
                fn cvar_set_r_cloudcoverage(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.set_cloud_coverage(Self::parse_cvar_finite(name, value)?);
                    Ok(())
                }
            }
        ]
    }







    APP_R_CLOUDRENDERRESOLUTION {
        runtime: CvarDef::new(
                "r_cloudRenderResolution",
                "",
                "custom",
                "Cloud buffer resolution for both JKA and Blue Water clouds: quarter (25%), half (50%), 75, full (100%). Lower resolutions reduce march/reconstruction cost and soften detail; shadow maps are controlled separately by the cloud quality tier.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_cloudrenderresolution(app)),
                |app, value| {
                    App::cvar_set_r_cloudrenderresolution(
                        app,
                        APP_R_CLOUDRENDERRESOLUTION.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_cloudrenderresolution, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.cloud_render_resolution = CloudRenderResolution::from_config(value)
                            .unwrap_or(settings.cloud_render_resolution)
                    }
                }),
                archive: Some((72, |state| {
                    let settings = state.video;
                    format!("{}", settings.cloud_render_resolution.config_value())
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_cloudrenderresolution(&self) -> String {
                    {
                        self.video.cloud_render_resolution.config_value().to_owned()
                    }
                }
                fn cvar_set_r_cloudrenderresolution(
                    &mut self,
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        self.video.cloud_render_resolution = CloudRenderResolution::from_config(value)
                            .ok_or_else(|| format!("{name}: expected full|75|half|quarter"))?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_CLOUDS {
        runtime: CvarDef::new("r_clouds", "1", "0|1|2",
            "0 Off, 1 Blue Water, 2 Ponlai (cached). Choose the sky separately. Fastsky hides clouds.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.cloud_model().to_string()),
            |app, value| App::cvar_set_r_clouds(app, "r_clouds", &value.to_string()))
            .with_text_setter(App::cvar_set_r_clouds, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if value.trim() == "2" { settings.set_cloud_model(2); }
                else if let Some(on) = parse_bool(value) { settings.set_cloud_model(u8::from(on)); }
            }),
            archive: Some((64, |state| state.video.cloud_model().to_string())),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_clouds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let model = if value.trim() == "2" { 2 } else { u8::from(Self::parse_cvar_bool(name, value)?) };
                    self.video.set_cloud_model(model);
                    self.sync_post_effects(); self.mark_config_dirty(); self.publish_ui(); Ok(())
                }
            }
        ]
    }

    APP_R_CLOUDSHADOWS {
        runtime: CvarDef::new(
                "r_cloudShadows",
                "",
                "custom",
                "Controls r_cloudShadows.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_cloudshadows(app)),
                |app, value| {
                    App::cvar_set_r_cloudshadows(app, APP_R_CLOUDSHADOWS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_cloudshadows, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    {
                        settings.cloud_shadows = parse_bool(value).unwrap_or(settings.cloud_shadows)
                    }
                }),
                archive: Some((71, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.cloud_shadows))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_cloudshadows(&self) -> String {
                    bool_value(self.video.cloud_shadows)
                }
                fn cvar_set_r_cloudshadows(&mut self, name: &str, value: &str) -> Result<(), String> {
                    let enabled = Self::parse_cvar_bool(name, value)?;
                    self.video.cloud_shadows = enabled;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }










    APP_R_AURORA {
        runtime: CvarDef::new("r_aurora", "0", "0|1|2",
            "Aurora layer over any sky: 0 off, 1 at night (by the sky clock, or a dark skybox when the sky has none), 2 always. Not drawn with r_fastsky.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_aurora")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORA.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56011, |state| state.video.aurora.text("r_aurora"))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_aurora(app: &mut Self, name: &str, value: &str) -> Result<(), String> {
                app.video.aurora.set_text(name, value)?;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
                Ok(())
            }
        }]
    }

    APP_R_AURORASTYLE {
        runtime: CvarDef::new("r_auroraStyle", "1", "1|2|3",
            "Aurora look: 1 curtains (folded sheets with rays), 2 Nimitz (bright bands across the sky), 3 arc (one soft ribbon).",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraStyle")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORASTYLE.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56012, |state| state.video.aurora.text("r_auroraStyle"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORABRIGHTNESS {
        runtime: CvarDef::new("r_auroraBrightness", "1 1 1", "0..4",
            "Aurora brightness. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraBrightness")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORABRIGHTNESS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56013, |state| state.video.aurora.text("r_auroraBrightness"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAACTIVITY {
        runtime: CvarDef::new("r_auroraActivity", "0.5", "0..1",
            "Aurora activity, calm arcs (0) to a fast rippling storm (1). Curtains style only.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraActivity")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAACTIVITY.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56014, |state| state.video.aurora.text("r_auroraActivity"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORASPEED {
        runtime: CvarDef::new("r_auroraSpeed", "1 1 1", "0..5",
            "Aurora speed: 0 frozen, 1 normal. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraSpeed")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORASPEED.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56015, |state| state.video.aurora.text("r_auroraSpeed"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAPALETTE {
        runtime: CvarDef::new("r_auroraPalette", "0 0 0", "0..5",
            "Aurora colours: 0 natural, 1 green to purple, 2 red, 3 blue, 4 pink, 5 custom (r_auroraLowColor and r_auroraHighColor). Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraPalette")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAPALETTE.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56016, |state| state.video.aurora.text("r_auroraPalette"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORALOWCOLOR {
        runtime: CvarDef::new("r_auroraLowColor", "3cff82 3cff82 3cff82", "rrggbb",
            "Aurora colour at the lower edge, with r_auroraPalette 5. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraLowColor")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORALOWCOLOR.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56017, |state| state.video.aurora.text("r_auroraLowColor"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAHIGHCOLOR {
        runtime: CvarDef::new("r_auroraHighColor", "aa3cff aa3cff aa3cff", "rrggbb",
            "Aurora colour at the top, with r_auroraPalette 5. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraHighColor")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAHIGHCOLOR.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56018, |state| state.video.aurora.text("r_auroraHighColor"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORASATURATION {
        runtime: CvarDef::new("r_auroraSaturation", "1 1 1", "0..2",
            "Aurora colour strength: 0 grey, 1 normal, 2 vivid. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraSaturation")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORASATURATION.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56019, |state| state.video.aurora.text("r_auroraSaturation"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAHORIZON {
        runtime: CvarDef::new("r_auroraHorizon", "0.1 0.1 0.1", "0..0.8",
            "How high above the horizon the aurora fades in: 0 reaches the horizon, 0.8 keeps it overhead. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraHorizon")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAHORIZON.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56020, |state| state.video.aurora.text("r_auroraHorizon"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAHEIGHT {
        runtime: CvarDef::new("r_auroraHeight", "1 1 1", "0.25..3",
            "Aurora ray height, 1 normal. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraHeight")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAHEIGHT.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56021, |state| state.video.aurora.text("r_auroraHeight"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORADIRECTION {
        runtime: CvarDef::new("r_auroraDirection", "0 0 0", "0..360",
            "Turns the aurora around the sky, in degrees. Per style: one value sets the selected style, three set curtains, nimitz and arc.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraDirection")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORADIRECTION.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56022, |state| state.video.aurora.text("r_auroraDirection"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORAAMOUNT {
        runtime: CvarDef::new("r_auroraAmount", "0.5", "0..1",
            "How much of the sky the curtains fill: 0 a few ribbons, 1 a full sky. Curtains style only.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraAmount")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORAAMOUNT.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56023, |state| state.video.aurora.text("r_auroraAmount"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_AURORASHARPNESS {
        runtime: CvarDef::new("r_auroraSharpness", "0.5", "0..1",
            "Aurora rays: 0 soft glow, 1 crisp streaks. Curtains style only.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.aurora.text("r_auroraSharpness")),
            |app, value| App::cvar_set_aurora(app, APP_R_AURORASHARPNESS.entry.name, &value.to_string())).with_text_setter(App::cvar_set_aurora, None),
        config: CvarBinding {
            load_video: Some(|settings, name, value, _context| { let _ = settings.aurora.set_text(name, value); }),
            archive: Some((56024, |state| state.video.aurora.text("r_auroraSharpness"))),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_R_SKYFRACTAL {
        runtime: CvarDef::new(
                "r_skyFractal", "", "0|1",
                "Experimental Star Nest sky override: 0 map sky, 1 procedural fractal sky. Affects BSP sky faces only. High GPU cost; A/B test.",
                CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
                |app: &App| CvarValue::String(bool_value(app.video.sky_fractal_override)),
                |app, value| App::cvar_set_r_skyfractal(app, APP_R_SKYFRACTAL.entry.name, &value.to_string()),
            ).with_text_setter(App::cvar_set_r_skyfractal, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.sky_fractal_override = parse_bool(value).unwrap_or(settings.sky_fractal_override)
                }),
                archive: Some((66, |state| format!("{}", u8::from(state.video.sky_fractal_override)))),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_set_r_skyfractal(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.sky_fractal_override = Self::parse_cvar_bool(name, value)?;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                    self.publish_ui();
                    Ok(())
                }
            }
        ]
    }
}

fn ponlai_night_tint_text([r,g,b]: [f32;3]) -> String { format!("{r} {g} {b}") }

fn ponlai_tune_text<const N: usize>(v: &[f32; N]) -> String {
    v.map(|x| x.to_string()).join(" ")
}

/// Cloud controls use seven weather profiles. Haze uses the four blended sky rows.
/// Loading an older four-value cloud archive leaves the three new profiles intact.
fn parse_ponlai_tune<const N: usize>(value: &str, mut current: [f32; N], weather: usize) -> Option<[f32; N]> {
    let parts = value.split_whitespace()
        .map(|p| p.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect::<Option<Vec<_>>>()?;
    match parts.len() {
        1 => *current.get_mut(weather)? = parts[0],
        n if n == N || (n == 4 && N == 7) => current[..n].copy_from_slice(&parts),
        _ => return None,
    }
    Some(current)
}

fn parse_ponlai_cover(value: &str, current: [f32; 7], weather: Option<usize>) -> Option<[f32; 7]> {
    let mut values = parse_ponlai_tune(value, current, weather.unwrap_or(0))?;
    // A legacy scalar archive overrode all four original skies.
    if weather.is_none() && value.split_whitespace().count() == 1 {
        let cover = values[0];
        values[..4].fill(cover);
    }
    for (i, v) in values.iter_mut().enumerate() {
        *v = if *v < 0.0 { crate::blue_water_environment::PONLAI_COVERAGE[i] } else { v.min(1.0) };
    }
    Some(values)
}
