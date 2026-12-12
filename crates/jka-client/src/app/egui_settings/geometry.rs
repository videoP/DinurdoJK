//! Curved BSP surface quality and diagnostics on Video -> Geometry.
use super::*;

impl App {
    pub(in crate::app) fn set_patch_menu_cvar(&mut self, name: &str, value: &str) {
        let _ = self.set_settings_cvar(name, value);
    }

}
