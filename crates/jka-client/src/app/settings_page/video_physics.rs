//! Setup > Video > Physics, natively: Rapier simulation, ragdolls, soft
//! tissue, detached limbs, cloth, props, debris and diagnostics (egui
//! `egui_physics`).
use super::video::{act, act_n, act_text_n, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_settings::*;
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;

fn physics_bool(app: &mut App, field: u32, value: Value) {
    if let Value::Bool(on) = value {
        app.set_physics_menu_bool(field as u8, on);
    }
}

fn index(values: &[u32], value: u32, fallback: usize) -> usize {
    values.iter().position(|v| *v == value).unwrap_or(fallback)
}

fn preset(field: u8) -> VideoId {
    VideoId::Reset(R::Physics(field))
}

const RATES: [u32; 4] = [30, 60, 120, 240];
const SUBSTEPS: [u32; 4] = [1, 2, 4, 8];
const RAGDOLL_MAX: [u32; 5] = [2, 4, 8, 16, 32];
const RAGDOLL_LIFE: [u32; 5] = [5, 10, 20, 30, 60];
const DISMEMBER_MAX: [u32; 5] = [8, 16, 24, 48, 96];
const DISMEMBER_LIFE: [u32; 5] = [5, 10, 16, 30, 60];
const PROP_MAX: [u32; 5] = [32, 64, 96, 192, 384];
const DEBRIS_MAX: [u32; 5] = [64, 128, 192, 384, 768];
const DEBRIS_LIFE: [u32; 5] = [2, 5, 10, 20, 30];
const UNIFIED_CVARS: [&str; 8] = [
    "r_clothUnifiedSubsteps", "r_clothUnifiedCompliance", "r_clothUnifiedConstraintDamping", "r_clothUnifiedRadius",
    "r_clothUnifiedSOR", "r_clothUnifiedFrictionStatic", "r_clothUnifiedFrictionKinetic", "r_clothUnifiedMaxDepenetrationSpeed",
];

fn seconds(values: &[u32]) -> Vec<String> {
    values.iter().map(|v| format!("{v} s")).collect()
}

fn counts(values: &[u32]) -> Vec<String> {
    values.iter().map(u32::to_string).collect()
}

fn refs(labels: &[String]) -> Vec<&str> {
    labels.iter().map(String::as_str).collect()
}

impl App {
    pub(super) fn physics_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        rows.note("Client-only visual physics: OpenJK/JKA movement and server snapshots stay authoritative.", Tone::Faint);

        rows.section("Simulation");
        rows.switch(act_n(physics_bool, u32::from(PHYS_CLIENT_ENABLED)), "Client physics",
            "Master switch for client-side visual physics. Rapier handles rigid/ragdoll simulation, while cloth and jiggle use dedicated solvers. It never replaces authoritative JKA movement.",
            "", v.client_physics);
        rows.reset_by(on_off(d.client_physics), preset(PHYS_CLIENT_ENABLED));
        let labels: Vec<String> = RATES.iter().map(|r| format!("{r} Hz")).collect();
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&rate) = RATES.get(k) { app.video.client_physics_hz = rate; app.physics_menu_changed(); }
            }),
            "Simulation rate",
            "Fixed timestep of the visual solvers. 60 Hz is the baseline; higher rates improve fast secondary motion and contacts at additional CPU cost.",
            "", &refs(&labels), index(&RATES, v.client_physics_hz, 1));
        rows.reset_by(&format!("{} Hz", d.client_physics_hz), preset(PHYS_RATE));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = SUBSTEPS.get(k) { app.video.client_physics_max_substeps = n; app.physics_menu_changed(); }
            }),
            "Catch-up steps",
            "Fixed steps allowed after a slow frame. Caps spiral-of-death behavior without changing the fixed timestep.",
            "", &refs(&counts(&SUBSTEPS)), index(&SUBSTEPS, v.client_physics_max_substeps, 2));
        rows.reset_by(&d.client_physics_max_substeps.to_string(), preset(PHYS_MAX_SUBSTEPS));
        rows.switch(act_n(physics_bool, u32::from(PHYS_CCD)), "Continuous collision detection",
            "Stops fast bodies tunnelling through walls. Rapier CCD for fast-moving visual bodies and thin map geometry; individual bodies can still opt out.",
            "", v.client_physics_ccd);
        rows.reset_by(on_off(d.client_physics_ccd), preset(PHYS_CCD));
        rows.switch(act_n(physics_bool, u32::from(PHYS_SLEEPING)), "Sleeping",
            "Settled bodies stop costing solver time. Ragdolls, props and debris sleep until disturbed.",
            "", v.client_physics_sleeping);
        rows.reset_by(on_off(d.client_physics_sleeping), preset(PHYS_SLEEPING));

        rows.section("Ragdolls");
        rows.switch(act_n(physics_bool, u32::from(PHYS_RAGDOLLS)), "Ragdolls",
            "Articulated corpses and knockdowns. Corpses, Force Grip victims and short living knockback reactions use the client-only Rapier presentation while server movement remains authoritative.",
            "", v.ragdolls);
        rows.reset_by(on_off(d.ragdolls), preset(PHYS_RAGDOLLS));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = RAGDOLL_MAX.get(k) { app.video.ragdoll_max = n; app.physics_menu_changed(); }
            }),
            "Active ragdolls",
            "Ragdolls kept simulating at once. The oldest are retired to a cheaper static/animated corpse path.",
            "", &refs(&counts(&RAGDOLL_MAX)), index(&RAGDOLL_MAX, v.ragdoll_max, 2));
        rows.reset_by(&d.ragdoll_max.to_string(), preset(PHYS_RAGDOLL_MAX));
        let life = v.ragdoll_lifetime.round().clamp(1.0, 300.0) as u32;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = RAGDOLL_LIFE.get(k) { app.video.ragdoll_lifetime = n as f32; app.physics_menu_changed(); }
            }),
            "Ragdoll lifetime",
            "How long a ragdoll keeps simulating. Its bodies then sleep; the solved pose stays visible and server entity lifetime is unchanged.",
            "", &refs(&seconds(&RAGDOLL_LIFE)), index(&RAGDOLL_LIFE, life, 2));
        rows.reset_by(&format!("{} s", d.ragdoll_lifetime.round() as u32), preset(PHYS_RAGDOLL_LIFETIME));
        rows.cvar_choice("Ragdoll joints",
            "Joint limit model. Classic uses Rapier hard angular limits. Soft limits adds bounded spring resistance near the limits and weak tension toward the bind pose. Changing it resets current ragdolls; server movement is unaffected.",
            "r_ragdollJointModel", &[("0", "Classic"), ("1", "Soft limits + tension")], &v.ragdoll_joint_model.to_string());
        rows.switch(act_n(physics_bool, u32::from(PHYS_RAGDOLL_SELF_COLLISION)), "Ragdoll self-collision",
            "Limbs of one ragdoll collide. Can look more physical but increases solver work and can make constrained skeletons less stable.",
            "", v.ragdoll_self_collision);
        rows.reset_by(on_off(d.ragdoll_self_collision), preset(PHYS_RAGDOLL_SELF_COLLISION));
        rows.switch(act_n(physics_bool, u32::from(PHYS_WEAPON_IMPULSES)), "Weapon knockback ragdolls",
            "Projectile hits trigger brief ragdolls. Non-explosive impacts give temporary torso-anchored ragdolls. The local/followed player needs the server knockback flag; remote players use an event-correlated velocity estimate. Saber contacts are excluded.",
            "", v.physics_weapon_impulses);
        rows.reset_by(on_off(d.physics_weapon_impulses), preset(PHYS_WEAPON_IMPULSES));
        rows.switch(act_n(physics_bool, u32::from(PHYS_EXPLOSION_IMPULSES)), "Explosion knockback ragdolls",
            "Explosions trigger brief ragdolls. Impact events open a short window for nearby players; only players whose authoritative trajectory receives a matching impulse ragdoll.",
            "", v.physics_explosion_impulses);
        rows.reset_by(on_off(d.physics_explosion_impulses), preset(PHYS_EXPLOSION_IMPULSES));
        rows.switch(act_n(physics_bool, u32::from(PHYS_FORCE_IMPULSES)), "Force push/pull ragdolls",
            "Force Push/Pull trigger brief ragdolls. Uses the networked presentation plus the victim's trajectory change for torso-anchored impulse ragdolls. Force Grip keeps its separate neck anchor.",
            "", v.physics_force_impulses);
        rows.reset_by(on_off(d.physics_force_impulses), preset(PHYS_FORCE_IMPULSES));

        self.soft_tissue_rows(rows);
        self.limb_cloth_rows(rows, &d);

        rows.section("Props");
        rows.switch(act_n(physics_bool, u32::from(PHYS_PROPS)), "Dynamic props",
            "Rapier simulation for promoted visual props. Server-owned movers and gameplay entities remain snapshot-driven.",
            "", v.physics_props);
        rows.reset_by(on_off(d.physics_props), preset(PHYS_PROPS));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = PROP_MAX.get(k) { app.video.physics_prop_max = n; app.physics_menu_changed(); }
            }),
            "Active props", "Loose visual props simulated at once.",
            "", &refs(&counts(&PROP_MAX)), index(&PROP_MAX, v.physics_prop_max, 2));
        rows.reset_by(&d.physics_prop_max.to_string(), preset(PHYS_PROP_MAX));

        rows.section("Debris");
        rows.cvar_choice("Breakables",
            "Server breakable and glass presentation. Legacy uses TaystJK trajectories and 6-second glass. Enhanced simulates fragments with Rapier for 15 seconds. Server destruction and collision are unchanged.",
            "r_breakables", &[("0", "Legacy"), ("1", "Enhanced")], if v.breakables_enhanced { "1" } else { "0" });
        rows.switch(act_n(physics_bool, u32::from(PHYS_DEBRIS)), "Physical debris",
            "Rigid-body fragments. Instead of purely ballistic particles for client-spawned fragments.",
            "", v.physics_debris);
        rows.reset_by(on_off(d.physics_debris), preset(PHYS_DEBRIS));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = DEBRIS_MAX.get(k) { app.video.physics_debris_max = n; app.physics_menu_changed(); }
            }),
            "Debris pieces", "Debris rigid bodies kept at once. Short-lived pieces in the local simulation.",
            "", &refs(&counts(&DEBRIS_MAX)), index(&DEBRIS_MAX, v.physics_debris_max, 2));
        rows.reset_by(&d.physics_debris_max.to_string(), preset(PHYS_DEBRIS_MAX));
        let life = v.physics_debris_lifetime.round().clamp(1.0, 300.0) as u32;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = DEBRIS_LIFE.get(k) { app.video.physics_debris_lifetime = n as f32; app.physics_menu_changed(); }
            }),
            "Debris lifetime", "How long physical debris lasts. Then it is culled from the local physics world.",
            "", &refs(&seconds(&DEBRIS_LIFE)), index(&DEBRIS_LIFE, life, 2));
        rows.reset_by(&format!("{} s", d.physics_debris_lifetime.round() as u32), preset(PHYS_DEBRIS_LIFETIME));

        rows.section("Prop interaction");
        rows.switch(act_n(physics_bool, u32::from(PHYS_PLAYER_PUSH)), "Player pushes props",
            "Players push props, never the reverse. The local/server player capsule is kinematic input to Rapier, so contact can push visual props without those props altering JKA movement.",
            "", v.physics_player_push);
        rows.reset_by(on_off(d.physics_player_push), preset(PHYS_PLAYER_PUSH));

        rows.section("Physics debug");
        rows.switch(act(|_, value| if let Value::Bool(on) = value {
                crate::cgame::player_presenter::set_physics_reference_enabled(on);
            }),
            "Server-time reference",
            "Green x-ray reference colliders. From a separate 60 Hz snapshot-only enhanced dismemberment simulation; no local prediction. Enable before the test. Session only.",
            "", crate::cgame::player_presenter::physics_reference_enabled());
        rows.switch(act_n(physics_bool, u32::from(PHYS_DEBUG_DRAW)), "Physics diagnostics",
            "Rapier diagnostics in the console. Initialization, ragdoll candidates, rejections and spawns.",
            "", v.physics_debug_draw);
        rows.reset_by(on_off(d.physics_debug_draw), preset(PHYS_DEBUG_DRAW));
        rows.switch(act_n(physics_bool, u32::from(PHYS_STATS)), "Physics stats",
            "Rapier counters once per second. Bodies, colliders, joints and fixed steps in the console.",
            "", v.physics_stats);
        rows.reset_by(on_off(d.physics_stats), preset(PHYS_STATS));

        ("Physics".to_owned(), "Client-side visual simulation for ragdolls, dynamic props and debris.".to_owned())
    }

    fn soft_tissue_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        rows.section("Soft tissue (experimental)");
        rows.cvar_choice("Jiggle physics",
            "Who gets soft-tissue size and motion. Breast/glute size and breast/glute/stomach secondary motion, by the loaded model's authored sex. Client physics must also be on.",
            "r_jigglePhysics", &[("0", "Off"), ("1", "Female"), ("2", "Male"), ("3", "Both")], &v.jiggle_physics.to_string());
        rows.cvar_choice("Solver",
            "Secondary-motion algorithm. KawaiiPhysics uses fixed-step point integration; JigglePhysics ports naelstrof/JigglePhysics' relativistic Verlet with angle/length constraints for a Motionless Root virtual child.",
            "r_jiggleSolver", &[("0", "KawaiiPhysics"), ("1", "JigglePhysics")], &v.jiggle_solver.to_string());
        for (label, tip, current, max, cvar) in [
            ("Overall motion", "Global multiplier for all soft-tissue displacement.", v.jiggle_strength, 2.0, "r_jiggleStrength"),
            ("Breast motion", "Multiplier for chest-region displacement only.", v.jiggle_breast_strength, 2.0, "r_jiggleBreastStrength"),
            ("Stomach motion", "Belly displacement. Only on models with detected abdominal fullness; zero disables it.", v.jiggle_stomach_strength, 2.0, "r_jiggleStomachStrength"),
            ("Glute motion", "Multiplier for glute-region displacement only.", v.jiggle_glute_strength, 2.0, "r_jiggleGluteStrength"),
            ("Locomotion kick", "How much your own acceleration throws the tissue. Start/stop, jumps, landings and direction changes; steady running adds no lag, and walk/run bounce comes from the animated body.", v.jiggle_locomotion, 2.0, "r_jiggleLocomotion"),
            ("Swirl", "Bends straight bounces into orbits. Mirrored elliptical/circular motion; energy-neutral, so damping still settles it. 0 = straight bounce.", v.jiggle_swirl, 1.0, "r_jiggleSwirl"),
        ] {
            rows.cvar_slider(label, tip, cvar, current, 0.0, max, 0.01);
        }
        rows.section("Remesh Z bounds");
        rows.note("Signed model-space Z offsets in JKA units; they change promoted topology only. 0 keeps the fitted default.", Tone::Faint);
        for (label, tip, current, cvar) in [
            ("Breast remesh bottom Z", "Offset the lower breast remesh edge. Positive raises it; negative lowers it within the fitted mask.", v.jiggle_breast_remesh_bottom_z, "r_jiggleBreastRemeshBottomZ"),
            ("Breast remesh top Z", "Offset the upper breast remesh edge. Negative lowers it; positive raises it within the fitted mask.", v.jiggle_breast_remesh_top_z, "r_jiggleBreastRemeshTopZ"),
            ("Glute remesh bottom Z", "Offset the lower glute remesh edge. Positive raises it; negative lowers it toward the fitted mask boundary.", v.jiggle_glute_remesh_bottom_z, "r_jiggleGluteRemeshBottomZ"),
            ("Glute remesh top Z", "Offset the upper glute remesh edge. Negative lowers it; positive raises it within the fitted mask.", v.jiggle_glute_remesh_top_z, "r_jiggleGluteRemeshTopZ"),
            ("Glute jiggle bottom Z", "Move the lower glute motion falloff. Positive keeps motion higher; negative allows it toward the upper thigh. Changes motion weighting only, never geometry.", v.jiggle_glute_jiggle_bottom_z, "r_jiggleGluteJiggleBottomZ"),
            ("Glute jiggle top Z", "Move the upper glute motion limit. Negative lowers the moving region; positive leaves room up to the fitted mask cap. Changes motion weighting only, never geometry.", v.jiggle_glute_jiggle_top_z, "r_jiggleGluteJiggleTopZ"),
        ] {
            rows.cvar_slider(label, tip, cvar, current, -8.0, 8.0, 0.05);
            rows.display_last(&format!("{current:+.2} u"));
        }
        if v.jiggle_solver == 0 {
            rows.section("KawaiiPhysics");
            rows.note("Overall multipliers apply to every region; breast/glute/stomach multipliers stack on top.", Tone::Faint);
            for (label, tip, current, cvar) in [
                ("Overall stiffness", "Stiffness multiplier for all regions. Higher pulls the soft point toward the animated pose faster.", v.jiggle_stiffness, "r_jiggleStiffness"),
                ("Overall damping", "Damping multiplier for all regions. Higher removes secondary velocity faster.", v.jiggle_damping, "r_jiggleDamping"),
                ("Breast stiffness", "Breast-only stiffness multiplier. Lower = slower, heavier bounce; higher = quicker and tighter.", v.jiggle_breast_stiffness, "r_jiggleBreastStiffness"),
                ("Breast damping", "Breast-only damping multiplier. Lower bounces longer; higher settles sooner.", v.jiggle_breast_damping, "r_jiggleBreastDamping"),
                ("Stomach stiffness", "Stomach-only stiffness multiplier. Lower gives a slower, heavier bounce.", v.jiggle_stomach_stiffness, "r_jiggleStomachStiffness"),
                ("Stomach damping", "Stomach-only damping multiplier. Higher settles motion sooner.", v.jiggle_stomach_damping, "r_jiggleStomachDamping"),
                ("Glute stiffness", "Glute-only stiffness multiplier. Lower = slower, heavier bounce; higher = quicker and tighter.", v.jiggle_glute_stiffness, "r_jiggleGluteStiffness"),
                ("Glute damping", "Glute-only damping multiplier. Lower bounces longer; higher settles sooner.", v.jiggle_glute_damping, "r_jiggleGluteDamping"),
            ] {
                rows.cvar_slider(label, tip, cvar, current, 0.0, 3.0, 0.01);
            }
        } else {
            rows.section("JigglePhysics");
            for (label, tip, current, max, cvar) in [
                ("Stiffness", "Target-angle constraint strength. 0 to 1.", v.jiggle_jp_stiffness, 1.0, "r_jiggleJPStiffness"),
                ("Drag", "Mechanical drag. Damps motion relative to the parent/root (0 to 1).", v.jiggle_jp_drag, 1.0, "r_jiggleJPDrag"),
                ("Air drag", "Damps inherited world/root motion. Separately from local oscillation (0 to 1).", v.jiggle_jp_air_drag, 1.0, "r_jiggleJPAirDrag"),
                ("Stretch", "Length correction. 0 enforces authored length fully; 1 makes length correction track Stiffness.", v.jiggle_jp_stretch, 1.0, "r_jiggleJPStretch"),
                ("Soften", "Less stiffness near the rest target. So small oscillation survives.", v.jiggle_jp_soften, 1.0, "r_jiggleJPSoften"),
                ("Gravity", "Gravity multiplier. 0 is the body-tissue default here; raise it for deliberate droop.", v.jiggle_jp_gravity, 2.0, "r_jiggleJPGravity"),
            ] {
                rows.cvar_slider(label, tip, cvar, current, 0.0, max, 0.01);
            }
        }
    }

    fn limb_cloth_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.section("Detached limbs");
        rows.note("Dismemberment itself is set under Effects.", Tone::Faint);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = DISMEMBER_MAX.get(k) { app.video.dismember_max = n; app.physics_menu_changed(); }
            }),
            "Detached limb budget", "Detached rigid bodies kept locally. The oldest retire first when the budget is exceeded.",
            "", &refs(&counts(&DISMEMBER_MAX)), index(&DISMEMBER_MAX, v.dismember_max, 2));
        rows.reset_by(&d.dismember_max.to_string(), preset(PHYS_DISMEMBER_MAX));
        let life = v.dismember_lifetime.round().clamp(1.0, 300.0) as u32;
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = DISMEMBER_LIFE.get(k) { app.video.dismember_lifetime = n as f32; app.physics_menu_changed(); }
            }),
            "Detached limb lifetime", "Local simulation time of a severed part. Server entity lifetime still decides visibility.",
            "", &refs(&seconds(&DISMEMBER_LIFE)), index(&DISMEMBER_LIFE, life, 2));
        rows.reset_by(&format!("{} s", d.dismember_lifetime.round() as u32), preset(PHYS_DISMEMBER_LIFETIME));

        rows.section("Cloth (experimental)");
        rows.switch(act_n(physics_bool, u32::from(PHYS_CLOTH)), "Cape / robe cloth",
            "Sway and momentum on capes, cloaks and robes. Preserves their animated shape.",
            "", v.cloth_physics);
        rows.reset_by(on_off(d.cloth_physics), preset(PHYS_CLOTH));
        rows.switch(act_n(physics_bool, u32::from(PHYS_CLOTH_BODY_COLLISION)), "Cloth body collision",
            "Keeps cloth out of the body. The animated head, torso, arms and legs; collision adapts to each garment's authored fit.",
            "", v.cloth_body_collision);
        rows.reset_by(on_off(d.cloth_body_collision), preset(PHYS_CLOTH_BODY_COLLISION));
        const SOLVERS: [&str; 3] = ["CPU", "Godot GPU", "Unified GPU"];
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.cloth_solver = k.min(2) as u8;
                app.physics_menu_changed();
            }),
            "Cloth solver",
            "CPU XPBD, Godot GPU PBD or Unified GPU XPBD. Unified shares one world particle pool. GPU modes need GPU Ghoul2 skinning.",
            "", &SOLVERS, usize::from(v.cloth_solver.min(2)));
        rows.reset_by(SOLVERS[usize::from(d.cloth_solver.min(2))], preset(PHYS_CLOTH_GPU));
        if v.cloth_solver == 0 {
            rows.switch(act_n(physics_bool, u32::from(PHYS_CLOTH_SELF_COLLISION)), "Cloth self collision",
                "Garment layers stay apart. CPU solver: folds and layers of one garment (cape over robe) do not pass through each other. Costs extra CPU per garment.",
                "", v.cloth_self_collision);
            rows.reset_by(on_off(d.cloth_self_collision), preset(PHYS_CLOTH_SELF_COLLISION));
        }
        rows.cvar_choice("Hair physics",
            "Procedural hair motion. Authored uses jigglebones on imported Source models. Authored + GLM also springs native JKA GLM surfaces whose names begin with hair. Cloth remeshes those hair surfaces and simulates them in the CPU cloth solver with body collision; it needs Cloth physics on with the CPU solver and otherwise behaves like Authored + GLM.",
            "cg_hairPhysics", &[("0", "Off"), ("1", "Authored"), ("2", "Authored + GLM"), ("3", "Cloth")], &v.hair_physics.to_string());
        if v.hair_physics == 3 {
            rows.switch(act_n(physics_bool, u32::from(PHYS_HAIR_SELF_COLLISION)), "Hair self collision",
                "Hair strands stay apart. Cloth hair layers (and garment fabric, with Cloth self collision) do not pass through each other. Costs extra CPU.",
                "", v.hair_self_collision);
            rows.reset_by(on_off(d.hair_self_collision), preset(PHYS_HAIR_SELF_COLLISION));
        }
        let unified = v.cloth_solver == 2;
        for (label, tip, current, max, cvar, cpu_only) in [
            ("Body clearance", "Extra gap between fabric and body, in JKA units.", v.cloth_body_clearance, 4.0, "r_clothBodyClearance", false),
            ("Air resistance", "Air pressure on moving fabric. Higher makes running and stopping pull the garment more strongly.", v.cloth_air_resistance, 4.0, "r_clothAirResistance", false),
            ("Turning response", "How much fabric lags and swings as you turn.", v.cloth_turn_response, 4.0, "r_clothTurnResponse", true),
            ("Animation influence", "How closely free fabric follows animation. 0 follows its sewn attachments; 1 follows the full authored pose.", v.cloth_animation_influence, 1.0, "r_clothAnimationInfluence", true),
            ("Stiffness", "Resistance to folding. Low drapes like silk, high behaves like canvas or leather. Above 10 the solver adds iterations, which costs CPU. Changing it restarts active cloth.", v.cloth_stiffness, 100.0, "r_clothStiffness", true),
            ("Damping", "How quickly fabric motion settles. Higher feels heavier; lower keeps swinging. Changing it restarts active cloth.", v.cloth_damping, 30.0, "r_clothDamping", false),
            ("Fold stiffening", "Stiffer fabric at sharp folds. Gentle drape stays soft; hard creases and fold-overs resist. Changing it restarts active cloth.", v.cloth_stiffening, 10.0, "r_clothStiffening", true),
        ] {
            if unified && cpu_only {
                continue;
            }
            rows.cvar_slider(label, tip, cvar, current, 0.0, max, if max > 10.0 { 0.1 } else { 0.01 });
        }
        if unified {
            let tuning = v.cloth_unified;
            rows.cvar_switch("Particle collision", "Upstream spatial hash and particle contacts.",
                "r_clothUnifiedParticleCollision", tuning.particle_collision);
            rows.cvar_switch("Self collision",
                "Upstream phase zero; adjacent particles also collide. Off by default, as in ClothGenerator.",
                "r_clothUnifiedSelfCollision", tuning.self_collision);
            // Typed: exact XPBD compliance values, not quantized to a slider.
            for (k, (label, tip, value)) in [
                ("Substeps", "Small Steps substeps per physics tick. One Jacobi solve per substep.", tuning.substeps.to_string()),
                ("Compliance", "XPBD distance compliance alpha. Zero is rigid; not the legacy cloth stiffness.", tuning.compliance.to_string()),
                ("ConstraintDamping", "XPBD distance damping beta. Independent of global velocity damping.", tuning.constraint_damping.to_string()),
                ("Radius", "Particle radius in metres. Hash cell size is twice this radius.", tuning.particle_radius.to_string()),
                ("SOR", "Successive over-relaxation factor. Upstream range 1 to 2.", tuning.sor.to_string()),
                ("FrictionStatic", "Coulomb static friction coefficient. Upstream range 0 to 2.", tuning.friction_static.to_string()),
                ("FrictionKinetic", "Coulomb kinetic friction coefficient. Keep it at or below static friction, as upstream recommends.", tuning.friction_kinetic.to_string()),
                ("MaxDepenetrationSpeed", "Maximum contact depenetration speed. In metres per second.", tuning.max_depenetration_speed.to_string()),
            ].into_iter().enumerate() {
                rows.text(act_text_n(|app, k, text| {
                        let Some(cvar) = UNIFIED_CVARS.get(k as usize) else { return };
                        let Ok(number) = text.trim().parse::<f64>() else { return };
                        let text = if k == 0 { format!("{number:.0}") } else { number.to_string() };
                        app.set_cv(cvar, &text);
                    }, k as u32),
                    label, tip, UNIFIED_CVARS[k], &value, "", None, false);
                rows.current_last(&value);
            }
        }
        rows.switch(act_n(physics_bool, u32::from(PHYS_CLOTH_WIND)), "Weather wind",
            "Weather wind moves cloth. The shared wind direction and gusts.",
            "", v.cloth_wind);
        rows.reset_by(on_off(d.cloth_wind), preset(PHYS_CLOTH_WIND));
    }
}
