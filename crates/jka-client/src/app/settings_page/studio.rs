//! Render Studio graphics, natively: the gear beside Studio's profile picker
//! opens the Video page over the Studio workspace, editing the Studio
//! profile instead of gameplay graphics (while a Studio profile is active
//! the renderer cvars belong to it; see `render_studio_cfg`). A "Studio
//! profile" rail group (profile file, HUD) comes before the Video groups.
use super::{Id, Rows, Value, ItemKind};
use crate::app::egui_menu::VideoSection;
use jka_studio::environment::Track;

pub(in crate::app) fn visible_section(section:VideoSection)->bool {
    // Post processing is the timeline's Post processing track; its depth of
    // field rows belong to the Studio camera lens.
    !matches!(section, VideoSection::DebugTools | VideoSection::Optimizations |
        VideoSection::Weather | VideoSection::EnvironmentLooks | VideoSection::PostProcessing)
}

#[derive(PartialEq)]
enum Placement { Profile, Skip, Timeline(Track) }

// Some controls are actions spanning multiple cvars. Match their row as well
// as the registry name so search and the native page agree.
fn placement(section:VideoSection,label:&str,cvar:&str)->Placement {
    use Placement::*;
    use VideoSection::*;
    if !visible_section(section) {return Skip}
    let key=cvar.to_ascii_lowercase();
    match section {
        Sun if label != "Sky mode" => Timeline(Track::Sky),
        Display if matches!(key.as_str(),"r_backend"|"r_gpuadapter"|"r_fullscreen"|"r_mode"|"r_swapinterval"|"r_maxframelatency")=>Skip,
        EnvironmentQuality if label=="Cloud coverage" || matches!(key.as_str(),"r_cloudcoverage"|"r_ponlaicloudcover")=>Timeline(Track::Sky),
        Lighting if matches!(key.as_str(),"r_relightambient"|"r_sunlighting"|"r_sunshadowstrength")=>Timeline(Track::Lighting),
        Water|BlueWater if matches!(label,"Wave height"|"Swell direction"|"Peak wavelength (m)"|"Choppiness"|"Foam gain"|"Spectrum wind speed")=>Timeline(Track::Ocean),
        Color if key.starts_with("r_color") || matches!(key.as_str(),"r_gamma"|"r_tonemap"|"r_autoexposure")=>Timeline(Track::Grade),
        _ if key.ends_with("debug")=>Skip,
        _=>Profile,
    }
}
pub(in crate::app) fn visible_row(section:VideoSection,label:&str,cvar:&str)->bool {
    placement(section,label,cvar)==Placement::Profile
}

impl Rows {
    // Filter after row decoration (reset, lock, ranges, etc.). Filtering in
    // push would attach the next decoration to the preceding visible row.
    pub(super) fn filter_studio_video(&mut self,section:VideoSection) {
        let mut keep=vec![false;self.items.len()];
        let mut controls=false;
        for (i,item) in self.items.iter().enumerate().rev() {
            keep[i]=match &item.kind {
                ItemKind::Section(_)=>std::mem::take(&mut controls),
                ItemKind::Note{..}=>controls,
                ItemKind::Row{label,..}=> {
                    let show=visible_row(section,label,&item.cvar) && self.pending_keys[i].is_none();
                    controls |= show;
                    show
                }
                _=>{controls=true;true}
            }
        }
        macro_rules! filter { ($($field:ident),*)=>{$({
            let mut flags=keep.iter();
            self.$field.retain(|_|*flags.next().unwrap());
        })*} }
        filter!(items,ids,ranges,buttons,defaults,cvars,choice_values,texts,resets,pending_keys,preset_keys,deferred,locks);
    }
}
use crate::app::render_studio_cfg::{StudioHudSettings, HUD_ELEMENTS};
use crate::app::{App, FrontendPage, OverlayMode};
use crate::ui::kit::Tone;

const HUD_PRESETS: [&str; 3] = ["Clean", "Gameplay", "Race"];

/// The Studio rail entries ahead of the Video sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum StudioSection {
    Profile,
    Hud,
}

pub(super) const STUDIO_RAIL: [(StudioSection, &str); 2] =
    [(StudioSection::Profile, "Profile"), (StudioSection::Hud, "HUD")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum StudioId {
    Profile,
    Save,
    MatchGameplay,
    HighQuality,
    Duplicate,
    Delete,
    ConfirmDelete,
    CancelDelete,
    Close,
    HudPreset(usize),
    /// Index into `HUD_ELEMENTS`.
    Hud(usize),
    EditPositions,
}

impl From<StudioId> for Id {
    fn from(id: StudioId) -> Self {
        Id::Studio(id)
    }
}

impl App {
    /// Render Studio's graphics window is open: the native page shows the
    /// Studio profile instead of Setup.
    pub(in crate::app) fn studio_graphics_native(&self) -> bool {
        self.front_end
            && self.frontend_page == FrontendPage::RenderStudio
            && self.render_studio.graphics_settings_open
            && !self.studio_locked()
            && self.egui_display_overlay() != OverlayMode::Video
    }

    pub(super) fn studio_rows(&self, rows: &mut Rows, section: StudioSection) -> (String, String) {
        match section {
            StudioSection::Profile => self.studio_profile_rows(rows),
            StudioSection::Hud => self.studio_hud_rows(rows),
        }
        ("Studio graphics".to_owned(),
            "Renderer and HUD settings for Studio preview and exports. Your gameplay settings are untouched; \
             the project remembers its profile."
                .to_owned())
    }

    fn studio_profile_rows(&self, rows: &mut Rows) {
        let studio = &self.render_studio;
        let unsaved = self.studio_cfg_unsaved();
        rows.section("Profile");
        rows.note("Choose Sky for the sky renderer. Use Track > Environment for time of day, weather and lighting.",Tone::Faint);
        let names: Vec<&str> = studio.graphics_profiles.iter().map(|name| name.trim_end_matches(".cfg")).collect();
        let selected = studio.graphics_profiles.iter().position(|name| *name == studio.graphics_profile)
            .unwrap_or(usize::MAX);
        rows.dropdown(StudioId::Profile, "Graphics profile",
            "The Studio CFG used for preview and exports. Unsaved changes are saved when you switch or leave. \
             Files: DinurdoJK/render-studio/profiles/*.cfg.",
            "", &names, selected);
        rows.status(Id::None, "Changes", "Whether the profile file matches the current Studio graphics.",
            if unsaved { "Unsaved changes" } else { "Saved" }, if unsaved { Tone::Warning } else { Tone::Dim });
        rows.action(StudioId::HighQuality, "Studio defaults",
            "Up to 8× MSAA, 16× anisotropic filtering, high model detail, shadows and reflections, and full-resolution clouds. Keeps your sky, grading and HUD. Changes auto-save when switching profiles or leaving Studio.",
            "High quality", false, true);
        rows.buttons("Match gameplay copies your gameplay renderer settings (not saved until you Save). \
            Save writes the current Studio graphics to the selected profile.",
            &[(StudioId::MatchGameplay.into(), "Match gameplay", false), (StudioId::Save.into(), "Save", unsaved)]);
        rows.text(StudioId::Duplicate, "Duplicate as",
            "Copy the current Studio graphics into a new named profile.", "",
            &studio.graphics_new_name, "new profile name", Some("Duplicate"), false);
        if studio.graphics_confirm_delete {
            rows.buttons("Delete the selected profile file? Gameplay settings are untouched.",
                &[(StudioId::CancelDelete.into(), "Cancel", false), (StudioId::ConfirmDelete.into(), "Confirm delete", true)]);
        } else {
            rows.action(StudioId::Delete, "Delete profile",
                "Delete the selected profile file. Gameplay settings are untouched.", "Delete", false,
                studio.graphics_profiles.len() > 1);
        }
        if !studio.status.is_empty() {
            rows.note(&studio.status, Tone::Dim);
        }
        rows.section("Studio");
        rows.action(StudioId::Close, "Back to Studio", "Close Studio graphics. Esc also closes it.", "Close", true, true);
    }

    fn studio_hud_rows(&self, rows: &mut Rows) {
        let hud = &self.render_studio.hud_settings;
        rows.section("HUD presets");
        let presets: Vec<(Id, &str, bool)> = HUD_PRESETS.iter().enumerate()
            .map(|(k, name)| (StudioId::HudPreset(k).into(), *name, false)).collect();
        rows.buttons("Set every HUD element at once. Independent from gameplay HUD cvars; saved with the Studio CFG.",
            &presets);
        rows.section("HUD elements");
        for (k, &(key, label)) in HUD_ELEMENTS.iter().enumerate() {
            rows.switch(StudioId::Hud(k), label,
                "Shown in Studio preview and exports. Saved in the selected Studio CFG.", "", hud.enabled(key));
        }
        rows.action(StudioId::EditPositions, "HUD positions",
            "Drag HUD elements in Program Preview. Closes Studio graphics.", "Edit positions", false, true);
    }

    pub(super) fn apply_studio_setting(&mut self, id: StudioId, value: Value) {
        let studio = &mut self.render_studio;
        match (id, value) {
            (StudioId::Profile, Value::Index(k)) => {
                if let Some(name) = studio.graphics_profiles.get(k).cloned() {
                    if let Err(error) = self.studio_cfg_select(&name) {
                        self.render_studio.status = format!("Could not load graphics profile: {error}");
                    }
                }
            }
            (StudioId::Save, Value::Press) => {
                self.render_studio.status = match self.studio_cfg_save() {
                    Ok(()) => format!("Saved {}", self.render_studio.graphics_profile),
                    Err(error) => format!("Could not save graphics profile: {error}"),
                };
            }
            (StudioId::HighQuality, Value::Press) => {
                self.render_studio.status = match self.studio_cfg_high_quality() {
                    Ok(()) => "High quality applied to the current Studio profile".into(),
                    Err(error) => format!("Could not apply Studio defaults: {error}"),
                };
            }
            (StudioId::MatchGameplay, Value::Press) => {
                if let Err(error) = self.studio_cfg_match_gameplay() {
                    self.render_studio.status = format!("Could not copy gameplay graphics: {error}");
                }
            }
            (StudioId::Delete, Value::Press) => studio.graphics_confirm_delete = true,
            (StudioId::CancelDelete, Value::Press) => studio.graphics_confirm_delete = false,
            (StudioId::ConfirmDelete, Value::Press) => {
                self.render_studio.status = match self.studio_cfg_delete() {
                    Ok(()) => format!("Deleted profile; now using {}", self.render_studio.graphics_profile),
                    Err(error) => format!("Could not delete graphics profile: {error}"),
                };
                self.render_studio.graphics_confirm_delete = false;
            }
            (StudioId::Close, Value::Press) => studio.graphics_settings_open = false,
            (StudioId::HudPreset(k), Value::Press) => {
                if let Some(name) = HUD_PRESETS.get(k) {
                    studio.hud_settings = StudioHudSettings::preset(name);
                }
            }
            (StudioId::Hud(k), Value::Bool(on)) => {
                if let Some(&(key, _)) = HUD_ELEMENTS.get(k) {
                    studio.hud_settings.set(key, on);
                }
            }
            (StudioId::EditPositions, Value::Press) => {
                self.render_studio.hud_editing = true;
                self.align_studio_defaults_for_editor();
                self.render_studio.graphics_settings_open = false;
            }
            _ => {}
        }
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    pub(super) fn apply_studio_text(&mut self, id: StudioId, text: &str) {
        if id != StudioId::Duplicate {
            return;
        }
        self.render_studio.graphics_new_name = text.to_owned();
        if text.trim().is_empty() {
            return;
        }
        self.render_studio.status = match self.studio_cfg_create(text) {
            Ok(()) => {
                self.render_studio.graphics_new_name.clear();
                format!("Created {}", self.render_studio.graphics_profile)
            }
            Err(error) => format!("Could not create graphics profile: {error}"),
        };
        self.publish_ui();
    }
}
