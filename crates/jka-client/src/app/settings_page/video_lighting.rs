//! Setup > Video > Lighting, natively: entity/world/dynamic lights, ambient
//! occlusion (with the baked-AO bake settings), sun & entity shadows, lamp
//! shadows and the .map light preview (egui `egui_lighting`,
//! `egui_shadows`, `egui_baked_ao`).
use super::video::{act, modes, step, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::app::egui_menu::VideoSection;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{DynamicLightsMode, DynamicShadowsMode, EntityAmbientLightingMode, VideoSettings};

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
    ("Irradiance volume", "Default: smooth per-fragment directional ambient cubes from the map lighting, plus live bounced light when shaded surfel GI is active. No model redraw."),
];
const LIGHTS: [DynamicLightsMode; 5] = [
    DynamicLightsMode::Off,
    DynamicLightsMode::Vertex,
    DynamicLightsMode::Legacy,
    DynamicLightsMode::PerPixelForwardPlus,
    DynamicLightsMode::RayTracedHardware,
];
const LIGHTS_TEXT: [(&str, &str); 5] = [
    ("Off", "Runtime-authored dynamic lights are disabled."),
    ("Vertex", "Cheapest authored dynamic-light path: evaluate runtime lights at BSP vertices and interpolate them. This is separate from static vertex lighting."),
    ("Legacy", "Low-cost JKA-style authored dynamic lights with a smooth radial falloff and no shadow pass."),
    ("Forward+", "Full clustered per-pixel local lighting, including the modern map-light path."),
    ("Ray traced", "Ray-traced shadows for transient lights such as sabers, blasters and explosions. Static map lights use raster lighting and optional cached shadow cubemaps. Sun shadows are separate. Falls back to Forward+ when RT is unavailable."),
];
const FX_TEXT: [(&str, &str); 3] = [
    ("Off", "Authored FX lights and faithful missile/entity lights still work."),
    ("Conservative", "Existing EFX semantic/material classifier; no additional live projectile lights."),
    ("Aggressive", "Broader EFX promotion with merged/budgeted inferred lights, including saber sparks and impacts; live projectiles remain lit."),
];
const SHADOWS: [DynamicShadowsMode; 3] = DynamicShadowsMode::ALL;
const SHADOWS_TEXT: [(&str, &str); 3] = [
    ("Off", "No moving-entity shadows. Relighting retains required static-world sunlight visibility."),
    ("Blob", "OpenJK cg_shadows 1 drop shadow: the stock markShadow decal projected beneath players (NPCs optional)."),
    ("Realistic", "Static and rigid geometry uses shadow maps; each nearby character is drawn once per shadow light into its own tight shadow-map tile, with penumbrae that widen with occluder distance."),
];
const AO_SAMPLES: [u32; 5] = [8, 16, 32, 64, 128];
const AO_RANGES: [u32; 4] = [50, 100, 150, 200];

fn labels(options: &[(&'static str, &str)]) -> Vec<&'static str> {
    options.iter().map(|(label, _)| *label).collect()
}

fn world_lighting(v: &VideoSettings) -> usize {
    if !v.world_lighting { 0 } else if v.vertex_lighting { 1 } else { 2 }
}

impl App {
    pub(in crate::app) fn lighting_developer_visible(&self) -> bool {
        self.egui_ctx.data(|data| data.get_temp::<bool>(egui::Id::new("lighting_developer_visible")).unwrap_or(false))
    }

    pub(in crate::app) fn set_lighting_developer_visible(&mut self, on: bool) {
        self.egui_ctx.data_mut(|data| data.insert_temp(egui::Id::new("lighting_developer_visible"), on));
    }

    /// Search may reveal UI-only developer controls, but must never enable a
    /// lighting feature or change algorithms merely to reach a hidden row.
    pub(in crate::app) fn lighting_search_target(&mut self, label: &'static str) -> &'static str {
        let visible = |app: &App, label: &str| {
            let mut rows = Rows::default();
            app.lighting_rows(&mut rows);
            rows.items.iter().any(|item| matches!(&item.kind,
                crate::ui::settings_page::ItemKind::Row { label: row, .. } if row.as_str() == label))
        };
        if visible(self, label) { return label; }
        let was_visible = self.lighting_developer_visible();
        self.set_lighting_developer_visible(true);
        if visible(self, label) { return label; }
        self.set_lighting_developer_visible(was_visible);
        let parent = match label {
            "GI method" | "Surfel rays per frame" | "Atlas receiver texels per frame"
            | "Lightmap atlas extent" | "Material atlas density" | "RC probe spacing"
            | "RC base ray dimension" | "RC cascades" | "Split RC probe spacing"
            | "Split RC probe budget (log2)" | "RNM bake density" | "Surfel placement scale"
            | "World GI bake FPS"
                => if crate::renderer::rc_world_bounce_mode(self.video.active_relighting_mode()) != 0 { "GI method" } else { "World GI strength" },
            "RT ray budget" | "RT regional TAA" | "RT samples" | "Dynamic light falloff"
            | "Promote emissive FX to lights" | "Dynamic light debug view" => "Dynamic lights",
            "Realtime nearby world shadows" | "Local light shadows"
            | "Source: glow stages" | "Source: additive stages" | "Source: emissive maps"
            | "Source: authored surfacelight" | "Source: fixed continuous EFX" | "Source: world flares" => "Shadows",
            "Contact shadow debug view" => "Sun screen-space contact shadows",
            "Blob shadow casters" | "Map shadow strength" => "Shadows",
            _ if label.starts_with("Baked AO") || label == "Bake current cell only" => "Ambient occlusion",
            _ if label.starts_with("Capsule ") => "Shadows",
            _ => "Show lighting developer settings",
        };
        if !visible(self, parent) { self.set_lighting_developer_visible(true); }
        parent
    }

    /// Shared by the Lighting page and the Sky page's World lighting section.
    pub(super) fn lighting_developer_switch(&self, rows: &mut Rows) {
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_lighting_developer_visible(on);
            }), "Show lighting developer settings", "UI-only, session-local. Shows tuning, diagnostics and experiments on the Lighting and Sky pages. Hidden settings keep their values; this changes no renderer setting.", "", self.lighting_developer_visible());
    }

    pub(super) fn lighting_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let developer = self.lighting_developer_visible();
        let relit = v.sun_override;
        let mode = v.active_relighting_mode();

        if self.studio_graphics_native() {
            rows.note("Use Track > Environment for sky, time and lighting changes.", Tone::Faint);
        } else {
            rows.buttons("Related settings.", &[
                (act(|app, _| app.video_section = VideoSection::Sun).into(), "Sky / time & sun", false),
            ]);
            self.lighting_developer_switch(rows);
        }
        if !relit && !self.studio_graphics_native() {
            rows.note("World lighting is Off (Sky page): relit lamps and GI are unavailable.", Tone::Faint);
        }

        let gi_sources = crate::renderer::effective_gi_sources(mode);
        let world_gi = gi_sources & crate::renderer::GI_WORLD != 0;
        // World bounce and added lamps belong to the relit world; Off keeps the
        // authored lighting, so these rows are absent. Saved choices are retained.
        if mode != 0 {
            rows.section("World GI");
            rows.cvar_slider("World GI strength",
                "Environmental bounce light from sun/moon, sky and selected map lamps. 0 = off, 1 = unscaled. Baked: multiplies the path-traced bake instantly, no rebake. Live: scales the sun, sky and lamp light feeding the realtime surfels; changes settle over a moment. Dynamic GI is not scaled.",
                "r_worldGI", self.cv_f("r_worldGI"), 0.0, 10.0, 0.05);
            rows.segmented_last(1.0);
            rows.pending_key("world_gi");
            if world_gi && mode == 1 {
                rows.cvar_slider("World GI bake FPS", "0 = monitor refresh, -1 = maximum work, positive = target FPS. Below target, baking backs off. No rebake.", "r_worldGIBakeFPS", self.cv_f("r_worldGIBakeFPS"), -1.0, 1000.0, 1.0);
                if self.rc_hit_table_restart_pending() {
                    rows.note("WORLD GI: RELOAD MAP to prepare this map", Tone::Warning);
                } else if let Some((progress, status)) = self.world_gi_progress {
                    let text = if progress < 1000 { format!("{status} — {:.1}%", progress as f32 / 10.0) } else { status.to_owned() };
                    rows.note(&text, Tone::Faint);
                } else { rows.note("WORLD GI: WAITING FOR PREPARATION", Tone::Faint); }
            }
            if world_gi && mode == 1 && developer {
                rows.subsettings(|rows| {
                    rows.cvar_dropdown("World GI debug", "Cached BSP receivers only. Coverage: green = valid, red = unfilled, magenta = invalid chart, yellow = no atlas.", "r_worldGIDebug", &[("0", "Off"), ("1", "GI contribution"), ("2", "Raw irradiance"), ("3", "Receiver coverage")], &crate::renderer::world_gi_debug().to_string());
                    rows.cvar_slider("GI texel size", "Default 24; 0 inherits cached world texel size. Larger values reduce GI gathering cost, not direct shadow resolution.", "r_worldGITexel", self.cv_f("r_worldGITexel"), 0.0, 64.0, 1.0);
                    rows.cvar_slider("World GI samples", "Paths per texel. Higher reduces noise; rebakes.", "r_worldGISamples", self.cv_f("r_worldGISamples"), 64.0, 16384.0, 64.0);
                    rows.cvar_slider("GI transport rays", "Per transport patch. Higher consumes more graph memory. Rebakes.", "r_worldGITransportRays", self.cv_f("r_worldGITransportRays"), 16.0, 256.0, 16.0);
                    rows.cvar_slider("GI transport spacing", "Requested world units. May increase to fit GPU limits. Rebakes.", "r_worldGITransportSpacing", self.cv_f("r_worldGITransportSpacing"), 16.0, 256.0, 8.0);
                    rows.cvar_slider("GI lamp samples", "Lamp evaluations per transport patch. Rebakes.", "r_worldGILampSamples", self.cv_f("r_worldGILampSamples"), 1.0, 64.0, 1.0);
                    rows.cvar_slider("World GI bounces", "Maximum diffuse bounces per path; rebakes.", "r_worldGIBounces", self.cv_f("r_worldGIBounces"), 1.0, 16.0, 1.0);
                });
            }
            rows.section("Lamps that add light");
            rows.subsettings(|rows| self.lamp_light_rows(rows, &d, relit));
        }

        rows.section("Dynamic lights");
        let current = position(&LIGHTS, &v.dynamic_lights, 0);
        rows.dropdown(step(u::VIDEO_ROW_DYNAMIC_LIGHTS, current), "Dynamic lights",
            "Technique for light from moving things. Blaster bolts, sabers, explosions and flickering map lights.",
            "r_dynamicLights", &labels(&LIGHTS_TEXT), current);
        rows.append_help(&modes(&LIGHTS_TEXT));
        rows.reset_by(LIGHTS_TEXT[position(&LIGHTS, &d.dynamic_lights, 0)].0, vreset(u::VIDEO_ROW_DYNAMIC_LIGHTS));

        if v.dynamic_lights != DynamicLightsMode::Off {
            rows.subsettings(|rows| {
                let current = usize::from(v.promote_fx_lights.min(2));
                rows.choice(step(u::VIDEO_ROW_PROMOTE_FX_LIGHTS, current), "Promote emissive FX to lights",
                    "Turn glowing effects into lights. Authored Light{} and gameplay saber lights are preserved; Aggressive merges nearby EFX and budgets dense effects (24 by default; direct weapon beams excluded).",
                    "r_promoteFxLights", &labels(&FX_TEXT), current);
                rows.append_help(&modes(&FX_TEXT));
                rows.reset_by(FX_TEXT[usize::from(d.promote_fx_lights.min(2))].0, vreset(u::VIDEO_ROW_PROMOTE_FX_LIGHTS));
            });
        }
        let dynamic_gi = gi_sources & crate::renderer::GI_DYNAMIC != 0;
        if mode != 0 {
            rows.cvar_slider("Dynamic GI strength",
                "Bounce light from transient gameplay lights only: sabers, blaster bolts, explosions. 0 = off, 1 = unscaled. Changes settle over a moment. World GI is not scaled.",
                "r_dynamicGI", self.cv_f("r_dynamicGI"), 0.0, 10.0, 0.05);
            rows.segmented_last(1.0);
            rows.pending_key("dynamic_gi");
        }
        if developer && v.dynamic_lights != DynamicLightsMode::Off {
            rows.subsettings(|rows| {
                if matches!(v.dynamic_lights, DynamicLightsMode::PerPixelForwardPlus | DynamicLightsMode::RayTracedHardware) {
                    rows.cvar_choice("Dynamic light falloff", "Stock JKA or inverse-square with a smooth finite radius.", "r_dynamicLightFalloff", &[("0", "JKA"), ("1", "Inverse square")], &v.dynamic_light_falloff.to_string());
                }
                if v.dynamic_lights == DynamicLightsMode::RayTracedHardware {
                    self.rt_lighting_rows(rows);
                }
                self.moving_light_debug_rows(rows);
            });
        }

        if world_gi || dynamic_gi {
            rows.section("GI status & tuning");
            rows.note("Method 4: independent realtime world/dynamic histories. Cached World GI automatically uses a persistent sparse path-traced bake; its live dynamic companion uses method 4.", Tone::Faint);
            if world_gi && mode == 1 && dynamic_gi {
                rows.note("Cached world bounce remains resident while transient surfel GI starts and stops.", Tone::Faint);
            }
            if world_gi && mode != 2 {
                rows.note("World bounce may overlap indirect light already in the authored lightmap.", Tone::Faint);
            }
            if world_gi && mode == 1 {
                rows.note("Cached World GI uses an independent lightmap receiver; fragment mode 5 is supported. First enable may require the pending renderer update; toggling with a prepared hit table is live.", Tone::Faint);
            }
            if dynamic_gi || (world_gi && mode != 1) {
                rows.note("Realtime shaded GI still requires hardware ray queries and fragment mode 1. Cached World GI is independent.", Tone::Faint);
            }
            if developer {
                if world_gi && mode == 1 {
                    if dynamic_gi {
                        rows.note("Realtime receiver: Surfels: lightmap space (method 4).", Tone::Faint);
                        rows.subsettings(|rows| self.gi_detail_rows(rows, developer, 4));
                    }
                } else {
                    rows.cvar_dropdown("Realtime GI method",
                        "Surfel receiver selection. Material space currently covers planar affine charts only. Method 4 supports independent realtime histories.",
                        "r_rcMethod", &[("3", "Surfels: screen space"), ("4", "Surfels: lightmap space"), ("5", "Surfels: material space")], &crate::renderer::rc_method().to_string());
                    rows.subsettings(|rows| self.gi_detail_rows(rows, developer, crate::renderer::rc_method()));
                }
            }
        }
        self.shadow_rows(rows, &d, developer);

        rows.section("Ambient occlusion");
        let ao = v.ambient_occlusion_mode();
        rows.cvar_choice("Ambient occlusion", "Baked combines cached BSP occlusion with MD3/GLM AO fields. Realtime uses full-resolution screen-space AO.",
            "r_ambientOcclusion", &[("0", "Off"), ("2", "Baked"), ("3", "Realtime")],
            match ao { 1 | 2 => "2", 3 => "3", _ => "0" });
        if ao == 1 || ao == 2 {
            rows.subsettings(|rows| self.baked_ao_rows(rows, &d, developer));
        }


        rows.section("Models");
        let current = position(&AMBIENT, &v.entity_ambient_lighting, 0);
        rows.choice(step(u::VIDEO_ROW_ENTITY_AMBIENT_LIGHTING, current), "Entity ambient lighting",
            "How moving objects pick up room light. Players, NPCs and moveable objects take on the room's ambient light as they move through the map.",
            "r_entityAmbientLighting", &labels(&AMBIENT_TEXT), current);
        rows.append_help(&modes(&AMBIENT_TEXT));
        rows.reset_by(AMBIENT_TEXT[position(&AMBIENT, &d.entity_ambient_lighting, 0)].0,
            vreset(u::VIDEO_ROW_ENTITY_AMBIENT_LIGHTING));

        if developer {
            rows.section("Experiments & other");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video_selected = u::VIDEO_ROW_WORLD_LIGHTING;
                app.set_world_lighting_quality(k);
            }),
            "BSP shading",
            "Base BSP shading path, independent of the relighting mode. Fullbright draws every surface at full brightness with no lighting, so the map looks flatter and brighter, not darker. Vertex light uses BSP vertex colors; BSP lightmaps uses the normal authored baked-lightmap path.",
            "r_fullbright", &["Fullbright", "Vertex light", "BSP lightmaps"], world_lighting(v));
        rows.reset_by(["Fullbright", "Vertex light", "BSP lightmaps"][world_lighting(&d)],
            vreset(u::VIDEO_ROW_WORLD_LIGHTING));

        self.sky_lighting_diagnostics(rows);
        rows.section("Source .map preview");
        rows.switch(step(u::VIDEO_ROW_MAP_LIGHT_SIMULATION, usize::from(v.map_light_simulation)), ".map light simulation",
            "Light entities of an editable .map file. When viewing a source .map, approximate authored light and lightJunior entities with clustered lighting. Never adds lamps to compiled BSP maps; independent of Relight map.",
            "", v.map_light_simulation);
        rows.reset_by(on_off(d.map_light_simulation), vreset(u::VIDEO_ROW_MAP_LIGHT_SIMULATION));

        }

        ("Lighting".to_owned(), "Light sources, indirect light, ambient occlusion and shadows.".to_owned())
    }

    fn lamp_light_rows(&self, rows: &mut Rows, d: &VideoSettings, relit: bool) {
        let v = &self.video;
        rows.choice(step(u::VIDEO_ROW_EMISSIVE_AREA_LIGHTS, usize::from(v.emissive_area_lights)), "Shader source: authored surfacelight",
            "Use mapper-authored q3map_surfacelight fixtures for added direct light and World GI (surfel methods). This is an individual source category, not a master switch.",
            "r_emissiveAreaLights", &crate::ui::MAP_LIGHT_GAIN_LABELS, usize::from(v.emissive_area_lights));
        rows.reset_by(crate::ui::MAP_LIGHT_GAIN_LABELS[usize::from(d.emissive_area_lights)], vreset(u::VIDEO_ROW_EMISSIVE_AREA_LIGHTS));
        rows.disable_last(!relit);
        rows.choice(step(u::VIDEO_ROW_PROMOTE_SHADER_GLOW, usize::from(v.promote_shader_glow)), "Shader source: glow stages",
            "Surfaces with the JKA glow marker emit light. Texture colour/energy and actual BSP surface geometry determine the light.",
            "r_promoteShaderGlow", &crate::ui::MAP_LIGHT_GAIN_LABELS, usize::from(v.promote_shader_glow));
        rows.reset_by(crate::ui::MAP_LIGHT_GAIN_LABELS[usize::from(d.promote_shader_glow)], vreset(u::VIDEO_ROW_PROMOTE_SHADER_GLOW));
        rows.disable_last(!relit);
        rows.choice(step(u::VIDEO_ROW_PROMOTE_SHADER_ADDITIVE, usize::from(v.promote_shader_additive)), "Shader source: additive stages",
            "Visible additive emission stages emit light. GL_ONE GL_ONE or SRC_ALPHA ONE: broader than glow, useful for legacy emissive materials never tagged for Dynamic Glow.",
            "r_promoteShaderAdditive", &crate::ui::MAP_LIGHT_GAIN_LABELS, usize::from(v.promote_shader_additive));
        rows.reset_by(crate::ui::MAP_LIGHT_GAIN_LABELS[usize::from(d.promote_shader_additive)], vreset(u::VIDEO_ROW_PROMOTE_SHADER_ADDITIVE));
        rows.disable_last(!relit);
        rows.choice(step(u::VIDEO_ROW_PROMOTE_SHADER_EMISSIVE, usize::from(v.promote_shader_emissive)), "Shader source: emissive maps",
            "Emissive companion textures emit light. _emissive/_emission/_emit/_glow maps; mostly-black masks are energy/coverage weighted so the surface is not a full-white emitter.",
            "r_promoteShaderEmissive", &crate::ui::MAP_LIGHT_GAIN_LABELS, usize::from(v.promote_shader_emissive));
        rows.reset_by(crate::ui::MAP_LIGHT_GAIN_LABELS[usize::from(d.promote_shader_emissive)], vreset(u::VIDEO_ROW_PROMOTE_SHADER_EMISSIVE));
        rows.disable_last(!relit);
        const ESTIMATES: [&str; 4] = ["Texture", "Area floor", "Lightgrid fit", "Lightmap fit"];
        rows.choice(step(u::VIDEO_ROW_GLOW_LIGHT_ESTIMATE, usize::from(v.glow_light_estimate)), "Shader source strength estimate",
            "How glow, additive and emissive sources get their strength. Texture: brightness x surface area, so tiny bulbs are weak. Area floor: every fixture emits at least like a 32x32 panel. Lightgrid fit / Lightmap fit: measure the authored light around the fixture in the BSP lightgrid or original lightmap; fixtures without a reliable fit keep Texture. Strength steps above multiply the result.",
            "r_glowLightEstimate", &ESTIMATES, usize::from(v.glow_light_estimate.min(3)));
        rows.reset_by(ESTIMATES[usize::from(d.glow_light_estimate.min(3))], vreset(u::VIDEO_ROW_GLOW_LIGHT_ESTIMATE));
        rows.disable_last(!relit);
    }

    fn baked_ao_rows(&self, rows: &mut Rows, d: &VideoSettings, developer: bool) {
        let v = &self.video;
        let current = position(&AO_SAMPLES, &v.static_bsp_ao_samples, 2);
        if developer {
        rows.choice(step(u::VIDEO_ROW_BAKED_AO_SAMPLES, current), "Baked AO samples",
            "Rays cast per bake point. More samples remove blotchiness and make the bake take proportionally longer.",
            "r_staticBspAoSamples", &["8", "16", "32", "64", "128"], current);
        rows.reset_by(&d.static_bsp_ao_samples.to_string(), vreset(u::VIDEO_ROW_BAKED_AO_SAMPLES));
        }
        // Two quality steps over the stored texel size (1|2|4|8 stay valid for
        // the console and old cfgs): 1 and 2 read as High, 4 and 8 as Low.
        rows.cvar_choice("Baked AO quality",
            "High resolves finer contact detail but makes the bake much longer. Same on every surface regardless of the map's lightmap scale.",
            "r_staticBspAoTexel", &[("4", "Low"), ("1", "High")],
            if v.static_bsp_ao_texel <= 2 { "1" } else { "4" });
        rows.cvar_slider("Baked AO strength", "How dark baked occlusion may get.",
            "r_staticBspAoStrength", v.static_bsp_ao_strength as f32, 0.0, 100.0, 5.0);
        if !developer {
            return;
        }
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

    fn shadow_rows(&self, rows: &mut Rows, d: &VideoSettings, developer: bool) {
        let v = &self.video;
        rows.section("Shadows");
        let current = position(&SHADOWS, &v.dynamic_shadows.menu_mode(), 0);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(mode) = SHADOWS.get(k) { app.set_cv("cg_shadows", mode.config_value()); }
            }), "Shadows",
            "One setting for moving-entity shadows, independent of original or relit world lighting.",
            "cg_shadows", &labels(&SHADOWS_TEXT), current);
        rows.append_help(&modes(&SHADOWS_TEXT));
        rows.reset_by(SHADOWS_TEXT[position(&SHADOWS, &d.dynamic_shadows.menu_mode(), 0)].0, vreset(u::VIDEO_ROW_DYNAMIC_SHADOWS));
        if developer {
            rows.switch(step(u::VIDEO_ROW_LOCAL_LIGHT_SHADOWS, usize::from(v.local_light_shadows)), "Local light shadows",
                "Cached cubemap shadows for static map lights. Ray traced dynamic lights independently include transient RT shadows.",
                "r_localLightShadows", v.local_light_shadows);
            rows.reset_by(on_off(d.local_light_shadows), vreset(u::VIDEO_ROW_LOCAL_LIGHT_SHADOWS));
        }
        if v.dynamic_shadows.menu_mode() == DynamicShadowsMode::Realistic {
            rows.subsettings(|rows| {
                self.shared_shadow_strength_row(rows);
                if v.active_relighting_mode() == 1 {
                    rows.cvar_switch("Realtime nearby world shadows",
                        "World shadows within 150 m are drawn live by the shadow maps instead of staying baked. Slower.",
                        "r_bakedLiveWorldShadows", v.baked_live_world_shadows);
                }
            });
            self.lamp_shadow_rows(rows, d);
        }
        if v.effective_shadow_mode().is_csm() {
            rows.cvar_choice("Sun shadow map resolution", "Per-cascade resolution of the sun's world shadow maps (4 cascades out to 150 m), used by Realtime relighting. Higher is sharper; GPU memory is about 224 MiB at 2048 and 900 MiB at 4096.",
                "r_shadowMapSize", &[("512", "512"), ("1024", "1024"), ("2048", "2048"), ("4096", "4096")], &v.shadow_map_size.to_string());
        }
        let realistic = v.dynamic_shadows.menu_mode() == DynamicShadowsMode::Realistic;
        if realistic {
            rows.subsettings(|rows| {
                rows.cvar_choice("Maximum shadow lights", "1 = strongest source. 2–4 = sunlight and additional independent local lights.", "r_capsuleShadowMaxLights", &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")], &v.capsule_shadow_max_lights.to_string());
                rows.cvar_slider("Direct shadow strength", "Direct skeletal shadow strength.", "r_capsuleShadowDirectStrength", v.capsule_shadow_direct_strength, 0.0, 3.0, 0.01);
                rows.cvar_slider("Shadow map resolution", "Tile resolution for the nearest characters; farther characters step down to 1/2 and 1/4 of it.", "r_characterShadowMapSize", f32::from(v.character_shadow_map_size), 32.0, 1024.0, 32.0);
                rows.cvar_slider("Shadow map softness", "Penumbra width. 0 = hard edges; higher values soften faster with distance from the caster.", "r_characterShadowSoftness", v.character_shadow_softness, 0.0, 4.0, 0.05);
                rows.cvar_slider("Shadow map tiles", "Full-size atlas slots. Far characters share a slot (4 at 1/2, 16 at 1/4 resolution). Characters that do not fit cast no shadow. Sizes the atlas.", "r_characterShadowMaxTiles", f32::from(v.character_shadow_max_tiles), 1.0, 64.0, 1.0);
                rows.cvar_choice("Shadow map blur quality", "Penumbra gather taps.", "r_characterShadowBlurQuality", &[("0", "Low"), ("1", "Medium"), ("2", "High")], &v.character_shadow_blur_quality.to_string());
            });
        }

        if realistic && developer {
        rows.switch(step(u::VIDEO_ROW_CONTACT_SHADOWS, usize::from(v.contact_shadows)), "Sun screen-space contact shadows",
            "Fine sun shadows where objects meet the ground. Marches a short ray from each pixel toward the map's sun through the depth buffer and darkens pixels a nearby on-screen surface blocks. Screen-space: occluders past the screen edge cast nothing. Needs a map with an authored sun.",
            "r_contactShadows", v.contact_shadows);
        rows.reset_by(on_off(d.contact_shadows), vreset(u::VIDEO_ROW_CONTACT_SHADOWS));
        if developer && v.contact_shadows {
            rows.subsettings(|rows| rows.cvar_switch("Contact shadow debug view", "Visualize why the directional contact ray is rejected.", "r_contactShadowDebug", self.cv("r_contactShadowDebug") == "1"));
        }
        }
    }

    fn shared_shadow_strength_row(&self, rows: &mut Rows) {
        let v = &self.video;
        rows.cvar_slider("Map shadow strength",
            "Strength of conventional map shadows. Skeletal direct shadow strength is set separately below.",
            "r_sunShadowStrength", v.sun_shadow_strength, 0.0, 1.0, 0.01);
    }

    fn lamp_shadow_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.section("Lamps that cast shadows");
        rows.note("Selected sources cast shadows without adding light or requiring relighting. Use at least two maximum shadow lights for independent capsule lamp shadows.", Tone::Faint);
        rows.subsettings(|rows| {
        let on = |bit: u32| u32::from(v.baked_local_sources) & bit != 0;
        let lamp = |rows: &mut Rows, row: usize, bit: u32| {
            rows.reset_by(on_off(u32::from(d.baked_local_sources) & bit != 0), vreset(row));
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
        });

    }
}
