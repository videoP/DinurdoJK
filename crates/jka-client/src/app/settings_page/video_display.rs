//! Setup > Video > Display & graphics, natively: window, backend and frame
//! pacing, then image quality. Port of the egui `egui_display_settings` and
//! `egui_image_quality`; setters, apply staging and resets are unchanged
//! (`change_video_setting`, `reset_video_row`).
use super::video::VideoId;
use super::{Id, Rows, Value};
use crate::app::display::{anti_aliasing_of, AntiAliasingChoice};
use crate::app::App;
use crate::renderer::RenderCommand;
use crate::ui::kit::Tone;
use crate::ui::{
    DlssMode, DlssModel, FullscreenMode, RendererBackend, TextureFilter, VideoSettings, VsyncMode,
    VIDEO_ROW_ANTI_ALIASING, VIDEO_ROW_DETAIL_TEXTURES, VIDEO_ROW_FPS_CAP, VIDEO_ROW_FULLSCREEN,
    VIDEO_ROW_GPU_ADAPTER, VIDEO_ROW_MAX_FRAME_LATENCY, VIDEO_ROW_PICMIP, VIDEO_ROW_RENDER_BACKEND,
    VIDEO_ROW_RESOLUTION, VIDEO_ROW_TEXTURE_FILTER, VIDEO_ROW_VSYNC,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum DisplayId {
    Backend,
    GpuAdapter,
    DisplayMode,
    Resolution,
    Vsync,
    FrameQueue,
    FpsCap,
    AntiAliasing,
    DlssMode,
    DlssModel,
    TextureFilter,
    Picmip,
    DetailTextures,
}

impl From<DisplayId> for Id {
    fn from(id: DisplayId) -> Self {
        Id::Video(VideoId::Display(id))
    }
}

#[cfg(target_os = "macos")]
const BACKENDS: [(RendererBackend, &str); 1] = [(RendererBackend::Metal, "Metal")];
#[cfg(target_os = "windows")]
const BACKENDS: [(RendererBackend, &str); 2] = [(RendererBackend::Vulkan, "Vulkan"), (RendererBackend::Dx12, "DX12")];
#[cfg(all(not(windows), not(target_os = "macos")))]
const BACKENDS: [(RendererBackend, &str); 1] = [(RendererBackend::Vulkan, "Vulkan")];
const DISPLAY_MODES: [(FullscreenMode, &str); 3] = [
    (FullscreenMode::Windowed, "Windowed"),
    (FullscreenMode::Borderless, "Borderless"),
    (FullscreenMode::Exclusive, "Exclusive"),
];
const VSYNC: [(VsyncMode, &str); 4] =
    [(VsyncMode::Off, "Off"), (VsyncMode::On, "On"), (VsyncMode::Fast, "Fast"), (VsyncMode::Adaptive, "Adaptive")];
const FRAME_LATENCY: [(u32, &str); 3] = [(1, "1 Lowest"), (2, "2 Balanced"), (3, "3 Throughput")];
const DLSS_MODES: [(DlssMode, &str); 5] = [
    (DlssMode::UltraPerformance, "Ultra Performance"),
    (DlssMode::Performance, "Performance"),
    (DlssMode::Balanced, "Balanced"),
    (DlssMode::Quality, "Quality"),
    (DlssMode::Dlaa, "DLAA"),
];
const DLSS_MODELS: [(DlssModel, &str); 3] = [
    (DlssModel::Cnn, "CNN (2.0)"),
    (DlssModel::Transformer, "Transformer (4.0)"),
    (DlssModel::Transformer2, "Transformer 2 (4.5)"),
];
const FILTERS: [(TextureFilter, &str); 7] = [
    (TextureFilter::Nearest, "Nearest"),
    (TextureFilter::Bilinear, "Bilinear"),
    (TextureFilter::Trilinear, "Trilinear"),
    (TextureFilter::Anisotropic2x, "2× AF"),
    (TextureFilter::Anisotropic4x, "4× AF"),
    (TextureFilter::Anisotropic8x, "8× AF"),
    (TextureFilter::Anisotropic16x, "16× AF"),
];
/// Ordered low -> high quality; r_picmip runs the other way.
const PICMIP: [(u32, &str); 5] = [(4, "1/16"), (3, "1/8"), (2, "1/4"), (1, "1/2"), (0, "Full")];

fn index_of<T: Copy + PartialEq>(options: &[(T, &str)], value: T, fallback: usize) -> usize {
    options.iter().position(|(candidate, _)| *candidate == value).unwrap_or(fallback)
}

fn labels<T>(options: &[(T, &'static str)]) -> Vec<&'static str> {
    options.iter().map(|(_, label)| *label).collect()
}

fn resolution_text(resolution: [u32; 2]) -> String {
    format!("{} × {}", resolution[0], resolution[1])
}

impl App {
    pub(super) fn display_rows(&self, rows: &mut Rows) -> (String, String) {
        // Studio profiles never rewrite the monitor, backend, window or
        // swapchain configuration.
        if self.render_studio.graphics_gameplay.is_some() {
            rows.section("Display & frame pacing");
            rows.note("Render Studio profile: window, backend and frame pacing stay your gameplay settings.", Tone::Faint);
        } else {
            self.display_pacing_rows(rows);
        }
        self.image_quality_rows(rows);
        ("Display & graphics".to_owned(), "Window mode, frame pacing, anti-aliasing and texture quality.".to_owned())
    }

    fn display_pacing_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = VideoSettings::default();
        let reset = |row| VideoId::Reset(crate::app::egui_theme::Reset::Video(row));

        rows.section("Display & frame pacing");
        let backend = index_of(&BACKENDS, v.renderer_backend, 0);
        let backend_labels = labels(&BACKENDS);
        if cfg!(target_os = "macos") {
            rows.choice(DisplayId::Backend, "Render backend", "Native Metal graphics backend for macOS.",
                "r_backend", &backend_labels, backend);
        } else if cfg!(target_os = "linux") {
            rows.choice(DisplayId::Backend, "Render backend", "Native Vulkan graphics backend for Linux.",
                "r_backend", &backend_labels, backend);
        } else {
            rows.choice(DisplayId::Backend, "Render backend",
                "Graphics API the renderer runs on. Driver quality differs per vendor, so try the other one if something looks wrong. DX12 caps presentation at three frames per refresh; Vulkan does not. Needs Apply.",
                "r_backend", &backend_labels, backend);
        }
        rows.reset_by(label_of_static(&BACKENDS, d.renderer_backend), reset(VIDEO_ROW_RENDER_BACKEND));
        rows.pending_key("render_backend");

        let adapters = &crate::renderer::gpu_adapter::LABELS;
        rows.dropdown(DisplayId::GpuAdapter, "Graphics processor",
            "WGPU adapter that runs the renderer. Automatic prefers the system's high-performance GPU. Dedicated or Integrated selects a matching compatible adapter. Software requires a CPU adapter exposed by the chosen graphics backend. Switching devices requires Apply; it does not move individual draws onto the CPU.",
            "r_gpuAdapter", adapters, usize::from(v.gpu_adapter));
        rows.reset_by(adapters.get(usize::from(d.gpu_adapter)).copied().unwrap_or(""), reset(VIDEO_ROW_GPU_ADAPTER));
        rows.pending_key("gpu_adapter");
        rows.append_help(&format!("Rendering right now on: {} ({}).", self.active_gpu_name, self.active_gpu_type));

        rows.choice(DisplayId::DisplayMode, "Display mode",
            "How the window covers the screen. Windowed keeps the desktop usable. Borderless keeps the desktop video mode. Vulkan Exclusive switches the monitor video mode. Direct3D 12 has no classic fullscreen-exclusive mode; its Exclusive option uses the HWND flip-model/FSO path that Windows can promote to DirectFlip / Independent Flip. Needs Apply.",
            "r_fullscreen", &labels(&DISPLAY_MODES), index_of(&DISPLAY_MODES, v.fullscreen, 0));
        rows.reset_by(label_of_static(&DISPLAY_MODES, d.fullscreen), reset(VIDEO_ROW_FULLSCREEN));
        rows.pending_key("display_mode");

        let desktop = self.selected_desktop_resolution();
        let desktop_text = format!("Desktop ({})", resolution_text(desktop));
        let resolutions = Self::available_resolutions(self.window.as_deref(), v.resolution);
        let mut options = vec![desktop_text.clone()];
        options.extend(resolutions.iter().map(|r| resolution_text(*r)));
        let selected = if v.resolution_desktop { 0 } else {
            resolutions.iter().position(|r| *r == v.resolution).map_or(0, |k| k + 1)
        };
        let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
        rows.dropdown(DisplayId::Resolution, "Resolution",
            "Render size of the window. Desktop uses the current monitor's desktop pixel resolution, even after restarting the game. Fixed sizes override it. Lower resolutions cost less on the GPU at the price of sharpness. Needs Apply.",
            "r_mode", &option_refs, selected);
        rows.reset_by(&desktop_text, reset(VIDEO_ROW_RESOLUTION));
        rows.pending_key("resolution");

        rows.choice(DisplayId::Vsync, "VSync",
            "Sync presents to the refresh rate. Off tears but has the lowest latency. On locks to the refresh rate. Fast presents the newest frame without blocking. Adaptive drops sync only when the frame rate falls below the refresh rate.",
            "r_swapInterval", &labels(&VSYNC), index_of(&VSYNC, v.vsync, 0));
        rows.reset_by(label_of_static(&VSYNC, d.vsync), reset(VIDEO_ROW_VSYNC));

        rows.choice(DisplayId::FrameQueue, "Frame queue",
            "Presentation frames in flight. 1 favors the lowest presentation/input latency, 2 balances latency and throughput, and 3 favors maximum throughput. Changes apply live through a surface-only reconfigure: no shader or render-pipeline rebuild. Useful for A/B testing.",
            "r_maxFrameLatency", &labels(&FRAME_LATENCY), index_of(&FRAME_LATENCY, v.max_frame_latency, 1));
        rows.reset_by(label_of_static(&FRAME_LATENCY, d.max_frame_latency), reset(VIDEO_ROW_MAX_FRAME_LATENCY));

        // Typed, applied on Enter or leaving the field: a cap applied per
        // keystroke would pass through 1 fps on the way to "142".
        let cap = self.effective_fps_cap().to_string();
        rows.text(DisplayId::FpsCap, "Frame rate cap",
            "Upper bound on rendered frames per second. 0 is unlimited.",
            "com_maxfps", &cap, "fps", None, false);
        rows.current_last(&cap);
        rows.reset_by(&self.resolved_fps_cap(d.fps_cap).to_string(), reset(VIDEO_ROW_FPS_CAP));
        if let Some(ceiling) = self.present_fps_ceiling() {
            rows.note(&format!(
                "DX12 with Fast VSync retires frames at vblank: {ceiling} fps is the most this mode can present. Higher caps snap back; VSync Off is uncapped."
            ), Tone::Warning);
        }

    }

    fn image_quality_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = VideoSettings::default();
        let reset = |row| VideoId::Reset(crate::app::egui_theme::Reset::Video(row));

        rows.section("Image quality");
        let ladder = self.anti_aliasing_ladder();
        let current_aa = self.current_anti_aliasing();
        let aa_labels: Vec<&str> = ladder.iter().map(|(_, text)| text.as_str()).collect();
        let aa = ladder.iter().position(|(choice, _)| *choice == current_aa).unwrap_or(0);
        rows.dropdown(DisplayId::AntiAliasing, "Anti-aliasing",
            "Edge smoothing, cheapest first. FXAA and SMAA are screen-space filters, MSAA supersamples geometry edges only, and TAA accumulates jittered frames so it also resolves shader and specular aliasing the others leave behind. NVIDIA DLSS, offered on Vulkan, is NVIDIA's learned temporal resolve and can also upscale from a lower internal resolution.",
            "", &aa_labels, aa);
        let default_aa = anti_aliasing_of(&d);
        let default_aa_label = ladder.iter().find(|(choice, _)| *choice == default_aa)
            .or_else(|| ladder.iter().find(|(choice, _)| *choice == AntiAliasingChoice::Off))
            .map_or("", |(_, text)| text.as_str());
        rows.reset_by(default_aa_label, reset(VIDEO_ROW_ANTI_ALIASING));

        if v.dlss {
            rows.choice(DisplayId::DlssMode, "DLSS mode",
                "Full-resolution DLAA or upscaling. DLAA anti-aliases at full resolution. Quality, Balanced, Performance and Ultra Performance render the world at a lower resolution and let DLSS upscale it: faster, softer.",
                "r_dlssMode", &labels(&DLSS_MODES), index_of(&DLSS_MODES, v.dlss_mode, 0));
            rows.set_default(None);
            rows.choice(DisplayId::DlssModel, "DLSS model",
                "Which NVIDIA network runs. CNN is the older, cheaper model; Transformer and Transformer 2 are sharper and more stable in motion but cost more GPU time.",
                "r_dlssModel", &labels(&DLSS_MODELS), index_of(&DLSS_MODELS, v.dlss_model, 0));
            rows.set_default(None);
        }

        rows.dropdown(DisplayId::TextureFilter, "Texture filtering",
            "How textures are sampled at a distance. Anisotropic filtering keeps floors and walls sharp far away and at grazing angles, and is nearly free on modern hardware. Applies immediately without vid_restart.",
            "r_textureMode", &labels(&FILTERS), index_of(&FILTERS, v.texture_filter, 2));
        rows.reset_by(label_of_static(&FILTERS, d.texture_filter), reset(VIDEO_ROW_TEXTURE_FILTER));

        rows.choice(DisplayId::Picmip, "Texture quality",
            "Resolution of map textures. Omits the highest map-texture mip levels at upload: Full keeps full resolution, 1/2 halves each dimension, 1/4 quarters it, and so on. The cached Blue Water sky uses this setting too (2K base; down face remains 2x2). the pending renderer update reloads the map to apply the latched setting.",
            "r_picmip", &labels(&PICMIP), index_of(&PICMIP, v.picmip.min(4), PICMIP.len() - 1));
        rows.reset_by(label_of_static(&PICMIP, d.picmip.min(4)), reset(VIDEO_ROW_PICMIP));
        rows.pending_key("picmip");

        rows.cvar_choice("Texture compression",
            "Compress textures to save VRAM. Off keeps original 8-bit textures; BC1/BC3 compresses eligible color textures; BC + lightmaps also compresses 8-bit lightmaps. BC formats are lossy. Applies when loading the next map or after vid_restart.",
            "r_ext_compress_textures", &[("0", "Off"), ("1", "BC1/BC3"), ("2", "BC + lightmaps")],
            &v.texture_compression.min(2).to_string());
        rows.pending_key("texture_compression");

        rows.switch(DisplayId::DetailTextures, "Auto detail textures",
            "Fine detail on eligible map surfaces. Adds textures/japro/detail/* to eligible opaque BSP materials using neutral 2× modulation. Authored legacy detail stages have their own setting.",
            "r_autoDetailTextures", v.detail_textures);
        rows.reset_by(if d.detail_textures { "On" } else { "Off" }, reset(VIDEO_ROW_DETAIL_TEXTURES));
    }

    pub(super) fn apply_display_setting(&mut self, id: DisplayId, value: Value) {
        let v = &self.video;
        match (id, value) {
            (DisplayId::Backend, Value::Index(k)) => {
                let Some(&(target, _)) = BACKENDS.get(k) else { return };
                let current = usize::from(v.renderer_backend == RendererBackend::Dx12);
                let next = usize::from(target == RendererBackend::Dx12);
                self.step_video_row(VIDEO_ROW_RENDER_BACKEND, current, next);
            }
            (DisplayId::GpuAdapter, Value::Index(k)) if k < crate::renderer::gpu_adapter::LABELS.len() => {
                self.latched_console_cvars.remove("r_gpuadapter");
                self.video.gpu_adapter = k as u8;
                self.video_selected = VIDEO_ROW_GPU_ADAPTER;
                self.mark_config_dirty();
            }
            (DisplayId::DisplayMode, Value::Index(k)) if k < DISPLAY_MODES.len() => {
                let current = index_of(&DISPLAY_MODES, v.fullscreen, 0);
                self.step_video_row(VIDEO_ROW_FULLSCREEN, current, k);
            }
            (DisplayId::Resolution, Value::Index(0)) => {
                self.clear_resolution_latches();
                self.set_desktop_resolution();
            }
            (DisplayId::Resolution, Value::Index(k)) => {
                let resolutions = Self::available_resolutions(self.window.as_deref(), v.resolution);
                if let Some(&resolution) = resolutions.get(k - 1) {
                    self.clear_resolution_latches();
                    self.set_custom_resolution(resolution);
                }
            }
            (DisplayId::Vsync, Value::Index(k)) if k < VSYNC.len() => {
                let current = index_of(&VSYNC, v.vsync, 0);
                self.step_video_row(VIDEO_ROW_VSYNC, current, k);
            }
            (DisplayId::FrameQueue, Value::Index(k)) if k < FRAME_LATENCY.len() => {
                let current = index_of(&FRAME_LATENCY, v.max_frame_latency, 1);
                self.step_video_row(VIDEO_ROW_MAX_FRAME_LATENCY, current, k);
            }
            (DisplayId::AntiAliasing, Value::Index(k)) => {
                let current_aa = self.current_anti_aliasing();
                let ladder = self.anti_aliasing_ladder();
                let current = ladder.iter().position(|(choice, _)| *choice == current_aa).unwrap_or(0);
                if k < ladder.len() {
                    self.step_video_row(VIDEO_ROW_ANTI_ALIASING, current, k);
                }
            }
            (DisplayId::DlssMode, Value::Index(k)) => {
                if let Some(&(mode, _)) = DLSS_MODES.get(k) {
                    self.set_dlss_mode(mode);
                }
            }
            (DisplayId::DlssModel, Value::Index(k)) => {
                if let Some(&(model, _)) = DLSS_MODELS.get(k) {
                    self.set_dlss_model(model);
                }
            }
            (DisplayId::TextureFilter, Value::Index(k)) if k < FILTERS.len() => {
                let current = index_of(&FILTERS, v.texture_filter, 2);
                self.step_video_row(VIDEO_ROW_TEXTURE_FILTER, current, k);
            }
            (DisplayId::Picmip, Value::Index(k)) if k < PICMIP.len() => {
                let current = index_of(&PICMIP, v.picmip.min(4), PICMIP.len() - 1);
                self.step_video_row(VIDEO_ROW_PICMIP, current, k);
            }
            (DisplayId::DetailTextures, Value::Bool(on)) => {
                self.video_selected = VIDEO_ROW_DETAIL_TEXTURES;
                self.video.detail_textures = on;
                self.render_command(RenderCommand::SetDetailTextures(on));
                self.mark_config_dirty();
            }
            _ => {}
        }
    }

    pub(super) fn apply_display_text(&mut self, id: DisplayId, text: &str) {
        if id == DisplayId::FpsCap {
            if let Ok(cap) = text.trim().trim_end_matches("fps").trim().parse::<u32>() {
                self.set_fps_cap(cap.min(crate::config::FPS_CAP_MAX));
            }
        }
    }
}

fn label_of_static<T: Copy + PartialEq>(options: &[(T, &'static str)], value: T) -> &'static str {
    options.iter().find(|(candidate, _)| *candidate == value).map_or("", |(_, label)| *label)
}
