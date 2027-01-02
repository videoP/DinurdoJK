//! Ocean cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

use crate::console::cvars::CvarScalar;

video_scalar_cvars! { SCALAR_DEFINITIONS, commit_ocean_settings;
    APP_R_MARINEFISH {
        name: "r_marineFish", default: "0", range: "0..4",
        description: "Wildlife in suitable BSP water with any water quality. 0 turns wildlife off and 1 gives the standard population. Changes apply live to whole schools.",
        kind: CvarType::Float { min: 0.0, max: 4.0 }, field: ocean_settings.marine_fish, archive: 38200
    }
    APP_R_MARINEFISHSHADOWS {
        name: "r_marineFishShadows", default: "1", range: "0|1",
        description: "Fish and other wildlife shade the bed, models and corals below them where the sun reaches the water; under Tidewater water also each other and the light shafts. Needs r_marineFish and the sun up. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.marine_fish_shadows, archive: 39257
    }
    APP_R_WATERREFLECTEDLIGHT {
        name: "r_waterReflectedLight", default: "1",
        range: "0..8", description: "Light reflected by map water onto the walls, ceilings and models above it, as moving caustics. Works with stock water and every water renderer. Under open sky it is the sun (the map's, or the relit sun or moon) and 2 is water's physical reflectance at its angle. Roofed water, and all water on a map without a sun, reflects the lightgrid's light instead (else _minlight), stronger than real. 0 off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 8.0 }, field: ocean_settings.reflected_light, archive: 39245
    }
    APP_R_WATERGLOW {
        name: "r_waterGlow", default: "0",
        range: "0..2", description: "Glowing blue plankton in the water at night: along the shore, in breaking waves and foam, and in the wakes of players and vehicles. One setting for lakes / ponds and the Tidewater ocean. Fades in at dusk with a relit sky, and shows on maps with a dark night sky. 0 off; off or by day it costs nothing. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.night_glow, archive: 39291
    }
    APP_R_WATERREFLECTEDLIGHTREACH {
        name: "r_waterReflectedLightReach", default: "8",
        range: "2..60", description: "How high above the water reflected light reaches, in metres (r_waterReflectedLight). Applies live.",
        kind: CvarType::Float { min: 2.0, max: 60.0 }, field: ocean_settings.reflected_light_reach, archive: 39246
    }
    APP_R_WATERCAUSTICS {
        name: "r_waterCaustics", default: "1",
        range: "0..2", description: "Light focused by the waves into moving lines on the bed, in every water (in the Tidewater ocean also in the light shafts). 0 off, 1 is Tidewater's strength. Softer under a roof and on a map without a sun; the Tidewater ocean needs the sun. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.caustics, archive: 39267
    }
    APP_R_WATERCAUSTICSNOISE {
        name: "r_waterCausticsNoise", default: "0", range: "0|1",
        description: "How r_waterCaustics and r_waterReflectedLight get their pattern. 0: sunlight refracted through simulated waves. 1: moving cell noise made to look the same, cheaper to draw; it does not follow the waves or the wind strength. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.caustics_noise, archive: 39273
    }
    APP_R_SEAHAZE {
        name: "r_seaHaze", default: "0", range: "0|1",
        description: "Atmospheric haze over distant water. Shared by all water types and skyboxes. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.sea_haze, archive: 39268
    }
    APP_R_SEABED {
        name: "r_seabed", default: "1",
        range: "0..3", description: "Sandy bed under the promoted ocean: ripples, seagrass and coral rubble painted over the map's own ground from the waterline down, with small rocks, pebbles and shell grit. 0 is off, higher adds more rocks and pebbles. Lakes, pools and metal or concrete floors keep the map's look. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 3.0 }, field: ocean_settings.seabed, archive: 39277
    }
    APP_R_REEF {
        name: "r_reef", default: "0",
        range: "0..10", description: "Coral reef density on submerged seabed. 0 is off (the reef is neither prepared nor drawn), 1 the regular density, 5 as dense as the reef used to be. Applies live; enabling it on a map loaded without it builds the reef in the background.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.reef.density, archive: 39200
    }
    APP_R_REEFDISTANCE {
        name: "r_reefDistance", default: "0",
        range: "0..400", description: "Coral draw distance in metres. 0 draws corals as far as the water clarity lets you see (out to 110 m of air above water). Corals fade out over the last 15% of the range. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 400.0 }, field: ocean_settings.reef.distance, archive: 39250
    }
    APP_R_IMPOSTORSKIPLODS {
        name: "r_impostorSkipLods", default: "0",
        range: "0..2", description: "Skip the intermediate LOD meshes: 0 uses every LOD, 1 takes corals straight from the full mesh to their impostor, 2 also misc_model_static MD3s that have a billboard. Applies live.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.reef.skip_lods, archive: 39251
    }
    APP_R_REEFSHADOWS {
        name: "r_reefShadows", default: "1", range: "0|1",
        description: "Corals and seabed rocks shade the bed, models and each other within about 30 m, in every promoted water; under Tidewater water also the fish and the light shafts. The shadow map is redrawn only when you move on, the sun moves or the reef changes. Needs r_reef or r_seabed and the sun up. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.reef_shadows, archive: 39265
    }
    APP_R_REEFMINDEPTH {
        name: "r_reefMinDepth", default: "1.5",
        range: "0..300", description: "Minimum reef attachment depth in metres below the surf zone (live). Corals also keep out of the depth where the waves break (wave height / 0.78), so with flat water this is the shallowest coral and higher swell pushes the reef deeper.",
        kind: CvarType::Float { min: 0.0, max: 300.0 }, field: ocean_settings.reef.min_depth, archive: 39237
    }
    APP_R_REEFMAXDEPTH {
        name: "r_reefMaxDepth", default: "30",
        range: "0..300", description: "Maximum reef attachment depth in metres (live).",
        kind: CvarType::Float { min: 0.0, max: 300.0 }, field: ocean_settings.reef.max_depth, archive: 39238
    }
    APP_R_REEFMAXSLOPE {
        name: "r_reefMaxSlope", default: "60",
        range: "0..90", description: "Maximum reef attachment slope in degrees from horizontal (live).",
        kind: CvarType::Float { min: 0.0, max: 90.0 }, field: ocean_settings.reef.max_slope, archive: 39239
    }
    APP_R_REEFMATERIALFILTER {
        name: "r_reefMaterialFilter", default: "1",
        range: "0|1", description: "Only spawn on the allowed submerged JKA materials.",
        kind: CvarType::Bool, field: ocean_settings.reef.material_filter, archive: 39201
    }
    APP_R_REEFMATERIALSAND {
        name: "r_reefMaterialSand", default: "1",
        range: "0|1", description: "Allow reef spawning on Sand.",
        kind: CvarType::Bool, field: ocean_settings.reef.sand, archive: 39202
    }
    APP_R_REEFMATERIALROCK {
        name: "r_reefMaterialRock", default: "1",
        range: "0|1", description: "Allow reef spawning on Rock.",
        kind: CvarType::Bool, field: ocean_settings.reef.rock, archive: 39203
    }
    APP_R_REEFMATERIALGRAVEL {
        name: "r_reefMaterialGravel", default: "1",
        range: "0|1", description: "Allow reef spawning on Gravel.",
        kind: CvarType::Bool, field: ocean_settings.reef.gravel, archive: 39204
    }
    APP_R_REEFMATERIALDIRT {
        name: "r_reefMaterialDirt", default: "1",
        range: "0|1", description: "Allow reef spawning on Dirt.",
        kind: CvarType::Bool, field: ocean_settings.reef.dirt, archive: 39205
    }
    APP_R_REEFMATERIALMUD {
        name: "r_reefMaterialMud", default: "1",
        range: "0|1", description: "Allow reef spawning on Mud.",
        kind: CvarType::Bool, field: ocean_settings.reef.mud, archive: 39206
    }
    APP_R_REEFMATERIALOTHER {
        name: "r_reefMaterialOther", default: "0",
        range: "0|1", description: "Allow reef spawning on Other materials (including metal).",
        kind: CvarType::Bool, field: ocean_settings.reef.other, archive: 39207
    }
    APP_R_TIDEWATERLODRANGE {
        name: "r_tidewaterLodRange", default: "2.5",
        range: "1..2.5", description: "Tidewater: distant CDLOD range factor. Lower selects coarse nodes sooner; nearest three levels and outer coverage remain unchanged.",
        kind: CvarType::Float { min: 1.0, max: 2.5 }, field: ocean_settings.tidewater.lod_range_factor, archive: 38195
    }
    APP_R_TIDEWATERLODWAVEHEIGHT {
        name: "r_tidewaterLodWaveHeight", default: "1",
        range: "0|1", description: "Tidewater: 1 scales the ocean mesh's cell size with the wave height. Below the default sea (1.8 m) cells grow as the waves shrink, up to 4 times wider on a flat sea; the default height and above keep the full mesh, and so do breaking ShoreBreak crests. 0 uses the full mesh at any height. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.lod_wave_height, archive: 39253
    }
    APP_R_TIDEWATERFETCH {
        name: "r_tidewaterFetch", default: "120",
        range: "5..2000 km", description: "Tidewater: distance the wind has blown over open water; longer fetch, longer and higher waves.",
        kind: CvarType::Float { min: 5.0, max: 2000.0 }, field: ocean_settings.tidewater.fetch, archive: 38192
    }
    APP_R_TIDEWATERWHITECAPS {
        name: "r_tidewaterWhitecaps", default: "0.5",
        range: "0..1", description: "Tidewater: more whitecaps form at less compression and persist longer. Changes the foam simulation, not the wave spectrum.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.tidewater.whitecaps, archive: 38193
    }
    APP_R_TIDEWATERSLICKS {
        name: "r_tidewaterSlicks", default: "0.3",
        range: "0..1", description: "Tidewater: strength of the calm streaks, long lanes along the wind where the fine ripples are damped and the water looks smooth. 1 is the original Tidewater. 0 turns them off and compiles them out of the water shader. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.tidewater.slicks, archive: 39254
    }
    APP_R_TIDEWATERWINDFOAM {
        name: "r_tidewaterWindFoam", default: "1",
        range: "0..2", description: "Tidewater: amount of foam the wind draws out into long thin lines. They start at about 5 m/s of wind and thicken into a gale. 0 turns them off and compiles them out of the water shader. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.tidewater.wind_foam, archive: 39274
    }
    APP_R_TIDEWATERSPRAY {
        name: "r_tidewaterSpray", default: "1",
        range: "0..2", description: "Tidewater: amount of sea spray the wind tears off breaking crests (GPU drops, and mist that lies on the waves). It starts at 5 m/s of wind and is full at 13. 0 off, no cost. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.tidewater.spray, archive: 39276
    }
    APP_R_TIDEWATERVEHICLEWAKE {
        name: "r_tidewaterVehicleWake", default: "1",
        range: "0..2", description: "Tidewater: vehicles in the water throw spray, splash as they enter and leave it, and leave a wake of foam. The value is the amount of spray and foam. Waves come from cg_waterwake, near the camera. 0 off, no cost. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.tidewater.vehicle_wake, archive: 39284
    }
    APP_R_TIDEWATERFROZEN {
        name: "r_waterFrozen", default: "-1",
        range: "-1..1", description: "Frozen water on lakes and the Tidewater ocean (GLSL Studies pancake ice). -1 follows the weather: frozen while it snows (r_we snow). 0 off, compiled out of the water shaders. Above 0, grease-ice slush covers the water and calms it; the value is the pancake floe coverage, in patches, 1 everywhere. The ocean also darkens below. Applies live.",
        kind: CvarType::Float { min: -1.0, max: 1.0 }, field: ocean_settings.tidewater.frozen, archive: 38206
    }
    APP_R_TIDEWATERFROZENFLOESCALE {
        name: "r_waterFrozenFloeScale", default: "3",
        range: "0.25..10", description: "Frozen water (r_waterFrozen): pancake floe size over the GLSL Studies original (1: 0.3-1.6 m floes in a 6 m repeating tile; 3: 1-5 m floes, 18 m tile). Applies live.",
        kind: CvarType::Float { min: 0.25, max: 10.0 }, field: ocean_settings.tidewater.floe_scale, archive: 38207
    }
    APP_R_TIDEWATERSHOREBREAK {
        name: "r_tidewaterShoreBreak", default: "1",
        range: "0|1", description: "Break incoming Tidewater waves along mapped shores, with spray, foam and backwash.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.shore_break, archive: 38211
    }
    APP_R_TIDEWATERSHORESTRENGTH {
        name: "r_tidewaterShoreStrength", default: "1",
        range: "0..3", description: "Scale the height of incoming breakers and the energy of the wash. Zero disables surf.",
        kind: CvarType::Float { min: 0.0, max: 3.0 }, field: ocean_settings.tidewater.shore_strength, archive: 38212
    }
    APP_R_TIDEWATERSHOREFULLSEA {
        name: "r_tidewaterShoreFullSea", default: "0",
        range: "0|1", description: "Apply ShoreBreak shading in the shallows (0) or across the entire Tidewater ocean (1). Both use the same FFT waves.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.shore_full_sea, archive: 38213
    }
    APP_R_TIDEWATERMAPAUTHORING {
        name: "r_tidewaterMapAuthoring", default: "1",
        range: "0|1", description: "Use the first authored ocean's swell direction, amplitude, chop and foam. Wind direction follows Weather.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.map_authoring, archive: 38194
    }
    APP_R_TIDEWATERSOURCEHINTS {
        name: "r_tidewaterSourceHints", default: "1",
        range: "0|1", description: "Lakes and Tidewater: give each pool the colour and clarity of the map's own water shader (times r_hybridTransparency), and its crests that hue; lakes also take its ripple height and roughness. Custom picker colors win. 0 uses the shared settings.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.source_hints, archive: 38198
    }
    APP_R_TIDEWATERAB {
        name: "r_tidewaterAB", default: "0",
        range: "0..65535", description: "Tidewater A/B bits (0 = all on): 1 caustic/light-map producers off, 2 horizon extension off, 4 seabed refraction trace off, 8 waterline off (in every water), 16 half-size caustics in high waves off, 32 shafts off, 64 marine snow off, 128 unused (r_seaHaze), 256 lens droplets off (in every water). ShoreBreak cost attribution: 512 break-zone mesh detail off (r_tidewaterBreakDetail 0), 1024 back-face exit pass off, 2048 lip ribbon off, 4096 whitewater spray off. ShoreBreak LODs off (full detail everywhere): 8192 lip ribbon distance LOD, 16384 crest light-column distance LOD, 32768 back-face exit pass over all water within 50 m instead of only the shore field's.",
        kind: CvarType::Int { min: 0, max: 65535 }, field: ocean_settings.tidewater.ab, archive: 38199
    }
    APP_R_TIDEWATERSHAFTSSTRENGTH {
        name: "r_tidewaterShaftsStrength", default: "0.5",
        range: "0..3", description: "Strength of the moving sun shafts underwater for either Tidewater sea material. 0 off, 0.5 the default. r_tidewaterAB bit 32 overrides this to off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 3.0 }, field: ocean_settings.tidewater.shafts_strength, archive: 38204
    }
    APP_R_TIDEWATERMURK {
        name: "r_tidewaterMurk", default: "1",
        range: "0..2", description: "Cloudy water that drifts past under Tidewater water, also with the camera still. 0 is even water; 1 the default. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.tidewater.murk, archive: 39258
    }
    APP_R_TIDEWATERDEPTHDARKENING {
        name: "r_tidewaterDepthDarkening", default: "1",
        range: "0..2", description: "How fast sunlight fades with depth under Tidewater water, on the seabed, players, corals, fish and drifting specks. 1 the default, the water color's own rate; lower is brighter. Above 0 it replaces the map's own painted depth fades. 0 turns it off and draws those fades again; caustics stay. Needs Underwater lighting (r_tidewaterAB bit 1 clear). Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.tidewater.depth_darkening, archive: 39262
    }
    APP_R_UNDERWATEREFFECTS {
        name: "r_underwaterEffects", default: "1",
        range: "0|1", description: "Underwater view of all water: 0 Vanilla (the stock blue tint, cg_drawScreenTints), 1 Tidewater (water that absorbs and scatters light). Lakes keep their own color and fog distance; stock water and rivers use r_tidewaterWaterColor and r_hybridTransparency. The waterline and lens droplets come with it in every water; light shafts, drifting haze and marine snow need the Tidewater ocean. Applies live.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.underwater_effects, archive: 39266
    }
    APP_R_TIDEWATERSHIMMER {
        name: "r_tidewaterShimmer", default: "1",
        range: "0..2.5", description: "Underwater shimmer: a full-screen wobble and blur while the camera is submerged in any water with Tidewater underwater effects (r_underwaterEffects 1). 1 the default, 2.5 is HL2's own strength, 0 turns it off and skips its passes. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.5 }, field: ocean_settings.tidewater.shimmer, archive: 39259
    }
    APP_R_TIDEWATERSHIMMERDISTANCE {
        name: "r_tidewaterShimmerDistance", default: "30",
        range: "0..300 feet", description: "Distance from the camera where r_tidewaterShimmer reaches full strength. The nearer half of it stays sharp and still. 0 shimmers everywhere. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 300.0 }, field: ocean_settings.tidewater.shimmer_distance, archive: 39260
    }
    APP_R_TIDEWATERSNOWDENSITY {
        name: "r_tidewaterSnowDensity", default: "1",
        range: "0..4", description: "Marine snow particle density relative to the new 6000-instance default. 0 disables the draw, 1 is default, 2 restores the original 12000 instances. r_tidewaterAB bit 64 overrides this to off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 4.0 }, field: ocean_settings.tidewater.snow_density, archive: 38205
    }
    APP_R_TIDEWATERDIVELAMP {
        name: "r_tidewaterDiveLamp", default: "1",
        range: "0..10", description: "A dive lamp held by the camera while it is underwater, in every water and with either r_underwaterEffects (GLSL Studies ribbed-wreck torch). Near surfaces keep their colour and the water turns them blue with distance. 0 off, 1 upstream strength. In the Tidewater ocean it lights the world, models, corals and fish per pixel; in other water, or with r_dynamicLights off, it is a cheap brightness overlay instead, seen only from under water. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.tidewater.dive_lamp, archive: 39242
    }
    APP_R_TIDEWATERDIVELAMPRANGE {
        name: "r_tidewaterDiveLampRange", default: "8",
        range: "1..50", description: "Dive lamp reach in metres (r_tidewaterDiveLamp). Applies live.",
        kind: CvarType::Float { min: 1.0, max: 50.0 }, field: ocean_settings.tidewater.dive_lamp_range, archive: 39243
    }
    APP_R_TIDEWATERDIVELAMPCONE {
        name: "r_tidewaterDiveLampCone", default: "32.5",
        range: "5..85", description: "Dive lamp beam width: degrees from the view direction where the beam ends. Full strength inside 40% of it (25 = 10 degrees full, fading out by 25). Applies live.",
        kind: CvarType::Float { min: 5.0, max: 85.0 }, field: ocean_settings.tidewater.dive_lamp_cone, archive: 39244
    }
    APP_R_TIDEWATERSABERLIGHTRANGE {
        name: "r_tidewaterSaberLightRange", default: "1",
        range: "1..5", description: "Reach of a saber's dynamic light while the blade is under Tidewater or lake water, times the stock radius (about 1.5 m). Needs r_dynamicLights. 1 is stock. Applies live.",
        kind: CvarType::Float { min: 1.0, max: 5.0 }, field: ocean_settings.tidewater.saber_light_range, archive: 39263
    }
    APP_R_TIDEWATERUNDERWATERTONEMAP {
        name: "r_tidewaterUnderwaterTonemap", default: "1",
        range: "0..1", description: "The r_tonemap curve on the view under Tidewater water only: deeper contrast and no clipped highlights, without r_hdr or r_tonemap. r_tonemap or HDR output replaces it. 0 off, 1 full. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.tidewater.underwater_tonemap, archive: 39256
    }
    APP_R_TIDEWATERBREAKDETAIL {
        name: "r_tidewaterBreakDetail", default: "1",
        range: "0..3", description: "Tidewater ShoreBreak: negative LOD bias, in levels, for the ocean mesh where a wave is breaking now (following its crest from just before the lip throws until it has landed, in a seaward strip sized from the breaker height). Each level doubles the density there at any distance: 0 off, 1 2x, 2 4x, 3 8x. Calm water and the rest of the ocean keep the regular mesh. r_tidewaterAB bit 512 overrides this to 0. Applies live.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.tidewater.break_detail, archive: 39247
    }
    APP_R_TIDEWATERFFTRATE {
        name: "r_tidewaterFftRate", default: "48",
        range: "0..240", description: "Tidewater wave FFT updates per second (0 = every frame). Between updates the last field is shown; it is computed for the time it appears. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 240.0 }, field: ocean_settings.tidewater.fft_rate, archive: 39248
    }
    APP_R_TIDEWATERNINJAWAKEHEIGHT {
        name: "r_tidewaterNinjaWakeHeight", default: "4",
        range: "0..10", description: "Tidewater: how far the Fluid Ninja wake (cg_waterwake) raises the water mesh. 1 is the Fluid Ninja Lake material's own strength, barely visible on our calmer field; higher makes taller waves. 0 leaves the mesh flat (ripples and foam only) and keeps the coarser calm-water cells. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.tidewater.ninja_wake_height, archive: 39255
    }
    APP_R_TIDEWATERPONLAIREFLECTION {
        name: "r_tidewaterPonlaiReflection", default: "0",
        range: "0|1", description: "Tidewater sea reflection: 0 Tidewater's own, 1 Ponlai's (Water.ts: averaged over the wave slopes too small to see, darkened band at the horizon). Applies live.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.ponlai_reflection, archive: 38203
    }
    APP_R_TIDEWATERPONLAIGLINT {
        name: "r_tidewaterPonlaiGlint", default: "0",
        range: "0|1", description: "Tidewater sun and moon glint: 0 Tidewater's own, 1 Ponlai's (Water.ts: Beckmann sun glint, softer colorless moon glint). Applies live.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.ponlai_glint, archive: 38197
    }
    APP_R_NINJAOCEANPRESET {
        name: "r_ninjaOceanPreset", default: "1",
        range: "0|1", description: "Scene of the Fluid Ninja ocean (r_oceanType 3): 0 open sea (Water_Sparse_Sea_Ship), 1 coast (Water_Dense_Sea: a 100 m simulated window around you in which waves run up the map's shores). Applies live.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.ninja_preset, archive: 25234
    }
    APP_R_NINJAOCEANOPTIMIZED {
        name: "r_ninjaOceanOptimized", default: "0",
        range: "0|1", description: "Fluid Ninja ocean, coast scene: 1 runs the wave simulation at 1024 instead of the scene's own 2048. Same material and wave size, coarser foam and swash. A change restarts the simulation.",
        kind: CvarType::Bool, field: ocean_settings.ninja_optimized, archive: 25237
    }
    APP_R_NINJACOASTDEBUG {
        name: "r_ninjaCoastDebug", default: "0",
        range: "0..11", description: "Fluid Ninja Coast debug view: 0 off; unlit 1 density (red) and wet map (green); 2 velocity; 3 pressure (red) and divergence (green +, blue -); 4 landscape gradient (red/green) and peaks (blue); 5 bed height (blue below, green above the plane, magenta unknown); lit components 6 SLW volume only (scattering + transmitted scene); 7 opaque surface layer only (BaseColor x Opacity lit, plus emissive); 8 water path (red = view path through water / 20 m, green = refraction depth valid, blue = Opacity x 4); whitewater sprites opaque: 9 particle colour / 300, 10 light term / 4, 11 emissive before fog.",
        kind: CvarType::Int { min: 0, max: 11 }, field: ocean_settings.ninja_coast_debug, archive: 25235
    }
    APP_R_NINJAVORTEX {
        name: "r_ninjaVortex", default: "1",
        range: "0|1", description: "Fluid Ninja whirlpools (r_oceanType 3): 1 draws each misc_sailing_current vortex as the Water_Sparse_DoubleSim_Vortex funnel (twisted mesh scaled to the marker's radius, its own twister sim and material) in place of the sea inside it. 0 = flat sea. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.ninja_vortex, archive: 37157
    }
    APP_R_NINJACOASTDUMP {
        name: "r_ninjaCoastDump", default: "0",
        range: "0..1000000", description: "Fluid Ninja Coast readback: changing this to a new nonzero value writes RT_VelocityDensity, RT_PressureDivergence, RT_Painter, the field capture and the bed as raw RGBA f32 (UE capture layout) plus stats.json to DinurdoJK/debug/ninja_coast. The value at startup never dumps.",
        kind: CvarType::Int { min: 0, max: 1000000 }, field: ocean_settings.ninja_coast_dump, archive: 25236
    }
    APP_R_WATERREFLECTIONS {
        name: "r_waterReflections", default: "1",
        range: "0..5", description: "What promoted water reflects: 4 nothing, the sky included (sun glints stay), 5 cubemaps (the world captured from up to 12 points over each pool and 24 in all, once and again when the lighting changes; no players or movers), 0 the sky only, 1 SSR (what is on screen), 2 planar (the world drawn again from below, off-screen parts included), 3 the image of the map water shader's own tcGen environment stage (the sky in pools without one). Source, Tidewater and Ninja; Ninja uses SSR for 2 and the sky for 3 and 5. Independent of the global reflection mode and quality. Applies live.",
        kind: CvarType::Int { min: 0, max: 5 }, field: ocean_settings.reflections.mode, archive: 39269
    }
    APP_R_WATERREFLECTIONRESOLUTION {
        name: "r_waterReflectionResolution", default: "1",
        range: "0..2", description: "Source and Tidewater: resolution of the reflected scene, 0 full, 1 half, 2 quarter. SSR (r_waterReflections 1): 0 traces at every pixel; 1 and 2 trace once at that size off the flat water and each wave looks it up, except in pools at another height than the nearest one. Planar (2): size of the reflected view; a map with its own mirrors draws every reflected view at full. Cubemaps (5): 512, 256 or 128 pixels per face. Ripples stay sharp. Applies live.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.reflections.resolution, archive: 39270
    }
    APP_R_WATERREFLECTIONSTRENGTH {
        name: "r_waterReflectionStrength", default: "1",
        range: "0..1", description: "Source and Tidewater: how much of the reflected scene or map image replaces the reflected sky. 0 leaves the sky only and skips the work. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.reflections.strength, archive: 39271
    }
    APP_R_UNDERWATERREFLECTIONS {
        name: "r_underwaterReflections", default: "1",
        range: "0|1", description: "Water seen from below reflects what is under it, fully past Snell's window, with the source, resolution and strength of r_waterReflections (0 there turns it off too). 0 shows the water's own color. Source, Tidewater, Ninja (traced on screen) and rivers (always traced on screen, whatever r_waterReflections is). Applies live.",
        kind: CvarType::Bool, field: ocean_settings.reflections.underwater, archive: 39272
    }
    APP_R_LAKEWAVEHEIGHT {
        name: "r_lakeWaveHeight", default: "0.17",
        range: "0..1", description: "Lakes, and all water at r_oceanType 4: how far the waves reach above and below the still water, in metres. Above the default, taller waves are also longer and faster. Lakes only; the ocean has r_blueWaterHeight. With source shader hints on, each pool's shader scales it, up to 1. 0 is flat. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.lake.wave_height, archive: 39280
    }
    APP_R_LAKEWINDFOAM {
        name: "r_lakeWindFoam", default: "1",
        range: "0..2", description: "Lakes, and all water at r_oceanType 4: amount of foam the wind draws out into long thin lines that drift downwind, as on the Tidewater ocean. They start at about 5 m/s (10 knots) of wind and thicken into a gale. 0 off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.lake.wind_foam, archive: 39285
    }
    APP_R_LAKESPRAY {
        name: "r_lakeSpray", default: "1",
        range: "0..2", description: "Lakes, and all water at r_oceanType 4: amount of spray (GPU drops) the wind tears off the water within 32 m of the camera. It starts at 5 m/s (10 knots) of wind and is full at 13 m/s (25 knots). None on flat lakes (r_lakeWaveHeight 0). 0 off, no cost. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.lake.spray, archive: 39286
    }
    APP_R_RIVERS {
        name: "r_rivers", default: "0",
        range: "0|1|2", description: "Who draws the map's own rivers. 0 the map's water. 1 Standard: the lakes' water running the way the map's shader was painted to, with waves and foam carried along; nothing is simulated, so it is cheap. 2 Fluid Ninja: a simulated river that takes over once its flow has settled. A river belongs to the river renderer, not to r_ocean. r_riverDetection picks the rivers. Reload the map to apply.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.river.mode, archive: 39287
    }
    APP_R_RIVERDETECTION {
        name: "r_riverDetection", default: "0",
        range: "0|1|2", description: "Which map water counts as a river (r_rivers). 0 conservative: channels and fast flowing water. 1 aggressive: also slow wide water with river sounds or a waterfall. 2 preview: simulate what 1 finds and keep the map's water visible (r_rivers 1 treats it as 1). r_riverPromotionDebug shows what was found. Reload the map to apply.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.river.detection, archive: 39288
    }
    APP_R_RIVERWAVES {
        name: "r_riverWaves", default: "0.07",
        range: "0..0.5", description: "Standard rivers (r_rivers 1): height in metres of the waves that run downstream. Fast rivers get up to half as much again, slow ones down to half. Calm at the banks. 0 is flat. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 0.5 }, field: ocean_settings.river.waves, archive: 39289
    }
    APP_R_RIVERMOVERS {
        name: "r_riverMovers", default: "1", range: "0|1",
        description: "Fluid Ninja rivers (r_rivers 2): wheels and other moving parts of the map push the water they turn in. The river then keeps simulating while one moves in view. 0 off. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.river.movers, archive: 39292
    }
    APP_R_RIVERFOAM {
        name: "r_riverFoam", default: "1",
        range: "0..2", description: "Standard rivers (r_rivers 1): amount of foam the water carries downstream, most on steep parts, at the banks and around rocks; it fades in where the river starts and out where it ends. 0 off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.river.foam, archive: 39290
    }
    APP_R_TIDEWATERAUTOSEA {
        name: "r_tidewaterAutoSea", default: "0",
        range: "0|1", description: "Tidewater: sea state follows the wind, between the Calm and Storm presets. While 1 it sets r_blueWaterDirection, r_blueWaterHeight, r_blueWaterChoppiness, r_tidewaterFetch and r_tidewaterWhitecaps; setting those from the console has no effect. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.auto_sea, archive: 39281
    }
}

app_cvars! {
    APP_R_TIDEWATERPONLAIHAZE {
        runtime: CvarDef::new("r_tidewaterPonlaiHaze", "0", "0|1", "Legacy alias of r_seaHaze.",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarScalar::cvar_value(app.video.ocean_settings.sea_haze),
            |app, value| {
                app.video.ocean_settings.sea_haze = CvarScalar::from_cvar_value(value)?;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|_, _, value, context| {
                if let Some(on) = parse_bool(value) { context.legacy_tidewater_haze = on; }
            }),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_TIDEWATERWATERCOLOR {
        runtime: CvarDef::new("r_tidewaterWaterColor", "0.55265677 0.77858996 0.83945704", "r g b (0..1)",
            "Tidewater water color: linear RGB transmission through 5m at clarity 1; white transmits, darker channels are absorbed. Scattering and wave crest colors follow it.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.tidewater.water_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_tidewater_water_color(app, APP_R_TIDEWATERWATERCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_tidewater_water_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.tidewater.water_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((38195, |state| { let c = state.video.ocean_settings.tidewater.water_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_tidewater_water_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.tidewater.water_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_TIDEWATERSNOWCOLOR {
        runtime: CvarDef::new("r_tidewaterSnowColor", "0.21 0.21 0.21", "r g b (0..1)",
            "Tidewater marine snow (underwater debris specks) tint, linear RGB; multiplies the light reaching their depth. Upstream 0.9 1 0.95.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.tidewater.snow_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_tidewater_snow_color(app, APP_R_TIDEWATERSNOWCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_tidewater_snow_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.tidewater.snow_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((38201, |state| { let c = state.video.ocean_settings.tidewater.snow_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_tidewater_snow_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.tidewater.snow_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_TIDEWATERDIVELAMPCOLOR {
        runtime: CvarDef::new("r_tidewaterDiveLampColor", "1 0.77 0.58", "r g b (0..1)",
            "Color of the dive lamp's light (r_tidewaterDiveLamp), linear RGB. Default is a warm torch. Applies live.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.tidewater.dive_lamp_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_tidewater_dive_lamp_color(app, APP_R_TIDEWATERDIVELAMPCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_tidewater_dive_lamp_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.tidewater.dive_lamp_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((39264, |state| { let c = state.video.ocean_settings.tidewater.dive_lamp_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_tidewater_dive_lamp_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.tidewater.dive_lamp_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_LAKEWAKE {
        // Compatibility console alias only; never load a second independent
        // wake strength from an old video.cfg or archive it a second time.
        runtime: CvarDef::new("r_lakeWake", "1", "0..10",
            "Legacy alias of r_oceanInteractionStrength. Player deformation strength is now global across ocean and lake renderers.",
            CvarType::Float { min: 0.0, max: 10.0 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.ocean_settings.interaction_strength.clamp(0.0, 10.0)),
            |app,value| { let CvarValue::Float(v)=value else {unreachable!()};
                app.video.ocean_settings.interaction_strength=v;app.commit_ocean_settings();Ok(()) }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_HYBRIDTRANSPARENCY {
        runtime: CvarDef::new("r_hybridTransparency", "1", "0.1..10",
            "Water clarity multiplier, 1 = each water's own: Tidewater (0.3..2 effective), rivers and stock JKA water. The Ninja ocean keeps its own.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.hybrid_transparency.to_string()),
            |app, value| App::cvar_set_hybrid_transparency(app, APP_R_HYBRIDTRANSPARENCY.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_transparency, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.hybrid_transparency = v.clamp(0.1, 10.0); } }
            }),
            archive: Some((25210, |state| state.video.ocean_settings.hybrid_transparency.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_transparency(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_transparency = Self::parse_cvar_finite(name, value)?.clamp(0.1, 10.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_HYBRIDWATERCOLOR {
        runtime: CvarDef::new("r_hybridWaterColor", "", "r g b (0..1)",
            "Color of rivers and of stock JKA water seen from below. The Ninja ocean, lakes and Tidewater have their own.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.hybrid_water_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_hybrid_water_color(app, APP_R_HYBRIDWATERCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_water_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.hybrid_water_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((25212, |state| { let c = state.video.ocean_settings.hybrid_water_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_water_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_water_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }

    APP_R_BLUEWATERHEIGHT {
        runtime: CvarDef::new("r_blueWaterHeight", "", "0.0..=60.0",
            "Wave height of the Tidewater ocean in metres, relative to its default sea. Lakes have r_lakeWaveHeight. Zero is flat.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.waves.height.to_string()),
            |app, value| App::cvar_set_blue_water_height(app, APP_R_BLUEWATERHEIGHT.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_height, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.waves.height = v.clamp(0.0, 60.0); }
                }
            }),
            archive: Some((25150, |state| state.video.ocean_settings.waves.height.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_height(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.waves.height = Self::parse_cvar_finite(name, value)?.clamp(0.0, 60.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERDIRECTION {
        runtime: CvarDef::new("r_blueWaterDirection", "", "-180.0..=180.0",
            "Direction the swell travels, in degrees from +X toward map +Y.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.waves.direction.to_string()),
            |app, value| App::cvar_set_blue_water_direction(app, APP_R_BLUEWATERDIRECTION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_direction, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.waves.direction = v.clamp(-180.0, 180.0); }
                }
            }),
            archive: Some((25151, |state| state.video.ocean_settings.waves.direction.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_direction(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.waves.direction = Self::parse_cvar_finite(name, value)?.clamp(-180.0, 180.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERCHOPPINESS {
        runtime: CvarDef::new("r_blueWaterChoppiness", "", "0.0..=4.0",
            "Horizontal displacement strength of the Tidewater waves, calibrated to its upstream default and clamped. Zero keeps only vertical waves.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.waves.choppiness.to_string()),
            |app, value| App::cvar_set_blue_water_choppiness(app, APP_R_BLUEWATERCHOPPINESS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_choppiness, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.waves.choppiness = v.clamp(0.0, 4.0); }
                }
            }),
            archive: Some((25153, |state| state.video.ocean_settings.waves.choppiness.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_choppiness(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.waves.choppiness = Self::parse_cvar_finite(name, value)?.clamp(0.0, 4.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }

    APP_CG_WATERWAKE {
        runtime: CvarDef::new("cg_waterwake", "1", "0|1|2",
            "Global player water wake (Effects > Water wake): 0 off everywhere, including the Fluid Ninja river/ocean wake; 1 animated legacy JKA wake on unpromoted water plus the shared Fluid Ninja wake (rivers, lakes, Tidewater, Ninja ocean); 2 localized vanilla water ripple normals (no wake shader or mesh changes) plus configured Godot and lake player interaction. Independent of r_oceanType.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.water_wake.to_string()),
            |app, value| App::cvar_set_water_wake(app, APP_CG_WATERWAKE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_water_wake, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.trim().parse::<u8>() {
                    settings.water_wake = mode.min(2);
                }
            }),
            archive: Some((25007, |state| state.video.water_wake.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_water_wake(&mut self, name: &str, value: &str) -> Result<(), String> {
                let mode: u8 = value.trim().parse()
                    .map_err(|_| format!("{name} expects 0, 1 or 2"))?;
                if mode > 2 { return Err(format!("{name} expects 0, 1 or 2")); }
                self.video.water_wake = mode;
                crate::renderer::set_lava_enhanced_wake(mode == 2);
                if let Some(session) = self.game_session.as_mut() {
                    session.water_wake_mode = mode;
                }
                // Keep saved ocean/lake preferences untouched. Only the
                // renderer-facing copies are gated by the global wake mode.
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_CG_FISHINGFORCEKG {
        runtime: CvarDef::new("cg_fishingForceKg", "0", "0..200",
            "Debug weight in kg for the next fish to approach the bait. 0 restores normal rolls. Session only, excluded from personal bests.",
            CvarType::Float { min: 0.0, max: 200.0 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Float(app.fishing.force_kg),
            |app, value| {
                let CvarValue::Float(kg)=value else { unreachable!() };
                app.fishing.force_kg=kg;
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_CG_WATERIMPACTSTRENGTH {
        runtime: CvarDef::new("cg_waterImpactStrength", "1", "0..4",
            "Bullet and explosion ripples on water and lava (lava/slime require Enhanced water wake), through the same wake as players: 1 = the japro sailing strengths, 0 off, up to 4x. Needs cg_waterwake.",
            CvarType::Float { min: 0.0, max: 4.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.water_impact_strength),
            |app, value| App::cvar_set_water_impact_strength(app, APP_CG_WATERIMPACTSTRENGTH.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_water_impact_strength, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(scale) = value.trim().parse::<f32>().ok().filter(|v| v.is_finite()) {
                    settings.water_impact_strength = scale.clamp(0.0, 4.0);
                }
            }),
            archive: Some((25008, |state| format!("{:.3}", state.video.water_impact_strength))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_water_impact_strength(&mut self, name: &str, value: &str) -> Result<(), String> {
                let scale = Self::parse_cvar_finite(name, value)?.clamp(0.0, 4.0);
                self.video.water_impact_strength = scale;
                jka_river::river_ninja::set_impact_strength(scale);
                self.mark_config_dirty();
                self.publish_ui();
                Ok(())
            }
        }]
    }
    APP_R_OCEANTYPE {
        runtime: CvarDef::new("r_oceanType", "4", "0..5",
            "Water quality: 0 Vanilla (stock JKA), 4 Standard (noise waves on all water), 5 High (Tidewater FFT waves and surf on oceans, Standard on lakes), 3 Fluid Ninja (2 is an alias; needs the private Ninja assets). Water that reaches the sky is an ocean; a shader's q3map_dinurdoWater salt or fresh overrides that. Switching is live. On a map loaded with 0, the water surfaces are built in the background first.",
            CvarType::Int { min: 0, max: 5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.ocean_type())),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                if value == 1 { return Err("r_oceanType 1 (Godot ocean) was removed; use 0, 3, 4 or 5".to_owned()); }
                if matches!(value, 2 | 3) && !jka_ninja::INCLUDED {
                    return Err("r_oceanType 3 (Fluid Ninja ocean) is not in this build; use 0, 4 or 5".to_owned());
                }
                app.set_ocean_type(value as u8);
                Ok(())
            }).with_restart_requirement(App::ocean_restart_required),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() {
                    if v <= 5 && v != 1 && (jka_ninja::INCLUDED || !matches!(v, 2 | 3)) {
                        settings.ocean = v != 0;
                        if v != 0 {
                            settings.ocean_settings.backend = if v == 2 { 2 } else { v - 1 };
                        }
                    }
                }
            }),
            archive: Some((25225, |state| if !state.video.ocean {
                "0".to_owned()
            } else {
                (state.video.ocean_settings.backend + 1).to_string()
            })),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_OCEANSURFACEPIXELS {
        runtime: CvarDef::new("r_oceanSurfacePixels", "1", "0|1",
            "Diagnostic A/B: 0 skips promoted ocean surface draws; the simulation continues. 1 renders normally.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.surface_pixels),
            |app, value| {
                let CvarValue::Bool(enabled) = value else { unreachable!() };
                if app.video.ocean_settings.surface_pixels != enabled {
                    app.video.ocean_settings.surface_pixels = enabled;
                    app.commit_ocean_settings();
                }
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(enabled) = parse_bool(value) { settings.ocean_settings.surface_pixels = enabled; }
            }),
            archive: Some((25226, |state| (state.video.ocean_settings.surface_pixels as u8).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_OCEANSKYEXTEND {
        runtime: CvarDef::new("r_oceanSkyExtend", "2", "0|1|2",
            "0 original water; 1 camera-relative 3D sky extension; 2 3D clipmap plus mesh-free far ocean.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.ocean_sky_extend as i32),
            |app, value| {
                let CvarValue::Int(mode) = value else { unreachable!() };
                let mode = mode as u8;
                if app.ocean_sky_extend != mode {
                    app.ocean_sky_extend = mode;
                    app.render_command(RenderCommand::SetOceanSkyExtend(mode));
                }
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANSKYFILL {
        runtime: CvarDef::new("r_oceanSkyFill", "1", "0|1",
            "Where water continued under the sky goes, on every water type: 0 as the map's water leads (its outline, then straight out from edges that touch sky); 1 every direction.",
            CvarType::Int { min: 0, max: 1 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.ocean_sky_fill as i32),
            |app, value| {
                let CvarValue::Int(mode) = value else { unreachable!() };
                let everywhere = mode != 0;
                if app.ocean_sky_fill != everywhere {
                    app.ocean_sky_fill = everywhere;
                    app.render_command(RenderCommand::SetOceanSkyFill(everywhere));
                }
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_COASTALDEBUG {
        runtime: CvarDef::new(
                "r_coastalDebug",
                "0",
                "0..3",
                "Phase 2.5 promoted-water evaluation: 0 off, 1 treatment tint, 2 boundary faces, 3 bathymetry/depth cells.",
                CvarType::Int { min: 0, max: 3 },
                CvarFlags::NONE,
                LatchScope::None,
                |app: &App| CvarValue::Int(app.coastal_debug_mode.into()),
                |app, value| {
                    let CvarValue::Int(mode) = value else { unreachable!() };
                    app.coastal_debug_mode = mode as u8;
                    app.coastal_debug_sent = None;
                    Ok(())
                },
            ),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANFOAMGAIN {
        runtime: CvarDef::new("r_oceanFoamGain", "1", "0..16",
            "Foam strength of the Tidewater ocean. 1 unchanged, 4 or 8 shows marginal foam.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.foam_gain.to_string()),
            |app, value| App::cvar_set_ab_foam_gain(app, APP_R_OCEANFOAMGAIN.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ab_foam_gain, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.foam_gain = v.clamp(0.0, 16.0); }
                }
            }),
            archive: Some((25012, |state| state.video.ocean_settings.foam_gain.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ab_foam_gain(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.foam_gain = Self::parse_cvar_finite(name, value)?.clamp(0.0, 16.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_OCEANINTERACTION {
        runtime: CvarDef::new("r_oceanInteraction", "", "0|1",
            "Nearby player water deformation.", CvarType::String,
            CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.ocean_settings.interaction)),
            |app, value| App::cvar_set_ocean_interaction(app, APP_R_OCEANINTERACTION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                settings.ocean_settings.interaction = parse_bool(value).unwrap_or(settings.ocean_settings.interaction);
            }),
            archive: Some((25000, |state| bool_value(state.video.ocean_settings.interaction))),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ocean_interaction(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.interaction = Self::parse_cvar_bool(name, value)?;
                self.commit_ocean_settings(); Ok(())
            }
        }]
    }
    APP_R_OCEANINTERACTIONSTRENGTH {
        runtime: CvarDef::new("r_oceanInteractionStrength", "", "nonnegative finite number",
            "Nearby water interaction force scale.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_strength.to_string()),
            |app, value| App::cvar_set_ocean_interaction_strength(app, APP_R_OCEANINTERACTIONSTRENGTH.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_strength, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.interaction_strength = v.max(0.0); } }
            }),
            archive: Some((25001, |state| state.video.ocean_settings.interaction_strength.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ocean_interaction_strength(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.interaction_strength = Self::parse_cvar_finite(name,value)?.max(0.0);
                self.commit_ocean_settings(); Ok(())
            }
        }]
    }
    APP_R_OCEAN {
        runtime: CvarDef::new(
                "r_ocean",
                "",
                "0|1",
                "GPU ocean. Live: on a map loaded without it, the water surfaces are built in the background first.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_ocean(app)),
                |app, value| App::cvar_set_r_ocean(app, APP_R_OCEAN.entry.name, &value.to_string()),
            )
            .with_text_setter(App::cvar_set_r_ocean, None)
            .with_restart_requirement(App::ocean_restart_required),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean = parse_bool(value).unwrap_or(settings.ocean)
                }),
                archive: Some((93, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.ocean))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_ocean(&self) -> String {
                    bool_value(self.video.ocean)
                }
                fn cvar_set_r_ocean(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean = Self::parse_cvar_bool(name, value)?;
                        let lake_wakes = self.lake_wakes_wanted();
                        if let Some(session) = self.game_session.as_mut() {
                            session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
                            session.ocean_interaction_enabled = self.video.ocean && self.video.ocean_settings.interaction && self.video.water_wake == 2;
                            session.lake_wakes_enabled = lake_wakes;
                        }
                        // OFF releases the ocean resources immediately. For ON, `sync_ocean`
                        // has the pools built if this world was loaded without them.
                        self.render_command(RenderCommand::SetOceanEnabled(self.video.ocean));
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }



    APP_R_OCEANUNDERWATERCULL {
        runtime: CvarDef::new(
                "r_oceanUnderwaterCull",
                "",
                "0..32",
                "Cull geometry that water absorption hides, as an absorption-distance multiple (floored at 2): everything past it (min 256) when underwater, and anything under that much water when viewed from above. Zero disables.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanunderwatercull(app)),
                |app, value| {
                    App::cvar_set_r_oceanunderwatercull(
                        app,
                        APP_R_OCEANUNDERWATERCULL.entry.name,
                        &value.to_string(),
                    )
                },
            )
            .with_text_setter(App::cvar_set_r_oceanunderwatercull, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            let o = &mut settings.ocean_settings.optics;
                            o.underwater_cull = v;
                            *o = o.sanitize();
                        }
                    }
                }),
                archive: Some((10418, |state| {
                    let settings = state.video;
                    let o = settings.ocean_settings.optics;
                    format!("{}", o.underwater_cull)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanunderwatercull(&self) -> String {
                    self.video.ocean_settings.optics.underwater_cull.to_string()
                }
                fn cvar_set_r_oceanunderwatercull(
                    &mut self,
                    _name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        let v = value
                            .parse::<f32>()
                            .map_err(|_| "Expected a finite number".to_owned())?;
                        if !v.is_finite() {
                            return Err("Expected a finite number".to_owned());
                        }
                        self.video.ocean_settings.optics.underwater_cull = v;
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }




    APP_R_OCEANSIMWHENHIDDEN {
        runtime: CvarDef::new(
                "r_oceanSimWhenHidden",
                "",
                "0|1",
                "Keep advancing the wave simulation even while no water is visible. Off freezes the field, which costs nothing and cannot be seen.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceansimwhenhidden(app)),
                |app, value| {
                    App::cvar_set_r_oceansimwhenhidden(app, APP_R_OCEANSIMWHENHIDDEN.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceansimwhenhidden, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean_settings.simulate_when_hidden =
                        parse_bool(value).unwrap_or(settings.ocean_settings.simulate_when_hidden);
                }),
                archive: Some((10426, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.ocean_settings.simulate_when_hidden))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceansimwhenhidden(&self) -> String {
                    bool_value(self.video.ocean_settings.simulate_when_hidden)
                }
                fn cvar_set_r_oceansimwhenhidden(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.simulate_when_hidden = Self::parse_cvar_bool(name, value)?;
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }


    APP_R_OCEANOPTICSMASKS {
        runtime: CvarDef::new(
                "r_oceanOpticsMasks",
                "",
                "0|1",
                "Honour water outline masks in the underwater optics capture. Off is visually wrong on hollow water; it exists to measure the mask cost.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanopticsmasks(app)),
                |app, value| {
                    App::cvar_set_r_oceanopticsmasks(app, APP_R_OCEANOPTICSMASKS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceanopticsmasks, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean_settings.optics.masks =
                        parse_bool(value).unwrap_or(settings.ocean_settings.optics.masks);
                }),
                archive: Some((10427, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.ocean_settings.optics.masks))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanopticsmasks(&self) -> String {
                    bool_value(self.video.ocean_settings.optics.masks)
                }
                fn cvar_set_r_oceanopticsmasks(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.optics.masks = Self::parse_cvar_bool(name, value)?;
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }

}
