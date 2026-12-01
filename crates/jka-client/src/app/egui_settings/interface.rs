//! Helpers left from the egui Interface page, which is now native
//! (`app::settings_page::interface`): the ocean cascade reset and the
//! catalog key of image crosshairs.
use crate::app::egui_settings::App;

// ---------------------------------------------------------------- resets --

impl App {
    pub(in crate::app::egui_settings) fn reset_ocean_cascade(&mut self, cascade: usize, field: u8) {
        if cascade >= crate::ocean::OCEAN_CASCADES {
            return;
        }
        let defaults = crate::ocean::OceanSettings::default();
        let source = defaults.cascades[cascade];
        let target = &mut self.video.ocean_settings.cascades[cascade];
        match field {
            0 => target.tile_length[0] = source.tile_length[0],
            1 => target.tile_length[1] = source.tile_length[1],
            2 => target.displacement_scale = source.displacement_scale,
            3 => target.normal_scale = source.normal_scale,
            4 => target.wind_speed = source.wind_speed,
            5 => target.wind_direction = source.wind_direction,
            6 => target.fetch_length = source.fetch_length,
            7 => target.swell = source.swell,
            8 => target.spread = source.spread,
            9 => target.detail = source.detail,
            10 => target.whitecap = source.whitecap,
            11 => target.foam_amount = source.foam_amount,
            _ => return,
        }
        self.commit_ocean_settings();
    }
}

impl App {
    /// Catalog key of image crosshair `index` (1..=10).
    pub(in crate::app) fn crosshair_image_key(index: u8) -> String {
        format!("crosshair-image:{index}")
    }
}
