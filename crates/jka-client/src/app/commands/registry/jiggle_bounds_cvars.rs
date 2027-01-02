//! Body shape, size, jiggle amount and jiggle softness cvars.
use super::{cvar_prelude::*, CvarDefinition};

// Keep the declaration owned by VideoSettings, then bind that exact typed cvar
// into App.  The cvar metadata/range/parser therefore has one source of truth.
macro_rules! jiggle_float_cvars {
    ($($settings_id:ident, $app_id:ident =>
        ($name:literal, $field:ident $([$index:literal])?, $default:literal, $range:literal, $min:expr, $max:expr,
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
                |settings| CvarValue::Float(settings.$field $([$index])?),
                |settings, value| {
                    let CvarValue::Float(value) = value else {
                        unreachable!("validated float cvar")
                    };
                    settings.$field $([$index])? = value;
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
                    archive: Some(($archive, |state| format!("{:.3}", state.video.$field $([$index])?))),
                    ..CvarBinding::NONE
                },
            }),*
        ];
    };
}

jiggle_float_cvars! {
    SETTINGS_R_BODYSHOULDERS, APP_R_BODYSHOULDERS => (
        "r_bodyShoulders", body_shoulders, "0.5", "0..1", 0.0, 1.0,
        "Shoulder span. The arm joints follow the shoulders.",
        10460
    );
    SETTINGS_R_BODYTORSO, APP_R_BODYTORSO => (
        "r_bodyTorso", body_torso, "0.5", "0..1", 0.0, 1.0,
        "Ribcage width, independent of waist and shoulder span.",
        10461
    );
    SETTINGS_R_BODYARMS, APP_R_BODYARMS => (
        "r_bodyArms", body_arms, "0.5", "0..1", 0.0, 1.0,
        "Upper arm and forearm thickness.",
        10462
    );
    SETTINGS_R_BODYHANDS, APP_R_BODYHANDS => (
        "r_bodyHands", body_hands, "0.5", "0..1", 0.0, 1.0,
        "Hand size around the wrists.",
        10463
    );
    SETTINGS_R_BODYCALVES, APP_R_BODYCALVES => (
        "r_bodyCalves", body_calves, "0.5", "0..1", 0.0, 1.0,
        "Calf thickness down to the ankle.",
        10464
    );
    SETTINGS_R_BODYFEET, APP_R_BODYFEET => (
        "r_bodyFeet", body_feet, "0.5", "0..1", 0.0, 1.0,
        "Foot size with the soles kept on the ground.",
        10465
    );
    SETTINGS_R_BODYHEAD, APP_R_BODYHEAD => (
        "r_bodyHead", body_head, "0.5", "0..1", 0.0, 1.0,
        "Head size; 0.5 is the model's own. Short bodies take less of the larger sizes, and Age below 0.5 ignores it.",
        10474
    );
    SETTINGS_R_FACENOSESIZE, APP_R_FACENOSESIZE => (
        "r_faceNoseSize", face_shape[0], "0.5", "0..1", 0.0, 1.0,
        "Nose size relative to the original face.",
        10466
    );
    SETTINGS_R_FACENOSEWIDTH, APP_R_FACENOSEWIDTH => (
        "r_faceNoseWidth", face_shape[1], "0.5", "0..1", 0.0, 1.0,
        "Nose width relative to the original face.",
        10467
    );
    SETTINGS_R_FACEMOUTHSIZE, APP_R_FACEMOUTHSIZE => (
        "r_faceMouthSize", face_shape[2], "0.5", "0..1", 0.0, 1.0,
        "Mouth size relative to the original face.",
        10468
    );
    SETTINGS_R_FACELIPS, APP_R_FACELIPS => (
        "r_faceLips", face_shape[3], "0.5", "0..1", 0.0, 1.0,
        "Lip fullness relative to the original face.",
        10469
    );
    SETTINGS_R_FACEEYESIZE, APP_R_FACEEYESIZE => (
        "r_faceEyeSize", face_shape[4], "0.5", "0..1", 0.0, 1.0,
        "Eye size relative to the original face.",
        10470
    );
    SETTINGS_R_FACEEYESPACING, APP_R_FACEEYESPACING => (
        "r_faceEyeSpacing", face_shape[5], "0.5", "0..1", 0.0, 1.0,
        "Eye spacing relative to the original face.",
        10471
    );
    SETTINGS_R_FACECHINWIDTH, APP_R_FACECHINWIDTH => (
        "r_faceChinWidth", face_shape[6], "0.5", "0..1", 0.0, 1.0,
        "Chin width relative to the original face.",
        10472
    );
    SETTINGS_R_FACECHEEKBONES, APP_R_FACECHEEKBONES => (
        "r_faceCheekbones", face_shape[7], "0.5", "0..1", 0.0, 1.0,
        "Cheekbones relative to the original face.",
        10473
    );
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
    SETTINGS_R_JIGGLEGLUTECREASE, APP_R_JIGGLEGLUTECREASE => (
        "r_jiggleGluteCrease", jiggle_glute_crease, "0.4", "0..1", 0.0, 1.0,
        "Rear center seam on your local model. 0 keeps the original fit, 1 gives the tightest fit.",
        10452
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
        "Jiggle from movement: 1 only when speed changes, plus footsteps on the glutes and raised arms on the breasts. 0 the steady drag of plain KawaiiPhysics.",
        10451
    );
}
