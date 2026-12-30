//! Cloud cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

app_cvars! {
    APP_R_BLUECLOUDPANORAMARAYS {
        runtime: CvarDef::new("r_blueCloudPanoramaRays", "8192", "0..32768",
            "A Ponlai cloud motion capture is spread over 4 to 24 seconds (stronger wind = sooner); this caps one submission at 4x this many cloud trace rays (lower = smoother frames, slower cloud refresh at low FPS). 0 stops periodic refreshes after the initial cache. Lower values extend capture time, not resolution.",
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
            "Cached Ponlai cloud wind scale: integrated wind displacement at the next capture. 0 disables wind translation, not native shape evolution.",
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
    APP_R_BLUECLOUDFREEZE {
        runtime: CvarDef::new("r_blueCloudFreeze", "0", "0..1",
            "Freeze atmosphere wind, time and weather simulation, including Ponlai cached cloud motion and crossfade. Camera remains movable.",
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
    APP_R_BLUESKYMOONPHASE {
        runtime:CvarDef::new("r_blueSkyMoonPhase","","0.0..1.0","Moon phase",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_phase.to_string()),|app,value|App::cvar_set_bluesky_moon_phase(app,APP_R_BLUESKYMOONPHASE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_phase,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_phase=v.clamp(0.0, 1.0) as f32;}}}),archive:Some((27307,|state|state.video.blue_water_environment.moon_phase.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_phase(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_phase=App::parse_cvar_finite(name,value)?.clamp(0.0,1.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONINTENSITY {
        runtime:CvarDef::new("r_blueSkyMoonIntensity","0.8","0..16","Authored world moon intensity. Effective only when r_blueSkyMoonIntensityCustom is 1; otherwise the lunar phase controls illumination.",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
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
        runtime:CvarDef::new("r_blueSkySunSize","1","0.1..30","Apparent size of the Ponlai sun disc and corona (1 upstream); sunlight unchanged",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.sun_size.to_string()),|app,value|App::cvar_set_bluesky_sun_size(app,APP_R_BLUESKYSUNSIZE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_sun_size,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.sun_size=v.clamp(0.1, 30.0);}}}),archive:Some((36368,|state|state.video.blue_water_environment.sun_size.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_sun_size(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.sun_size=App::parse_cvar_finite(name,value)?.clamp(0.1,30.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }
    APP_R_BLUESKYMOONSIZE {
        runtime:CvarDef::new("r_blueSkyMoonSize","1","0.1..30","Apparent size of the Ponlai moon disc and halo (1 upstream); moonlight unchanged",CvarType::String,CvarFlags::ARCHIVE,LatchScope::None,
            |app:&App|CvarValue::String(app.video.blue_water_environment.moon_size.to_string()),|app,value|App::cvar_set_bluesky_moon_size(app,APP_R_BLUESKYMOONSIZE.entry.name,&value.to_string())).with_text_setter(App::cvar_set_bluesky_moon_size,None),
        config:CvarBinding {load_video:Some(|settings,_name,value,_context| {if let Ok(v)=value.parse::<f32>() {if v.is_finite() {settings.blue_water_environment.moon_size=v.clamp(0.1, 30.0);}}}),archive:Some((36369,|state|state.video.blue_water_environment.moon_size.to_string())),..CvarBinding::NONE},
        implementations:[impl App {fn cvar_set_bluesky_moon_size(app:&mut Self,name:&str,value:&str)->Result<(),String>{app.video.blue_water_environment.moon_size=App::parse_cvar_finite(name,value)?.clamp(0.1,30.0) as f32; app.sync_post_effects();app.mark_config_dirty();app.publish_ui();Ok(())}}]
    }

    APP_R_SKYBACKEND {
        runtime: CvarDef::new("r_skyBackend", "0", "0|2",
            "0 authored JKA sky; 2 cached Ponlai sky. HDR and clouds are independent. JKA relighting remains separate.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.sky_backend as i32),
            |app, value| {
                let CvarValue::Int(backend) = value else { unreachable!() };
                if backend == 1 { return Err("r_skyBackend expects 0 (map sky) or 2 (Ponlai)".into()); }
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
                if let Ok(mode @ (0 | 2)) = value.trim().parse::<u8>() { settings.sky_backend = mode; }
            }),
            archive: Some((36370, |state| state.video.sky_backend.to_string())),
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

    APP_R_CLOUDS {
        runtime: CvarDef::new("r_clouds", "0", "0|2",
            "0 Off, 2 Ponlai (cached). Choose the sky separately. Fastsky hides clouds.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(clouds_text(app.video.ponlai_clouds)),
            |app, value| App::cvar_set_r_clouds(app, "r_clouds", &value.to_string()))
            .with_text_setter(App::cvar_set_r_clouds, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                match value.trim() { "0" => settings.ponlai_clouds = false, "2" => settings.ponlai_clouds = true, _ => {} }
            }),
            archive: Some((64, |state| clouds_text(state.video.ponlai_clouds))),
            ..CvarBinding::NONE
        },
        implementations: [
            impl App {
                fn cvar_set_r_clouds(&mut self, name: &str, value: &str) -> Result<(), String> {
                    self.video.ponlai_clouds = match value.trim() {
                        "0" => false, "2" => true,
                        _ => return Err(format!("{name} expects 0 (off) or 2 (Ponlai)")),
                    };
                    self.sync_post_effects(); self.mark_config_dirty(); self.publish_ui(); Ok(())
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

fn clouds_text(on: bool) -> String { if on { "2" } else { "0" }.to_owned() }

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
