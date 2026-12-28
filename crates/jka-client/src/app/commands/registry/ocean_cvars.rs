//! Ocean cvars: declarative runtime and config bindings.
use super::cvar_prelude::*;

use crate::console::cvars::CvarScalar;

video_scalar_cvars! { SCALAR_DEFINITIONS, commit_ocean_settings;
    APP_R_MARINEFISH {
        name: "r_marineFish", default: "0", range: "0..4",
        description: "Wildlife in suitable BSP water with any water renderer. 0 turns wildlife off and 1 gives the standard population. Changes apply live to whole schools.",
        kind: CvarType::Float { min: 0.0, max: 4.0 }, field: ocean_settings.marine_fish, archive: 38200
    }
    APP_R_MARINEFISHSHADOWS {
        name: "r_marineFishShadows", default: "1", range: "0|1",
        description: "Fish and other wildlife shade the bed, models and corals below them where the sun reaches the water; under Tidewater water also each other and the light shafts. Needs r_marineFish and the sun up. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.marine_fish_shadows, archive: 39257
    }
    APP_R_WATERREFLECTEDLIGHT {
        name: "r_waterReflectedLight", default: "1",
        range: "0..8", description: "Sunlight reflected by map water onto the walls, ceilings and models above it, as moving caustics. Works with stock water and every water renderer, with Relighting off (the map's sun) or on (the relit sun or moon). 0 off; 1 is water's physical reflectance at the sun's angle. Covered water reflects nothing. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 8.0 }, field: ocean_settings.reflected_light, archive: 39245
    }
    APP_R_WATERREFLECTEDLIGHTREACH {
        name: "r_waterReflectedLightReach", default: "20",
        range: "2..60", description: "How high above the water reflected light reaches, in metres (r_waterReflectedLight). Applies live.",
        kind: CvarType::Float { min: 2.0, max: 60.0 }, field: ocean_settings.reflected_light_reach, archive: 39246
    }
    APP_R_REEF {
        name: "r_reef", default: "0",
        range: "0..10", description: "Coral reef density on submerged seabed. 0 is off (the reef is neither prepared nor drawn), 1 the regular density, 5 as dense as the reef used to be. Enabling it on a map loaded without it needs Apply Video Settings or vid_restart; after that it applies live.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.reef.density, archive: 39200,
        restart: |app| app.reef_restart_required()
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
        description: "Corals shade the sea bed, models, fish, each other and the light shafts within about 30 m under Tidewater water. The shadow map is redrawn only when you move on, the sun moves or the reef changes. Needs r_reef and the sun up. Applies live.",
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
    APP_R_TIDEWATERFROZEN {
        name: "r_tidewaterFrozen", default: "0",
        range: "0..1", description: "Tidewater frozen ocean (GLSL Studies pancake ice). 0 off, compiled out of the water shader. Above 0, grease-ice slush covers the whole sea, calms it (short waves, wind sea, chop and whitecaps) and dims the light under the water (no sun shafts or caustics there). The value is the pancake floe coverage: floes gather in patches that grow with it, 1 everywhere. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.tidewater.frozen, archive: 38206
    }
    APP_R_TIDEWATERFROZENFLOESCALE {
        name: "r_tidewaterFrozenFloeScale", default: "3",
        range: "0.25..10", description: "Tidewater frozen ocean: pancake floe size over the GLSL Studies original (1: 0.3-1.6 m floes in a 6 m repeating tile; 3: 1-5 m floes, 18 m tile). Applies live.",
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
        range: "0|1", description: "Tidewater: use the first real map/server-authored ocean's heading, amplitude, wind chop and foam. Does not overwrite archived controls.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.map_authoring, archive: 38194
    }
    APP_R_TIDEWATERSOURCEHINTS {
        name: "r_tidewaterSourceHints", default: "1",
        range: "0|1", description: "Tidewater: use the promoted JKA shader's hue per pool for default water, scattering, crest and lens fog colors. Custom picker colors win. 0 uses the shared colors.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.source_hints, archive: 38198
    }
    APP_R_TIDEWATERAB {
        name: "r_tidewaterAB", default: "0",
        range: "0..65535", description: "Tidewater A/B bits (0 = all on): 1 caustic/light-map producers off, 2 horizon extension off, 4 seabed refraction trace off, 8 waterline post off, 16 underwater medium off, 32 shafts off, 64 marine snow off, 128 sea haze off, 256 lens droplets off. ShoreBreak cost attribution: 512 break-zone mesh detail off (r_tidewaterBreakDetail 0), 1024 back-face exit pass off, 2048 lip ribbon off, 4096 whitewater spray off. ShoreBreak LODs off (full detail everywhere): 8192 lip ribbon distance LOD, 16384 crest light-column distance LOD, 32768 back-face exit pass over all water within 50 m instead of only the shore field's.",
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
        range: "0|1", description: "Underwater view of all water except the Hybrid ocean: 0 Vanilla (the stock blue tint, cg_drawScreenTints), 1 Tidewater (water that absorbs and scatters light). Lakes keep their own color and fog distance; stock water and rivers use r_tidewaterWaterColor, r_tidewaterScatteringColor and r_hybridTransparency. Light shafts, drifting haze, caustics, marine snow and the waterline need the Tidewater ocean. Applies live.",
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
    APP_R_TIDEWATERDISTORTION {
        name: "r_tidewaterDistortion", default: "1",
        range: "0..3", description: "Tidewater seen from below: how far the waves bend players, walls and everything else above the surface, as the lakes' Distortion does. 1 the default, about real water; 0 draws them straight. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 3.0 }, field: ocean_settings.tidewater.distortion, archive: 39261
    }
    APP_R_TIDEWATERSNOWDENSITY {
        name: "r_tidewaterSnowDensity", default: "1",
        range: "0..4", description: "Marine snow particle density relative to the new 6000-instance default. 0 disables the draw, 1 is default, 2 restores the original 12000 instances. r_tidewaterAB bit 64 overrides this to off. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 4.0 }, field: ocean_settings.tidewater.snow_density, archive: 38205
    }
    APP_R_TIDEWATERDIVELAMP {
        name: "r_tidewaterDiveLamp", default: "1",
        range: "0..10", description: "Tidewater: a dive lamp held by the camera while it is underwater (GLSL Studies ribbed-wreck torch). Near surfaces keep their colour and the water turns them blue with distance. 0 off, 1 upstream strength. Lights the world, models, corals and fish per pixel; with r_dynamicLights off it is a cheap brightness overlay instead, seen only from under water. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.tidewater.dive_lamp, archive: 39242
    }
    APP_R_TIDEWATERDIVELAMPRANGE {
        name: "r_tidewaterDiveLampRange", default: "8",
        range: "1..50", description: "Tidewater dive lamp reach in metres (r_tidewaterDiveLamp). Applies live.",
        kind: CvarType::Float { min: 1.0, max: 50.0 }, field: ocean_settings.tidewater.dive_lamp_range, archive: 39243
    }
    APP_R_TIDEWATERDIVELAMPCONE {
        name: "r_tidewaterDiveLampCone", default: "32.5",
        range: "5..85", description: "Tidewater dive lamp beam width: degrees from the view direction where the beam ends. Full strength inside 40% of it (25 = 10 degrees full, fading out by 25). Applies live.",
        kind: CvarType::Float { min: 5.0, max: 85.0 }, field: ocean_settings.tidewater.dive_lamp_cone, archive: 39244
    }
    APP_R_TIDEWATERSABERLIGHTRANGE {
        name: "r_tidewaterSaberLightRange", default: "1",
        range: "1..5", description: "Reach of a saber's dynamic light while the blade is under Tidewater water, times the stock radius (about 1.5 m). Needs r_dynamicLights. 1 is stock. Applies live.",
        kind: CvarType::Float { min: 1.0, max: 5.0 }, field: ocean_settings.tidewater.saber_light_range, archive: 39263
    }
    APP_R_TIDEWATERUNDERWATERTONEMAP {
        name: "r_tidewaterUnderwaterTonemap", default: "1",
        range: "0..1", description: "The r_tonemap curve on the view under Tidewater water only: deeper contrast and no clipped highlights, without r_hdr or r_tonemap. r_tonemap, HDR output and the filmic sky replace it. 0 off, 1 full. Applies live.",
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
    APP_R_TIDEWATERNINJAWAKE {
        name: "r_tidewaterNinjaWake", default: "1",
        range: "0|1", description: "Tidewater: Fluid Ninja wake. Players, NPCs, moving brush models, shots and explosions leave ripples and foam on the sea, in a 50 m window of the Fluid Ninja Lake simulation that follows the camera. 0 frees it. Needs cg_waterwake 1 or 2; hidden while r_tidewaterFrozen is on. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.ninja_wake, archive: 39252
    }
    APP_R_TIDEWATERNINJAWAKEHEIGHT {
        name: "r_tidewaterNinjaWakeHeight", default: "4",
        range: "0..10", description: "Tidewater: how far the Fluid Ninja wake raises the water mesh. 1 is the Fluid Ninja Lake material's own strength, barely visible on our calmer field; higher makes taller waves. 0 leaves the mesh flat (ripples and foam only) and keeps the coarser calm-water cells. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.tidewater.ninja_wake_height, archive: 39255
    }
    APP_R_TIDEWATERPONLAISEA {
        name: "r_tidewaterPonlaiSea", default: "0",
        range: "0|1", description: "Tidewater surface lighting: 0 Tidewater's own water material, 1 Ponlai's sea lighting (Water.ts: reflection lobe over the unresolved slopes, darkened horizon band, Beckmann sun glint, Lee et al. shallow-water body). Waves, foam and simulation stay Tidewater's.",
        kind: CvarType::Bool, field: ocean_settings.tidewater.ponlai_sea, archive: 38203
    }
    APP_R_BLUEWATERCOASTSHELTER {
        name: "r_blueWaterCoastShelter", default: "0",
        range: "0|1", description: "Upstream coast: 1 includes land/wind-fetch shelter; 0 keeps depth breaking and moving surf only. Shelter can remove long waves under weak wind. Use bluewater_coast_debug to inspect local attenuation.",
        kind: CvarType::Bool, field: ocean_settings.blue_water_coast_shelter, archive: 27345
    }
    APP_R_BLUEWATERCOAST {
        name: "r_blueWaterCoast", default: "0",
        range: "0|1", description: "Original Blue Water coastal waves/surf on native or Hybrid: depth breaking, land fetch shelter and moving surf bands.",
        kind: CvarType::Bool, field: ocean_settings.blue_water_coast, archive: 27344
    }
    APP_R_LAKESOURCEHINTS {
        name: "r_lakeSourceHints", default: "1",
        range: "0|1", description: "Use each promoted JKA water shader's source hue, alpha-blend clarity, authored deformation, roughness and tcMod scroll heading in Lake mode. 0 restores the global Lake material.",
        kind: CvarType::Bool, field: ocean_settings.lake.source_hints, archive: 27377
    }
    APP_R_LAKEDIRECTION {
        name: "r_lakeDirection", default: "52",
        range: "-180..180", description: "Lake surface relief drift direction in degrees from +X toward world +Z.",
        kind: CvarType::Float { min: -180.0, max: 180.0 }, field: ocean_settings.lake.direction, archive: 27341
    }
    APP_R_LAKEREFLECTIONS {
        name: "r_lakeReflections", default: "0.525",
        range: "0..1", description: "Lake world reflections (SSR/planar); 0 leaves only the sky reflection.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.lake.reflections, archive: 27363
    }
    APP_R_LAKEAMPLITUDE {
        name: "r_lakeAmplitude", default: "6.65",
        range: "0..12", description: "Lake geometric amplitude in inches above/below the map plane; 0 is flat and draws one quad per pool instead of the relief clipmap.",
        kind: CvarType::Float { min: 0.0, max: 12.0 }, field: ocean_settings.lake.amplitude, archive: 27360
    }
    APP_R_LAKESPEED {
        name: "r_lakeSpeed", default: "1.45",
        range: "0..3", description: "Lake deformation animation speed; 0 freezes it, 1 is normal.",
        kind: CvarType::Float { min: 0.0, max: 3.0 }, field: ocean_settings.lake.speed, archive: 27364
    }
    APP_R_LAKEREFRACTION {
        name: "r_lakeRefraction", default: "0.026",
        range: "0..0.05", description: "Lake distortion: scales the HL2 material's $refractamount/$reflectamount; the default 0.026 is exactly HL2. Zero disables distortion.",
        kind: CvarType::Float { min: 0.0, max: 0.05 }, field: ocean_settings.lake.cheap_refraction, archive: 27370
    }
    APP_R_LAKEOPAQUEDEPTH {
        name: "r_lakeOpaqueDepth", default: "8",
        range: "0.25..300 feet", description: "Lake fog distance in feet (Source $fogend), shared above and below the surface; also the depth below which submerged geometry is culled from above.",
        kind: CvarType::Float { min: 0.25, max: 300.0 }, field: ocean_settings.lake.opaque_depth, archive: 27375
    }
    APP_R_LAKEREFLECTIONMODE {
        name: "r_lakeReflectionMode", default: "2",
        range: "0..2", description: "Lake-local reflections: 0 Sky, 1 SSR, 2 Planar. Independent of global reflection mode and quality.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.lake.reflection_mode, archive: 27368
    }
    APP_R_HYBRIDGERSTNERAMPLITUDE {
        name: "r_hybridGerstnerAmplitude", default: "128",
        range: "0.0..16384.0", description: "Hybrid-only directional Gerstner amplitude; independent of the Blue Water FFT.",
        kind: CvarType::Float { min: 0.0, max: 16384.0 }, field: ocean_settings.hybrid_swell.amplitude, archive: 25180
    }
    APP_R_HYBRIDGERSTNERWAVELENGTH {
        name: "r_hybridGerstnerWavelength", default: "1400",
        range: "64.0..32768.0", description: "Hybrid-only directional Gerstner wavelength; independent of the Blue Water FFT.",
        kind: CvarType::Float { min: 64.0, max: 32768.0 }, field: ocean_settings.hybrid_swell.wavelength, archive: 25181
    }
    APP_R_HYBRIDGERSTNERSPEED {
        name: "r_hybridGerstnerSpeed", default: "180",
        range: "-4096.0..4096.0", description: "Hybrid-only directional Gerstner speed; independent of the Blue Water FFT.",
        kind: CvarType::Float { min: -4096.0, max: 4096.0 }, field: ocean_settings.hybrid_swell.speed, archive: 25183
    }
    APP_R_HYBRIDGERSTNERSTEEPNESS {
        name: "r_hybridGerstnerSteepness", default: "0.65",
        range: "0.0..1.0", description: "Hybrid-only directional Gerstner steepness; independent of the Blue Water FFT.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.hybrid_swell.steepness, archive: 25184
    }
    APP_R_HYBRIDFFTBLEND {
        name: "r_hybridFftBlend", default: "1",
        range: "0..1", description: "Hybrid ocean: 1 pure Blue Water FFT; 0 authored Gerstner; intermediate values mix FFT and analytical displacement. ",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.hybrid_fft_blend, archive: 25189
    }
    APP_R_OCEANLONGWAVES {
        name: "r_oceanLongWaves", default: "0",
        range: "0..4096", description: "Hybrid: rebuild the FFT's long waves (its largest tile) from this many stronger waves with the same total height, wavelength and direction spread, instead of thousands of weak ones. 0 = original spectrum. Shorter waves are unchanged. Look test for a wave count the server could sum.",
        kind: CvarType::Int { min: 0, max: 4096 }, field: ocean_settings.long_waves, archive: 27390
    }
    APP_R_OCEANMEDIUMWAVES {
        name: "r_oceanMediumWaves", default: "0",
        range: "0..4096", description: "Hybrid: rebuild the FFT's medium waves (its second tile) from this many stronger waves with the same total height and spread. 0 = original spectrum. Pair with r_oceanLongWaves.",
        kind: CvarType::Int { min: 0, max: 4096 }, field: ocean_settings.medium_waves, archive: 27391
    }
    APP_R_OCEANSMALLWAVEDETAIL {
        name: "r_oceanSmallWaveDetail", default: "1",
        range: "0..16", description: "Hybrid: height multiplier for the FFT's fine chop (its smallest tile). Raise it for more small surface variation. Visual only: physics never sums these waves. 1 = Blue Water's own spectrum.",
        kind: CvarType::Float { min: 0.0, max: 16.0 }, field: ocean_settings.small_wave_detail, archive: 27392
    }
    APP_R_OCEANMEDIUMWAVEDETAIL {
        name: "r_oceanMediumWaveDetail", default: "1",
        range: "0..16", description: "Hybrid: height multiplier for the FFT's medium waves (its second tile, a few metres to ~20 m). Raise it for more mid-size surface variation. 1 = Blue Water's own spectrum.",
        kind: CvarType::Float { min: 0.0, max: 16.0 }, field: ocean_settings.medium_wave_detail, archive: 27393
    }
    APP_R_HYBRIDBREAKER {
        name: "r_hybridBreaker", default: "0",
        range: "0..3", description: "Hybrid crest A/B: 0 original; 1 conservative horizontal compression limit; 2 bounded crest folds (legacy spilling); 3 conservative spill, no intentional overhang budget, foam driven by pre-limit compression. Preserves vertical wave height. Applies live.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.hybrid_breaker, archive: 25221
    }
    APP_R_BLUEWATERMESHLEVELS {
        name: "r_blueWaterMeshLevels", default: "6",
        range: "6..9", description: "Blue Water clipmap level count; 9 is native reference. Rebuilds geometry.",
        kind: CvarType::Int { min: 6, max: 9 }, field: ocean_settings.blue_water_mesh_levels, archive: 25191
    }
    APP_R_BLUEWATERSSRSTEPS {
        name: "r_blueWaterSSRSteps", default: "16",
        range: "4..32", description: "Native Blue Water reflection ray steps (compile-time specialization; rebuilds only its surface pipeline).",
        kind: CvarType::Int { min: 4, max: 32 }, field: ocean_settings.blue_water_ssr_steps, archive: 25201
    }
    APP_R_OCEANWAKE {
        name: "r_oceanWake", default: "0",
        range: "0..1", description: "Hybrid ocean: 0 JKA's own water interaction only; 1 Blue Water's ship wake (dispersive wake field, trail foam, bow waves, hull foam, impact rings) for A/B. Drive it with the oceanwake command.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.blue_wake, archive: 27330
    }
    APP_R_OCEANSPINDRIFT {
        name: "r_oceanSpindrift", default: "0",
        range: "0..1", description: "Hybrid ocean: Blue Water's spindrift, wisps of spray torn off breaking crests from a gale's wind (13 m/s, set the wind in Water settings). 0 off.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.spindrift, archive: 27331
    }
    APP_R_HYBRIDREFRACTIONMODE {
        name: "r_hybridRefractionMode", default: "1",
        range: "0..2", description: "Hybrid only: 0 off, 1 cheap screen offset, 2 ray trace.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.hybrid_refraction_mode, archive: 25202
    }
    APP_R_HYBRIDCAUSTICSMODE {
        name: "r_hybridCausticsMode", default: "3",
        range: "0..4", description: "Hybrid: 0 native, 1 native FFT only, 2 off, 3 wave curvature, 4 animated procedural.",
        kind: CvarType::Int { min: 0, max: 4 }, field: ocean_settings.hybrid_caustics_mode, archive: 25203
    }
    APP_R_HYBRIDUNDERWATERMODE {
        name: "r_hybridUnderwaterMode", default: "0",
        range: "0..3", description: "Hybrid underwater view: 0 Blue Water, 1 without motes, 2 off (test), 3 only while the camera is submerged.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.hybrid_underwater_mode, archive: 25204
    }
    APP_R_HYBRIDMATERIAL {
        name: "r_hybridMaterial", default: "1",
        range: "0..5", description: "Hybrid ocean quality: 0 original Bluewater material; 1 compact full-resolution GGX/foam (default, honors r_hybridSSR); 2 compact with SSR disabled; 3 experimental adaptive compact: restores resolved near ripples, skips unresolvable FFT cascade reads and draws inexpensive stable world-space sun glints. Material 3 honors r_hybridSSR. 4 private Fluid Ninja (r_ninjaOceanPreset) + bounded FFT; FFT wave height 0 runs the Ninja surface alone. 4 requires the Ninja preset's authored textures. 5 Ninja FFT (optimized): Coast offshore vertex-interpolated FFT slopes and noise ripples; independent live A/B controls. All fast modes shade at native pixel resolution, independent of r_oceanPixelDetail; native FFT geometry, sky admission, and underwater behavior are preserved.",
        kind: CvarType::Int { min: 0, max: 5 }, field: ocean_settings.hybrid_material, archive: 25206
    }
    APP_R_NINJAOCEANHEAVYSHADING {
        name: "r_ninjaOceanHeavyShading", default: "1",
        range: "0|1", description: "Ninja FFT optimized offshore heavy wave shading: 0 direct pixel FFT, 1 vertex FFT with interpolated slope/strain/foam moments. No geometry change. Applies live.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.ninja_ocean_heavy_shading, archive: 37157
    }
    APP_R_NINJAOCEANMEDIUMSHADING {
        name: "r_ninjaOceanMediumShading", default: "1",
        range: "0|1", description: "Ninja FFT optimized offshore medium wave shading: 0 direct pixel FFT, 1 vertex FFT with interpolated slope/strain/foam moments. Applies live.",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.ninja_ocean_medium_shading, archive: 37158
    }
    APP_R_NINJAOCEANFINESHADING {
        name: "r_ninjaOceanFineShading", default: "1",
        range: "0..2", description: "Ninja FFT optimized offshore fine shading: 0 direct FFT, 1 moving noise ripples, 2 statistical roughness only. No FFT simulation or displacement change. Applies live.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.ninja_ocean_fine_shading, archive: 37159
    }
    APP_R_NINJAOCEANNOISESTRENGTH {
        name: "r_ninjaOceanNoiseStrength", default: "1",
        range: "0..2", description: "Ninja FFT optimized offshore noise ripple slope strength relative to the finest cascade's slope variance. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.ninja_ocean_noise_strength, archive: 37160
    }
    APP_R_NINJAOCEANPRESET {
        name: "r_ninjaOceanPreset", default: "1",
        range: "0|1", description: "Private Fluid Ninja preset used by r_hybridMaterial 4: 0 Ocean2 (Water_Sparse_Sea_Ship, fixed open-water field); 1 Coast (Water_Dense_Sea 100 m: BSP bed capture, shore wave forcing and the Coast material). Coast needs its local textures (t_foam2c_normal_soft, t_sandheight1b, t_windnoise).",
        kind: CvarType::Int { min: 0, max: 1 }, field: ocean_settings.ninja_preset, archive: 25234
    }
    APP_R_NINJACOASTDEBUG {
        name: "r_ninjaCoastDebug", default: "0",
        range: "0..11", description: "Fluid Ninja Coast debug view: 0 off; unlit 1 density (red) and wet map (green); 2 velocity; 3 pressure (red) and divergence (green +, blue -); 4 landscape gradient (red/green) and peaks (blue); 5 bed height (blue below, green above the plane, magenta unknown); lit components 6 SLW volume only (scattering + transmitted scene); 7 opaque surface layer only (BaseColor x Opacity lit, plus emissive); 8 water path (red = view path through water / 20 m, green = refraction depth valid, blue = Opacity x 4); whitewater sprites opaque: 9 particle colour / 300, 10 light term / 4, 11 emissive before fog.",
        kind: CvarType::Int { min: 0, max: 11 }, field: ocean_settings.ninja_coast_debug, archive: 25235
    }
    APP_R_NINJACOASTWHITEWATER {
        name: "r_ninjaCoastWhitewater", default: "0.3",
        range: "0..1", description: "Fluid Ninja Coast whitewater particle amount: scale on the reference spawn rate (300000/s); 0 disables the particles, 1 = UE's rate.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.ninja_coast_whitewater, archive: 25237
    }
    APP_R_NINJACOASTWHITEWATEROPACITY {
        name: "r_ninjaCoastWhitewaterOpacity", default: "0.2",
        range: "0..1", description: "Fluid Ninja Coast whitewater sprite opacity: host scale on each sprite's displayed alpha (1 = the measured UE HDR calibration, 0 invisible). Independent of r_ninjaCoastWhitewater, which sets how many spawn.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.ninja_coast_whitewater_opacity, archive: 25238
    }
    APP_R_NINJACOASTWAVEGAIN {
        name: "r_ninjaCoastWaveGain", default: "1",
        range: "0..4", description: "Fluid Ninja Coast wave push toward the shore: multiplier on the automatic gain, which scales UE's landscape-slope gain (10) by the reference seabed slope / this window's slope so steep BSP seabeds do not flood the beach. 1 = auto, 0 = no waves.",
        kind: CvarType::Float { min: 0.0, max: 4.0 }, field: ocean_settings.ninja_coast_wave_gain, archive: 25239
    }
    APP_R_NINJACOASTTILEMAP {
        name: "r_ninjaCoastTileMap", default: "1",
        range: "0|1", description: "Fluid Ninja Coast passive tile map: the long dark density streaks, their foam boost and their mesh distortion. 0 removes it (and its texture reads); the fluid sim, flow map and tile normals stay.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_tile_map, archive: 37136
    }
    APP_R_NINJACOASTTILENORMALS {
        name: "r_ninjaCoastTileNormals", default: "1",
        range: "0|1", description: "Fluid Ninja Coast tile height normals: the fine honeycomb ripple pattern. 0 removes them (and their texture reads); FFT waves, flow-map normals and the sim remain.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_tile_normals, archive: 37137
    }
    APP_R_NINJACOASTWAKEFOAM {
        name: "r_ninjaCoastWakeFoam", default: "1",
        range: "0|1", description: "Fluid Ninja Coast wake foam: 1 adds the Lake material's textured velocity foam over both shore and deep water, independently of the shore-depth mask. Fast swash can also foam. 0 = original Coastline material.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_wake_foam, archive: 37153
    }
    APP_R_LAKENINJAWAKE {
        name: "r_lakeNinjaWake", default: "1",
        range: "0|1", description: "Lakes / ponds (Source water): Fluid Ninja wake. A 50 m window of the Fluid Ninja Lake simulation follows the camera over the lake and players moving through the water push it; the lake draws its ripples and the Lake material's foam trails. Needs Fluid Ninja in the build and Water wake (cg_waterwake) not Off. 0 frees it.",
        kind: CvarType::Bool, field: ocean_settings.lake_ninja_wake, archive: 37154
    }
    APP_R_NINJACOASTSIMDISTANCE {
        name: "r_ninjaCoastSimDistance", default: "0",
        range: "0..10000", description: "Fluid Ninja Coast: hold the fluid solver and whitewater simulation while the eye is more than this many metres (3D) from the nearest water in the 100 m sim window (0 = always simulate). Past 45 m the sim no longer shades any visible water; only the frozen swash height inside the window remains. 55 is a safe value.",
        kind: CvarType::Float { min: 0.0, max: 10000.0 }, field: ocean_settings.ninja_coast_sim_distance, archive: 37138
    }
    APP_R_NINJACOASTFARMESHLEVELS {
        name: "r_ninjaCoastFarMeshLevels", default: "2",
        range: "0..3", description: "Fluid Ninja Coast mesh when the eye is more than 55 m from all water in the sim window: drop this many of the finest clipmap levels (each removes one ring, about 25k triangles). The fine Coast mesh only resolves the sim's swash near you; FFT waves keep the coarser levels. 0 = always the full mesh.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.ninja_coast_far_mesh_levels, archive: 37139
    }
    APP_R_NINJACOASTSHOREDEPTH {
        name: "r_ninjaCoastShoreDepth", default: "8",
        range: "0..1000", description: "Fluid Ninja Coast: the base sim detail (small ripples, swash foam/height, wet sand), whitewater particles and passive tile map only over seabed shallower than this many metres. Lake wake foam with cg_waterwake enabled is independent of this shore limit. Past the 100 m sim window the depth comes from the Blue Water coast (r_blueWaterCoast). 0 = everywhere (the original).",
        kind: CvarType::Float { min: 0.0, max: 1000.0 }, field: ocean_settings.ninja_coast_shore_depth, archive: 37140
    }
    APP_R_NINJACOASTOPENFOAM {
        name: "r_ninjaCoastOpenFoam", default: "4",
        range: "0..10", description: "Fluid Ninja Coast open-sea foam strength: over open sea (outside r_ninjaCoastShoreDepth) the Coast foam (its flow-map and roughness lace) shows on the FFT wave crests (from the mean level, full at 30% of the significant height), riding with the waves, at every distance, up to 80% opaque; bright foam only, no dark bands. 4 matches the tile map's foam density; 0 = off. Needs FFT waves (r_blueWaterHeight > 0). Near shore the tile map (r_ninjaCoastTileMap) draws as authored.",
        kind: CvarType::Float { min: 0.0, max: 10.0 }, field: ocean_settings.ninja_coast_open_foam, archive: 37141
    }
    APP_R_NINJACOASTFOLLOWSWELL {
        name: "r_ninjaCoastFollowSwell", default: "1",
        range: "0|1", description: "Fluid Ninja Coast sim waves follow the Blue Water wave sliders: shores facing the swell direction get the full wave drive (lee shores a quarter), the drive speed scales with the square root of the peak wavelength and its strength with the wave height (relative to the default sea). Near shore the waves still run up the beach, as real swell does. 0 = the authored Fluid Ninja drive.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_follow_swell, archive: 37142
    }
    APP_R_NINJACOASTFARLOD {
        name: "r_ninjaCoastFarLod", default: "0",
        range: "0..10000", description: "Fluid Ninja Coast far-water LOD A/B (lossy): eye distance in metres where the far material starts; it fully replaces the authored material at 1.5x. 0 = authored everywhere. r_ninjaCoastFarDetail picks the far material.",
        kind: CvarType::Float { min: 0.0, max: 10000.0 }, field: ocean_settings.ninja_coast_far_lod, archive: 37128
    }
    APP_R_NINJACOASTFARDETAIL {
        name: "r_ninjaCoastFarDetail", default: "1",
        range: "0..2", description: "Fluid Ninja Coast far material (r_ninjaCoastFarLod > 0): 0 flat (FFT slope, fixed roughness, no tile foam); 1 tile density/foam without tile normals or flow map; 2 tile density and tile normals without the flow map.",
        kind: CvarType::Int { min: 0, max: 2 }, field: ocean_settings.ninja_coast_far_detail, archive: 37129
    }
    APP_R_NINJACOASTSSRDISTANCE {
        name: "r_ninjaCoastSSRDistance", default: "0",
        range: "0..100000", description: "Fluid Ninja Coast SSR range A/B (lossy): eye distance in metres past which screen-space reflections are skipped (fading over the last quarter) and the sky reflection remains. 0 = unlimited.",
        kind: CvarType::Float { min: 0.0, max: 100000.0 }, field: ocean_settings.ninja_coast_ssr_distance, archive: 37130
    }
    APP_R_NINJACOASTFFTDISTANCE {
        name: "r_ninjaCoastFftDistance", default: "0",
        range: "0..100000", description: "Fluid Ninja Coast FFT detail range A/B (lossy): eye distance in metres past which the full FFT wave slope hands over (over the last quarter) to r_ninjaCoastFftLite. 0 = unlimited.",
        kind: CvarType::Float { min: 0.0, max: 100000.0 }, field: ocean_settings.ninja_coast_fft_distance, archive: 37132
    }
    APP_R_NINJACOASTFFTLITE {
        name: "r_ninjaCoastFftLite", default: "2",
        range: "0..4", description: "Fluid Ninja Coast FFT slope past r_ninjaCoastFftDistance (lossy): 0 tile ripples only; 1 anisotropic filtering capped at 4:1; 2 4:1 and no strain reads; 3 2:1 and no strain reads; 4 tile ripples and slope-variance roughness.",
        kind: CvarType::Int { min: 0, max: 4 }, field: ocean_settings.ninja_coast_fft_lite, archive: 37133
    }
    APP_R_NINJACOASTDEEPWATER {
        name: "r_ninjaCoastDeepWater", default: "1",
        range: "0|1", description: "Fluid Ninja Coast deep-water pass: 1 = water past the shore band (seabed deeper than 1.5x r_ninjaCoastShoreDepth, or open sea) is drawn by a separate pipeline with the compact Optimized Blue Water material (FFT normals, wave-variance roughness, persistent whitecap foam); the Coast material shades the shore band and blends over it. 0 = Coast everywhere. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.ninja_coast_deep_water, archive: 37134
    }
    APP_R_NINJACOASTWAVECLIPMAP {
        name: "r_ninjaCoastWaveClipmap", default: "0",
        range: "0|1", description: "Experimental live A/B for the Coast deep-water pass. 1 samples baked FFT slope, roughness and crest coverage from a camera-centred clipmap. 0 samples the FFT cascades directly.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_wave_clipmap, archive: 37143
    }
    APP_R_NINJAVORTEX {
        name: "r_ninjaVortex", default: "1",
        range: "0|1", description: "Fluid Ninja whirlpools (r_hybridMaterial 4): 1 draws each misc_sailing_current vortex as the Water_Sparse_DoubleSim_Vortex funnel (twisted mesh scaled to the marker's radius, its own twister sim and material) in place of the sea inside it. 0 = flat sea. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.ninja_vortex, archive: 37157
    }
    APP_R_NINJACOASTSHORECLIPMAP {
        name: "r_ninjaCoastShoreClipmap", default: "0",
        range: "0|1", description: "Extend r_ninjaCoastWaveClipmap to the Coast shore band's FFT normals. Applies live when the wave clipmap and deep-water split are enabled.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_shore_clipmap, archive: 37150
    }
    APP_R_NINJACOASTDEEPFOAM {
        name: "r_ninjaCoastDeepFoam", default: "1",
        range: "0..2", description: "Persistent foam gain for the split Coast deep-water pass. 1 keeps the current foam, 0 removes it. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: ocean_settings.ninja_coast_deep_foam, archive: 37144
    }
    APP_R_NINJACOASTADAPTIVE {
        name: "r_ninjaCoastAdaptive", default: "0",
        range: "0|1", description: "Experimental live 2x2 shading for the Coast deep-water pass. Protects visible detail, occlusion, foam and reflections. Uses direct shading or the requested wave clipmap near active shore water or when too little of the screen qualifies for 2x2 shading.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_adaptive, archive: 37145
    }
    APP_R_NINJACOASTSHOREBLEND {
        name: "r_ninjaCoastShoreBlend", default: "1.5",
        range: "1.01..2", description: "End of the Coast material and solver blend band, as a multiple of r_ninjaCoastShoreDepth. Applies live.",
        kind: CvarType::Float { min: 1.01, max: 2.0 }, field: ocean_settings.ninja_coast_shore_blend, archive: 37146
    }
    APP_R_NINJACOASTFFTDETAIL {
        name: "r_ninjaCoastFftDetail", default: "1",
        range: "0..1", description: "Coast FFT shading detail. Lower values fade the smallest wave bands first. Wave height, mesh displacement and simulation rate stay the same. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: ocean_settings.ninja_coast_fft_detail, archive: 37147
    }
    APP_R_NINJACOASTSIMQUALITY {
        name: "r_ninjaCoastSimQuality", default: "3",
        range: "0..3", description: "Fluid Ninja Coast fluid sim resolution over its 100 m window. 3 = 2048 solver with a 2048 velocity/density output (the original port); 2 = 2048 solver with the UE water actor's 512 output (UE parity, cheaper surface reads); 1 = 1024 solver (about a quarter of the sim cost); 0 = 512 solver. Below 2048 the solver keeps the reference's world-space step, so waves and swirls keep their size and speed and only fine detail coarsens. A change restarts the Coast sim.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.ninja_coast_sim_quality, archive: 37152
    }
    APP_R_NINJACOASTFOAMLACE {
        name: "r_ninjaCoastFoamLace", default: "0",
        range: "0|1", description: "Deep-water foam texture A/B. 1 uses the Coast flow texture's foam lace with the persistent Blue Water foam. Applies live.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_foam_lace, archive: 37148
    }
    APP_R_NINJACOASTDEEPRED {
        name: "r_ninjaCoastDeepRed", default: "0",
        range: "0..0.2", description: "Red in-scatter added to the deep-water body as a fraction of its green or blue in-scatter. Applies live.",
        kind: CvarType::Float { min: 0.0, max: 0.2 }, field: ocean_settings.ninja_coast_deep_red, archive: 37149
    }
    APP_R_NINJACOASTFFTLATE {
        name: "r_ninjaCoastFftLate", default: "0",
        range: "0|1", description: "Live split Coast shore-pass A/B. 1 evaluates its FFT normal after the material, 0 evaluates it before the material. Bench with the shore clipmap off.",
        kind: CvarType::Bool, field: ocean_settings.ninja_coast_fft_late, archive: 37151
    }
    APP_R_NINJACOASTCOSTPROBE2 {
        name: "r_ninjaCoastCostProbe2", default: "0",
        range: "0..524287", description: "Fluid Ninja Coast per-operation ablation (diagnostic, wrong image): FFT slope 1 isotropic reads, 2 no strain reads, 4 one scatter copy, 8/16/32 skip cascade 0/1/2, 64 no ripple read, 128 no gust noise, 256 no shore lookup; 512 no scene colour reads, 1024 no cloud shadow, 2048 no sun shadow map, 4096 no sky irradiance, 8192 no sky radiance, 16384 no BRDF LUT, 32768 no sky admission, 65536 no fog; material 131072 no tile density reads, 262144 no roughness map read.",
        kind: CvarType::Int { min: 0, max: 524287 }, field: ocean_settings.ninja_coast_cost_probe2, archive: 37135
    }
    APP_R_NINJACOASTCOSTPROBE {
        name: "r_ninjaCoastCostProbe", default: "0",
        range: "0..65535", description: "Fluid Ninja Coast cost bisection (diagnostic, wrong image): bits remove 1 SSR, 2 whole material (flat), 4 FFT slope, 8 scene depth/colour reads, 16 sun/cloud shadow, 32 sky lighting lookups, 64 SLW volume, 128 flow map (its mean), 256 tile normals; 512 uses the full vendor wave_surface instead of the Coast slope-only copy (same image); 1024 lite FFT slope everywhere (r_ninjaCoastFftLite, 1 if 0); 2048 no FFT vertex displacement (flat mesh); 4096 Coast fragment returns black at once; deep-water split: 8192 skip deep gates, 16384 flat deep shading, 32768 omit the Coast shore draw.",
        kind: CvarType::Int { min: 0, max: 65535 }, field: ocean_settings.ninja_coast_cost_probe, archive: 37131
    }
    APP_R_NINJACOASTDUMP {
        name: "r_ninjaCoastDump", default: "0",
        range: "0..1000000", description: "Fluid Ninja Coast readback: changing this to a new nonzero value writes RT_VelocityDensity, RT_PressureDivergence, RT_Painter, the field capture and the bed as raw RGBA f32 (UE capture layout) plus stats.json to DinurdoJK/debug/ninja_coast. The value at startup never dumps.",
        kind: CvarType::Int { min: 0, max: 1000000 }, field: ocean_settings.ninja_coast_dump, archive: 25236
    }
    APP_R_HYBRIDSSR {
        name: "r_hybridSSR", default: "0",
        range: "0|1", description: "Hybrid and Tidewater: screen-space reflection tracing (sky/env reflection remains).",
        kind: CvarType::Bool, field: ocean_settings.hybrid_ssr, archive: 25205
    }
    APP_R_HYBRIDCAUSTICSFAST {
        name: "r_hybridCausticsFast", default: "0",
        range: "0|1", description: "Hybrid A/B: 3-tap forward-difference caustics versus reference 4-tap central differences.",
        kind: CvarType::Bool, field: ocean_settings.hybrid_caustics_fast, archive: 25215
    }
    APP_R_BLUEWATERBOUNDARY {
        name: "r_blueWaterBoundaryMode", default: "3",
        range: "0..3", description: "0 exact JKA footprint+PVS; 1 bounds/PVS only; 2 no boundary/PVS test (diagnostic); 3 exact with per-tile candidate masks.",
        kind: CvarType::Int { min: 0, max: 3 }, field: ocean_settings.blue_water_boundary_mode, archive: 25192
    }
    APP_R_BLUEWATERADAPTER {
        name: "r_blueWaterAdapter", default: "1",
        range: "0|1", description: "A/B: generate legacy displacement/normal textures for JKA water consumers. 0 freezes these textures, Blue Water surface unaffected.",
        kind: CvarType::Bool, field: ocean_settings.blue_water_adapter, archive: 25195
    }
    APP_R_OCEANSCREENLODPIXELS {
        name: "r_oceanScreenLodPixels", default: "0",
        range: "0..16", description: "Native/Hybrid screen-space ring LOD. Protects closest 3 rings with adaptive mesh Off; with curvature-adaptive On, coarsens selected rings as requested instead of being overridden. Boundary vertices remain stitched.",
        kind: CvarType::Float { min: 0.0, max: 16.0 }, field: ocean_settings.screen_lod_pixels, archive: 25227
    }
    APP_R_OCEANPIXELDETAIL {
        name: "r_oceanPixelDetail", default: "0",
        range: "0..5", description: "Native Blue Water: 0 full resolution; 1 true 1/2 resolution (2x2); 2 true 1/4 resolution (4x4); 3 distance-aware 2x2; 4 distance-aware 4x4; 5 adaptive 2x2 (full shading only on 2x2 blocks the 2x2 shading cannot reconstruct, see r_oceanPixelContrast). Full-res wave geometry/depth remains.",
        kind: CvarType::Int { min: 0, max: 5 }, field: ocean_settings.pixel_detail_mode, archive: 25228
    }
    APP_R_OCEANPIXELDISTANCE {
        name: "r_oceanPixelDistance", default: "100",
        range: "1..2000", description: "Native/Hybrid metres from camera where full-resolution near-water shading transitions to true reduced-resolution material.",
        kind: CvarType::Float { min: 1.0, max: 2000.0 }, field: ocean_settings.pixel_detail_distance, archive: 25229
    }
    APP_R_OCEANPIXELCONTRAST {
        name: "r_oceanPixelContrast", default: "0.1",
        range: "0.001..0.5", description: "Native/Hybrid r_oceanPixelDetail 5: how far the 2x2-shaded water's luminance may curve across a 2x2 block (share of its level); a 16x16 tile with 8+ such blocks gets full shading. Lower = more full-shaded tiles (closer to Full, slower). Costa: 0.1 = +20% FPS, 0.05 = break-even.",
        kind: CvarType::Float { min: 0.001, max: 0.5 }, field: ocean_settings.pixel_detail_contrast, archive: 25230
    }
}

app_cvars! {
    APP_R_TIDEWATERWATERCOLOR {
        runtime: CvarDef::new("r_tidewaterWaterColor", "0.55265677 0.77858996 0.83945704", "r g b (0..1)",
            "Tidewater water color: linear RGB transmission through 5m at clarity 1; white transmits, darker channels are absorbed.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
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
    APP_R_TIDEWATERSCATTERINGCOLOR {
        runtime: CvarDef::new("r_tidewaterScatteringColor", "0.12 0.18 0.24", "r g b (0..1)",
            "Tidewater scattering color: RGB per-metre scattering at clarity 1, scaled by 0.1. Higher values increase scattering and extinction.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.tidewater.scattering_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_tidewater_scattering_color(app, APP_R_TIDEWATERSCATTERINGCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_tidewater_scattering_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.tidewater.scattering_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((38196, |state| { let c = state.video.ocean_settings.tidewater.scattering_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_tidewater_scattering_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.tidewater.scattering_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_TIDEWATERCRESTCOLOR {
        runtime: CvarDef::new("r_tidewaterCrestColor", "0.37800002 0.55 0.51", "r g b (0..1)",
            "Tidewater sunlit crest translucency color, before the original 0.06 strength.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.tidewater.crest_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_tidewater_crest_color(app, APP_R_TIDEWATERCRESTCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_tidewater_crest_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.tidewater.crest_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((38197, |state| { let c = state.video.ocean_settings.tidewater.crest_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_tidewater_crest_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.tidewater.crest_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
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
            "Color of the Tidewater dive lamp's light (r_tidewaterDiveLamp), linear RGB. Default is a warm torch. Applies live.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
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
    APP_R_LAKEWATERCOLOR {
        runtime: CvarDef::new("r_lakeWaterColor", "0.41818184 0.9619174 1", "r g b (0..1)",
            "Lake optical color for absorption and scattering; independent of surface tint and fog.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.lake.water_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_lake_water_color(app, APP_R_LAKEWATERCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_lake_water_color, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.lake.water_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((27361, |state| { let c = state.video.ocean_settings.lake.water_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_lake_water_color(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.lake.water_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_LAKEDEEPCOLOR {
        runtime: CvarDef::new("r_lakeDeepColor", "0 0.08160421 0.061574105", "r g b (0..1)", "Lake water color (Source $fogcolor): what deep water fades to from above, and the color of the water around you under it.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c=app.video.ocean_settings.lake.deep_color; CvarValue::String(format!("{} {} {}",c[0],c[1],c[2])) },
            |app,value| App::cvar_set_lake_deep_color(app, APP_R_LAKEDEEPCOLOR.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_lake_deep_color, None),
        config: CvarBinding {
            load_video: Some(|settings,_name,value,_context| { if let Some(c)=parse_vec3(value) { if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.lake.deep_color=c.map(|v| v.clamp(0.0,1.0)); } } }),
            archive: Some((27374, |state| { let c=state.video.ocean_settings.lake.deep_color; format!("{} {} {}",c[0],c[1],c[2]) })),
            ..CvarBinding::NONE
        }, implementations: [impl App {
            fn cvar_set_lake_deep_color(&mut self,name:&str,value:&str)->Result<(),String> {
                self.video.ocean_settings.lake.deep_color=Self::parse_cvar_floats(name,value)?.map(|v| v.clamp(0.0,1.0));
                self.commit_ocean_settings();Ok(())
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
    APP_R_LAKEPLANAR {
        runtime: CvarDef::new("r_lakePlanar", "1", "0|1", "Compatibility alias: 1 selects lake Planar, 0 selects Sky. Use r_lakeReflectionMode for Sky/SSR/Planar comparisons.",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.lake.reflection_mode == 2),
            |app,value| { let CvarValue::Bool(v)=value else {unreachable!()};
                app.video.ocean_settings.lake.reflection_mode=if v {2} else {0};app.commit_ocean_settings();Ok(()) }),
        config: CvarBinding {
            load_video: Some(|settings,_name,value,_context| { settings.ocean_settings.lake.reflection_mode=if value=="1" {2} else {0}; }),
            ..CvarBinding::NONE
        }, implementations: []
    }
    APP_R_LAKETINT {
        runtime: CvarDef::new("r_lakeTint", "0.09994107 0.09994107 0.09994107", "r g b (0..1)",
            "Lake surface tint, independent of optical color and fog; white is neutral.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| { let c = app.video.ocean_settings.lake.tint_color;
                CvarValue::String(format!("{} {} {}", c[0], c[1], c[2])) },
            |app, value| App::cvar_set_lake_tint(app, APP_R_LAKETINT.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_lake_tint, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Some(c) = parse_vec3(value) {
                    if c.iter().all(|v| v.is_finite()) { settings.ocean_settings.lake.tint_color = c.map(|v| v.clamp(0.0, 1.0)); }
                }
            }),
            archive: Some((27365, |state| { let c = state.video.ocean_settings.lake.tint_color;
                format!("{} {} {}", c[0], c[1], c[2]) })),
            ..CvarBinding::NONE
        }, implementations: [impl App {
            fn cvar_set_lake_tint(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.lake.tint_color = Self::parse_cvar_floats(name, value)?.map(|v| v.clamp(0.0, 1.0));
                self.commit_ocean_settings(); Ok(())
            }
        }]
    }
    APP_R_BLUEWATERMESHSEGMENTS {
        runtime: CvarDef::new("r_blueWaterMeshSegments", "64", "64|128|256",
            "Blue Water native clipmap segments per level: 64/128/256. Independent of r_oceanMeshQuality.", CvarType::Int { min: 64, max: 256 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.ocean_settings.blue_water_mesh_segments as i32),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                if !matches!(value, 64 | 128 | 256) { return Err("r_blueWaterMeshSegments: use 64, 128, or 256".into()); }
                app.video.ocean_settings.blue_water_mesh_segments = value as u32;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u32>() {
                    if matches!(v, 64 | 128 | 256) { settings.ocean_settings.blue_water_mesh_segments = v; }
                }
            }),
            archive: Some((25190, |state| state.video.ocean_settings.blue_water_mesh_segments.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_HYBRIDFASTFOAM {
        runtime: CvarDef::new("r_hybridFastFoam", "1", "0..3",
            "Hybrid compact material only (r_hybridMaterial 1/2), session A/B: foam opacity gain. 0 no foam, 1 reference, up to 3 stronger. Applies live without recompiling or changing the FFT.",
            CvarType::Float { min: 0.0, max: 3.0 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.ocean_settings.hybrid_fast_foam),
            |app, value| {
                let CvarValue::Float(v) = value else { unreachable!() };
                app.video.ocean_settings.hybrid_fast_foam = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_HYBRIDFASTFOAMDETAIL {
        runtime: CvarDef::new("r_hybridFastFoamDetail", "1", "0|1",
            "Hybrid compact material only, session A/B: 1 keep the native foam pattern layout; 0 one-pattern approximation (more visibly different). Applies live without recompiling. Does not change wave geometry or simulation.",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.hybrid_fast_foam_detail),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.hybrid_fast_foam_detail = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_HYBRIDTRANSPARENCY {
        runtime: CvarDef::new("r_hybridTransparency", "1", "0.1..10",
            "Hybrid clarity multiplier, above and below the surface; Tidewater surface clarity uses the same value (0.3..2 effective).", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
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
            "Hybrid / Fluid Ninja water color: the surface body tint and the underwater fog.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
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
    APP_R_HYBRIDCAUSTICSSCALE {
        runtime: CvarDef::new("r_hybridCausticsScale", "3", "1..6",
            "Hybrid wave-curvature caustic pattern density.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.hybrid_caustics_scale.to_string()),
            |app, value| App::cvar_set_hybrid_caustics_scale(app, APP_R_HYBRIDCAUSTICSSCALE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_caustics_scale, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.hybrid_caustics_scale = v.clamp(1.0, 6.0); } }
            }),
            archive: Some((25213, |state| state.video.ocean_settings.hybrid_caustics_scale.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_caustics_scale(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_caustics_scale = Self::parse_cvar_finite(name, value)?.clamp(1.0, 6.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_HYBRIDCAUSTICSGAIN {
        runtime: CvarDef::new("r_hybridCausticsGain", "1.5", "0..4",
            "Hybrid-only caustic focus contrast multiplier.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.hybrid_caustics_gain.to_string()),
            |app, value| App::cvar_set_hybrid_caustics_gain(app, APP_R_HYBRIDCAUSTICSGAIN.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_caustics_gain, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.hybrid_caustics_gain = v.clamp(0.0, 4.0); } }
            }),
            archive: Some((25214, |state| state.video.ocean_settings.hybrid_caustics_gain.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_caustics_gain(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_caustics_gain = Self::parse_cvar_finite(name, value)?.clamp(0.0, 4.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_HYBRIDPROCEDURALSCALE {
        runtime: CvarDef::new("r_hybridProceduralScale", "1", "0.25..4",
            "Hybrid animated caustic pattern density. Does not increase FFT or GPU generation cost.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.hybrid_procedural_scale.to_string()),
            |app, value| App::cvar_set_hybrid_procedural_scale(app, APP_R_HYBRIDPROCEDURALSCALE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_procedural_scale, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.hybrid_procedural_scale = v.clamp(0.25, 4.0); } }
            }),
            archive: Some((25217, |state| state.video.ocean_settings.hybrid_procedural_scale.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_procedural_scale(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_procedural_scale = Self::parse_cvar_finite(name, value)?.clamp(0.25, 4.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_HYBRIDPROCEDURALSPEED {
        runtime: CvarDef::new("r_hybridProceduralSpeed", "1", "0..3",
            "Hybrid animated caustic evolution speed, modulated by ocean roughness.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.hybrid_procedural_speed.to_string()),
            |app, value| App::cvar_set_hybrid_procedural_speed(app, APP_R_HYBRIDPROCEDURALSPEED.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_hybrid_procedural_speed, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.hybrid_procedural_speed = v.clamp(0.0, 3.0); } }
            }),
            archive: Some((25218, |state| state.video.ocean_settings.hybrid_procedural_speed.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_hybrid_procedural_speed(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.hybrid_procedural_speed = Self::parse_cvar_finite(name, value)?.clamp(0.0, 3.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERREFRACTION {
        runtime: CvarDef::new("r_blueWaterRefraction", "0.1", "0..0.15",
            "Blue Water refraction strength; 0 disables. Select cheap screen offset or physical trace with r_hybridRefractionMode.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_refraction.to_string()),
            |app, value| App::cvar_set_blue_water_refraction(app, APP_R_BLUEWATERREFRACTION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_refraction, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_refraction = v.clamp(0.0, 0.15); }
                }
            }),
            archive: Some((25198, |state| state.video.ocean_settings.blue_water_refraction.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_refraction(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_refraction = Self::parse_cvar_finite(name, value)?.clamp(0.0, 0.15);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }

    APP_R_BLUEWATERHEIGHT {
        runtime: CvarDef::new("r_blueWaterHeight", "", "0.0..=60.0",
            "Shared ocean wave height in metres. Blue Water: significant height (4 times the surface height standard deviation); Tidewater: height relative to the default sea. Zero is flat.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_waves.height.to_string()),
            |app, value| App::cvar_set_blue_water_height(app, APP_R_BLUEWATERHEIGHT.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_height, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_waves.height = v.clamp(0.0, 60.0); }
                }
            }),
            archive: Some((25150, |state| state.video.ocean_settings.blue_water_waves.height.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_height(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_waves.height = Self::parse_cvar_finite(name, value)?.clamp(0.0, 60.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERDIRECTION {
        runtime: CvarDef::new("r_blueWaterDirection", "", "-180.0..=180.0",
            "Direction waves travel, in degrees from +X toward world +Z.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_waves.direction.to_string()),
            |app, value| App::cvar_set_blue_water_direction(app, APP_R_BLUEWATERDIRECTION.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_direction, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_waves.direction = v.clamp(-180.0, 180.0); }
                }
            }),
            archive: Some((25151, |state| state.video.ocean_settings.blue_water_waves.direction.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_direction(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_waves.direction = Self::parse_cvar_finite(name, value)?.clamp(-180.0, 180.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERWAVELENGTH {
        runtime: CvarDef::new("r_blueWaterWavelength", "", "2.0..=512.0",
            "Dominant crest spacing in metres. Controls wave speed through the native dispersion relation.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_waves.wavelength.to_string()),
            |app, value| App::cvar_set_blue_water_wavelength(app, APP_R_BLUEWATERWAVELENGTH.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_wavelength, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_waves.wavelength = v.clamp(2.0, 512.0); }
                }
            }),
            archive: Some((25152, |state| state.video.ocean_settings.blue_water_waves.wavelength.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_wavelength(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_waves.wavelength = Self::parse_cvar_finite(name, value)?.clamp(2.0, 512.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERCHOPPINESS {
        runtime: CvarDef::new("r_blueWaterChoppiness", "", "0.0..=4.0",
            "Shared horizontal displacement strength. Tidewater calibrates to its upstream default and clamps its effective chop. Zero keeps only vertical waves.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_waves.choppiness.to_string()),
            |app, value| App::cvar_set_blue_water_choppiness(app, APP_R_BLUEWATERCHOPPINESS.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_choppiness, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_waves.choppiness = v.clamp(0.0, 4.0); }
                }
            }),
            archive: Some((25153, |state| state.video.ocean_settings.blue_water_waves.choppiness.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_choppiness(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_waves.choppiness = Self::parse_cvar_finite(name, value)?.clamp(0.0, 4.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_BLUEWATERWINDSPEED {
        runtime: CvarDef::new("r_blueWaterWindSpeed", "", "0.1..=40.0",
            "Reference wind speed in metres per second. Changes the native spectral shape and fine surface roughness; independent of weather wind.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.blue_water_waves.wind_speed.to_string()),
            |app, value| App::cvar_set_blue_water_wind_speed(app, APP_R_BLUEWATERWINDSPEED.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_blue_water_wind_speed, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.blue_water_waves.wind_speed = v.clamp(0.1, 40.0); }
                }
            }),
            archive: Some((25154, |state| state.video.ocean_settings.blue_water_waves.wind_speed.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_blue_water_wind_speed(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.blue_water_waves.wind_speed = Self::parse_cvar_finite(name, value)?.clamp(0.1, 40.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }

    APP_CG_WATERWAKE {
        runtime: CvarDef::new("cg_waterwake", "1", "0|1|2",
            "Global player water wake (Effects > Water wake): 0 off everywhere, including the Fluid Ninja river/ocean wake; 1 animated legacy JKA wake on unpromoted water plus the shared Fluid Ninja river/ocean wake; 2 localized vanilla water ripple normals (no wake shader or mesh changes) plus configured Godot and lake player interaction. Independent of r_oceanType.",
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
            "Water promotion: 0 stock JKA, 3 Hybrid ocean (2 is an alias), 4 lakes/ponds (Source water, no FFT), 5 Tidewater ocean with optional ShoreBreak surf. Switching is live on a map loaded with promoted water; leaving 0 on a map loaded without it needs Apply Video Settings or vid_restart.",
            CvarType::Int { min: 0, max: 5 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.ocean_type())),
            |app, value| {
                let CvarValue::Int(value) = value else { unreachable!() };
                if value == 1 { return Err("r_oceanType 1 (Godot ocean) was removed; use 0, 3, 4 or 5".to_owned()); }
                app.set_ocean_type(value as u8);
                Ok(())
            }).with_restart_requirement(App::ocean_restart_required),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() {
                    if v <= 5 && v != 1 {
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
            "Diagnostic A/B: 0 skips promoted ocean surface draws (Hybrid and infinity); FFT, foam and mesh updates continue. 1 renders normally.",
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
    APP_R_OCEANADAPTIVEMESH {
        runtime: CvarDef::new("r_oceanAdaptiveMesh", "0", "0..2",
            "0 native clipmap; 1 whole-ring curvature; 2 experimental stitched per-tile LOD with temporal vertex geomorph. Independent screen-space LOD still applies.",
            CvarType::Int { min: 0, max: 2 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.ocean_settings.adaptive_mesh)),
            |app, value| { let CvarValue::Int(v) = value else { unreachable!() };
                app.video.ocean_settings.adaptive_mesh = v.clamp(0, 2) as u8;
                app.commit_ocean_settings(); Ok(()) }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<u8>() { settings.ocean_settings.adaptive_mesh = v.min(2); }
            }),
            archive: Some((25375, |state| state.video.ocean_settings.adaptive_mesh.to_string())),
            ..CvarBinding::NONE
        }, implementations: []
    }
    APP_R_OCEANADAPTIVEMESHTOLERANCE {
        runtime: CvarDef::new("r_oceanAdaptiveMeshTolerance", "1", "0.25..16",
            "Mode 2 local mesh error tolerance (1 original, 2 twice the allowed projected/normal error, 4 more aggressive). Larger values remove more triangles but may reduce crest fidelity. Modes 0/1 unaffected.",
            CvarType::Float { min: 0.25, max: 16.0 }, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Float(app.video.ocean_settings.adaptive_mesh_tolerance),
            |app, value| { let CvarValue::Float(v) = value else { unreachable!() };
                app.video.ocean_settings.adaptive_mesh_tolerance = if v.is_finite() { v.clamp(0.25, 16.0) } else { 1.0 };
                app.commit_ocean_settings(); Ok(()) }),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() {
                    settings.ocean_settings.adaptive_mesh_tolerance = v.clamp(0.25, 16.0);
                } }
            }),
            archive: Some((25376, |state| state.video.ocean_settings.adaptive_mesh_tolerance.to_string())),
            ..CvarBinding::NONE
        }, implementations: []
    }
    APP_R_OCEANADAPTIVEMESHDEBUG {
        runtime: CvarDef::new("r_oceanAdaptiveMeshDebug", "0", "0|1",
            "Print actual native ocean triangles vs identically PVS-pruned full-detail reference every second. Debug only.",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.adaptive_mesh_debug),
            |app, value| { let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.adaptive_mesh_debug = v;
                app.commit_ocean_settings(); Ok(()) }),
        config: CvarBinding::NONE, implementations: []
    }
    APP_R_OCEANCOSTPROBE {
        runtime: CvarDef::new("r_oceanCostProbe", "0", "0..67108863",
            "Diagnostic A/B, not archived: bitmask stubbing Blue Water surface features to size their GPU cost (changes the image). 1 SSR, 2 foam, 4 glints, 8 wake, 16 rain, 32 refraction, 64 FFT waves, 128 fog, 256 shadows, 512 sky lobe, 1024 hull shelter, 2048 underside, 4096 admission floor only; equivalent-math experiments 8192 defer water body until after SSR, 32768 serial SSR refinement; 16384 native FFT single-copy tiling (changes wave pattern); foam parts 131072 spread reads, 262144 breaking groups, 524288 gale streaks, 1048576 pattern reads; 2097152 value_noise reduced to a fract (noise cost bound); 4194304 wave sample + foam patterns as 8 reads (baked-cache bound); register packing across the reflection march: 8388608 fp16 pack2x16float, 16777216 fp16 wider set (sky, daylight, variances), 33554432 bfloat16 by shifts (not folded by the driver).",
            CvarType::Int { min: 0, max: 67108863 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.ocean_settings.surface_cost_probe as i32),
            |app, value| {
                let CvarValue::Int(v) = value else { unreachable!() };
                app.video.ocean_settings.surface_cost_probe = v as u32;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANSKIPFADEDCASCADES {
        runtime: CvarDef::new("r_oceanSkipFadedCascades", "0", "0|1",
            "Native Blue Water A/B, not archived: 1 skips a wave cascade's texture reads at pixels where it has fully faded with distance (lossless: every use is scaled by its zero detail).",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.skip_faded_cascades),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.skip_faded_cascades = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANWAVESTATISTICS {
        runtime: CvarDef::new("r_oceanWaveStatistics", "0", "0|1|2|3",
            "Native Blue Water A/B, not archived (lossy): 1 draws a wave cascade's slopes as their spectral statistics where a pixel's long side has averaged it (grazing far water), skipping its derivative reads; 2 also folds its foam spread read into the foam read; 3 debug: water shows how statistical each cascade is (red finest, green middle, blue largest).",
            CvarType::Int { min: 0, max: 3 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(i32::from(app.video.ocean_settings.wave_statistics)),
            |app, value| {
                let CvarValue::Int(v) = value else { unreachable!() };
                app.video.ocean_settings.wave_statistics = v.clamp(0, 3) as u8;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANPIXELDEBUG {
        runtime: CvarDef::new("r_oceanPixelDebug", "0", "0|1",
            "Adaptive ocean shading diagnostic. Native mode 5 colors full-rate tiles by reason. Coast colors full-rate pixels pink and reconstructed pixels green. Applies live for the session.",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.pixel_detail_debug),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.pixel_detail_debug = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_BLUEWATERSSRTILES {
        runtime: CvarDef::new("r_blueWaterSSRTiles", "1", "0|1",
            "Native Blue Water, not archived: 1 builds upstream's reflection tile table so reflection rays whose screen path holds only sky (or seabed below the wave envelope) skip the march, image-identical; 0 traces every ray (A/B).",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.blue_water_ssr_tiles),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.blue_water_ssr_tiles = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANOPTICSRECEIVERONLY {
        runtime: CvarDef::new("r_oceanOpticsReceiverOnly", "1", "0|1",
            "Hybrid with wave-curvature or animated caustics, not archived: 1 runs the optical capture for its caustic receiver output alone when nothing else reads the fogged capture (image-identical); 0 runs the full capture (A/B).",
            CvarType::Bool, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.video.ocean_settings.optics_receiver_only),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!() };
                app.video.ocean_settings.optics_receiver_only = v;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
        implementations: []
    }
    APP_R_OCEANFARSHADER {
        runtime: CvarDef::new("r_oceanFarShader", "0", "0..134217727",
            "Native Blue Water A/B, not archived: 0 one shader everywhere; 1 water past the sky walls uses a slimmer shader (no screen-space reflection, refraction, wake or hull shelter; foam at its far-field average); above 1 an explicit stub mask (r_oceanCostProbe bits).",
            CvarType::Int { min: 0, max: 134217727 }, CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::Int(app.video.ocean_settings.far_shader as i32),
            |app, value| {
                let CvarValue::Int(v) = value else { unreachable!() };
                app.video.ocean_settings.far_shader = v as u32;
                app.commit_ocean_settings();
                Ok(())
            }),
        config: CvarBinding::NONE,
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
            "Post-simulation breaker foam strength before smoothstep. 1 unchanged, 4 or 8 shows marginal foam. Tidewater applies the same gain to surface foam coverage.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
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
            "Nearby player water deformation; inherits r_oceanUpdates.", CvarType::String,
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
    APP_R_OCEANINTERACTIONFX {
        runtime: CvarDef::new("r_oceanInteractionFx", "", "0..5",
            "Player water FX: 0 off, 1 entry droplets, 2 wake spray, 3 both, 4 entry jets, 5 all.", CvarType::String,
            CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_splash_mode.to_string()),
            |app, value| App::cvar_set_ocean_interaction_fx(app, APP_R_OCEANINTERACTIONFX.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_fx, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(mode) = value.parse::<u8>() {
                    settings.ocean_settings.interaction_splash_mode = mode.min(5);
                }
            }),
            archive: Some((25006, |state| state.video.ocean_settings.interaction_splash_mode.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ocean_interaction_fx(&mut self, name: &str, value: &str) -> Result<(), String> {
                let mode = value.parse::<u8>()
                    .map_err(|_| format!("{name} must be in the range 0..5"))?;
                if mode > 5 {
                    return Err(format!("{name} must be in the range 0..5"));
                }
                self.video.ocean_settings.interaction_splash_mode = mode;
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_OCEANINTERACTIONLIFETIME {
        runtime: CvarDef::new("r_oceanInteractionLifetime", "", "0.1..60 seconds",
            "Seconds after the last moving input before retiring the local field.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_lifetime.to_string()),
            |app, value| App::cvar_set_ocean_interaction_falloff(app, APP_R_OCEANINTERACTIONLIFETIME.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_falloff, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.interaction_lifetime = v.clamp(0.1,60.0); } }
            }),
            archive: Some((25002, |state| state.video.ocean_settings.interaction_lifetime.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_ocean_interaction_falloff(&mut self, name: &str, value: &str) -> Result<(), String> {
                let v = Self::parse_cvar_finite(name,value)?;
                match name.to_ascii_lowercase().as_str() {
                    "r_oceaninteractionlifetime" => self.video.ocean_settings.interaction_lifetime = v.clamp(0.1,60.0),
                    "r_oceaninteractionfade" => self.video.ocean_settings.interaction_fade = v.clamp(0.0,60.0),
                    "r_oceaninteractiondamping" => self.video.ocean_settings.interaction_damping = v.max(0.0),
                    "r_oceaninteractionedgefade" => self.video.ocean_settings.interaction_edge_fade = v.clamp(0.0,256.0),
                    _ => unreachable!(),
                }
                self.commit_ocean_settings(); Ok(())
            }
        }]
    }
    APP_R_OCEANINTERACTIONFADE {
        runtime: CvarDef::new("r_oceanInteractionFade", "", "0..60 seconds",
            "Duration of the final smooth fade before field retirement; zero disables temporal fading.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_fade.to_string()),
            |app, value| App::cvar_set_ocean_interaction_falloff(app, APP_R_OCEANINTERACTIONFADE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_falloff, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.interaction_fade = v.clamp(0.0,60.0); } }
            }),
            archive: Some((25003, |state| state.video.ocean_settings.interaction_fade.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_OCEANINTERACTIONDAMPING {
        runtime: CvarDef::new("r_oceanInteractionDamping", "", "nonnegative finite number",
            "Velocity decay per second; zero disables bulk damping; height decay is 0.175 times this rate.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_damping.to_string()),
            |app, value| App::cvar_set_ocean_interaction_falloff(app, APP_R_OCEANINTERACTIONDAMPING.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_falloff, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.interaction_damping = v.max(0.0); } }
            }),
            archive: Some((25004, |state| state.video.ocean_settings.interaction_damping.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_OCEANINTERACTIONEDGEFADE {
        runtime: CvarDef::new("r_oceanInteractionEdgeFade", "", "0..256 world units",
            "Width of the local-window edge fade; sponge width is 1.5 times this value; zero disables both.", CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.interaction_edge_fade.to_string()),
            |app, value| App::cvar_set_ocean_interaction_falloff(app, APP_R_OCEANINTERACTIONEDGEFADE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_falloff, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() { if v.is_finite() { settings.ocean_settings.interaction_edge_fade = v.clamp(0.0,256.0); } }
            }),
            archive: Some((25005, |state| state.video.ocean_settings.interaction_edge_fade.to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
    APP_R_OCEANINTERACTIONDEBUG {
        runtime: CvarDef::new("r_oceanInteractionDebug", "", "0|1",
            "Show nearby interaction height (red/blue) and slopes (green).", CvarType::String,
            CvarFlags::NONE, LatchScope::None,
            |app: &App| CvarValue::String(bool_value(app.video.ocean_settings.interaction_debug)),
            |app, value| App::cvar_set_ocean_interaction_debug(app, APP_R_OCEANINTERACTIONDEBUG.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_ocean_interaction_debug, None),
        config: CvarBinding::NONE,
        implementations: [impl App {
            fn cvar_set_ocean_interaction_debug(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.interaction_debug = Self::parse_cvar_bool(name,value)?;
                self.commit_ocean_settings(); Ok(())
            }
        }]
    }
    APP_R_OCEAN {
        runtime: CvarDef::new(
                "r_ocean",
                "",
                "0|1",
                "GPU ocean. Enabling on a world loaded without ocean requires applying video settings.",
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
                        if let Some(session) = self.game_session.as_mut() {
                            session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
                            session.ocean_interaction_enabled = self.video.ocean && self.video.ocean_settings.interaction && self.video.water_wake == 2;
                            session.lake_wakes_enabled = self.video.water_wake == 2 && self.video.ocean
                                && self.video.ocean_settings.backend == 3
                                && self.video.ocean_settings.interaction && self.video.ocean_settings.interaction_strength > 0.0;
                        }
                        // OFF releases the FFT resources immediately, and ON can be
                        // restored live only when the loaded world already carries its
                        // promoted ocean clipmap.
                        if !self.video.ocean || self.applied_ocean {
                            self.render_command(RenderCommand::SetOceanEnabled(self.video.ocean));
                        }
                        self.mark_config_dirty();
                        self.publish_ui();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_OCEANCAUSTICSMAXDISTANCE {
        runtime: CvarDef::new("r_oceanCausticsMaxDistance", "80", "0..500 metres",
            "Hybrid wave-curvature and animated caustics: camera-to-receiver range with fade over outer 25%; 0 disables. Native Blue Water has its own height cull.",
            CvarType::String, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::String(app.video.ocean_settings.optics.caustic_max_distance_m.to_string()),
            |app, value| App::cvar_set_r_oceancausticsmaxdistance(app, APP_R_OCEANCAUSTICSMAXDISTANCE.entry.name, &value.to_string()))
            .with_text_setter(App::cvar_set_r_oceancausticsmaxdistance, None),
        config: CvarBinding {
            load_video: Some(|settings, _name, value, _context| {
                if let Ok(v) = value.parse::<f32>() {
                    if v.is_finite() { settings.ocean_settings.optics.caustic_max_distance_m = v.clamp(0.0, 500.0); }
                }
            }),
            archive: Some((25216, |state| state.video.ocean_settings.optics.caustic_max_distance_m.to_string())),
            ..CvarBinding::NONE
        },
        implementations: [impl App {
            fn cvar_set_r_oceancausticsmaxdistance(&mut self, name: &str, value: &str) -> Result<(), String> {
                self.video.ocean_settings.optics.caustic_max_distance_m = Self::parse_cvar_finite(name, value)?.clamp(0.0, 500.0);
                self.commit_ocean_settings();
                Ok(())
            }
        }]
    }
    APP_R_OCEANCAUSTICS {
        runtime: CvarDef::new(
                "r_oceanCaustics",
                "",
                "0..8",
                "Hybrid caustic strength; not shadow-aware.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceancaustics(app)),
                |app, value| {
                    App::cvar_set_r_oceancaustics(app, APP_R_OCEANCAUSTICS.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceancaustics, None),
        config: CvarBinding {
                load_video: Some(|settings, name, value, _context| {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            let o = &mut settings.ocean_settings.optics;
                            match name.to_ascii_lowercase().as_str() {
                                "r_oceancaustics" => o.caustics = v,
                                _ => o.underwater_cull = v,
                            }
                            *o = o.sanitize();
                        }
                    }
                }),
                archive: Some((10417, |state| {
                    let settings = state.video;
                    let o = settings.ocean_settings.optics;
                    format!("{}", o.caustics)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceancaustics(&self) -> String {
                    self.video.ocean_settings.optics.caustics.to_string()
                }
                fn cvar_set_r_oceancaustics(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        let v = value
                            .parse::<f32>()
                            .map_err(|_| "Expected a finite number".to_owned())?;
                        if !v.is_finite() {
                            return Err("Expected a finite number".to_owned());
                        }
                        let o = &mut self.video.ocean_settings.optics;
                        match name.to_ascii_lowercase().as_str() {
                            "r_oceancaustics" => o.caustics = v,
                            _ => o.underwater_cull = v,
                        }
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_OCEANFOAMCOLOR {
        runtime: CvarDef::new(
                "r_oceanFoamColor",
                "",
                "custom",
                "Controls r_oceanFoamColor.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanfoamcolor(app)),
                |app, value| {
                    App::cvar_set_r_oceanfoamcolor(app, APP_R_OCEANFOAMCOLOR.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceanfoamcolor, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean_settings.foam_color =
                        parse_vec3(value).unwrap_or(settings.ocean_settings.foam_color);
                }),
                archive: Some((102, |state| {
                    let settings = state.video;
                    format!(
                        "{:.4} {:.4} {:.4}",
                        settings.ocean_settings.foam_color[0],
                        settings.ocean_settings.foam_color[1],
                        settings.ocean_settings.foam_color[2]
                    )
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanfoamcolor(&self) -> String {
                    {
                        let c = self.video.ocean_settings.foam_color;
                        format!("{:.4} {:.4} {:.4}", c[0], c[1], c[2])
                    }
                }
                fn cvar_set_r_oceanfoamcolor(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.foam_color = Self::parse_cvar_floats(name, value)?;
                        self.commit_ocean_settings();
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
                load_video: Some(|settings, name, value, _context| {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            let o = &mut settings.ocean_settings.optics;
                            match name.to_ascii_lowercase().as_str() {
                                "r_oceancaustics" => o.caustics = v,
                                _ => o.underwater_cull = v,
                            }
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
                    name: &str,
                    value: &str,
                ) -> Result<(), String> {
                    {
                        let v = value
                            .parse::<f32>()
                            .map_err(|_| "Expected a finite number".to_owned())?;
                        if !v.is_finite() {
                            return Err("Expected a finite number".to_owned());
                        }
                        let o = &mut self.video.ocean_settings.optics;
                        match name.to_ascii_lowercase().as_str() {
                            "r_oceancaustics" => o.caustics = v,
                            _ => o.underwater_cull = v,
                        }
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_OCEANUPDATES {
        runtime: CvarDef::new(
                "r_oceanUpdates",
                "",
                "custom",
                "Controls r_oceanUpdates.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanupdates(app)),
                |app, value| {
                    App::cvar_set_r_oceanupdates(app, APP_R_OCEANUPDATES.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceanupdates, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            settings.ocean_settings.updates_per_second = v;
                        }
                    }
                }),
                archive: Some((96, |state| {
                    let settings = state.video;
                    format!("{:.2}", settings.ocean_settings.updates_per_second)
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanupdates(&self) -> String {
                    format!("{:.3}", self.video.ocean_settings.updates_per_second)
                }
                fn cvar_set_r_oceanupdates(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.updates_per_second =
                            Self::parse_cvar_finite(name, value)?.clamp(0.0, 60.0);
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_OCEANOPTICSCULL {
        runtime: CvarDef::new(
                "r_oceanOpticsCull",
                "",
                "0|1",
                "Skip the underwater optics capture entirely when the camera is dry and no ocean surface is on screen. Nothing can sample it then.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanopticscull(app)),
                |app, value| {
                    App::cvar_set_r_oceanopticscull(app, APP_R_OCEANOPTICSCULL.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceanopticscull, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean_settings.optics.cull =
                        parse_bool(value).unwrap_or(settings.ocean_settings.optics.cull);
                }),
                archive: Some((10424, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.ocean_settings.optics.cull))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanopticscull(&self) -> String {
                    bool_value(self.video.ocean_settings.optics.cull)
                }
                fn cvar_set_r_oceanopticscull(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.optics.cull = Self::parse_cvar_bool(name, value)?;
                        self.commit_ocean_settings();
                    }
                    Ok(())
                }
            }
        ]
    }

    APP_R_OCEANOPTICSSCISSOR {
        runtime: CvarDef::new(
                "r_oceanOpticsScissor",
                "",
                "0|1",
                "Restrict the underwater optics capture to the screen rectangle the visible water covers instead of the whole framebuffer.",
                CvarType::String,
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |app| CvarValue::String(App::cvar_get_r_oceanopticsscissor(app)),
                |app, value| {
                    App::cvar_set_r_oceanopticsscissor(app, APP_R_OCEANOPTICSSCISSOR.entry.name, &value.to_string())
                },
            )
            .with_text_setter(App::cvar_set_r_oceanopticsscissor, None),
        config: CvarBinding {
                load_video: Some(|settings, _name, value, _context| {
                    settings.ocean_settings.optics.scissor =
                        parse_bool(value).unwrap_or(settings.ocean_settings.optics.scissor);
                }),
                archive: Some((10425, |state| {
                    let settings = state.video;
                    format!("{}", u8::from(settings.ocean_settings.optics.scissor))
                })),
                ..CvarBinding::NONE
            },
        implementations: [
            impl App {
                fn cvar_get_r_oceanopticsscissor(&self) -> String {
                    bool_value(self.video.ocean_settings.optics.scissor)
                }
                fn cvar_set_r_oceanopticsscissor(&mut self, name: &str, value: &str) -> Result<(), String> {
                    {
                        self.video.ocean_settings.optics.scissor = Self::parse_cvar_bool(name, value)?;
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
                "Keep advancing the FFT wave simulation even while no water is visible. Off freezes the field, which costs nothing and cannot be seen.",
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
