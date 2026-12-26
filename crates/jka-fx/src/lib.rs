macro_rules! println {
    () => { crate::logging::write_line(crate::logging::Level::Info, format_args!("")) };
    ($($arg:tt)*) => { crate::logging::write_line(crate::logging::Level::Info, format_args!($($arg)*)) };
}

macro_rules! eprintln {
    () => { crate::logging::write_line(crate::logging::Level::Error, format_args!("")) };
    ($($arg:tt)*) => { crate::logging::write_line(crate::logging::Level::Error, format_args!($($arg)*)) };
}

/// Renderer-specific verbose output. `r_verbose` can enable this without also
/// enabling cgame/client diagnostics; a matching `developer` level also enables it.
macro_rules! rverbose {
    ($level:expr, $($arg:tt)*) => {{
        if crate::logging::renderer_verbose_enabled($level) {
            println!($($arg)*);
        }
    }};
}

use jka_client_core::*;

pub mod fx;
pub mod ninja_blood;
pub mod ninja_blood_air;
pub mod ninja_fire_debug;
pub mod ninja_fire_reactions;
pub mod strafe_trail;
