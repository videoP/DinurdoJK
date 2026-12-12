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
            "Hard cap on capture rays per frame (rounded down to multiples of 64); 0 freezes after the first complete panorama. Lower cap extends capture duration, not resolution. GPU profiler feedback may further reduce work.",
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
            "Multiplier on the wind advection applied to a cached cloud panorama between captures. Raise above 1 if clouds lurch forward when a new capture swaps in; lower if they jump back.",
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
            "Freeze native atmosphere wind/time and weather simulation at the current frame; camera remains movable. Also enables still-frame convergence, so do not benchmark FPS while frozen.",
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
            "Experimental negative-altitude A/B: 0 current placement; 1 translate all resolved cloud layers once into the lowered reference. Haze/rain particles/lightning are unchanged; not a complete atmosphere fix.",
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
    APP_R_BLUESKYRAIN {
        runtime:CvarDef::new("r_blueSkyRain","","0.0..1.0","Native rainfall",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.rain.to_string()),|app,value|App::cvar_set_bluesky_rain(app,APP_R_BLUESKYRAIN.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_rain,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.rain=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27315,|state|state.video.blue_water_environment.rain.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_rain(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.rain=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYRAINSPEED {
        runtime:CvarDef::new("r_blueSkyRainSpeed","","0.25..4.0","Native rain fall speed multiplier",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.rain_speed.to_string()),|app,value|App::cvar_set_bluesky_rain_speed(app,APP_R_BLUESKYRAINSPEED.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_rain_speed,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.rain_speed=v.clamp(0.25,4.0);}}}),archive:Some((27325,|state|state.video.blue_water_environment.rain_speed.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_rain_speed(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.rain_speed=App::parse_cvar_finite(name,value)?.clamp(0.25,4.0); app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYLIGHTNING {
        runtime:CvarDef::new("r_blueSkyLightning","","0.0..30.0","Lightning strikes / minute",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.lightning.to_string()),|app,value|App::cvar_set_bluesky_lightning(app,APP_R_BLUESKYLIGHTNING.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_lightning,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.lightning=v.clamp(0.0, 30.0) as f32;}}}),archive:Some((27316,|state|state.video.blue_water_environment.lightning.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_lightning(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.lightning=App::parse_cvar_finite(name,value)?.clamp(0.0,30.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYFOG {
        runtime:CvarDef::new("r_blueSkyFog","","0.0..1.0","Sea fog banks",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.fog.to_string()),|app,value|App::cvar_set_bluesky_fog(app,APP_R_BLUESKYFOG.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_fog,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.fog=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27317,|state|state.video.blue_water_environment.fog.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_fog(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.fog=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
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
    APP_R_BLUESKYWEATHERBACKEND {
        runtime:CvarDef::new("r_blueSkyWeatherBackend","","0..2","Weather renderer",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.weather_backend.to_string()),|app,value|App::cvar_set_bluesky_weather_backend(app,APP_R_BLUESKYWEATHERBACKEND.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_weather_backend,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.weather_backend=v.clamp(0.0, 2.0) as u8;}}}),archive:Some((27322,|state|state.video.blue_water_environment.weather_backend.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_weather_backend(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.weather_backend=App::parse_cvar_finite(name,value)?.clamp(0.0,2.0) as u8; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONCUSTOM {
        runtime:CvarDef::new("r_blueSkyMoonCustom","","0..1","Manual moon position",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_custom.to_string()),|app,value|App::cvar_set_bluesky_moon_custom(app,APP_R_BLUESKYMOONCUSTOM.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_custom,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {settings.blue_water_environment.moon_custom=parse_bool(value).unwrap_or(settings.blue_water_environment.moon_custom);}),archive:Some((27323,|state|state.video.blue_water_environment.moon_custom.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_custom(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_custom=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    // One saved strength, routed to the bake or live pass by the relighting mode.
    APP_R_BLUESKYWORLDLIGHTING {
        runtime:CvarDef::new("r_blueSkyWorldLighting","1","0..1","World day/night sky lighting strength: 0 off, 1 full. Baked composes the adjustment into cached lighting; Realtime uses live sky shading and CSM shadows. Lighting is independent of the visible sky and r_fastsky.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.sky_world_lighting_strength.to_string()),|app,value|App::cvar_set_bluesky_world_lighting(app,APP_R_BLUESKYWORLDLIGHTING.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_world_lighting,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.sky_world_lighting_strength=v.clamp(0.0,1.0);}}}),archive:Some((27324,|state|state.video.sky_world_lighting_strength.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_world_lighting(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.sky_world_lighting_strength=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0);app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYSTRIKEPREVIEW {
        runtime:CvarDef::new("r_blueSkyStrikePreview","0","0|1","Hold a branched ground strike in front of the camera for inspection",CvarType::String,CvarFlags::NONE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.strike_preview.to_string()),|app,value|App::cvar_set_bluesky_strike_preview(app,APP_R_BLUESKYSTRIKEPREVIEW.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_strike_preview,None),
        config:CvarBinding::NONE,
        implementations:[impl App {fn cvar_set_bluesky_strike_preview(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.strike_preview=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYFILMIC {
        runtime:CvarDef::new("r_blueSkyFilmic","1","0|1","Sky-referenced exposure (eye adaptation, AgX, night readability); active only under the Blue Water sky",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.filmic.to_string()),|app,value|App::cvar_set_bluesky_filmic(app,APP_R_BLUESKYFILMIC.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_filmic,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {settings.blue_water_environment.filmic=parse_bool(value).unwrap_or(settings.blue_water_environment.filmic);}),archive:Some((27326,|state|state.video.blue_water_environment.filmic.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_filmic(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.filmic=parse_bool(value).ok_or_else(||format!("{name} expects 0/1"))?; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYNIGHTSKY {
        runtime:CvarDef::new("r_blueSkyNightSky","0","0.0..1.0","Night sky dome glow and ocean sky reflection; not moonlight/world lighting",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.night_sky.to_string()),|app,value|App::cvar_set_bluesky_night_sky(app,APP_R_BLUESKYNIGHTSKY.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_night_sky,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.night_sky=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27327,|state|state.video.blue_water_environment.night_sky.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_night_sky(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.night_sky=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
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
        runtime: CvarDef::new("r_skyBackend", "0", "0|1",
            "0 authored JKA sky; 1 Blue Water atmosphere and celestial bodies. Relighting uses the same lighting and shadows for both displays. Fastsky and Star Nest remain separate archived compatibility cvars.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.sky_backend as i32),
            |app, value| {
                let CvarValue::Int(backend) = value else { unreachable!() };
                app.video.sky_backend = backend as u8;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() { settings.sky_backend = mode.min(1); }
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
        runtime: CvarDef::new(
                "r_clouds",
                "",
                "custom",
                "Controls r_clouds.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_clouds(app)),
                |app, value| App::cvar_set_r_clouds(app, APP_R_CLOUDS.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_clouds, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.clouds = parse_bool(value).unwrap_or(settings.clouds)
                }),
                archive: Some((64, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.clouds))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_clouds(&self) -> String {
                    bool_value(self.video.clouds)
                }
                fn cvar_set_r_clouds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.clouds = Self::parse_cvar_bool(name, value)?;
                        self.sync_post_effects();
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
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
