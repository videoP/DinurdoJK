//! Everything below cgame/net/config of the DinurdoJK client: renderer, scene, ocean,
//! UI, fx and the rest. cgame, net, config and console are in `jka-client-game`. `crates/jka-client` is the binary: the `app`
//! module, startup and the build-time bits that belong to the executable. It
//! is split out so edits to `app` do not recompile this crate.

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

pub mod heap_profile;
pub use jka_audio::{audio, eal, steam_audio};
pub mod emotes;
pub use jka_render_core::camera;
pub use jka_client_base::{
    asset_jobs, clipboard, color_grading, color_lut, command_history, crash, dependency_dll, filesystem_paths,
    gpu_bindings, lagometer, logging, map_jobs, nwh_colors, palette, pipeline_cache, pipeline_jobs, slang_runtime,
    startup_console, thread_activity, windows_timer,
};
#[cfg(windows)]
pub use jka_client_base::terminal_console;
pub use jka_client_services::{
    chat_llm, chat_translation, credential_store, display_gamma, frontend_cache_color,
    jk2_diagnostics, neon_menu, protocol_link, pure, screenshot, server_browser, startup_timeline, vgs, vote,
};
pub mod global_cosmetics;
pub mod cloud_wind;
pub mod gamma;
pub mod cpu_job_handle;
pub mod download;
pub mod updater;
pub mod entity_graph;
pub mod extensions;
pub mod foliage;
pub mod impostor;
pub mod items;
pub mod japro_cg;
pub mod jump_shade;
pub mod lightmap_atlas;
pub mod materials;
pub mod material_flags;
pub mod media_mp4;
pub mod model_frame_log;
pub mod emote_net;
pub mod emote_net_codec;
pub mod ocean;
pub use jka_river::{river_authoring, river_runtime, river_settings, river_slw, river_surface};
// The remaining river modules are reached directly only by the GPU port tests.
#[cfg(test)]
pub use jka_river::{
    river_capture, river_composite, river_discharge, river_foam, river_gpu, river_grid_mesh, river_map,
    river_material, river_ocean, river_water_info, river_water_info_capture,
};
#[cfg(test)]
mod river_port_tests;
pub mod blue_water_environment;
pub mod presentmon;
pub mod performance;
pub mod scene;
pub mod streamer;
pub mod speedometer;
pub mod strafehelper;
pub mod startup_error;
pub mod ui;
pub mod water_wetness;
pub mod world_effects;
pub mod renderer;
pub mod fx;
pub mod weather;
pub mod grass;
pub mod glass;
pub mod surface_deformation;
pub mod ninja_blood;
pub mod saber_melt;
pub mod aurora;
pub mod ninja_blood_air;
pub mod ninja_fire_debug;
pub mod ninja_fire_reactions;
pub mod strafe_trail;
pub mod runtime;
pub mod cgame_shared;
pub mod skin_gore_assets;
