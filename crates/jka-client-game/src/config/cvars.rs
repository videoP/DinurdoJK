//! Config adapters attached to the canonical cvar declarations.
use super::*;

pub struct ArchiveState<'a> {
    pub video: &'a VideoSettings,
    pub presentation: &'a ClientPresentationSettings,
    pub audio: &'a AudioSettings,
}
#[derive(Default)]
pub struct VideoLoadState {
    pub custom_width: Option<u32>,
    pub custom_height: Option<u32>,
    pub resolution_mode_seen: bool,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub novis: Option<bool>,
    pub pvs_mode: Option<PvsMode>,
    pub anisotropy: Option<f32>,
    pub legacy_split_toning_enabled: Option<bool>,
    pub legacy_tidewater_haze: bool,
    pub split_toning_strength_seen: bool,
    pub dof_mode_seen: bool,
    pub dof_strength_seen: bool,
}
#[derive(Clone, Copy)]
pub struct CvarBinding {
    pub default: Option<fn(&ArchiveState<'_>) -> String>,
    pub load_video: Option<fn(&mut VideoSettings, &str, &str, &mut VideoLoadState)>,
    pub load_presentation: Option<fn(&mut ClientPresentationSettings, &str, &str)>,
    pub load_audio: Option<fn(&mut AudioSettings, &str, &str)>,
    pub apply_latched: Option<fn(&mut VideoSettings, &str)>,
    pub archive: Option<(usize, fn(&ArchiveState<'_>) -> String)>,
}
impl CvarBinding {
    /// Load/apply helpers shared by the app's declarations and the catalog.
    pub fn load_video_named(
        &self, name: &'static str, video: &mut VideoSettings, text: &str, context: &mut VideoLoadState,
    ) -> bool {
        if let Some(load) = self.load_video { load(video, name, text, context); true } else { false }
    }
    pub fn load_audio_named(&self, name: &'static str, audio: &mut AudioSettings, text: &str) -> bool {
        if let Some(load) = self.load_audio { load(audio, name, text); true } else { false }
    }
    pub fn load_presentation_named(
        &self, name: &'static str, presentation: &mut ClientPresentationSettings, text: &str,
    ) -> bool {
        if let Some(load) = self.load_presentation { load(presentation, name, text); true } else { false }
    }
    pub fn apply_latched_to(&self, video: &mut VideoSettings, text: &str) {
        if let Some(apply) = self.apply_latched { apply(video, text); }
    }
    pub const NONE: Self = Self {
        default: None,
        load_video: None,
        load_presentation: None,
        load_audio: None,
        apply_latched: None,
        archive: None,
    };
}
pub fn texture_mode(filter: TextureFilter) -> &'static str {
    match filter {
        TextureFilter::Nearest => "GL_NEAREST",
        TextureFilter::Bilinear => "GL_LINEAR_MIPMAP_NEAREST",
        _ => "GL_LINEAR_MIPMAP_LINEAR",
    }
}
pub fn anisotropy(filter: TextureFilter) -> u32 {
    match filter {
        TextureFilter::Anisotropic2x => 2,
        TextureFilter::Anisotropic4x => 4,
        TextureFilter::Anisotropic8x => 8,
        TextureFilter::Anisotropic16x => 16,
        _ => 0,
    }
}
