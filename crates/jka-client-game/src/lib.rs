//! Gameplay, networking, config and console share scene, FX and UI types.
//! The executable connects this crate to the GPU renderer.

macro_rules! println {
    () => { crate::logging::write_line(crate::logging::Level::Info, format_args!("")) };
    ($($arg:tt)*) => { crate::logging::write_line(crate::logging::Level::Info, format_args!($($arg)*)) };
}

macro_rules! eprintln {
    () => { crate::logging::write_line(crate::logging::Level::Error, format_args!("")) };
    ($($arg:tt)*) => { crate::logging::write_line(crate::logging::Level::Error, format_args!($($arg)*)) };
}

/// Global diagnostic output. `developer 0` is quiet, 1 is basic lifecycle
/// information, 2 is verbose per-entity/per-job diagnostics, and 3 is trace-level.
macro_rules! devprintln {
    ($level:expr, $($arg:tt)*) => {{
        if crate::logging::developer_enabled($level) {
            println!($($arg)*);
        }
    }};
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

pub use jka_client_core::*;
pub use jka_fx::*;
pub use jka_ui::*;

pub mod cgame;
pub mod net;
pub mod config;
pub mod console;
pub mod keybinds;
pub mod chat_log;
pub mod local_server;
pub mod profile_wire;
pub mod player;
pub mod registry_catalog;
