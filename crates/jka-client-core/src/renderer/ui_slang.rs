//! Native Slang recipes for the 2D UI, menu, menu-preview, CRT filter,
//! Studio transition/lens and HDR output pipelines. Each keeps its WGSL
//! descriptor and falls back to it (models/native.rs).
//! `groups` mirrors the sorted bindings of the pipeline layout.
use super::models::native;

macro_rules! post_ui {
    ($name:literal) => {
        include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/post_ui/", $name, ".slang"))
    };
}

/// The in-process compiler takes one source with no include path.
fn inline_includes(source: &str) -> String {
    source
        .replace("#include \"fullscreen.slang\"", post_ui!("fullscreen"))
        .replace("#include \"color.slang\"", post_ui!("color"))
        .replace("#include \"post_translation_ops.slang\"", post_ui!("post_translation_ops"))
}

#[derive(Clone, Copy)]
pub(in crate::renderer) enum UiShader {
    Ui,
    UiSceneGamma,
    ScreenFx,
    ScreenFxSceneGamma,
    GammaComposite,
    MenuBackdrop,
    PreviewPresent,
    PreviewBackground,
    NeonSigns,
    NeonText,
    NeonBlur,
    NeonOutside,
    NeonWindow,
    NeonFooter,
    NeonChrome,
    /// In-game CRT filter and the menu monitor.
    CrtLottes,
    CrtLottesFast,
    StudioTransition,
    StudioLens,
    ViewProjection,
    /// Display encoding, UI overlay and SDR capture (`hdr_output.wgsl`).
    HdrOutput,
}

impl UiShader {
    fn parts(self) -> (&'static str, &'static [&'static [u32]]) {
        /// The 13 atlases/sampler of the UI texture layout.
        const UI: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        const PAIR: &[u32] = &[0, 1];
        const THREE: &[u32] = &[0, 1, 2];
        match self {
            Self::Ui => (post_ui!("ui"), &[UI]),
            Self::UiSceneGamma => (post_ui!("ui_scene_gamma"), &[UI, &[0]]),
            Self::ScreenFx => (post_ui!("screen_fx"), &[PAIR]),
            Self::ScreenFxSceneGamma => (post_ui!("screen_fx_scene_gamma"), &[PAIR, &[0]]),
            Self::GammaComposite => (post_ui!("ui_gamma_composite"), &[THREE]),
            Self::MenuBackdrop => (post_ui!("menu_backdrop"), &[PAIR]),
            Self::PreviewPresent => (post_ui!("preview_present"), &[PAIR]),
            Self::PreviewBackground => (post_ui!("preview_background"), &[THREE]),
            Self::NeonSigns => (post_ui!("neon_signs"), &[THREE]),
            Self::NeonText => (post_ui!("neon_text"), &[&[0, 1, 2, 3]]),
            Self::NeonBlur => (post_ui!("neon_blur"), &[THREE]),
            Self::NeonOutside => (post_ui!("neon_outside"), &[&[0, 1, 2, 3, 4, 5, 6]]),
            Self::NeonWindow => (post_ui!("neon_window"), &[&[0, 1, 2, 4, 5, 6, 7, 8]]),
            Self::NeonFooter => (post_ui!("neon_footer"), &[&[0]]),
            Self::NeonChrome => (post_ui!("neon_chrome"), &[THREE]),
            Self::CrtLottes => (post_ui!("crt_lottes"), &[THREE]),
            Self::CrtLottesFast => (post_ui!("crt_lottes_fast"), &[THREE]),
            Self::StudioTransition => (post_ui!("studio_transition"), &[&[0, 1, 2, 3, 4, 5, 6]]),
            Self::ViewProjection => (post_ui!("view_projection"), &[THREE]),
            Self::StudioLens => (post_ui!("studio_lens"), &[&[0, 1, 2, 3]]),
            Self::HdrOutput => (post_ui!("hdr_output"), &[PAIR]),
        }
    }

    pub(in crate::renderer) fn render(
        self,
        device: &wgpu::Device,
        desc: &wgpu::RenderPipelineDescriptor<'_>,
    ) -> wgpu::RenderPipeline {
        let (source, groups) = self.parts();
        let source = inline_includes(source);
        native::render(device, native::Recipe { tidewater: false, vertex: &source, fragment: &source, groups }, desc)
    }
}
