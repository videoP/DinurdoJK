//! Bottom layer of the game client: logging and console output, crash
//! reporting, worker pools, thread activity, pipeline cache and compile jobs,
//! Slang loading, filesystem paths and a few self-contained data types. Nothing
//! here may depend on the renderer, cgame or app. It is its own crate so edits
//! above it don't recompile it.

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

pub mod asset_jobs;
pub mod clipboard;
pub mod color_grading;
pub mod color_lut;
mod film_stock;
pub mod command_history;
pub mod crash;
pub mod dependency_dll;
pub mod filesystem_paths;
pub mod gpu_bindings;
pub mod lagometer;
pub mod logging;
pub mod map_jobs;
pub mod nwh_colors;
pub mod palette;
pub mod pipeline_cache;
pub mod pipeline_jobs;
pub mod slang_runtime;
pub mod startup_console;
#[cfg(windows)]
pub mod terminal_console;
pub mod thread_activity;
pub mod windows_timer;
