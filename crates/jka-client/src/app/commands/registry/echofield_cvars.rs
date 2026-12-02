use super::cvar_prelude::*;
use crate::console::cvars::CvarScalar;

macro_rules! audio_cvars {
    ($($id:ident, $field:ident, $name:literal, $range:literal, $kind:expr, $order:literal, $help:literal;)*) => {
        app_cvars! {
            $($id {
                runtime: CvarDef::new(
                    $name, "", $range, $help, $kind, CvarFlags::ARCHIVE, LatchScope::None,
                    |app: &App| CvarScalar::cvar_value(app.audio.echofield_settings.$field),
                    |app, value| {
                        app.audio.echofield_settings.$field = CvarScalar::from_cvar_value(value)?;
                        app.apply_echofield_settings();
                        Ok(())
                    },
                ),
                config: CvarBinding {
                    load_audio: Some(|settings, _, text| {
                        if let Ok(value) = $id.parse(text).and_then(CvarScalar::from_cvar_value) {
                            settings.echofield_settings.$field = value;
                        }
                    }),
                    archive: Some(($order, |state| CvarScalar::cvar_value(state.audio.echofield_settings.$field).to_string())),
                    ..CvarBinding::NONE
                },
                implementations: []
            })*
        }
    };
}

audio_cvars! {
    ECHO_ENHANCEMENTS, enhancements, "s_echoFieldEnhancements", "0..1", CvarType::Bool, 43000,
        "Enable the optional Echofield environmental soundscape for any acoustic engine.";
    ECHO_ACOUSTIC_ENHANCEMENTS, acoustic_enhancements, "s_echoFieldAcousticEnhancements", "0..1", CvarType::Bool, 43041,
        "Enable optional EAX/Echofield acoustic supplements independently of the environmental soundscape.";
    ECHO_VOLUME, master_volume, "s_echoFieldVolume", "0..1", CvarType::Float { min: 0.0, max: 1.0 }, 43001,
        "Overall level of Echofield ambience.";
    ECHO_EMITTERS, emitters, "s_echoFieldEmitters", "0..1", CvarType::Bool, 43002,
        "Enable positioned environmental loops and triggered emitters.";
    ECHO_DENSITY, emitter_density, "s_echoFieldEmitterDensity", "0.25..1", CvarType::Float { min: 0.25, max: 1.0 }, 43003,
        "Density of emitters beyond half their audible range.";
    ECHO_EMITTER_MASK, emitter_mask, "s_echoFieldEmitterMask", "0..32766", CvarType::Int { min: 0, max: 32766 }, 43004,
        "Add enabled emitter bits: leaves 16, grass 32, whistle 64, flow 128, drip 256, rain 512, still water 1024, lava 2048, cave events 4096, cave drone 8192, mechanical 16384.";
    ECHO_EXCITATION_MASK, excitation_mask, "s_echoFieldExcitationMask", "0..31", CvarType::Int { min: 0, max: 31 }, 43007,
        "Add enabled excitation bits: wind 1, foliage 2, grass 4, water 8, lava 16.";
    ECHO_EXCITATION, excitation_volume, "s_echoFieldExcitationVolume", "0..1", CvarType::Float { min: 0.0, max: 1.0 }, 43008,
        "Level of wind and other continuous environmental excitation.";
    ECHO_TERRAIN, terrain, "s_echoFieldTerrain", "0..1", CvarType::Bool, 43009,
        "Enable positional sounds that reveal terrain features.";
    ECHO_TERRAIN_RANGE, terrain_range, "s_echoFieldTerrainRange", "8..32", CvarType::Int { min: 8, max: 32 }, 43010,
        "Terrain scan radius in metres.";
    ECHO_TERRAIN_LEVEL, terrain_intensity, "s_echoFieldTerrainIntensity", "0..1", CvarType::Float { min: 0.0, max: 1.0 }, 43011,
        "Level of Echofield terrain sounds.";
    ECHO_REFLECTION, reflection_intensity, "s_echoFieldEarlyReflections", "0..1", CvarType::Float { min: 0.0, max: 1.0 }, 43012,
        "Level of delayed reflections for Echofield sounds. Works with speakers and HRTF, independently of the single main direction.";
    ECHO_DR, per_source_dr, "s_echoFieldDirectReverb", "0..1", CvarType::Bool, 43013,
        "Adjust each BSP source's direct-to-reverberant ratio using critical distance.";
    ECHO_DIFFRACTION, diffraction, "s_echoFieldDiffraction", "0..1", CvarType::Bool, 43014,
        "Allow directional rerouting of sound around obstacles.";
    ECHO_TRANSMISSION, transmission, "s_echoFieldTransmission", "0..1", CvarType::Bool, 43015,
        "Enable Echofield material and mover attenuation.";
    ECHO_AIR, air_absorption, "s_echoFieldAirAbsorption", "0..1", CvarType::Bool, 43016,
        "Enable frequency-dependent atmospheric absorption.";
    ECHO_HUMIDITY, humidity, "s_echoFieldHumidity", "0..100", CvarType::Float { min: 0.0, max: 100.0 }, 43017,
        "Relative humidity in percent. Zero derives humidity from weather and local liquid.";
    ECHO_MOVING, resample_moving_sources, "s_echoFieldUpdateMoving", "0..1", CvarType::Bool, 43018,
        "Refresh acoustic results when a sound source moves.";
    ECHO_RAYS, rays, "s_echoFieldRays", "8..512", CvarType::Int { min: 8, max: 512 }, 43019,
        "Rays cast from each sound to find its reflections and the ways round walls (upstream default 32). More rays: steadier directions, more worker CPU.";
    ECHO_WALL_MODEL, wall_per_crossing, "s_echoFieldWallModel", "0..1", CvarType::Bool, 43020,
        "1: each wall a sound goes through counts as at least one upstream block. 0: upstream's metre of solid per block (a 16-unit JKA wall then counts as 0.4).";
    ECHO_WALL_LOSS, wall_loss_db, "s_echoFieldWallLoss", "0..60", CvarType::Float { min: 0.0, max: 60.0 }, 43021,
        "dB the part of a sound heard through walls loses per wall, on top of upstream's muffling (which alone costs about 2.6 dB a wall). 0: upstream.";
    ECHO_SEALED_SENDS, sealed_sends, "s_echoFieldSealedSends", "0..1", CvarType::Bool, 43042,
        "Realism option. 1: the reverb a sound starts in a room you do not share air with reaches you only through the walls, losing s_echoFieldWallLoss like the sound itself. 0: upstream, where a sealed room still sets off the reverb around you.";
    ECHO_REFLECTION_PATHS, early_reflection_paths, "s_echoFieldEarlyReflectionPaths", "0..8", CvarType::Int { min: 0, max: jka_audio::EchoSettings::MAX_EARLY_REFLECTION_PATHS as i32 }, 43022,
        "Maximum delayed early-reflection voices per sound (0 disables them). Never affects the one main direction or debug paths.";
    ECHO_SMOOTHING, direction_smoothing, "s_echoFieldDirectionSmoothing", "0..2", CvarType::Float { min: 0.0, max: 2.0 }, 43023,
        "Seconds a rerouted direction takes to follow a change, so it glides instead of jumping as you move. 0: at once (upstream).";
    ECHO_EAL_GUIDANCE, eal_guidance, "s_echoFieldEalGuidance", "0..1", CvarType::Bool, 43040,
        "Use EAL aperture/diffraction hints and EAP probe guidance in EchoField when EAL data is available. Off retains authored reverb; separate probe reuse may still guide rays.";
    ECHO_BRIDGE, bridge, "s_echoFieldBridge", "0..1", CvarType::Bool, 43024,
        "Cast 32 rays from the listener and connect their hits to source rays to find paths that bounce near you.";
    ECHO_REFLECTION_WINDOW, early_reflection_window_ms, "s_echoFieldEarlyReflectionMaxMs", "1..250", CvarType::Int { min: 1, max: jka_audio::EchoSettings::MAX_EARLY_REFLECTION_MS as i32 }, 43025,
        "Latest delay at which Echofield plays a bounce as a separate reflection, in milliseconds after the direct arrival. Default 50.";
    ECHO_SOURCE_BOUNCES, source_bounces, "s_echoFieldSourceBounces", "1..16", CvarType::Int { min: 1, max: jka_audio::EchoSettings::MAX_SOURCE_BOUNCES as i32 }, 43026,
        "Maximum surface hits per ray cast from a sound. The first surface counts as one bounce. Default 5.";
    ECHO_LISTENER_BOUNCES, listener_bounces, "s_echoFieldListenerBounces", "1..8", CvarType::Int { min: 1, max: jka_audio::EchoSettings::MAX_LISTENER_BOUNCES as i32 }, 43027,
        "Maximum surface hits per ray cast from the listener by Find routes from your side. The separate room-profile pass has its own bounce count. Default 2.";
    ECHO_PROBE_REUSE, probe_reuse, "s_echoFieldProbeReuse", "0..1", CvarType::Bool, 43028,
        "Experimental: guide up to a quarter of the source rays toward recent EAP wall hits and share listener-side bridge traces across sources. 0 disables this option; EAL guidance can still use probes when active.";
    ECHO_ROUTE_REUSE, route_reuse, "s_echoFieldRouteReuse", "0..1", CvarType::Bool, 43029,
        "Shorten and group routes around walls for the main bearing. Reuse successful routes over short listener movement while their last leg stays clear. Requires s_echoFieldBridge and s_echoFieldDiffraction. Default 0.";
}
