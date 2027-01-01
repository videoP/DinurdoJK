//! Setup > Video > Effects, natively: FX cadence and LOD, sabers, flares,
//! water wake, blood & gore, Fluid Ninja diagnostics and reflections (egui
//! `egui_effects`, `egui_water_wake`, `egui_ninja_effects`,
//! `egui_reflections`).
use super::video::{act, step, VideoId};
use super::video_lighting::{on_off, vreset};
use super::{Id, Rows, Value};
use crate::app::egui_settings::{PHYS_DISMEMBERMENT, PHYS_DISMEMBER_STYLE};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{Ghoul2SkinningMode, ReflectionQuality, SaberMarkMode};

const FX_LEGACY_SLIDER: f32 = crate::fx::FX_FPS_MAX as f32 + 1.0;
const FX_PHYSICS: [u32; 3] = [crate::fx::FX_PHYSICS_OFF, crate::fx::FX_PHYSICS_AUTHORED, crate::fx::FX_PHYSICS_ALL];
const FX_LOD: [u32; 3] = [crate::fx::FX_LOD_OFF, crate::fx::FX_LOD_AUTHORED, crate::fx::FX_LOD_ADAPTIVE];
const SABER_MARKS: [SaberMarkMode; 3] = [SaberMarkMode::Off, SaberMarkMode::Legacy, SaberMarkMode::Enhanced];
const REFLECTIONS: [ReflectionQuality; 6] = [
    ReflectionQuality::Off, ReflectionQuality::Legacy, ReflectionQuality::Low,
    ReflectionQuality::Medium, ReflectionQuality::High, ReflectionQuality::Ultra,
];
const REFLECTION_LABELS: [&str; 6] = ["Off", "Legacy", "Low", "Medium", "High", "Ultra"];

const NINJA_CVARS: &[&str] = &[
    "r_ninjaFireReactions", "r_ninjaFirePromote", "r_ninjaSmokePromote", "r_ninjaFireFlicker", "r_ninjaFireAirflow",
    "r_ninjaFireCollision", "r_ninjaFireEmbers", "r_ninjaFireHeatHaze",
];

fn fx_fps_text(fps: u32) -> String {
    if fps == crate::fx::FX_FPS_LEGACY_JKA { "Legacy (per-frame)".to_owned() } else { format!("{fps} Hz") }
}

fn position<T: PartialEq>(options: &[T], value: &T, fallback: usize) -> usize {
    options.iter().position(|o| o == value).unwrap_or(fallback)
}

fn command(id: VideoId) -> Id {
    id.into()
}

impl App {
    pub(super) fn effects_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("Effects");
        rows.cvar_choice("FX FPS game",
            "Which game uses the fixed FX cadence. The excluded game uses the legacy per-frame FX path without changing your saved rate or scope.",
            "cg_fxFPSGame", &[("1", "JKA only"), ("2", "JK2 only"), ("0", "Both")], &v.fx_fps_game.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_FX_FPS_GAME));
        let fixed = crate::fx::fx_fps_game_enabled(v.fx_fps_game, self.fs_roots.active_jk2.is_some());
        let slider = if v.fx_fps == crate::fx::FX_FPS_LEGACY_JKA { FX_LEGACY_SLIDER }
            else { v.fx_fps.clamp(crate::fx::FX_FPS_MIN, crate::fx::FX_FPS_MAX) as f32 };
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                let fps = if n >= FX_LEGACY_SLIDER { crate::fx::FX_FPS_LEGACY_JKA }
                    else { (n.round() as u32).clamp(crate::fx::FX_FPS_MIN, crate::fx::FX_FPS_MAX) };
                app.set_cv("cg_fxFPS", &fps.to_string());
            }),
            "FX FPS",
            "Fixed FX worker update rate. Also samples projectile/trail emission. Worker snapshots are prepared asynchronously while the renderer reuses the last completed FX visuals; authored EFX lifetimes and counts are preserved. The far-right Legacy end updates synchronously every frame.",
            "cg_fxFPS", slider, crate::fx::FX_FPS_MIN as f32, FX_LEGACY_SLIDER, 1.0);
        rows.display_last(&fx_fps_text(v.fx_fps));
        rows.reset_by(&fx_fps_text(d.fx_fps), vreset(u::VIDEO_ROW_FX_FPS));
        rows.disable_last(!fixed);
        rows.cvar_choice("FX FPS scope",
            "Which effects follow the FX FPS. Continuous (default) only resamples projectile/trail EFX whose stock density follows render FPS. All frame-driven also applies it to eligible stock presentation-frame effects such as legacy saber wall sparks and mark sampling. Authored .efx count/life/delay values are respected.",
            "cg_fxFPSScope", &[("0", "Continuous"), ("1", "All frame-driven")], &v.fx_fps_scope.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_FX_FPS_SCOPE));
        rows.disable_last(!fixed);

        let current = position(&FX_PHYSICS, &v.fx_physics, 1);
        rows.choice(step(u::VIDEO_ROW_FX_PHYSICS, current), "FX physics",
            "World collision for bouncing EFX debris. Particles, tails and emitters bounce off the map using the exact OpenJK collision world, spawn their authored impact effects and stop when they settle. Off lets them fly through walls. Authored (default) traces only primitives marked expensivePhysics (rock falls, dust, debris). All traces every primitive with physics enabled (glass, sparks): one collision trace per such particle per frame on the FX thread. Stock level 1 behaves like Off.",
            "fx_physics", &["Off", "Authored", "All"], current);
        rows.reset_by(["Off", "Authored", "All"][position(&FX_PHYSICS, &d.fx_physics, 1)], vreset(u::VIDEO_ROW_FX_PHYSICS));
        let current = position(&FX_LOD, &v.fx_lod, 2);
        rows.choice(step(u::VIDEO_ROW_FX_LOD, current), "FX LOD",
            "Spawn-time EFX level of detail. Live particles are never thinned. Off is stock. Authored honors the cullRange effect authors put on smoke, sparks, fire and impacts (stock OpenJK ignores it). Adaptive (default) also spawns fewer particles/tails whose elements project to only a few pixels; near or large effects stay as authored. Sounds, camera shakes, lights and single sparks are never reduced.",
            "fx_lod", &["Off", "Authored", "Adaptive"], current);
        rows.reset_by(["Off", "Authored", "Adaptive"][position(&FX_LOD, &d.fx_lod, 2)], vreset(u::VIDEO_ROW_FX_LOD));
        rows.cvar_slider("FX LOD scale",
            "Multiplies every authored EFX cullRange. Like model LOD scale (default 5; 1 is the raw, short authored range). Also shifts where Adaptive FX LOD starts thinning particles. Needs FX LOD Authored or Adaptive.",
            "r_fxLodScale", v.fx_lod_scale, 0.5, 20.0, 0.1);
        rows.disable_last(v.fx_lod == crate::fx::FX_LOD_OFF);
        rows.cvar_slider("Wall mark count",
            "Retained authored EFX wall marks. Default 100; zero disables them. BSP marks appear only on markable surfaces.",
            "r_markcount", v.mark_count as f32, 0.0, 4096.0, 1.0);
        rows.cvar_slider("Vehicle wingtip vortices",
            "Condensation trails off the wingtips of flying vehicles in turns and pull-ups, strongest in tight ones. Higher is thicker and longer. 0 is off (no cost).",
            "r_vehicleVortices", v.vehicle_vortices, 0.0, 2.0, 0.05);
        rows.preset_key(R::Cvar("r_vehicleVortices"));
        if jka_ninja::INCLUDED {
            rows.cvar_choice("Vortex look",
                "Smoke rolls up behind each wingtip, simulated by Fluid Ninja for the three nearest vehicles. Lines are thin and cheaper.",
                "r_vehicleVortexSmoke", &[("0", "Lines"), ("1", "Smoke")], if v.vehicle_vortex_smoke { "1" } else { "0" });
            rows.preset_key(R::Cvar("r_vehicleVortexSmoke"));
            rows.disable_last(v.vehicle_vortices <= 0.0);
        }
        rows.cvar_choice("Vehicle wing vapor",
            "Vapor condenses over the wings of flying vehicles in hard turns, thicker in harder ones. Only on models with flat wings, such as the X-wing and Z-95. Off has no cost.",
            "r_vehicleWingVapor", &[("0", "Off"), ("1", "On")], if v.vehicle_wing_vapor { "1" } else { "0" });
        rows.cvar_choice("Force Speed trail",
            "Classic leaves two afterimages behind a player using Force Speed. Modern smears the model along its own movement and, while Motion blur is on, blurs the world more as you run.",
            "cg_speedTrail", &[("0", "Off"), ("1", "Classic"), ("2", "Modern")], &self.speed_trail.to_string());
        rows.cvar_choice("Force Protect",
            "Legacy is the original green shader. Web is a net of light, Plasma is frayed strands and haze, and Dune blurs and tints the player's own image where a hit lands, like the shields in the Dune films.",
            "cg_forceProtectStyle", &[("0", "Legacy"), ("1", "Web"), ("2", "Plasma"), ("3", "Dune")], &self.force_protect_style.to_string());

        rows.cvar_choice("Force Absorb",
            "When a player absorbs a Force attack, Legacy flashes the original blue shield. Undertow draws ripples inward, Vortex spirals into a bright core, and Mirror sweeps reflections across the body.",
            "cg_forceAbsorbStyle", &[("0", "Legacy"), ("1", "Undertow"), ("2", "Vortex"), ("3", "Mirror")], &self.force_absorb_style.to_string());
        rows.cvar_choice("Always show Absorb",
            "Keep the Force Absorb shield, in the style chosen above, on a player for as long as the power is active, instead of only when it absorbs a Force attack. Base Enhanced servers ignore this.",
            "cg_alwaysShowAbsorb", &[("0", "Off"), ("1", "On")], if self.always_show_absorb { "1" } else { "0" });

        rows.cvar_choice("Force Rage",
            "Legacy uses the original red electricity. Bloodlust sends a double heartbeat through crimson veins. With Fluid Ninja, nearby players also flicker with dark red flames.",
            "cg_forceRageStyle", &[("0", "Legacy"), ("1", "Bloodlust")], &self.force_rage_style.to_string());

        rows.cvar_choice("Force Grip",
            "JKA shows red puffs. JK2 adds a glowing copy of the outstretched arm. Spectral projects a larger crimson hand. Crush draws wisps into the palm and pulses around the victim's throat.",
            "cg_forceGripStyle", &[("0", "JKA"), ("1", "JK2"), ("2", "Spectral"), ("3", "Crush")], &self.force_grip_style.to_string());

        rows.cvar_choice("Force Boon",
            "The glow around a player with the Force Boon or a Light or Dark Enlightenment. Legacy is the original shell. Living Force puts the same starburst inside the player and lets Force stream in over the floor and up the body, most while the Force Boon refills it. Light radiates outwards, Dark swallows light.",
            "cg_forceBoonStyle", &[("0", "Legacy"), ("1", "Living Force")], &self.force_boon_style.to_string());

        rows.section("Sabers & flares");
        rows.cvar_dropdown("Saber blades",
            "Classic is the OpenJK-compatible chain of glow sprites. The others draw each blade as one glowing beam, with core and glow fitted to that film. Luke (ROTJ) has a white core inside a second, full-colour layer. Applies to every player's saber on your screen; blade colours stay their own.",
            "r_modernSabers", &SABER_BLADES, &v.modern_sabers.to_string());
        rows.reset_by(crate::fx::system::saber_style_name(d.modern_sabers), vreset(u::VIDEO_ROW_MODERN_SABERS));
        rows.cvar_slider("Saber flicker",
            "How much every lit saber blade flickers, Classic or not. 1 is the stock strength, 0 is a steady blade. Also calms or wakes the crackle of Kylo's blade.",
            "r_saberFlicker", crate::fx::system::saber_flicker(), 0.0, 2.0, 0.05);
        rows.cvar_slider("Saber heat haze",
            "Strength of the hot air that bends the scene behind every lit saber blade, Classic or not. 0 is off.",
            "r_saberHeatHaze", crate::renderer::saber_heat_haze(), 0.0, 3.0, 0.05);
        rows.cvar_choice("Legacy saber core",
            "Core drawn inside legacy sabers. Original = normal OpenJK core only; SBAK = thin pulsing 0.8..0.9-unit core only; Both = normal plus thin pulsing core; Glow only = neither core. The legacy glow remains in every mode. Only for Classic blades.",
            "r_saberCoreMode", &[("0", "Original"), ("1", "SBAK"), ("2", "Both"), ("3", "Glow only")], &v.saber_core_mode.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_SABER_CORE_MODE));
        rows.disable_last(v.modern_sabers > 0);
        let flares = v.world_flare_mode();
        rows.cvar_choice("Map flares",
            "Authored BSP world flares. Off hides them; Legacy keeps the original textured shader sprites; Enhanced replaces their look with a mu6k/ShaderToy-style procedural lens flare. Authored position, BSP tint, shader image/color, occlusion and fog remain in use. Saber clash flares are separate.",
            "r_flares", &[("0", "Off"), ("1", "Legacy"), ("2", "Enhanced")], &flares.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_FLARES));
        let enhanced = flares == 2;
        rows.cvar_slider("Enhanced flare intensity",
            "Brightness of Enhanced lens flares. 0% hides lens light, 12% is the balanced default, 100% is the unscaled contribution. Multiplies authored tint after the lens equations. Legacy and saber flares are unaffected.",
            "r_flareEnhancedIntensity", v.flare_enhanced_intensity, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.0}%", v.flare_enhanced_intensity * 100.0));
        rows.disable_last(!enhanced);
        rows.cvar_slider("Enhanced flare source strength",
            "Bright peak at the light source. Independent of the broad wash, so the origin can be bright without filling the screen. 1.0x = original peak; 3.0x = default. Legacy is unaffected.",
            "r_flareEnhancedCore", v.flare_enhanced_core, 0.0, 8.0, 0.1);
        rows.display_last(&format!("{:.1}x", v.flare_enhanced_core));
        rows.disable_last(!enhanced);
        rows.cvar_slider("Enhanced flare wash",
            "Broad screen-filling haze of Enhanced flares. 0% keeps the localized lens/ghost features without the veil; 10% is the balanced default; 100% is the full ported wash.",
            "r_flareEnhancedWash", v.flare_enhanced_wash, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.0}%", v.flare_enhanced_wash * 100.0));
        rows.disable_last(!enhanced);
        rows.cvar_slider("Enhanced flare localization",
            "Screen-distance falloff of Enhanced flares. 0% keeps the broad Shadertoy footprint; 70% is the balanced default; 100% confines lens and wash close to the source.",
            "r_flareEnhancedLocality", v.flare_enhanced_locality, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.0}%", v.flare_enhanced_locality * 100.0));
        rows.disable_last(!enhanced);
        rows.switch(step(u::VIDEO_ROW_SABER_FLARES, usize::from(v.saber_flares)), "Saber flares",
            "The screen-space saber clash flash. Other impact EFX, sounds and marks are unaffected.",
            "r_saberFlares", v.saber_flares);
        rows.reset_by(on_off(d.saber_flares), vreset(u::VIDEO_ROW_SABER_FLARES));
        rows.switch(step(u::VIDEO_ROW_SABER_IMPACT_FX, usize::from(v.saber_impact_fx)), "Saber impact effects",
            "Authored saber hit/block EFX. Sparks, smoke and EFX-owned lights; off hides the whole tagged impact-effect tree while leaving blades, flares, sounds and saber marks alone. Live impact primitives are kept, so toggling while a demo is paused A/Bs the same frozen FX population.",
            "", v.saber_impact_fx);
        rows.reset_by(on_off(d.saber_impact_fx), vreset(u::VIDEO_ROW_SABER_IMPACT_FX));
        let current = position(&SABER_MARKS, &v.saber_marks, 1);
        rows.choice(step(u::VIDEO_ROW_SABER_MARKS, current), "Saber marks",
            "Saber/world contact presentation. Legacy follows OpenJK: contact once per presentation frame, a 10-second burn/glow mark and 100 ms saberhitwall audio debounce. Enhanced is a smooth molten-surface effect: movement lays a curved melt path, holding the blade still accumulates heat, widens and raises the molten lips, sags under gravity and grows sludge/drips before cooling to a dark scar. FX FPS does not control saber/world marks. Presentation only.",
            "", &["Off", "Legacy", "Enhanced"], current);
        rows.reset_by(["Off", "Legacy", "Enhanced"][position(&SABER_MARKS, &d.saber_marks, 1)], vreset(u::VIDEO_ROW_SABER_MARKS));

        self.water_wake_rows(rows);
        self.gore_rows(rows, &d);
        self.ninja_effect_rows(rows);
        self.reflection_rows(rows, &d);
        ("Effects".to_owned(), "Particles, saber effects, water wake, flares and reflections.".to_owned())
    }

    fn water_wake_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let ocean = &v.ocean_settings;
        rows.section("Water wake");
        rows.cvar_choice("Water wake",
            "Player wakes on every water type. Off disables all player wakes, including the Fluid Ninja river and ocean wake. Legacy uses the animated JKA wake on unpromoted water and the shared Fluid Ninja wake on lakes, Tidewater, Ninja rivers and Ninja ocean. Enhanced applies lake ripple normals to vanilla water instead of the wake shader and enables promoted-water deformation (lakes). Enhanced also enables full-resolution lava and slime wakes. Ambient wave foam is unchanged.",
            "cg_waterwake", &[("0", "Off"), ("1", "Legacy"), ("2", "Enhanced")], &v.water_wake.to_string());
        if v.water_wake == 0 {
            return;
        }
        rows.cvar_slider("Bullet / explosion ripples",
            "Ripples from shots and explosions. Bullets and explosions disturb water and lava through the player wake (japro sailing route). 1 = japro's strengths, 0 off. Needs Water wake on; lava and slime require Enhanced.",
            "cg_waterImpactStrength", v.water_impact_strength, 0.0, 4.0, 0.05);
        rows.display_last(&format!("{:.2}x", v.water_impact_strength));
        if jka_ninja::INCLUDED {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.tidewater.ninja_wake_height = n) }),
                "Wake height", "How far the Fluid Ninja wake raises the Tidewater ocean's surface. 1 is Fluid Ninja's own strength; 0 keeps the surface flat, with ripples and foam only. Lakes and rivers draw ripples and foam without it.",
                "r_tidewaterNinjaWakeHeight", ocean.tidewater.ninja_wake_height, 0.0, 10.0, 0.25);
            rows.set_default(Some(Value::Number(crate::ocean::OceanSettings::default().tidewater.ninja_wake_height)));
        }
        if v.water_wake != 2 {
            return;
        }
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.video.ocean_settings.interaction = on;
                app.commit_ocean_settings();
            }),
            "Player water deformation",
            "Players push the water surface. Lake surfaces. Requires Enhanced wake.",
            "", ocean.interaction);
        if ocean.interaction {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.video.ocean_settings.interaction_strength = n.max(0.0);
                    app.commit_ocean_settings();
                }),
                "Deformation strength",
                "How far players push the water. Applies to all water renderers.",
                "", ocean.interaction_strength, 0.0, 20.0, 0.1);
        }
    }

    fn gore_rows(&self, rows: &mut Rows, d: &u::VideoSettings) {
        let v = &self.video;
        let game = &self.audio.game;
        rows.section("Blood & gore");
        rows.cvar_choice("Blood effects",
            "Blood, pools, gore and gibs. Blood: animated Ninja blood, surface pools, SkinGore and a skull/brain gib. Blood + gibs: full jaPRO gib models with Ninja blood droplets/marks instead of the legacy trail and marks. SkinGore requires GPU Ghoul2 skinning; gibs need the gib MD3 assets. Dynamic gibs use the actual player model. Physical debris and detached-limb limits are under Physics.",
            "cg_blood", &[("0", "Off"), ("1", "Blood"), ("2", "Blood + gibs"), ("3", "Dynamic gibs")], &game.blood.to_string());
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.dismemberment = k.min(2) as u8;
                app.physics_menu_changed();
            }),
            "Dismemberment",
            "Which server-authored limbs may sever. OpenJK cg_dismember semantics: Limbs hides head/waist severing; Full permits every part. Never invents a client-side saber hit or changes gameplay.",
            "cg_dismember", &["Off", "Limbs", "Full"], usize::from(v.dismemberment.min(2)));
        rows.reset_by(["Off", "Limbs", "Full"][usize::from(d.dismemberment.min(2))],
            VideoId::Reset(R::Physics(PHYS_DISMEMBERMENT)));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.dismember_style = k.min(1) as u8;
                app.physics_menu_changed();
            }),
            "Sever style",
            "How limbs come off. Authored seam: the server's limb entity splits at the model's cap surfaces. Dynamic cut: the actual saber swing slices corpses on the client, one swing can take several parts, and pieces become ragdolls with SkinGore caps. Needs client physics and ragdolls; a swing that separates nothing leaves a gash. Presentation only.",
            "cg_dismemberStyle", &["Authored seam", "Dynamic cut"], usize::from(v.dismember_style.min(1)));
        rows.reset_by(["Authored seam", "Dynamic cut"][usize::from(d.dismember_style.min(1))],
            VideoId::Reset(R::Physics(PHYS_DISMEMBER_STYLE)));
        rows.disable_last(v.dismemberment == 0);
        rows.cvar_choice("Legacy burn marks",
            "Scorch marks kept per model. Applies when Blood effects are off; requires GPU Ghoul2 skinning (Optimizations).",
            "cg_ghoul2Marks", &[("0", "Off"), ("4", "4"), ("16", "16"), ("32", "32")], &game.g2_marks.to_string());
        rows.disable_last(!(v.ghoul2_skinning == Ghoul2SkinningMode::Gpu && game.blood == 0));
        if !jka_ninja::INCLUDED {
            rows.note("Ninja blood simulation and its test emitters require the private Fluid Ninja implementation.", Tone::Faint);
        }
        rows.buttons("Test Ninja blood on the presented player.", &[
            (command(act(|app, _| app.execute_command_line("ninjablood spurt"))), "Spurt", false),
            (command(act(|app, _| app.execute_command_line("ninjablood leak"))), "Leak", false),
            (command(act(|app, _| app.execute_command_line("ninjablood gush"))), "Gush", false),
            (command(act(|app, _| app.execute_command_line("ninjablood hit"))), "Impact", false),
            (command(act(|app, _| app.execute_command_line("ninjablood"))), "Stop bleeding", false),
        ]);
        let blood = jka_ninja::INCLUDED && crate::ninja_blood::enabled();
        for k in 0..5 {
            rows.button_enabled(k, blood);
        }
    }

    fn ninja_effect_rows(&self, rows: &mut Rows) {
        let ninja = jka_ninja::INCLUDED;
        rows.section("Fluid Ninja fire");
        if !ninja {
            rows.note("The private Fluid Ninja crate is not in this build; fire and fog diagnostics need it.", Tone::Faint);
        }
        rows.cvar_switch("Fire reactions",
            "You catch fire when the game says so. Burn in lava and map fires, and after a deadly explosion; smoke when it is over or while you disintegrate; blue smoke from your hands when you use Force lightning and all over when it hits you. Shown on the player you play or watch, in third person. Map flame jets become the Fluid Ninja flamethrower; the nearest two are simulated.",
            "r_ninjaFireReactions", crate::ninja_fire_reactions::enabled());
        rows.disable_last(!ninja);
        rows.cvar_switch("Promote authored fire effects",
            "Ninja fire for map flames. Replaces supported stationary ET_FX flames with Ninja fire and Burning Man sparks; the closest four eligible flames are simulated.",
            "r_ninjaFirePromote", crate::ninja_fire_debug::promote());
        rows.disable_last(!ninja);
        rows.cvar_switch("Promote authored smoke effects",
            "Ninja smoke for map smoke and steam. Replaces upright particle smoke from the two nearest eligible continuous map emitters once their volumes are ready.",
            "r_ninjaSmokePromote", crate::ninja_fire_debug::promote_smoke());
        rows.disable_last(!ninja);
        rows.cvar_slider("Smoke lifetime",
            "How long promoted EFX smoke lingers. 0.25x to 8x, default 1x.",
            "r_fxSmokeDurationScale", self.video.fx_smoke_duration_scale,
            crate::fx::SMOKE_DURATION_SCALE_MIN, crate::fx::SMOKE_DURATION_SCALE_MAX, 0.05);
        rows.display_last(&format!("{:.2}x", self.video.fx_smoke_duration_scale));
        rows.disable_last(!ninja);
        rows.buttons("Spawn a fire 96 units in front of the view.", &[
            (command(act(|app, _| app.execute_command_line("ninjafire bonfire"))), "Bonfire", false),
            (command(act(|app, _| app.execute_command_line("ninjafire candle"))), "Candle", false),
            (command(act(|app, _| app.execute_command_line("ninjafire torch"))), "Torch", false),
            (command(act(|app, _| app.execute_command_line("ninjafire logfire"))), "Log fire", false),
        ]);
        for k in 0..4 {
            rows.button_enabled(k, ninja);
        }
        rows.buttons("Player effects on the presented player.", &[
            (command(act(|app, _| app.execute_command_line("ninjafireon"))), "Burning Man", false),
            (command(act(|app, _| app.execute_command_line("ninjafireon smokingman"))), "Smoking Man", false),
            (command(act(|app, _| app.execute_command_line("ninjafireon smokingman2"))), "Smoking (always)", false),
            (command(act(|app, _| app.execute_command_line("ninjafireon fist"))), "Blue Fist", false),
        ]);
        for k in 0..4 {
            rows.button_enabled(k, ninja);
        }
        rows.buttons("Burning + Smoking Man (Fire Smoke demo key 3), and stopping effects.", &[
            (command(act(|app, _| app.execute_command_line("ninjafireon burningman3"))), "Burning + Smoking", false),
            (command(act(|app, _| app.execute_command_line("ninjafireon burningman3b"))), "Burning + Smoking (always)", false),
            (command(act(|app, _| app.execute_command_line("ninjafireoff"))), "Player effect off", false),
            (command(act(|app, _| app.execute_command_line("ninjafireclear"))), "Clear flames", false),
        ]);
        for k in 0..4 {
            rows.button_enabled(k, ninja);
        }
        rows.cvar_switch("Flickering fire light", "Animate the Burning Man light. Off restores steady intensity.",
            "r_ninjaFireFlicker", crate::ninja_fire_debug::flicker());
        rows.disable_last(!ninja);
        rows.cvar_switch("Airflow response", "Fire reacts to moving air. Thins the outer flame in fast air and flares as the airflow subsides.",
            "r_ninjaFireAirflow", crate::ninja_fire_debug::airflow_response());
        rows.disable_last(!ninja);
        rows.cvar_switch("Brush collision", "Fire collides with map brushes. Uses Fluid Ninja MeshField collision against solid map brushes.",
            "r_ninjaFireCollision", crate::ninja_fire_debug::collision());
        rows.disable_last(!ninja);
        rows.cvar_switch("Fire embers",
            "Falling embers from every Ninja fire. Fire Smoke flamethrower-turret embers: bright streaks and soft glowing dots that fall, bounce and settle on the floor.",
            "r_ninjaFireEmbers", crate::ninja_fire_debug::embers());
        rows.disable_last(!ninja);
        rows.cvar_switch("Heat haze",
            "Shimmer above Ninja flames. The scene behind them wavers in the rising hot air; the flames stay sharp.",
            "r_ninjaFireHeatHaze", crate::ninja_fire_debug::heat_haze());
        rows.disable_last(!ninja);

        rows.section("Snow");
        rows.cvar_choice("Snow footprints",
            "Footprints in snow and other media. Same choice as the Surface page; Ninja composite selects the Fluid Ninja painter and composite presentation when available.",
            "r_footprints", &[("off", "Off"), ("2d", "2D"), ("3d", "3D"), ("ninja", "Ninja"), ("ninja_composite", "Ninja composite")],
            self.video.footprints.config_value());
        rows.buttons("Restore the registered session defaults for Ninja fire.", &[
            (command(act(|app, _| {
                for name in NINJA_CVARS {
                    if let Some(def) = crate::app::commands::registry::cvar_registry().find(name) {
                        let default = def.entry.default.to_owned();
                        app.set_cv(name, &default);
                    }
                }
            })), "Reset Ninja diagnostics", false),
        ]);
    }

    fn reflection_rows(&self, rows: &mut Rows, d: &u::VideoSettings) {
        let v = &self.video;
        rows.section("Reflections");
        let current = position(&REFLECTIONS, &v.reflection_quality, 4);
        rows.dropdown(step(u::VIDEO_ROW_SSR, current), "Reflection quality",
            "Master reflection policy. Off removes optional tcGen environment stages but keeps genuinely translucent authored effects (such as custom glass), and strips opaque environment bases that have a diffuse replacement. Legacy keeps authored environment maps with no enhanced reflections; Low enables probes, Medium adds screen-space reflections, High adds one dynamically selected planar reflector, and Ultra raises SSR quality with up to four planar reflectors. Changes apply live, except raising to High/Ultra or crossing Off needs the map prepared again; until the pending renderer update the renderer runs the nearest quality the loaded map supports. Expensive techniques fall back automatically.",
            "r_reflectionQuality", &REFLECTION_LABELS, current);
        rows.reset_by(REFLECTION_LABELS[position(&REFLECTIONS, &d.reflection_quality, 4)], vreset(u::VIDEO_ROW_SSR));
        rows.pending_key("reflections");
    }
}

/// `r_modernSabers` values and their names.
const SABER_BLADES: [(&str, &str); 9] = {
    use crate::fx::system::SABER_STYLES as S;
    [("0", "Classic"), ("1", S[0].name), ("2", S[1].name), ("3", S[2].name), ("4", S[3].name),
        ("5", S[4].name), ("6", S[5].name), ("7", S[6].name), ("8", S[7].name)]
};
