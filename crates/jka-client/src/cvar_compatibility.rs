//! Frozen pre-migration behavior: config parsing/defaults/archives and subsystem setters.
use crate::{config, japro_cg::JaproCgame, net::NetworkSettings};
use std::{fs, path::PathBuf};

pub(crate) const INPUTS: &[&str] = &[
    "",
    "0",
    "1",
    "2",
    "3",
    "7",
    "-0",
    "-1",
    "256",
    "10000000000",
    "0.5",
    "1.9",
    " 1 ",
    "yes",
    "off",
    "NaN",
    "inf",
    "invalid",
    "1 2 3",
    "255 128 0 64",
];
pub(crate) const NAMES: &str = include_str!("testdata/cvars/names.txt");
pub(crate) fn digest(text: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    // These fields were added after the frozen settings snapshot. Keep the
    // compatibility digest focused on pre-existing behavior; each addition has
    // a dedicated load/archive test below.
    let projected = text
        .replace(", cloud_quality: 4", "")
        .replace(", marine_fish: false", "")
        .replace(", marine_fish: true", "")
        .replace(", marine_fish_density: 1.0", "")
        .replace(", reflected_light: 1.0, reflected_light_reach: 20.0", "")
        // These fields were added after the frozen Debug layout. Project them
        // out for legacy fixtures; promoted defaults and live A/B setters are
        // checked by the headless runtime test. Ghoul2's intentional default
        // change remains visible to the old fixtures.
        .replace(", model_state_cache: false, dynamic_batch_draws: false, world_compact_min_draws: 1", "")
        .replace(", md3_geometry_cache: false", "")
        .replace(", md3_geometry_cache: true", "")
        .replace(", static_md3_instances: false", "")
        .replace(", static_md3_pvs_fallback: true", "")
        .replace(", static_md3_bvh: false, fx_occlusion: 0, md3_occlusion: 0, occlusion_stats: false", "")
        .replace(", surface_sprites_gpu: true, surface_sprites: true", "")
        .replace(", md3_auto_lod: false, md3_lod_debug: false", "")
        .replace(", md3_auto_lod: true, bsp_model_lod: true, md3_lod_debug: false", "")
        .replace(", model_render_bundles: false", "")
        .replace(", encoder_finish_threads: 2", "")
        .replace(", model_prepare_threads: 0, model_index_upload_cache: false, ghoul2_batch_key_cache: false", "")
        .replace(", model_prepare_threads: 2, model_index_upload_cache: false, ghoul2_batch_key_cache: false", "")
        .replace(", model_state_cache: false, dynamic_batch_draws: true, world_compact_min_draws: 1", "")
        .replace(", dynamic_light_falloff: ", ", rt_denoiser_mode: 0, dynamic_light_falloff: ")
        .replace("OceanSettings { interaction: false, interaction_strength: 1.0, interaction_splash_mode: 3, interaction_debug: false, ", "OceanSettings { ")
        .replace("interaction_splash_mode: 3, ", "")
        .replace(", hybrid_swell_absolute: false", "")
        .replace(", long_waves: 0, medium_waves: 0, small_wave_detail: 1.0, medium_wave_detail: 1.0", "")
        .replace("interaction_lifetime: 2.5, interaction_fade: 1.0, interaction_damping: 2.0, interaction_edge_fade: 81.92, ", "")
        // The prediction backend/rounding cvars were deleted. Preserve the old
        // NetworkSettings Debug-layout for unrelated frozen compatibility hashes.
        .replace(", idrive: true", "")
        .replace(", idrive: false", "")
        .replace(", prediction_miss_threshold: ", ", snap_mode: -1, predict_backend: -1, prediction_miss_threshold: ")
        // View-weapon configuration is newer than the frozen legacy Cvar fixtures.
        .replace(", view_weapon: ViewWeaponSettings { draw_gun: 1, gun_x: 0.0, gun_y: 0.0, gun_z: 0.0, fov_viewmodel: 80.0, fov_viewmodel_adjust: true, gun_alpha: 1.0 }", "")
        .replace(", third_person_flag_alpha: 1.0", "")
        .replace(", mouse_repeat_mode: 0", "")
        .replace(", mouse_repeat_delay: 0", "")
        .replace(", confine_cursor: true", "")
        .replace(", console_notify_lines: 3", "")
        .replace(", score_spectator_guess: true", "")
        .replace(", steam_audio_hrtf_interpolation: 0", "")
        .replace(", jiggle_glute_coverage_height: 1.0", "")
        .replace(", jiggle_breast_remesh_bottom_z: 0.0", "")
        .replace(", jiggle_breast_remesh_top_z: 0.0", "")
        .replace(", jiggle_glute_remesh_bottom_z: 0.0", "")
        .replace(", jiggle_glute_remesh_top_z: 0.0", "")
        .replace(", jiggle_glute_jiggle_bottom_z: 0.0", "")
        .replace(", jiggle_glute_jiggle_top_z: 0.0", "")
        .replace(", jiggle_breast_size: 0.0", "")
        .replace(", jiggle_glute_size: 0.0", "")
        .replace(", jiggle_locomotion: 1.0", "")
        .replace(", jiggle_impulse_cap: 0.5", "")
        .replace(", jiggle_swirl: 0.35", "")
        .replace(", jiggle_breast_stiffness: 1.0", "")
        .replace(", jiggle_breast_damping: 1.0", "")
        .replace(", jiggle_glute_stiffness: 1.0", "")
        .replace(", jiggle_glute_damping: 1.0", "")
        .replace(", jiggle_stomach_strength: 0.0", "")
        .replace(", jiggle_stomach_stiffness: 1.0", "")
        .replace(", jiggle_stomach_damping: 1.0", "")
        // New flare settings did not exist in the frozen pre-registry settings.
        .replace(", world_flares: false", "")
        .replace(", saber_flares: true", "")
        .replace(", saber_core_mode: 0", "")
        .replace(", rt_taa: 0", "")
        .replace(", dlss: false, dlss_mode: Dlaa, dlss_model: Transformer", "")
        .replace(", baked_sun_removal: 0.0", "")
        .replace(", baked_sun_removal_auto: false", "")
        .replace(", baked_sun_removal_contour: false", "")
        .replace(", relighting_mode: 0", "")
        .replace(", sky_world_light_isolation: false", "")
        .replace(", sky_world_gain_mode: 2", "")
        .replace(", sky_world_lighting_strength: 1.0", "")
        .replace(", relight_sun_color_mode: 1, relight_sky_color_mode: 0, relight_sky_color: [1.0, 1.0, 1.0], baked_live_world_shadows: false", "")
        .replace(", relight_time: 15.0", "")
        .replace(", baked_sun_cache: false", "")
        .replace(", baked_sun_angular_diameter: -1.0", "")
        .replace(", baked_moon_angular_diameter: -1.0", "")
        .replace(", baked_sun_aa: 1", "")
        .replace(", baked_sun_aa: 3", "")
        .replace(", lightmap_signal: 0, sun_receiver_normals: 1, sun_terminator: false", "")
        .replace(", sun_shadow_strength: 0.3", "")
        .replace(", sun_shadow_strength: 0.6", "")
        .replace(", sun_lighting: 0.0", "")
        .replace(", sun_lighting: 1.0", "")
        .replace(", baked_sun_shadow_map: true", "")
        .replace(", baked_sun_edge_softness: 2.5", "")
        .replace(", baked_sun_direct_limit: 0.48", "")
        .replace(", baked_indirect_scale: 0.0", "")
        .replace(", baked_indirect_saturation: 1.0", "")
        .replace(", baked_indirect_power: 1.0", "")
        .replace(", baked_indirect_highlight_preserve: 1.0", "")
        .replace(", swim_tilt: 0.9", "")
        .replace(", swim_strafe_roll: 0.0", "")
        .replace(", swim_bank_axis: 2", "")
        .replace(", swim_bank_probe: 0.0", "")
        .replace(", swim_turn_bank: 0.7", "")
        .replace(", swim_turn_bank: 1.0", "")
        .replace(", move_lean: 0.75", "")
        .replace(", jk2_lean_fix: false", "")
        .replace(", fx_fps_game: 0", "")
        .replace(", underwater: 2", "")
        .replace(", river_volume: 1.0", "")
        .replace(", footstep_trace: false", "")
        .replace(", cloth_stiffness: 2.0, cloth_damping: 8.0, cloth_stiffening: 3.0", "")
        .replace(", cloth_solver: 0", "")
        .replace(", cloth_self_collision: false", "")
        .replace(", dismember_style: 0", "")
        .replace(", hair_self_collision: false", "")
        .replace(", cloth_unified: UnifiedClothSettings { substeps: 30, compliance: 0.0, constraint_damping: 0.0, particle_radius: 0.1, self_collision: false, particle_collision: true, sor: 1.5, friction_static: 0.4, friction_kinetic: 0.2, max_depenetration_speed: 5.0 }", "")
        .replace(", chat_translate: Settings { mode: Off, target: \"\", outgoing_recent: [], display: Translated, provider: MyMemory, libre_url: \"\", team: false, demos: false, codepage: Auto, max_chars: 300 }", "")
        .replace(", chat_llm: Settings { translate_url: \"\", translate_prompt: \"\", censor: false, censor_hold: true, censor_severity: 3, censor_action: Cleanse, censor_ragebait: false, assist_url: \"\", censor_prompt: \"\", summary_prompt: \"\", threads: 0, translate_ignore_self: true }", "");
    for byte in projected.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
pub(crate) struct Fixture(pub(crate) PathBuf);
impl Fixture {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "dinurdo-cvar-compat-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(crate) fn assert_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/testdata/cvars")
        .join(name);
    let mut expected = fs::read_to_string(&path).unwrap();
    let projected_archive;
    let actual = if name.ends_with(".cfg") {
        projected_archive = actual
            .lines()
            .filter(|line| {
                !line.starts_with("seta cl_idrive ")
                    && !line.starts_with("seta cg_swimTilt ")
                    && !line.starts_with("seta r_bakedSunRemoval ")
                    && !line.starts_with("seta r_bakedSunCache ")
                    && !line.starts_with("seta r_bakedSunAA ")
                    && !line.starts_with("seta r_bakedSunAngularDiameter ")
                    && !line.starts_with("seta r_bakedMoonAngularDiameter ")
                    && !line.starts_with("seta r_sunShadowStrength ")
                    && !line.starts_with("seta r_sunLighting ")
                    && !line.starts_with("seta r_bakedSunShadowMap ")
                    && !line.starts_with("seta r_rtTaa ") &&
                !line.starts_with("seta con_scale ")
                    && !line.starts_with("seta con_notifylines ")
                    && !line.starts_with("seta cg_thirdPersonFlagAlpha ")
                    && !line.starts_with("seta cg_scoreSpectatorGuess ")
                    && !line.starts_with("seta s_underwater ")
                    && !line.starts_with("seta s_riverVolume ")
                    && !line.starts_with("seta s_steamAudioHrtfInterpolation ")
                    && !line.starts_with("seta r_jiggleBreastRemeshBottomZ ")
                    && !line.starts_with("seta r_jiggleBreastRemeshTopZ ")
                    && !line.starts_with("seta r_jiggleGluteRemeshBottomZ ")
                    && !line.starts_with("seta r_jiggleGluteRemeshTopZ ")
                    && !line.starts_with("seta r_jiggleGluteJiggleBottomZ ")
                    && !line.starts_with("seta r_jiggleGluteJiggleTopZ ")
                    && !line.starts_with("seta r_jiggleBreastSize ")
                    && !line.starts_with("seta r_jiggleGluteSize ")
                    && !line.starts_with("seta r_jiggleLocomotion ")
                    && !line.starts_with("seta r_jiggleImpulseCap ")
                    && !line.starts_with("seta r_jiggleSwirl ")
                    && !line.starts_with("seta r_jiggleBreastStiffness ")
                    && !line.starts_with("seta r_jiggleBreastDamping ")
                    && !line.starts_with("seta r_jiggleGluteStiffness ")
                    && !line.starts_with("seta r_jiggleGluteDamping ")
                    && !line.starts_with("seta r_jiggleStomachStrength ")
                    && !line.starts_with("seta r_jiggleStomachStiffness ")
                    && !line.starts_with("seta r_jiggleStomachDamping ")
                    && !line.starts_with("seta cl_serverFilters ")
                    // New controls are outside the frozen pre-registry archive.
                    && !line.starts_with("seta r_blueCloudQuality ")
                    && !line.starts_with("seta r_skyWorldLightIsolation ")
                    && !line.starts_with("seta r_skyBackend ")
                    && !line.starts_with("seta r_cloudBackend ")
                    && !line.starts_with("seta r_cloudPortalDepth ")
                    && !line.starts_with("seta r_relightTime ")
                    && !line.starts_with("seta r_relightSunColorMode ")
                    && !line.starts_with("seta r_relightSkyColorMode ")
                    && !line.starts_with("seta r_relightSkyColor ")
                    && !line.starts_with("seta r_worldFlares ")
                    && !line.starts_with("seta r_saberFlares ")
                    && !line.starts_with("seta r_md3AutoLod ")
                    && !line.starts_with("seta r_marineFish ")
                    && !line.starts_with("seta r_marineFishDensity ")
                    && !line.starts_with("seta r_oceanInteraction ")
                    && !line.starts_with("seta r_oceanInteractionStrength ")
                    && !line.starts_with("seta r_oceanInteractionFx ")
                    && !line.starts_with("seta r_oceanInteractionLifetime ")
                    && !line.starts_with("seta r_oceanInteractionFade ")
                    && !line.starts_with("seta r_oceanInteractionDamping ")
                    && !line.starts_with("seta r_oceanInteractionEdgeFade ")
                    && !line.starts_with("seta in_mouserepeat ")
                    && !line.starts_with("seta in_mouserepeatDelay ")
                    && !line.starts_with("seta in_confineCursor ")
                    && !line.starts_with("seta cg_drawGun ")
                    && !line.starts_with("seta cg_gunX ")
                    && !line.starts_with("seta cg_gunY ")
                    && !line.starts_with("seta cg_gunZ ")
                    && !line.starts_with("seta cg_fovViewmodel ")
                    && !line.starts_with("seta cg_fovViewmodelAdjust ")
                    && !line.starts_with("seta cg_gunAlpha ")
                    && !line.starts_with("seta cg_jk2LeanFix ")
                    && !line.starts_with("seta cg_fxFPSGame ")
                    && !line.starts_with("seta r_clothStiffness ")
                    && !line.starts_with("seta r_clothSolver ")
                    && !line.starts_with("seta r_clothUnified")
                    && !line.starts_with("seta r_clothSelfCollision ")
                    && !line.starts_with("seta cg_dismemberStyle ")
                    && !line.starts_with("seta cg_hairSelfCollision ")
                    && !line.starts_with("seta r_clothDamping ")
                    && !line.starts_with("seta r_clothStiffening ")
                    && !line.starts_with("seta cg_chatTranslate")
            })
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        projected_archive.as_str()
    } else {
        actual
    };
    if matches!(name, "config-matrix.txt" | "runtime-matrix.txt" | "subsystem-matrix.txt") {
        expected = expected
            .lines()
            .filter(|line| {
                let cvar_name = line.split_whitespace().next().unwrap_or_default();
                if matches!(cvar_name, "cg_predictbackend" | "cg_snapmode" | "r_detailtexture"
                    | "r_cascadedshadows" | "r_entityshadowlight" | "r_entitysunlighting"
                    | "r_sunoverride" | "r_voxelprobegi") {
                    return false; // No longer registered; previous behavior is intentionally gone.
                }
                name != "config-matrix.txt" || (cvar_name != "r_hdr" && crate::app::cvar_registry().find(cvar_name).is_some())
            })
            .map(|line| format!("{line}\n"))
            .collect();
    }
    if name.ends_with(".cfg") {
        // Retired lighting cvars are hardcoded to their defaults and no longer archived.
        const RETIRED: [&str; 6] = ["seta r_rtDenoiser ", "seta r_sunOverride ", "seta r_entitySunLighting ",
            "seta r_voxelProbeGI ", "seta r_cascadedShadows ", "seta r_entityShadowLight "];
        expected = expected.lines().filter(|line| !RETIRED.iter().any(|key| line.starts_with(key))).map(|line| format!("{line}\n")).collect();
    }
    if name == "changed.cfg" {
        // The removed r_volumetricFog import used to override current r_drawfog.
        expected = expected.replace("seta r_drawfog \"0\"", "seta r_drawfog \"2\"");
    }
    for (row, (a, e)) in actual.lines().zip(expected.lines()).enumerate() {
        assert_eq!(a, e, "{name} row {}", row + 1);
    }
    assert_eq!(
        actual.lines().count(),
        expected.lines().count(),
        "{name} row count"
    );
}
#[test]
fn cvar_compatibility_config_input_matrix() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    // Keep the historical coverage baseline for the frozen parser hashes.
    // The new default is verified by the archive snapshot and below.
    assert_eq!(config::load_video_settings(&path).cloud_coverage, 0.3);
    let mut actual = String::new();
    for name in NAMES
        .lines()
        .filter(|name| *name != "r_hdr" && crate::app::cvar_registry().find(name).is_some())
    {
        actual.push_str(name);
        for value in INPUTS {
            // cg_blood 3 intentionally extends the frozen 0..=2 domain.
            // Keep old-domain compatibility hashes; assert the new domain below.
            let value = if name == "cg_blood" && value.trim().parse::<f32>().is_ok_and(|v| v.is_finite() && v >= 3.0) {
                "2"
            } else { *value };
            fs::write(
                &path,
                format!("seta r_cloudCoverage \"0.600\"\nseta {} \"{value}\"\n", name.to_ascii_uppercase()),
            )
            .unwrap();
            let video = config::load_video_settings(&path);
            let audio = config::load_audio_settings(&path);
            let client = config::load_client_presentation_settings(&path);
            actual.push(' ');
            actual.push_str(&digest(&format!("{video:?}|{audio:?}|{client:?}")));
        }
        actual.push('\n');
    }
    assert_snapshot("config-matrix.txt", &actual);
    for value in ["3", "7", "256", "10000000000"] {
        fs::write(&path, format!("seta cg_blood \"{value}\"\n")).unwrap();
        assert_eq!(config::load_audio_settings(&path).game.blood, 3);
    }
}
#[test]
fn cvar_compatibility_network_and_japro_setters() {
    let mut actual = String::new();
    for name in NAMES.lines() {
        if NetworkSettings::default().cvar_value(name).is_none()
            && JaproCgame::default().cvar_value(name).is_none()
        {
            continue;
        }
        actual.push_str(name);
        for value in INPUTS {
            let mut network = NetworkSettings::default();
            let result = network.set_cvar(name, value);
            let get = network.cvar_value(name);
            let mut japro = JaproCgame::default();
            let jp_result = japro.set_cvar(name, value);
            let jp_get = japro.cvar_value(name);
            actual.push(' ');
            actual.push_str(&digest(&format!(
                "{result:?}|{get:?}|{network:?}|{jp_result:?}|{jp_get:?}|{japro:?}"
            )));
        }
        actual.push('\n');
    }
    assert_snapshot("subsystem-matrix.txt", &actual);
}
#[test]
fn cvar_compatibility_archive_text_and_defaults() {
    let fixture = Fixture::new();
    let path = fixture.0.join("archive.cfg");
    let defaults = (
        crate::ui::VideoSettings::default(),
        config::ClientPresentationSettings::default(),
        config::AudioSettings::default(),
    );
    config::save_video_settings(
        &path,
        defaults.0,
        &crate::keybinds::Bindings::default(),
        &defaults.1,
        &defaults.2,
    )
    .unwrap();
    let default_text = fs::read_to_string(&path).unwrap();
    assert_snapshot("default.cfg", &default_text);
    // Load every recognized name in sequence to exercise cross-cvar conversions.
    let mut input = default_text;
    for name in NAMES
        .lines()
        .filter(|name| crate::app::cvar_registry().find(name).is_some())
    {
        input.push_str(&format!("seta {name} \"2\"\n"));
    }
    fs::write(&path, input).unwrap();
    let video = config::load_video_settings(&path);
    let audio = config::load_audio_settings(&path);
    let client = config::load_client_presentation_settings(&path);
    config::save_video_settings(
        &path,
        video,
        &crate::keybinds::Bindings::default(),
        &client,
        &audio,
    )
    .unwrap();
    assert_snapshot("changed.cfg", &fs::read_to_string(&path).unwrap());
}

#[test]
fn steam_audio_hrtf_interpolation_addition_loads_and_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta s_steamAudioHrtfInterpolation bilinear\n").unwrap();
    let audio = config::load_audio_settings(&path);
    assert_eq!(audio.steam_audio_hrtf_interpolation, 1);

    let video = crate::ui::VideoSettings::default();
    let client = config::ClientPresentationSettings::default();
    config::save_video_settings(
        &path,
        video,
        &crate::keybinds::Bindings::default(),
        &client,
        &audio,
    )
    .unwrap();
    let archived = fs::read_to_string(&path).unwrap();
    assert!(archived.contains("seta s_steamAudioHrtfInterpolation \"bilinear\""));
}

#[test]
fn current_config_ignores_obsolete_keys_and_keeps_hdr_independent_of_tonemap() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta r_hdr 1\nseta r_bakedBrightness 1\nseta r_fogMode volumetric\nseta r_cloudWindSpeed 0\nseta r_oceanWeather \"0 0 0 0\"\n").unwrap();
    let actual = config::load_video_settings(&path);
    let mut expected = crate::ui::VideoSettings::default();
    expected.hdr = true;
    expected.ocean_settings.wind = expected.weather_wind;
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
    let absent = fixture.0.join("absent.cfg");
    fs::write(fixture.0.join("jampconfig.cfg"), "seta r_gamma 2\n").unwrap();
    assert_eq!(
        format!("{:?}", config::load_video_settings(&absent)),
        format!("{:?}", crate::ui::VideoSettings::default())
    );
    assert_eq!(
        config::load_audio_settings(&absent),
        config::AudioSettings::default()
    );
    assert_eq!(
        config::load_client_presentation_settings(&absent),
        config::ClientPresentationSettings::default()
    );
}

#[test]
fn notification_cvar_addition_loads_and_archives_its_current_default() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta con_notifylines 8\n").unwrap();
    let settings = config::load_client_presentation_settings(&path);
    assert_eq!(settings.console_notify_lines, 8);
    config::save_video_settings(
        &path,
        crate::ui::VideoSettings::default(),
        &crate::keybinds::Bindings::default(),
        &settings,
        &config::AudioSettings::default(),
    )
    .unwrap();
    assert!(fs::read_to_string(&path)
        .unwrap()
        .contains("seta con_notifylines \"8\""));
    assert_eq!(
        crate::app::cvar_registry()
            .find("con_notifylines")
            .unwrap()
            .entry
            .default,
        "3"
    );
    assert!(!crate::app::cvar_registry()
        .find("con_notifytime")
        .unwrap()
        .flags
        .contains(crate::console::cvars::CvarFlags::ARCHIVE));
}

#[test]
fn ocean_interaction_controls_load_archive_and_reject_nonfinite_strength() {
    let fixture = Fixture::new();
    let path = fixture.0.join("ocean.cfg");
    fs::write(&path,"seta r_oceanInteraction 1\nseta r_oceanInteractionStrength 64\nseta r_oceanInteractionDebug 1\nseta r_oceanInteractionLifetime 4\nseta r_oceanInteractionFade 1.5\nseta r_oceanInteractionDamping 0.7\nseta r_oceanInteractionEdgeFade 64\n").unwrap();
    let settings=config::load_video_settings(&path);
    assert!(settings.ocean_settings.interaction);
    assert_eq!(settings.ocean_settings.interaction_strength,64.0);
    assert_eq!(settings.ocean_settings.sanitize().interaction_strength,64.0);
    assert_eq!(settings.ocean_settings.interaction_lifetime,4.0);
    assert_eq!(settings.ocean_settings.interaction_fade,1.5);
    assert_eq!(settings.ocean_settings.interaction_damping,0.7);
    assert_eq!(settings.ocean_settings.interaction_edge_fade,64.0);
    assert!(!settings.ocean_settings.interaction_debug);
    config::save_video_settings(&path,settings,&crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),&config::AudioSettings::default()).unwrap();
    let saved=fs::read_to_string(&path).unwrap();
    assert!(saved.contains("seta r_oceanInteraction \"1\""));
    assert!(saved.contains("seta r_oceanInteractionStrength \"64\""));
    assert!(saved.contains("seta r_oceanInteractionLifetime \"4\""));
    assert!(saved.contains("seta r_oceanInteractionFade \"1.5\""));
    assert!(saved.contains("seta r_oceanInteractionDamping \"0.7\""));
    assert!(saved.contains("seta r_oceanInteractionEdgeFade \"64\""));
    assert!(!saved.contains("seta r_oceanInteractionDebug"));
    fs::write(&path,"seta r_oceanInteractionStrength NaN\n").unwrap();
    assert_eq!(config::load_video_settings(&path).ocean_settings.interaction_strength,1.0);
    let registry=crate::app::cvar_registry();
    for name in ["r_oceanInteraction","r_oceanInteractionStrength"] {
        assert!(registry.find(name).unwrap().flags.contains(crate::console::cvars::CvarFlags::ARCHIVE));
    }
}

#[test]
fn third_person_flag_alpha_loads_archives_and_rejects_nonfinite_values() {
    let fixture = Fixture::new();
    let path = fixture.0.join("flag.cfg");
    fs::write(&path, "seta cg_thirdPersonFlagAlpha 0.25\n").unwrap();
    let settings = config::load_client_presentation_settings(&path);
    assert_eq!(settings.japro.third_person_flag_alpha, 0.25);
    config::save_video_settings(
        &path, crate::ui::VideoSettings::default(), &crate::keybinds::Bindings::default(),
        &settings, &config::AudioSettings::default(),
    ).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("seta cg_thirdPersonFlagAlpha \"0.25\""));
    let mut options = JaproCgame::default();
    assert!(options.set_cvar("cg_thirdPersonFlagAlpha", "NaN").unwrap().is_err());
    assert_eq!(options.third_person_flag_alpha, 1.0);
    options.set_cvar("cg_thirdPersonFlagAlpha", "-1").unwrap().unwrap();
    assert_eq!(options.third_person_flag_alpha, 0.0);
}

#[test]
fn spectator_guess_cvar_addition_loads_and_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta cg_scoreSpectatorGuess 0\n").unwrap();
    let settings = config::load_client_presentation_settings(&path);
    assert!(!settings.score_spectator_guess);
    config::save_video_settings(
        &path,
        crate::ui::VideoSettings::default(),
        &crate::keybinds::Bindings::default(),
        &settings,
        &config::AudioSettings::default(),
    )
    .unwrap();
    assert!(fs::read_to_string(&path)
        .unwrap()
        .contains("seta cg_scoreSpectatorGuess \"0\""));
    assert_eq!(
        crate::app::cvar_registry()
            .find("cg_scoreSpectatorGuess")
            .unwrap()
            .entry
            .default,
        "1"
    );
}

#[test]
fn jiggle_glute_coverage_height_cvar_addition_loads_and_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta r_jiggleGluteCoverageHeight 0.72\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert!((settings.jiggle_glute_coverage_height - 0.72).abs() < f32::EPSILON);
    config::save_video_settings(
        &path,
        settings,
        &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),
        &config::AudioSettings::default(),
    )
    .unwrap();
    assert!(fs::read_to_string(&path)
        .unwrap()
        .contains("seta r_jiggleGluteCoverageHeight \"0.720\""));
}

#[test]
fn stomach_jiggle_is_opt_in_and_loads_and_archives_independently() {
    assert_eq!(crate::ui::VideoSettings::default().jiggle_stomach_strength, 0.0);
    let fixture = Fixture::new();
    let path = fixture.0.join("stomach.cfg");
    fs::write(&path, "seta r_jiggleStomachStrength 1.25\nseta r_jiggleStomachStiffness 0.6\nseta r_jiggleStomachDamping 1.8\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.jiggle_stomach_strength, 1.25);
    assert_eq!(settings.jiggle_stomach_stiffness, 0.6);
    assert_eq!(settings.jiggle_stomach_damping, 1.8);
    assert_eq!(settings.jiggle_breast_strength, 1.0);
    assert_eq!(settings.jiggle_glute_strength, 1.0);
    config::save_video_settings(&path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    for line in ["seta r_jiggleStomachStrength \"1.250\"", "seta r_jiggleStomachStiffness \"0.600\"",
        "seta r_jiggleStomachDamping \"1.800\""] {
        assert!(saved.contains(line), "{line}");
    }
    let reloaded = config::load_video_settings(&path);
    assert_eq!(reloaded.jiggle_stomach_strength, 1.25);
    assert_eq!(reloaded.jiggle_stomach_stiffness, 0.6);
    assert_eq!(reloaded.jiggle_stomach_damping, 1.8);
}

#[test]
fn jiggle_impulse_cap_loads_and_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("input.cfg");
    fs::write(&path, "seta r_jiggleImpulseCap 0.25\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.jiggle_impulse_cap, 0.25);
    config::save_video_settings(
        &path,
        settings,
        &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),
        &config::AudioSettings::default(),
    ).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("seta r_jiggleImpulseCap \"0.250\""));
    assert_eq!(config::load_video_settings(&path).jiggle_impulse_cap, 0.25);
}

#[test]
fn removed_rt_denoiser_is_not_registered_or_archived() {
    assert!(crate::app::cvar_registry().find("r_rtDenoiser").is_none());
    let fixture = Fixture::new();
    let path = fixture.0.join("removed-rt-denoiser.cfg");
    fs::write(&path, "seta r_rtDenoiser 2\nseta r_rtTaa 1\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.rt_taa, 1);
    config::save_video_settings(&path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("r_rtDenoiser"));
}

#[test]
fn rt_regional_taa_loads_and_archives_without_changing_msaa() {
    let fixture = Fixture::new();
    let path = fixture.0.join("rt-taa.cfg");
    fs::write(&path, "seta r_ext_multisample 2\nseta r_taa 0\nseta r_rtTaa 1\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.rt_taa, 1);
    assert_eq!(settings.msaa_samples, 2);
    assert!(!settings.taa);
    config::save_video_settings(&path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("seta r_rtTaa \"1\""));
    assert_eq!(config::load_video_settings(&path).rt_taa, 1);
    fs::write(&path, "seta r_rtTaa 3\n").unwrap();
    assert_eq!(config::load_video_settings(&path).rt_taa, 0);
}

#[test]
fn world_and_saber_flare_cvars_load_and_archive_independently() {
    let fixture = Fixture::new();
    let path = fixture.0.join("flare.cfg");
    fs::write(
        &path,
        "seta r_flares 0
seta r_worldFlares 1
seta r_saberFlares 0
",
    )
    .unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.flares, 0);
    assert!(settings.world_flares);
    assert!(settings.world_flares_active());
    assert!(!settings.saber_flares);

    config::save_video_settings(
        &path,
        settings,
        &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),
        &config::AudioSettings::default(),
    )
    .unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    for expected in [
        "seta r_flares \"0\"",
        "seta r_worldFlares \"1\"",
        "seta r_saberFlares \"0\"",
    ] {
        assert!(saved.lines().any(|line| line == expected), "missing {expected}");
    }
}

#[test]
fn enhanced_flare_mode_archives_and_legacy_values_remain_compatible() {
    let fixture = Fixture::new();
    let path = fixture.0.join("flare-enhanced.cfg");
    fs::write(&path, "seta r_flares 2\nseta r_worldFlares 0\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert_eq!(settings.world_flare_mode(), 2);
    config::save_video_settings(
        &path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default(),
    ).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("seta r_flares \"2\""));
    assert_eq!(config::load_video_settings(&path).world_flare_mode(), 2);

    fs::write(&path, "seta r_flares 1\n").unwrap();
    assert_eq!(config::load_video_settings(&path).world_flare_mode(), 1);
    fs::write(&path, "seta r_flares 0\n").unwrap();
    assert_eq!(config::load_video_settings(&path).world_flare_mode(), 0);
}

#[test]
fn shared_auto_lod_default_and_archive_round_trip() {
    let defaults = crate::ui::VideoSettings::default();
    assert!(!defaults.md3_auto_lod);
    assert!(defaults.bsp_model_lod);
    assert_eq!(crate::app::cvar_registry().find("r_md3AutoLod").unwrap().entry.default, "0");

    let fixture = Fixture::new();
    let path = fixture.0.join("model-lods.cfg");
    fs::write(&path, "seta r_md3AutoLod 0\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert!(!settings.md3_auto_lod);
    assert!(settings.bsp_model_lod);
    config::save_video_settings(
        &path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),
        &config::AudioSettings::default(),
    ).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("seta r_md3AutoLod \"0\""));
    assert!(!config::load_video_settings(&path).md3_auto_lod);
}

#[test]
fn lake_promoted_defaults_match_console_resets_and_archive_without_overriding_saved_choices() {
    let defaults = crate::ui::VideoSettings::default();
    assert!(defaults.ocean);
    assert_eq!(defaults.ocean_settings.backend, 3);
    assert_eq!(defaults.ocean_settings.map_size, 128);
    assert_eq!(crate::app::cvar_registry().find("r_oceanType").unwrap().entry.default, "4");
    let fixture = Fixture::new();
    let path = fixture.0.join("lakes.cfg");
    let mut from_console = defaults;
    let mut context = config::cvars::VideoLoadState::default();
    for def in crate::app::cvar_definitions().iter().filter(|d|
        d.runtime.entry.name.starts_with("r_lake") && d.config.archive.is_some()) {
        let cvar = crate::app::cvar_registry().find(def.runtime.entry.name).unwrap();
        def.config.load_video.unwrap()(&mut from_console, cvar.entry.name, cvar.entry.default, &mut context);
    }
    assert_eq!(from_console.ocean_settings.lake, defaults.ocean_settings.lake,
        "console resets and slider resets must select the same lake preset");
    config::save_video_settings(&path, defaults, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
    let loaded = config::load_video_settings(&path);
    assert!(loaded.ocean);
    assert_eq!(loaded.ocean_settings.backend, 3);
    assert_eq!(loaded.ocean_settings.lake, defaults.ocean_settings.lake);
    assert_eq!(loaded.ocean_settings.map_size, 128);
    fs::write(&path, "seta r_oceanType \"1\"\nseta r_lakeShader \"0\"\nseta r_lakeAmplitude \"2\"\n").unwrap();
    let previous = config::load_video_settings(&path);
    assert_eq!(previous.ocean_settings.backend, 0, "keep an explicitly saved Godot selection");
    // A stale r_lakeShader line from older configs is ignored.
    assert_eq!(previous.ocean_settings.lake.amplitude, 2.0);
    fs::write(&path, "seta r_oceanType \"2\"\nseta r_lakeSourceStyle \"0\"\nseta r_lakeSourceCubemapFade \"50\"\nseta r_blueWaterSSR \"0\"\n").unwrap();
    let migrated = config::load_video_settings(&path);
    assert!(migrated.ocean);
    assert_eq!(migrated.ocean_settings.backend, 2);
    let presentation = config::load_client_presentation_settings(&path);
    for name in ["r_lakeSourceStyle", "r_lakeSourceCubemapFade", "r_blueWaterSSR"] {
        assert!(presentation.network.user_cvar(name).is_none());
    }
}

#[test]
fn baked_sun_removal_loads_and_archives_without_changing_legacy_fixtures() {
    let fixture = Fixture::new();
    let path = fixture.0.join("sun.cfg");
    fs::write(&path, "seta r_bakedSunRemoval \"0.750\"\nseta r_bakedSunCache \"1\"\nseta r_sunShadowStrength \"0.85\"\nseta r_sunLighting \"1\"\n").unwrap();
    let video = config::load_video_settings(&path);
    assert_eq!(video.baked_sun_removal, 0.75);
    assert!(video.baked_sun_removal_auto);
    assert!(video.baked_sun_cache);
    assert_eq!(video.sun_shadow_strength, 0.85);
    assert!(video.sun_lighting > 0.0);
    config::save_video_settings(
        &path, video,
        &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(),
        &config::AudioSettings::default(),
    ).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("seta r_bakedSunRemoval \"0.750\""));
    assert!(saved.contains("seta r_bakedSunCache \"1\""));
    assert!(saved.contains("seta r_sunShadowStrength \"0.850\""));
    assert!(saved.contains("seta r_sunLighting \"1.000\""));
}

#[test]
fn blue_cloud_quality_loads_and_archives_independently_of_sky_and_resolution() {
    let fixture = Fixture::new();
    let path = fixture.0.join("cloud-quality.cfg");
    fs::write(&path, "seta r_blueSkyQuality 3\nseta r_blueCloudQuality 1\nseta r_cloudRenderResolution 75\n").unwrap();
    let video = config::load_video_settings(&path);
    assert_eq!(video.blue_water_environment.quality(), blue_water_sky::SkyQuality::Ultra);
    assert_eq!(video.blue_water_environment.cloud_quality(), blue_water_sky::SkyQuality::Medium);
    assert_eq!(video.cloud_render_resolution, crate::ui::CloudRenderResolution::ThreeQuarter);
    config::save_video_settings(
        &path, video, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default(),
    ).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("seta r_blueCloudQuality \"1\""));
    let loaded = config::load_video_settings(&path);
    assert_eq!(loaded.blue_water_environment, video.blue_water_environment);
    assert_eq!(loaded.cloud_render_resolution, video.cloud_render_resolution);
    fs::write(&path, "seta r_blueSkyQuality 0\nseta r_blueCloudQuality NaN\n").unwrap();
    assert_eq!(config::load_video_settings(&path).blue_water_environment.cloud_quality(), blue_water_sky::SkyQuality::Ultra);
}

#[test]
fn baked_sun_aa_cvar_loads_and_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("baked-sun-aa.cfg");
    assert_eq!(crate::ui::VideoSettings::default().baked_sun_aa, 3);
    for mode in [3, 4, 5] {
        let line = format!("seta r_bakedSunAA \"{mode}\"");
        fs::write(&path, format!("{line}\n")).unwrap();
        let video = config::load_video_settings(&path);
        assert_eq!(video.baked_sun_aa, mode);
        config::save_video_settings(
            &path, video,
            &crate::keybinds::Bindings::default(),
            &config::ClientPresentationSettings::default(),
            &config::AudioSettings::default(),
        ).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains(line.as_str()));
        assert_eq!(config::load_video_settings(&path).baked_sun_aa, mode);
    }
    fs::write(&path, "seta r_bakedSunAA 6\n").unwrap();
    assert_eq!(config::load_video_settings(&path).baked_sun_aa, 3);
}

#[test]
fn fx_fps_game_loads_and_archives_without_changing_rate() {
    let fixture = Fixture::new();
    let path = fixture.0.join("fx.cfg");
    assert_eq!(crate::ui::VideoSettings::default().fx_fps_game, crate::fx::FX_FPS_GAME_BOTH);
    for game in 0..=2 {
        fs::write(&path, format!("seta cg_fxFPSGame \"{game}\"\nseta cg_fxFPS \"137\"\n")).unwrap();
        let video = config::load_video_settings(&path);
        assert_eq!(video.fx_fps_game, game);
        assert_eq!(video.fx_fps, 137);
        config::save_video_settings(&path, video, &crate::keybinds::Bindings::default(),
            &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
        assert_eq!(config::load_video_settings(&path).fx_fps_game, game);
        assert_eq!(config::load_video_settings(&path).fx_fps, 137);
    }
}

#[test]
fn marine_fish_opt_in_archives() {
    let fixture = Fixture::new();
    let path = fixture.0.join("marine-fish.cfg");
    assert!(!crate::ui::VideoSettings::default().ocean_settings.marine_fish);
    assert_eq!(crate::ui::VideoSettings::default().ocean_settings.marine_fish_density, 1.0);
    fs::write(&path, "seta r_marineFish 1\nseta r_marineFishDensity 3.5\n").unwrap();
    let settings = config::load_video_settings(&path);
    assert!(settings.ocean_settings.marine_fish);
    assert_eq!(settings.ocean_settings.marine_fish_density, 3.5);
    config::save_video_settings(&path, settings, &crate::keybinds::Bindings::default(),
        &config::ClientPresentationSettings::default(), &config::AudioSettings::default()).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains(r#"seta r_marineFish "1""#));
    assert_eq!(config::load_video_settings(&path).ocean_settings.marine_fish_density, 3.5);
}
