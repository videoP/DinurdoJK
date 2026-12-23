//! Helpers left from the egui Interface page, which is now native
//! (`app::settings_page::interface`): the
//! catalog key of image crosshairs.
use super::*;

impl App {
    /// Catalog key of image crosshair `index` (1..=10).
    pub(in crate::app) fn crosshair_image_key(index: u8) -> String {
        format!("crosshair-image:{index}")
    }
}
