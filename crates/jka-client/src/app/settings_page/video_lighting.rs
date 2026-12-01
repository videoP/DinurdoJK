//! Setup > Video > Lighting, natively: entity/world/dynamic lights, ambient
//! occlusion (with the baked-AO bake settings), sun & entity shadows, lamp
//! shadows and the .map light preview (egui `egui_lighting`,
//! `egui_shadows`, `egui_baked_ao`).
use super::video::{act, modes, step, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{DynamicLightsMode, DynamicShadowsMode, EntityAmbientLightingMode, EntityShadowLight, VideoSettings};

pub(super) fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

/// Reset row `row` through the egui reset routine.
pub(super) fn vreset(row: usize) -> VideoId {
    VideoId::Reset(R::Video(row))
}

fn position<T: PartialEq>(options: &[T], value: &T, fallback: usize) -> usize {
    options.iter().position(|o| o == value).unwrap_or(fallback)
}

const AMBIENT: [EntityAmbientLightingMode; 3] = [
    EntityAmbientLightingMode::Off,
    EntityAmbientLightingMode::BspLightgridClassic,
    EntityAmbientLightingMode::BevyIrradianceVolume,
];
const AMBIENT_TEXT: [(&str, &str); 3] = [
    ("Off", "Dynamic objects receive a uniform, constant ambient color with no environmental lighting."),
    ("BSP lightgrid", "OpenJK-style entity lighting from the map's BSP lightgrid: trilinear ambient + directed light and direction, sampled at the entity origin."),
    ("Irradiance volume", "Bevy irradiance-volume runtime over the BSP lightgrid: bounded LightProbe volume, Valve ambient cubes, hardware trilinear interpolation, N² weighting and diffuse-indirect PBR integration."),
];
const LIGHTS: [DynamicLightsMode; 6] = [
    DynamicLightsMode::Off,
    DynamicLightsMode::Vertex,
    DynamicLightsMode::Legacy,
    DynamicLightsMode::ClusteredLite,
    DynamicLightsMode::PerPixelForwardPlus,
    DynamicLightsMode::RayTracedHardware,
];
const LIGHTS_TEXT: [(&str, &str); 6] = [
    ("Off", "Runtime-authored dynamic lights are disabled."),
    ("Vertex", "Cheapest authored dynamic-light path: evaluate runtime lights at BSP vertices and interpolate them. This is separate from static vertex lighting."),
    ("Legacy", "Low-cost JKA-style authored dynamic lights with a smooth radial falloff and no shadow pass."),
    ("Clustered lite", "Transient authored lights only through GPU cluster lists, using the cheap Lambert model and no local-light shadows."),
    ("Forward+", "Full clustered per-pixel local lighting, including the modern map-light path."),
    ("Ray traced", "Ray-traced shadows for transient lights such as sabers, blasters and explosions. Static map lights use raster lighting and optional cached shadow cubemaps. Sun shadows are separate. Falls back to Forward+ when RT is unavailable."),
];
const FX_TEXT: [(&str, &str); 3] = [
    ("Off", "Authored FX lights and faithful missile/entity lights still work."),
    ("Conservative", "Existing EFX semantic/material classifier; no additional live projectile lights."),
    ("Aggressive", "Broader EFX promotion with merged/budgeted inferred lights, including saber sparks and impacts; live projectiles remain lit."),
];
const AO_TEXT: [(&str, &str); 4] = [
    ("Off", "Disable ambient occlusion."),
    ("Baked", "Compute static BSP ambient occlusion per map; no realtime SSAO pass."),
    ("Half res", "Realtime SSAO at half width and height (one quarter of the pixels), with temporal accumulation and bilateral upsampling."),
    ("Full res", "Realtime SSAO at native scene resolution with temporal accumulation and no bilateral upsampling."),
];
const SHADOWS: [DynamicShadowsMode; 4] = [
    DynamicShadowsMode::Off,
    DynamicShadowsMode::Blob,
    DynamicShadowsMode::EntityMap,
    DynamicShadowsMode::CascadedShadowMapsEntities,
];
const SHADOWS_TEXT: [(&str, &str); 4] = [
    ("Off", "No directional shadow maps. Player foot-contact blobs are controlled separately."),
    ("Blob", "OpenJK cg_shadows 1 drop shadow: the stock markShadow decal projected onto the floor beneath players and NPCs."),
    ("Entity map", "One small shadow map that only draws players, NPCs and models; the map is not re-rendered, so it costs a few depth-only draws. It is aimed by the baked lightgrid's dominant light direction at the camera (or the runtime sun), and fades out where the baked light is mostly ambient."),
    ("Cascaded Shadow Maps", "Four directional cascades for players, NPCs and brush movers. Static BSP casters remain baked by default; optionally enable static-world CSM in Relighting."),
];
const SHADOW_LIGHTS: [EntityShadowLight; 2] = [EntityShadowLight::Lightgrid, EntityShadowLight::Authored];
const LAMP_AB_TEXT: [(&str, &str); 5] = [
    ("A: Cubes", "Original six-face cubemap generation and sampling (reference)."),
    ("B: Receiver", "Conservative per-octant caster test before sampling dynamic shadow cubemaps."),
    ("C: Casters", "Pre-filter models and BSP movers against each lamp before testing the six faces."),
    ("B+C", "Apply both experimental optimizations; shadows still update at frame rate."),
    ("Receiver early-out", "B plus a conservative per-pixel precheck: skip all inferred-lamp weight/PCF evaluation if no selected moving caster can shadow that pixel."),
];
const AO_SAMPLES: [u32; 5] = [8, 16, 32, 64, 128];
const AO_RESOLUTIONS: [u32; 3] = [1, 3, 5];
const AO_STRENGTHS: [u32; 4] = [25, 50, 75, 100];
const AO_RANGES: [u32; 4] = [50, 100, 150, 200];

fn labels(options: &[(&'static str, &str)]) -> Vec<&'static str> {
    options.iter().map(|(label, _)| *label).collect()
}

fn ao_mode(v: &VideoSettings) -> usize {
    if v.ssao {
        if v.ssao_resolution == 1 { 3 } else { 2 }
    } else if v.static_bsp_ao {
        1
    } else {
        0
    }
}

fn world_lighting(v: &VideoSettings) -> usize {
    if !v.world_lighting { 0 } else if v.vertex_lighting { 1 } else { 2 }
}

impl App {
    pub(super) fn lighting_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();

        rows.section("Lights");
        let current = position(&AMBIENT, &v.entity_ambient_lighting, 0);
        rows.choice(step(u::VIDEO_ROW_ENTITY_AMBIENT_LIGHTING, current), "Entity ambient lighting",
            "How moving objects pick up room light. Players, NPCs and moveable objects take on the room's ambient light as they move through the map.",
            "r_entityAmbientLighting", &labels(&AMBIENT_TEXT), current);
        rows.append_help(&modes(&AMBIENT_TEXT));
        rows.reset_by(AMBIENT_TEXT[position(&AMBIENT, &d.entity_ambient_lighting, 0)].0,
            vreset(u::VIDEO_ROW_ENTITY_AMBIENT_LIGHTING));

        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video_selected = u::VIDEO_ROW_WORLD_LIGHTING;
                app.set_world_lighting_quality(k);
            }),
            "World lighting",
            "Master for classic BSP world lighting. Fullbright draws every surface at full brightness with no lighting, so the map looks flatter and brighter, not darker. Vertex light uses BSP vertex colors; BSP lightmaps uses the normal authored baked-lightmap path.",
            "r_fullbright", &["Fullbright", "Vertex light", "BSP lightmaps"], world_lighting(v));
        rows.reset_by(["Fullbright", "Vertex light", "BSP lightmaps"][world_lighting(&d)],
            vreset(u::VIDEO_ROW_WORLD_LIGHTING));

        let current = position(&LIGHTS, &v.dynamic_lights, 0);
        rows.dropdown(step(u::VIDEO_ROW_DYNAMIC_LIGHTS, current), "Dynamic lights",
            "Technique for light from moving things. Blaster bolts, sabers, explosions and flickering map lights.",
            "r_dynamicLights", &labels(&LIGHTS_TEXT), current);
        rows.append_help(&modes(&LIGHTS_TEXT));
        rows.reset_by(LIGHTS_TEXT[position(&LIGHTS, &d.dynamic_lights, 0)].0, vreset(u::VIDEO_ROW_DYNAMIC_LIGHTS));

        let current = usize::from(v.promote_fx_lights.min(2));
        rows.choice(step(u::VIDEO_ROW_PROMOTE_FX_LIGHTS, current), "Promote emissive FX to lights",
            "Turn glowing effects into lights. Authored Light{} and gameplay saber lights are preserved; Aggressive merges nearby EFX and budgets dense effects (24 by default; direct weapon beams excluded).",
            "r_promoteFxLights", &labels(&FX_TEXT), current);
        rows.append_help(&modes(&FX_TEXT));
        rows.reset_by(FX_TEXT[usize::from(d.promote_fx_lights.min(2))].0, vreset(u::VIDEO_ROW_PROMOTE_FX_LIGHTS));

        let ao = ao_mode(v);
        rows.choice(step(u::VIDEO_ROW_AMBIENT_OCCLUSION, ao), "Ambient occlusion",
            "Contact darkening in creases and corners. Baked misses moving objects; half and full compute AO from scene depth each frame.",
            "r_ssao", &labels(&AO_TEXT), ao);
        rows.append_help(&modes(&AO_TEXT));
        rows.reset_by(AO_TEXT[ao_mode(&d)].0, vreset(u::VIDEO_ROW_AMBIENT_OCCLUSION));
        if ao == 1 {
            self.baked_ao_rows(rows, &d);
        }

        rows.switch(step(u::VIDEO_ROW_VOXEL_PROBE_GI, usize::from(v.voxel_probe_gi)), "Voxel / probe GI",
            "Bounced indirect light. Gathered into a voxel or probe volume, so lit surfaces spill colour onto their surroundings. Enabling it on a map prepared without GI needs Apply Video Settings, which reloads the map.",
            "r_voxelProbeGI", v.voxel_probe_gi);
        rows.reset_by(on_off(d.voxel_probe_gi), vreset(u::VIDEO_ROW_VOXEL_PROBE_GI));
        rows.pending_key("voxel_probe_gi");

        rows.section("Source .map preview");
        rows.switch(step(u::VIDEO_ROW_MAP_LIGHT_SIMULATION, usize::from(v.map_light_simulation)), ".map light simulation",
            "Light entities of an editable .map file. When viewing a source .map, approximate authored light and lightJunior entities with clustered lighting. Never adds lamps to compiled BSP maps; independent of Relight map.",
            "", v.map_light_simulation);
        rows.reset_by(on_off(d.map_light_simulation), vreset(u::VIDEO_ROW_MAP_LIGHT_SIMULATION));

        self.shadow_rows(rows, &d);
        self.lamp_shadow_rows(rows, &d);

        ("Lighting".to_owned(), "Ambient, local lights, sun and entity shadows.".to_owned())
    }

    fn baked_ao_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        let current = position(&AO_SAMPLES, &v.static_bsp_ao_samples, 2);
        rows.choice(step(u::VIDEO_ROW_BAKED_AO_SAMPLES, current), "Baked AO samples",
            "Rays cast per bake point. More samples remove blotchiness and make the bake take proportionally longer.",
            "r_staticBspAoSamples", &["8", "16", "32", "64", "128"], current);
        rows.reset_by(&d.static_bsp_ao_samples.to_string(), vreset(u::VIDEO_ROW_BAKED_AO_SAMPLES));
        let current = position(&AO_RESOLUTIONS, &v.static_bsp_ao_resolution, 1);
        rows.choice(step(u::VIDEO_ROW_BAKED_AO_RESOLUTION, current), "Baked AO resolution",
            "Density of bake points across a surface. Higher resolves occlusion around small detail geometry at the cost of memory.",
            "r_staticBspAoResolution", &["1×", "3×", "5×"], current);
        rows.reset_by(&format!("{}×", d.static_bsp_ao_resolution), vreset(u::VIDEO_ROW_BAKED_AO_RESOLUTION));
        let current = position(&AO_STRENGTHS, &v.static_bsp_ao_strength, 2);
        rows.choice(step(u::VIDEO_ROW_BAKED_AO_STRENGTH, current), "Baked AO strength",
            "How dark baked occlusion may get. Applied to the lightmap.",
            "", &["25%", "50%", "75%", "100%"], current);
        rows.reset_by(&format!("{}%", d.static_bsp_ao_strength), vreset(u::VIDEO_ROW_BAKED_AO_STRENGTH));
        let current = position(&AO_RANGES, &v.static_bsp_ao_range, 1);
        rows.choice(step(u::VIDEO_ROW_BAKED_AO_RANGE, current), "Baked AO range",
            "World distance the occlusion rays reach. Longer range darkens whole rooms; shorter keeps it to creases and corners.",
            "", &["0.5×", "1×", "1.5×", "2×"], current);
        rows.reset_by(["0.5×", "1×", "1.5×", "2×"][position(&AO_RANGES, &d.static_bsp_ao_range, 1)],
            vreset(u::VIDEO_ROW_BAKED_AO_RANGE));
        rows.switch(step(u::VIDEO_ROW_BAKED_AO_CURRENT_CELL, usize::from(v.static_bsp_ao_current_cell)),
            "Bake current cell only",
            "Bakes just the camera's PVS cell. Fast to iterate on while tuning the settings above.",
            "", v.static_bsp_ao_current_cell);
        rows.reset_by(on_off(d.static_bsp_ao_current_cell), vreset(u::VIDEO_ROW_BAKED_AO_CURRENT_CELL));
    }

    fn shadow_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.section("Sun & entity shadows");
        let current = position(&SHADOWS, &v.dynamic_shadows, 0);
        rows.choice(step(u::VIDEO_ROW_DYNAMIC_SHADOWS, current), "Sun & entity shadow method",
            "Sunlight and entity drop-shadows. These are shadow techniques, not additional static light sources. Cascaded Shadow Maps is the highest setting; static BSP caster shadows can be enabled in Relighting.",
            "r_dynamicShadows", &labels(&SHADOWS_TEXT), current);
        rows.append_help(&modes(&SHADOWS_TEXT));
        rows.reset_by(SHADOWS_TEXT[position(&SHADOWS, &d.dynamic_shadows, 0)].0, vreset(u::VIDEO_ROW_DYNAMIC_SHADOWS));
        if v.sun_override && v.effective_shadow_mode() != v.dynamic_shadows {
            rows.note("Relight world forces Cascaded Shadow Maps; this is your choice for when relighting is off.", Tone::Faint);
        }
        rows.cvar_slider("Player contact multiplier",
            "Strength of player foot-contact blobs. 0 disables them; 1 is normal and 2 doubles their opacity. Multiplies the shadow strength below and keeps the airborne fade. Classic Blob mode is unchanged.",
            "r_playerContactShadows", v.player_contact_shadows, 0.0, 4.0, 0.05);
        rows.cvar_slider("CSM & player contact strength",
            "How dark CSM and contact shadows get. Scales CSM shadow darkening and player foot-contact opacity. Independent of map sun intensity; the contact height fade stays the same.",
            "r_sunShadowStrength", v.sun_shadow_strength, 0.0, 1.0, 0.01);
        let current = position(&SHADOW_LIGHTS, &v.entity_shadow_light, 0);
        rows.choice(step(u::VIDEO_ROW_ENTITY_SHADOW_LIGHT, current), "Entity shadow light",
            "Where the Entity map aims its light. Lightgrid uses the baked dominant direction at the player: cheap and always available, but an average of every lamp in range. Authored light picks the strongest map light that agrees with the lightgrid and shadows from its real position. Both cast one shadow. Only used by the Entity map method.",
            "r_entityShadowLight", &["Lightgrid", "Authored light"], current);
        rows.reset_by(["Lightgrid", "Authored light"][position(&SHADOW_LIGHTS, &d.entity_shadow_light, 0)],
            vreset(u::VIDEO_ROW_ENTITY_SHADOW_LIGHT));
        rows.disable_last(v.dynamic_shadows != DynamicShadowsMode::EntityMap);

        let local_applies = matches!(v.dynamic_lights, DynamicLightsMode::PerPixelForwardPlus | DynamicLightsMode::RayTracedHardware);
        rows.switch(step(u::VIDEO_ROW_LOCAL_LIGHT_SHADOWS, usize::from(v.local_light_shadows)), "Local light shadows",
            "Cached cubemap shadows for static map lights. Transient lights use RT visibility when hardware RT is active; Ray traced dynamic lights always include their transient shadows.",
            "r_localLightShadows", v.local_light_shadows);
        match v.dynamic_lights {
            DynamicLightsMode::PerPixelForwardPlus => {}
            DynamicLightsMode::RayTracedHardware => rows.append_help(
                "In Ray traced mode this controls static map-light cubemap shadows; transient lights always use RT shadows."),
            _ => rows.append_help("Not used: this dynamic-lights mode never shadows local lights. Choose Forward+ to use it."),
        }
        rows.reset_by(on_off(d.local_light_shadows), vreset(u::VIDEO_ROW_LOCAL_LIGHT_SHADOWS));
        rows.disable_last(!local_applies);
        rows.switch(step(u::VIDEO_ROW_CONTACT_SHADOWS, usize::from(v.contact_shadows)), "Sun screen-space contact shadows",
            "Fine sun shadows where objects meet the ground. Marches a short ray from each pixel toward the map's sun through the depth buffer and darkens pixels a nearby on-screen surface blocks. Screen-space: occluders past the screen edge cast nothing. Needs a map with an authored sun.",
            "r_contactShadows", v.contact_shadows);
        rows.reset_by(on_off(d.contact_shadows), vreset(u::VIDEO_ROW_CONTACT_SHADOWS));

        let rt = v.dynamic_lights == DynamicLightsMode::RayTracedHardware;
        let rt_note = "Needs ray-traced dynamic lights.";
        const TRACE: [(&str, &str); 3] = [
            ("Full", "Fresh dynamic-light shadow rays every frame."),
            ("Half", "Solari importance resampling: trace one local-light sample per two candidates. More noise."),
            ("Quarter", "Solari importance resampling: trace one local-light sample per four candidates. More noise."),
        ];
        rows.cvar_choice("RT ray budget",
            "Shadow rays per receiver. Solari weighted light sampling reduces shadow rays at the material receiver, without a visibility-history pass. Lower budgets add sampling noise. Dynamic lights have a one-sample floor, so a lone point light cannot become cheaper. FPS gains depend on the scene.",
            "r_rtTraceRate", &[("1", "Full"), ("2", "Half"), ("4", "Quarter")], &v.rt_trace_rate.to_string());
        rows.append_help(&modes(&TRACE));
        if !rt {
            rows.append_help(rt_note);
        }
        rows.disable_last(!rt);
        const TAA: [(&str, &str); 3] = [
            ("Off", "No regional temporal resolve."),
            ("On", "Temporal filtering inside runtime-light influence volumes. Retains MSAA; no extra shadow rays. Also filters textures and FX inside those regions."),
            ("Mask", "Green marks conservative RT light influence volumes; black stays unfiltered. Includes surfaces behind shadow blockers."),
        ];
        rows.cvar_choice("RT regional TAA",
            "Temporal filtering inside RT light volumes. Adds it to the final scene color there. Retains MSAA; enabling disables FXAA and SMAA. Uses full-screen history and depth/motion data, so savings depend on scene coverage.",
            "r_rtTaa", &[("0", "Off"), ("1", "On"), ("2", "Mask")], &v.rt_taa.to_string());
        rows.append_help(&modes(&TAA));
        if v.taa {
            rows.append_help("Inactive while global TAA is enabled: global TAA already filters the scene.");
        } else if !rt {
            rows.append_help(rt_note);
        }
        rows.disable_last(!rt || v.taa);
        const SAMPLES: [(&str, &str); 3] = [
            ("1", "Current ray budget. Fastest; more visible grain."),
            ("2", "Two samples per soft source. Less grain, higher GPU cost."),
            ("4", "Four samples per soft source. Highest quality and GPU cost."),
        ];
        rows.cvar_choice("RT samples",
            "Samples per soft dynamic light. Point lights stay at one ray. TAA can further reduce noise.",
            "r_rtSamples", &[("1", "1"), ("2", "2"), ("4", "4")], &v.rt_samples.to_string());
        rows.append_help(&modes(&SAMPLES));
        if !rt {
            rows.append_help(rt_note);
        }
        rows.disable_last(!rt);

        rows.switch(step(u::VIDEO_ROW_DYNAMIC_LIGHT_DEBUG, usize::from(v.dynamic_light_debug)), "Dynamic light debug view",
            "Shows direct local-light footprints. World surfaces become neutral dark gray and normal BSP textures, baked lightmaps/static vertex light, sun, reflections, GI, emissive shading and in-surface weather/fog are bypassed so RGB/intensity footprints are easy to inspect. Runtime FX, enabled map point lights, authored surfacelight emitters and shader-promoted emitters follow their normal source toggles. Session-only; does not alter light data.",
            "", v.dynamic_light_debug);
        rows.reset_by(on_off(d.dynamic_light_debug), vreset(u::VIDEO_ROW_DYNAMIC_LIGHT_DEBUG));
    }

    fn lamp_shadow_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.section("Lamp shadows");
        let csm = v.effective_shadow_mode().is_csm();
        if !csm {
            rows.note("Cascaded Shadow Maps are required for these lamp shadows.", Tone::Faint);
        }
        let on = |bit: u32| u32::from(v.baked_local_sources) & bit != 0;
        let lamp = |rows: &mut Rows, row: usize, bit: u32| {
            rows.reset_by(on_off(u32::from(d.baked_local_sources) & bit != 0), vreset(row));
            rows.disable_last(!csm);
        };
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_GLOW, usize::from(on(1))), "Source: glow stages",
            "Use static shader glow emitters as shadow sources.", "", on(1));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_GLOW, 1);
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_ADDITIVE, usize::from(on(2))), "Source: additive stages",
            "Infer lamps from additive stages. Broad inference, disabled by default.", "", on(2));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_ADDITIVE, 2);
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_EMISSIVE, usize::from(on(4))), "Source: emissive maps",
            "Use emissive companion textures as shadow sources.", "", on(4));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_EMISSIVE, 4);
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_SURFACELIGHT, usize::from(on(8))), "Source: authored surfacelight",
            "Use authored surfacelight lamps as shadow sources. This switch alone adds no light.", "", on(8));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_SURFACELIGHT, 8);
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_FX, usize::from(on(16))), "Source: fixed continuous EFX",
            "Use fixed, continuously active EFX lamps. Moving, triggered and intermittent effects are excluded.", "", on(16));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_FX, 16);
        rows.switch(step(u::VIDEO_ROW_BAKED_LOCAL_FLARES, usize::from(on(32))), "Source: world flares",
            "Use compiled BSP flares as shadow-only lamps. Nearby compatible authored, shader and EFX lamps share one shadow cubemap (32-unit radius). This adds no direct map lighting and does not affect flare sprites.", "", on(32));
        lamp(rows, u::VIDEO_ROW_BAKED_LOCAL_FLARES, 32);
        rows.cvar_dropdown("Lamp shadow A/B experiment",
            "Session-only lamp-shadow variants. Use GPU timings or perfcapture; no update-rate cap. Octahedral shadow maps are not implemented by these variants.",
            "r_lampShadowAB", &[("0", "A: Cubes"), ("1", "B: Receiver"), ("2", "C: Casters"), ("3", "B+C"), ("4", "Receiver early-out")],
            &v.lamp_shadow_ab.to_string());
        rows.append_help(&modes(&LAMP_AB_TEXT));
        rows.disable_last(!(csm && v.baked_local_sources != 0));
    }
}
