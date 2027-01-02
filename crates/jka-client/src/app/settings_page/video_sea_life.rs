//! Setup > Video > Sea life: what lives on and over the bed. Draw distance and shadows are on
//! Environment quality.
use super::video::act;
use super::video_underwater::quality_page_button;
use super::{Rows, Value};
use crate::app::App;
use crate::ocean::OceanSettings;
use crate::ui::kit::Tone;

impl App {
    pub(super) fn sea_life_rows(&self, rows: &mut Rows) -> (String, String) {
        let o = &self.video.ocean_settings;
        rows.section("Fish");
        rows.cvar_slider("Fish density", "Fish and other wildlife in suitable BSP water with any water quality. 0 turns wildlife off and 1 gives the standard population. Changes apply live to whole schools.",
            "r_marineFish", o.marine_fish, 0.0, 4.0, 0.05);
        rows.segmented_last(1.0);
        rows.set_default(Some(Value::Number(0.0)));

        rows.section("Seabed and coral");
        if self.video.ocean {
            rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.seabed = v) }),
                "Sandy seabed", "Sand, seagrass and rubble over the ground under the ocean, with small rocks and pebbles. 0 is off, higher adds more rocks and pebbles.",
                "r_seabed", o.seabed, 0.0, 3.0, 0.1);
            rows.set_default(Some(Value::Number(OceanSettings::default().seabed)));
            rows.slider(act(|app, value| if let Value::Number(v) = value { app.edit_shared_ocean(|o| o.reef.density = v) }),
                "Coral reef", "Authored coral on submerged seabed. 0 is off, 1 the regular density, 5 as dense as the reef used to be. Applies live; the first time on a map it is built in the background.",
                "r_reef", o.reef.density, 0.0, 10.0, 0.1);
            rows.segmented_last(1.0);
            rows.set_default(Some(Value::Number(crate::ocean::reef::Settings::default().density)));
        } else {
            rows.note("Seabed and coral need a Water quality other than Vanilla.", Tone::Dim);
        }
        quality_page_button(rows);

        ("Sea life".to_owned(), "Fish, seabed and coral.".to_owned())
    }
}
