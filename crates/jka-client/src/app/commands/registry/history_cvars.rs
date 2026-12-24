//! Automatic demo recording and the saved match history (Setup -> Game).
use super::cvar_prelude::*;

app_cvars! {
    APP_CG_AUTORECORDDEMO {
        runtime: CvarDef::new("cg_autoRecordDemo", "0", "0|1",
            "Record a demo of every map automatically, and of every round in duel and team games. A recording started with /record is left alone.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.auto_demo.enabled),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!("validated cvar type") };
                app.set_auto_demo(v);
                app.mark_config_dirty();
                Ok(())
            }),
        config: CvarBinding {
            load_presentation: Some(|settings, _name, value| {
                if let Some(v) = parse_bool(value) { settings.auto_record_demo = v; }
            }),
            archive: Some((28200, |state| u8::from(state.presentation.auto_record_demo).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }

    APP_CL_MATCHHISTORY {
        runtime: CvarDef::new("cl_matchHistory", "1", "0|1",
            "Save your result, kills, deaths and opponents after each match on a server, for the History page. Stored only on this PC in DinurdoJK/match_history.jsonl.",
            CvarType::Bool, CvarFlags::ARCHIVE, LatchScope::None,
            |app: &App| CvarValue::Bool(app.match_history_enabled),
            |app, value| {
                let CvarValue::Bool(v) = value else { unreachable!("validated cvar type") };
                app.match_history_enabled = v;
                app.mark_config_dirty();
                Ok(())
            }),
        config: CvarBinding {
            load_presentation: Some(|settings, _name, value| {
                if let Some(v) = parse_bool(value) { settings.match_history = v; }
            }),
            archive: Some((28201, |state| u8::from(state.presentation.match_history).to_string())),
            ..CvarBinding::NONE
        },
        implementations: []
    }
}
