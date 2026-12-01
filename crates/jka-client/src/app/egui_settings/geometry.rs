//! Curved BSP surface quality and diagnostics on Video -> Geometry.
use super::*;

impl App {
    pub(in crate::app) fn set_patch_menu_cvar(&mut self, name: &str, value: &str) {
        // An explicit menu choice replaces a previously latched console choice.
        if name == "r_subdivisions" {
            self.latched_console_cvars.remove("r_subdivisions");
        }
        let _ = self.set_console_cvar(name, value);
    }

}
