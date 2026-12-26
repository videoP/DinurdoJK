//! Body shape, size, jiggle amount and jiggle softness cvars.
use super::{cvar_prelude::*, CvarDefinition};

// Keep the declaration owned by VideoSettings, then bind that exact typed cvar
// into App.  The cvar metadata/range/parser therefore has one source of truth.
macro_rules! jiggle_float_cvars {
    ($($settings_id:ident, $app_id:ident =>
        ($name:literal, $field:ident, $default:literal, $range:literal, $min:expr, $max:expr,
         $description:literal, $archive:expr);)*) => {
        $(
            pub(crate) static $settings_id: CvarDef<VideoSettings> = CvarDef::new(
                $name,
                $default,
                $range,
                $description,
                CvarType::Float { min: $min, max: $max },
                CvarFlags::ARCHIVE,
                LatchScope::None,
                |settings| CvarValue::Float(settings.$field),
                |settings, value| {
                    let CvarValue::Float(value) = value else {
                        unreachable!("validated float cvar")
                    };
                    settings.$field = value;
                    Ok(())
                },
            );

            pub(super) static $app_id: CvarDef<App> = $settings_id.bind(
                |app| ($settings_id.get)(&app.video),
                |app, value| {
                    ($settings_id.set)(&mut app.video, value)?;
                    app.mark_config_dirty();
                    app.publish_ui();
                    Ok(())
                },
            );
        )*

        pub(crate) static DEFINITIONS: &[CvarDefinition] = &[
            $(CvarDefinition {
                runtime: &$app_id,
                config: CvarBinding {
                    // Clamp saved configs into range (a narrowed range must not
                    // silently reset a stored value to its default).
                    load_video: Some(|settings, _name, value, _context| {
                        if let Some(value) =
                            value.trim().parse::<f32>().ok().filter(|value| value.is_finite())
                        {
                            let _ = ($settings_id.set)(
                                settings,
                                CvarValue::Float(value.clamp($min, $max)),
                            );
                        }
                    }),
                    archive: Some(($archive, |state| format!("{:.3}", state.video.$field))),
                    ..CvarBinding::NONE
                },
            }),*
        ];
    };
}

jiggle_float_cvars! {
    SETTINGS_R_BODYMUSCLE, APP_R_BODYMUSCLE => (
        "r_bodyMuscle", body_muscle, "0.5", "0..1", 0.0, 1.0,
        "Muscle; 0.5 is the model's own body.",
        10440
    );
    SETTINGS_R_BODYWEIGHT, APP_R_BODYWEIGHT => (
        "r_bodyWeight", body_weight, "0.5", "0..1", 0.0, 1.0,
        "Body fat; 0.5 is the model's own body.",
        10441
    );
    SETTINGS_R_BODYHEIGHT, APP_R_BODYHEIGHT => (
        "r_bodyHeight", body_height, "0.5", "0..1", 0.0, 1.0,
        "Height; 0.5 is the model's own. Cosmetic, collision bounds unchanged.",
        10444
    );
    SETTINGS_R_BODYBELLY, APP_R_BODYBELLY => (
        "r_bodyBelly", body_belly, "0", "0..1", 0.0, 1.0,
        "Belly: 0 is the model's own, 1 is full-term pregnant.",
        10442
    );
    SETTINGS_R_BODYWAIST, APP_R_BODYWAIST => (
        "r_bodyWaist", body_waist, "0.5", "0..1", 0.0, 1.0,
        "Waist width; 0.5 is the model's own.",
        10443
    );
    SETTINGS_R_BODYHIPS, APP_R_BODYHIPS => (
        "r_bodyHips", body_hips, "0.5", "0..1", 0.0, 1.0,
        "Hip width; 0.5 is the model's own.",
        10445
    );
    SETTINGS_R_BODYTHIGHS, APP_R_BODYTHIGHS => (
        "r_bodyThighs", body_thighs, "0.5", "0..1", 0.0, 1.0,
        "Thigh thickness; 0.5 is the model's own.",
        10447
    );
    SETTINGS_R_BODYAGE, APP_R_BODYAGE => (
        "r_bodyAge", body_age, "0.5", "0..1", 0.0, 1.0,
        "Age below 0.5 changes proportions at the selected height. 0.5 is neutral, 1 is old with a stoop.",
        10448
    );
    SETTINGS_R_JIGGLEBREASTSIZE, APP_R_JIGGLEBREASTSIZE => (
        "r_jiggleBreastSize", jiggle_breast_size, "0", "-2..3", -2.0, 3.0,
        "Breast size; 0 is the model's own.",
        10426
    );
    SETTINGS_R_JIGGLEBREASTSHAPE, APP_R_JIGGLEBREASTSHAPE => (
        "r_jiggleBreastShape", jiggle_breast_shape, "0.5", "0..1", 0.0, 1.0,
        "Breast shape: 0 natural, 0.5 the model's own, 1 round and lifted.",
        10449
    );
    SETTINGS_R_JIGGLEGLUTESIZE, APP_R_JIGGLEGLUTESIZE => (
        "r_jiggleGluteSize", jiggle_glute_size, "0", "-2..4", -2.0, 4.0,
        "Glute size; 0 is the model's own.",
        10427
    );
    SETTINGS_R_JIGGLEBREASTAMOUNT, APP_R_JIGGLEBREASTAMOUNT => (
        "r_jiggleBreastAmount", jiggle_breast_amount, "1", "0..2", 0.0, 2.0,
        "How far the breast jiggle moves: 0 none, 1 natural.",
        10428
    );
    SETTINGS_R_JIGGLEGLUTEAMOUNT, APP_R_JIGGLEGLUTEAMOUNT => (
        "r_jiggleGluteAmount", jiggle_glute_amount, "1", "0..2", 0.0, 2.0,
        "How far the glute jiggle moves: 0 none, 1 natural.",
        10431
    );
    SETTINGS_R_JIGGLESTOMACHAMOUNT, APP_R_JIGGLESTOMACHAMOUNT => (
        "r_jiggleStomachAmount", jiggle_stomach_amount, "1", "0..2", 0.0, 2.0,
        "How far the stomach jiggle moves: 0 none, 1 natural.",
        10435
    );
    SETTINGS_R_JIGGLEBREASTSOFTNESS, APP_R_JIGGLEBREASTSOFTNESS => (
        "r_jiggleBreastSoftness", jiggle_breast_softness, "0", "-1..1", -1.0, 1.0,
        "Breast jiggle on top of body fat and muscle: -1 firmer, 0 as the body, 1 softer.",
        10430
    );
    SETTINGS_R_JIGGLEGLUTESOFTNESS, APP_R_JIGGLEGLUTESOFTNESS => (
        "r_jiggleGluteSoftness", jiggle_glute_softness, "0", "-1..1", -1.0, 1.0,
        "Glute jiggle on top of body fat and muscle: -1 firmer, 0 as the body, 1 softer.",
        10432
    );
    SETTINGS_R_JIGGLESTOMACHSOFTNESS, APP_R_JIGGLESTOMACHSOFTNESS => (
        "r_jiggleStomachSoftness", jiggle_stomach_softness, "0", "-1..1", -1.0, 1.0,
        "Stomach jiggle on top of body fat and muscle: -1 firmer, 0 as the body, 1 softer.",
        10436
    );
    SETTINGS_R_JIGGLESWIRL, APP_R_JIGGLESWIRL => (
        "r_jiggleSwirl", jiggle_swirl, "0.35", "0..1", 0.0, 1.0,
        "Jiggle: bend straight bounces into small loops. 0 is plain KawaiiPhysics.",
        10450
    );
    SETTINGS_R_JIGGLEMOVEKICK, APP_R_JIGGLEMOVEKICK => (
        "r_jiggleMoveKick", jiggle_move_kick, "1", "0..1", 0.0, 1.0,
        "Jiggle from movement: 1 only when speed changes, 0 the steady drag of plain KawaiiPhysics.",
        10451
    );
}
