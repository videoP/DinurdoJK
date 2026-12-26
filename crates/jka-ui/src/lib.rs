macro_rules! println {
    () => { crate::logging::write_line(crate::logging::Level::Info, format_args!("")) };
    ($($arg:tt)*) => { crate::logging::write_line(crate::logging::Level::Info, format_args!($($arg)*)) };
}

use jka_client_core::*;
use jka_fx::fx;

pub mod ui;
pub mod runtime;
pub mod extensions;
pub mod streamer;
pub mod speedometer;
pub mod strafehelper;
pub mod japro_cg;
pub mod updater;
