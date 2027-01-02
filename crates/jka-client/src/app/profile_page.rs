//! Native Profile page (frontend Profile and the in-game PROFILE tab):
//! Look, Force and Emotes beside the renderer-owned character preview.
//!
//! The page is laid out here, once per tick, into a `ui::profile_page`
//! widget list. The same list answers hit tests: each interactive widget
//! carries an index into `ProfilePageUi::actions`. Model portraits share the
//! renderer's thumbnail atlas with the Shader Remaps page (never shown
//! together). Every control writes the same cvars the egui page did; Apply
//! still sends userinfo and `forcechanged`. No egui.
mod emotes;
mod force;
mod look;

use super::egui_menu::TOP_PROFILE;
use super::shader_remap_editor::ThumbSlots;
use super::{ui_catalog, App, FrontendPage, OverlayMode};
use crate::renderer::RenderCommand;
use crate::ui::color_picker::{self, Part};
use crate::ui::flex::{contains, Bounds};
use crate::ui::kit::{EditResult, FieldEdit, FieldView, ScrollDrag, Scrollbar, Tone};
use crate::ui::profile_page::{Align, HitId, ProfileView, Widget};
use jka_assets::body_shape::procedural::BodyArea;
use std::time::Instant;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// `profile_selected_section` values (shared with the preview code).
pub(in crate::app) const SECTION_LOOK: usize = 1;
pub(in crate::app) const SECTION_FORCE: usize = 2;
pub(in crate::app) const SECTION_EMOTES: usize = 5;
const TABS: [(usize, &str); 3] = [(SECTION_LOOK, "LOOK"), (SECTION_FORCE, "FORCE"), (SECTION_EMOTES, "EMOTES")];
const STATUS_SECS: f32 = 4.0;
/// A slider turned with the wheel applies after this pause.
const WHEEL_REST: std::time::Duration = std::time::Duration::from_millis(250);
const BODY_EDIT_PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum FieldId {
    Name,
    ModelSearch,
    PresetName,
    EmoteSearch,
    /// Rename an emote wheel category (index).
    Category(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ListId {
    Library,
    Variants,
    Emotes,
    Categories,
    Popup,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum PopupKind {
    Multipart(usize),
    ModelColor,
    Hilt(usize),
    SaberColor(usize),
    Cosmetic(u8),
    ForceModel(u8),
    Preset,
    EmoteCategory(String),
    EmoteVariant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum SliderId {
    Fat,
    Muscle,
    Belly,
    Waist,
    Hips,
    Thighs,
    Shoulders,
    Torso,
    Arms,
    Hands,
    Calves,
    Face(usize),
    Feet,
    Head,
    Glute,
    GluteCrease,
    Breast,
    BreastShape,
    Height,
    Age,
    /// Viewer settings for every character, not part of this body.
    JiggleStrength(JigglePart),
    JiggleFirmness(JigglePart),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum JigglePart {
    Breast,
    Glute,
    Stomach,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum Action {
    Tab(usize),
    Apply,
    Focus(FieldId),
    Clear(FieldId),
    Open(PopupKind),
    Slider(SliderId),
    /// The colour picker of the model or a blade.
    Picker(PickerTarget),
    /// Pointer over the character stage: orbit and zoom.
    Stage,
    /// A click on a surface that must not fall through.
    Block,
    // Look
    LookView(bool),
    SkinFilter(usize),
    Model(String),
    MultipartStep(usize, i32),
    MultipartSet(usize, String),
    ModelColorSet([u8; 3]),
    SaberMode(u8),
    HiltStep(usize, i32),
    HiltSet(usize, String),
    SaberStock(usize, i32),
    CosmeticStep(u8, i32),
    CosmeticSet(u8, Option<u32>),
    EditFace(bool),
    ResetBody,
    /// A part's two bits of `r_jigglePhysics`.
    JiggleWho(JigglePart, u8),
    JiggleAllOff,
    /// `r_jiggleOtherPlayers`.
    JiggleOthers(u8),
    RemoteBodyCustomization(crate::ui::settings::video::RemoteBodyCustomization),
    ForceModelMode(u8),
    ForceModelStep(u8, i32),
    ForceModelSet(u8, String),
    HideCosmetics,
    Seasonal,
    // Force
    ForceSide(u8),
    ForcePower(usize, u8),
    PresetStep(i32),
    PresetLoad(String),
    PresetSave,
    PresetDelete,
    // Emotes
    EmoteEffects,
    EmoteStop,
    EmoteRefresh,
    EmoteFilter(String, bool),
    EditCategories,
    CategoryRemove(String),
    CategoryAdd,
    EmotePlay(String),
    EmoteStar(String),
    EmoteCategoryStep(String, i32),
    EmoteCategorySet(String, String),
    EmoteVariantSet(usize),
}

/// What a colour picker edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PickerTarget {
    /// char_color_red/green/blue.
    Model,
    /// Blade 0 or 1: custom RGB (`cp_sbRGB1/2`).
    Saber(usize),
}

/// The colour picker last used: the HSV it shows (keeps the hue through
/// grey and black), its bounds and the part being dragged.
#[derive(Clone, Copy, Debug)]
struct PickerDrag {
    target: PickerTarget,
    hsv: [f32; 3],
    bounds: Bounds,
    part: Option<Part>,
}

#[derive(Clone, Copy, Debug)]
struct SliderDrag {
    id: SliderId,
    hit: HitId,
    track: Bounds,
    staged: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
struct StageDrag {
    start: [f32; 2],
    last: [f32; 2],
    at: Instant,
    moved: bool,
}

/// Value range and behaviour of one slider.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct SliderSpec {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub default: f32,
    pub value: f32,
    /// Apply on release (body remeshes are costly).
    pub defer: bool,
}

#[derive(Default)]
pub(in crate::app) struct ProfilePageUi {
    active: bool,
    thumbs: ThumbSlots,
    view: Option<ProfileView>,
    actions: Vec<Action>,
    lists: Vec<(Bounds, ListId)>,
    /// Force power rows, by power, for right click.
    force_rows: Vec<(Bounds, usize)>,
    stage: Bounds,
    region: Bounds,
    pointer: [f32; 2],
    hover: Option<HitId>,
    focus: Option<FieldId>,
    edit: FieldEdit,
    /// Category rename buffer while a category field is focused.
    category_text: String,
    popup: Option<(PopupKind, Bounds)>,
    drag: Option<SliderDrag>,
    scroll_drag: Option<(ListId, ScrollDrag)>,
    scrollbars: Vec<(ListId, Scrollbar)>,
    picker: Option<PickerDrag>,
    stage_drag: Option<StageDrag>,
    /// The slider the wheel changes, picked by clicking it or the body.
    selected: Option<SliderId>,
    /// The body part clicked to select it.
    selected_area: Option<BodyArea>,
    /// Body parts tinted in the preview.
    pub(in crate::app) highlight: Vec<BodyArea>,
    /// A wheel change waiting for the wheel to rest (body remeshes are costly).
    wheel: Option<(SliderId, f32, Instant)>,
    /// Part of a notch from a fine-grained wheel.
    wheel_rest: f32,
    /// Last slider-label click, for double-click reset.
    label_click: Option<(SliderId, Instant)>,
    /// A slider value being typed into its value box.
    number: Option<(SliderId, String, FieldEdit)>,
    last_tick: Option<Instant>,
    status: Option<(String, Tone, Instant)>,
    // Scroll positions (first row or item).
    library_first: usize,
    variant_first: usize,
    emote_first: usize,
    category_first: usize,
    popup_first: usize,
    // Look
    look_others: bool,
    pub(in crate::app) editing_face: bool,
    body_edit_at: Option<Instant>,
    pub(in crate::app) preview_motion: super::frontend_previews::ProfilePreviewMotion,
    /// Model and sex the body panel last showed; keeps it up while a slider
    /// change reloads that model.
    body_model: Option<(String, bool)>,
    // Force
    preset_name: String,
    presets: Option<(u8, Vec<super::profile_force::ForcePreset>)>,
    preset_selected: Option<String>,
    // Emotes
    emote_search: String,
    emote_filter: String,
    emote_favorites: bool,
    editing_categories: bool,
    /// The character's world spot while it stands in the live world.
    pub(in crate::app) scene: Option<super::profile_scene::ProfileScene>,
    /// Asset-preview mode last sent for the scene (isolated = true).
    preview_mode_sent: Option<bool>,
}

impl ProfilePageUi {
    pub(in crate::app) fn stage_bounds(&self) -> Bounds {
        self.stage
    }

    pub(in crate::app) fn preview_should_idle(&mut self, now: Instant) -> bool {
        if self.editing_face {
            return true;
        }
        if self.drag.is_some() || self.number.is_some() || self.wheel.is_some() {
            self.body_edit_at = Some(now);
        }
        self.body_edit_at.is_some_and(|at| now.saturating_duration_since(at) < BODY_EDIT_PAUSE)
    }

    pub(in crate::app) fn clear_body_edit_pause(&mut self) {
        self.body_edit_at = None;
    }

    /// The filesystem changed: every resident portrait may be stale.
    pub(in crate::app) fn forget_thumbs(&mut self) {
        let allocated = self.thumbs.allocated();
        self.thumbs = ThumbSlots::default();
        if allocated {
            // Keep the flag so the atlas is still released on close.
            self.thumbs.take_uploads();
        }
        self.presets = None;
    }

    fn scroll_mut(&mut self, list: ListId) -> &mut usize {
        match list {
            ListId::Library => &mut self.library_first,
            ListId::Variants => &mut self.variant_first,
            ListId::Emotes => &mut self.emote_first,
            ListId::Categories => &mut self.category_first,
            ListId::Popup => &mut self.popup_first,
        }
    }
}

// ------------------------------------------------------------- builder --

/// One page build: widgets, their actions, tooltips and wheel regions.
pub(super) struct Build {
    pub w: Vec<Widget>,
    pub actions: Vec<Action>,
    pub tips: Vec<(Bounds, Vec<(String, Tone)>)>,
    pub lists: Vec<(Bounds, ListId)>,
    scrollbars: Vec<(ListId, Scrollbar)>,
    pub force_rows: Vec<(Bounds, usize)>,
    pub s: f32,
    pub popup: Option<usize>,
    /// Portrait keys to request from the catalog worker: (key, model, skin).
    pub requests: Vec<(String, String, String)>,
    /// The slider whose value is being typed, and its text.
    pub number: Option<(SliderId, FieldView)>,
}

impl Build {
    pub fn act(&mut self, action: Action) -> HitId {
        self.actions.push(action);
        (self.actions.len() - 1) as HitId
    }

    pub fn add(&mut self, widget: Widget) {
        self.w.push(widget);
    }

    pub fn text(&mut self, b: Bounds, text: impl Into<String>, size: f32, tone: Tone) {
        self.add(Widget::Text { b, text: text.into(), size, tone, align: Align::Left });
    }

    pub fn text_at(&mut self, b: Bounds, text: impl Into<String>, size: f32, tone: Tone, align: Align) {
        self.add(Widget::Text { b, text: text.into(), size, tone, align });
    }

    pub fn heading(&mut self, b: Bounds, text: &str, detail: impl Into<String>) {
        self.add(Widget::Heading { b, text: text.to_owned(), detail: detail.into() });
    }

    pub fn button(&mut self, b: Bounds, label: &str, primary: bool, enabled: bool, action: Action) {
        let hit = self.act(action);
        self.add(Widget::Button { b, label: label.to_owned(), primary, enabled, hit });
    }

    pub fn chip(&mut self, b: Bounds, label: &str, selected: bool, action: Action) {
        let hit = self.act(action);
        self.add(Widget::Chip { b, label: label.to_owned(), selected, enabled: true, hit });
    }

    pub fn check(&mut self, b: Bounds, label: &str, on: bool, action: Action) {
        let hit = self.act(action);
        self.add(Widget::Check { b, label: label.to_owned(), on, hit });
    }

    pub fn select(&mut self, b: Bounds, value: &str, open: bool, enabled: bool, popup: PopupKind, prev: Action, next: Action) {
        let hit = self.act(Action::Open(popup));
        let prev = self.act(prev);
        let next = self.act(next);
        self.add(Widget::Select { b, value: value.to_owned(), open, enabled, hit, prev, next });
    }

    pub fn tip(&mut self, b: Bounds, lines: &[&str]) {
        let mut out: Vec<(String, Tone)> = Vec::with_capacity(lines.len());
        for (k, line) in lines.iter().enumerate() {
            out.push(((*line).to_owned(), if k == 0 { Tone::Text } else { Tone::Dim }));
        }
        self.tips.push((b, out));
    }

    pub fn area(&mut self, b: Bounds, action: Action) {
        let hit = self.act(action);
        self.add(Widget::Area { b, hit });
    }

    /// Label, track and value on one row.
    pub fn slider(&mut self, b: Bounds, id: SliderId, label: &str, spec: SliderSpec, text: String) {
        let s = self.s;
        let track = [b[0] + b[2] * 0.44, b[1] + 4.0 * s, b[2] * 0.38, b[3] - 8.0 * s];
        let fraction = if spec.max > spec.min { (spec.value - spec.min) / (spec.max - spec.min) } else { 0.0 };
        let modified = (spec.value - spec.default).abs() > spec.step * 0.5;
        let hit = self.act(Action::Slider(id));
        let editing = self.number.as_ref().filter(|(at, _)| *at == id).map(|(_, field)| field.clone());
        self.add(Widget::Slider { b, track, label: label.to_owned(), fraction, value: text, modified, hit, editing });
    }

    pub fn scrollbar(&mut self, list: ListId, b: Bounds, first: usize, total: usize, visible: usize) {
        if let Some(bar) = Scrollbar::list(b, self.s, first, total, visible) {
            self.scrollbars.push((list, bar));
            self.add(Widget::Scroll { b, first, total, visible });
        }
    }

    /// Wheel target for a scrolling list.
    pub fn list(&mut self, b: Bounds, list: ListId) {
        self.lists.push((b, list));
    }
}

/// Page geometry shared by every tab.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub s: f32,
    pub region: Bounds,
    pub card: Bounds,
    pub stage: Bounds,
    /// Card body between the tab strip and the footer.
    pub content: Bounds,
    pub footer: Bounds,
}

impl App {
    /// The Profile page is the visible menu page.
    pub(in crate::app) fn profile_page_visible(&self) -> bool {
        let page = if self.front_end {
            self.frontend_page == FrontendPage::Profile && self.egui_display_overlay() != OverlayMode::Video
        } else {
            self.egui_display_overlay() == OverlayMode::Game
                && self.menu_selected == TOP_PROFILE
                && self.native_menu_bar_visible()
        };
        page && self.video_confirmation.is_none()
            && self.loading.is_none()
            && !self.video.skip_ui
            && self.window.is_some()
    }

    pub(in crate::app) fn profile_page_snapshot(&self) -> Option<ProfileView> {
        if self.profile_page_visible() { self.profile_page.view.clone() } else { None }
    }

    pub(in crate::app) fn install_profile_thumb(&mut self, key: String, image: Option<ui_catalog::DecodedImage>) {
        if !self.profile_page_visible() {
            self.profile_page.thumbs.drop_pending(&key);
            return;
        }
        self.profile_page.thumbs.accept(key, image);
    }

    fn profile_frame(&self) -> Option<Frame> {
        let size = self.window.as_ref()?.inner_size();
        let (w, h) = (size.width.max(1) as f32, size.height.max(1) as f32);
        let s = h / 1125.0;
        let (top, bottom) = self.menu_chrome_insets()?;
        let g = 28.0 * s;
        let region = [g, top + 10.0 * s, w - 2.0 * g, (bottom - top - 20.0 * s).max(200.0 * s)];
        let card_w = match self.profile_selected_section {
            SECTION_FORCE => 560.0 * s,
            SECTION_EMOTES => (region[2] * 0.52).clamp(560.0 * s, 960.0 * s),
            _ => (region[2] * 0.31).clamp(440.0 * s, 580.0 * s),
        }
        .min(region[2] * 0.6);
        let card = [region[0], region[1], card_w, region[3]];
        let stage_x = card[0] + card[2] + 16.0 * s;
        let stage = [stage_x, region[1], (region[0] + region[2] - stage_x).max(1.0), region[3]];
        let footer_h = if self.profile_selected_section == SECTION_EMOTES { 0.0 } else { 58.0 * s };
        let top_h = 60.0 * s;
        let content = [card[0] + 20.0 * s, card[1] + top_h, card[2] - 40.0 * s, card[3] - top_h - footer_h - 10.0 * s];
        let footer = [card[0] + 20.0 * s, card[1] + card[3] - footer_h, card[2] - 40.0 * s, footer_h];
        Some(Frame { s, region, card, stage, content, footer })
    }

    pub(super) fn profile_field(&self, id: FieldId, text: &str) -> FieldView {
        let ui = &self.profile_page;
        if ui.focus == Some(id) {
            let text = if matches!(id, FieldId::Category(_)) { ui.category_text.as_str() } else { text };
            ui.edit.view(text)
        } else {
            FieldView { text: text.to_owned(), caret: None, all_selected: false }
        }
    }

    pub(super) fn profile_field_widget(&self, b: &mut Build, bounds: Bounds, id: FieldId, text: &str, hint: &str) {
        let field = self.profile_field(id, text);
        let hit = b.act(Action::Focus(id));
        let clear = b.act(Action::Clear(id));
        b.add(Widget::Field { b: bounds, field, hint: hint.to_owned(), hit, clear: Some(clear) });
    }

    pub(super) fn profile_popup_open(&self, kind: &PopupKind) -> bool {
        self.profile_page.popup.as_ref().is_some_and(|(open, _)| open == kind)
    }

    pub(super) fn profile_status(&mut self, text: impl Into<String>, tone: Tone) {
        self.profile_page.status = Some((text.into(), tone, Instant::now()));
    }

    // -------------------------------------------------------------- build --

    /// Rebuild the page; true when the view changed.
    fn refresh_profile_view(&mut self) -> bool {
        let Some(frame) = self.profile_frame() else { return false };
        self.profile_page.thumbs.next_frame();
        let mut b = Build {
            w: Vec::with_capacity(512),
            actions: Vec::with_capacity(512),
            tips: Vec::new(),
            lists: Vec::new(),
            scrollbars: Vec::new(),
            force_rows: Vec::new(),
            s: frame.s,
            popup: None,
            requests: Vec::new(),
            number: self.profile_page.number.as_ref().map(|(id, text, edit)| (*id, edit.view(text))),
        };
        let s = frame.s;
        // The stage comes first so every panel drawn over it wins hit tests.
        b.area(frame.stage, Action::Stage);
        b.add(Widget::Frame { b: frame.stage });
        b.add(Widget::Card { b: frame.card });
        b.area(frame.card, Action::Block);
        let mut x = frame.card[0] + 14.0 * s;
        for (section, label) in TABS {
            let w = 112.0 * s;
            let hit = b.act(Action::Tab(section));
            b.add(Widget::Tab { b: [x, frame.card[1] + 8.0 * s, w, 42.0 * s], label: label.to_owned(),
                selected: self.profile_selected_section == section, hit });
            x += w;
        }
        b.add(Widget::Divider { b: [frame.card[0] + 14.0 * s, frame.card[1] + 50.0 * s, frame.card[2] - 28.0 * s, 1.0] });

        match self.profile_selected_section {
            SECTION_FORCE => self.profile_force_page(&mut b, &frame),
            SECTION_EMOTES => self.profile_emotes_page(&mut b, &frame),
            _ => self.profile_look_page(&mut b, &frame),
        }
        if self.profile_selected_section != SECTION_EMOTES {
            self.profile_footer(&mut b, &frame);
        }
        // Model name on the stage (Look places its own beside the hand box).
        let display = self.profile_model_staged.clone().unwrap_or_else(|| self.solo_client_info.model_cvar());
        let model_name = display.split('/').next().unwrap_or(&display).to_ascii_uppercase();
        if self.profile_selected_section != SECTION_LOOK {
            b.text([frame.stage[0] + 20.0 * s, frame.stage[1] + frame.stage[3] - 46.0 * s, 600.0 * s, 34.0 * s],
                model_name, 22.0, Tone::Text);
        }
        self.profile_popup(&mut b, &frame);

        let ui = &mut self.profile_page;
        let tooltip_ok = ui.drag.is_none() && ui.scroll_drag.is_none();
        let view = ProfileView {
            widgets: std::mem::take(&mut b.w),
            scale: s,
            pointer: ui.pointer,
            popup: b.popup,
            tips: if tooltip_ok { std::mem::take(&mut b.tips) } else { Vec::new() },
            drag: ui.drag.map(|d| d.hit),
            selected: ui.selected.and_then(|id| b.actions.iter().position(|a| *a == Action::Slider(id)))
                .map(|hit| hit as HitId),
        };
        ui.actions = std::mem::take(&mut b.actions);
        ui.lists = std::mem::take(&mut b.lists);
        ui.scrollbars = b.scrollbars;
        ui.force_rows = b.force_rows;
        ui.stage = frame.stage;
        ui.region = frame.region;
        let changed = ui.view.as_ref() != Some(&view);
        ui.view = Some(view);

        for (slot, size, rgba) in self.profile_page.thumbs.take_uploads() {
            self.render_command(RenderCommand::RemapThumb { slot, size, rgba });
        }
        for (key, model, skin) in b.requests {
            self.ui_catalog.request(&self.base, self.game.as_deref(),
                ui_catalog::CatalogRequest::ProfileIcon { key, model, skin });
        }
        if self.profile_page.scene.is_none() {
            self.set_asset_preview_viewport_px(frame.stage);
        }
        changed
    }

    fn profile_footer(&mut self, b: &mut Build, frame: &Frame) {
        let s = frame.s;
        let f = frame.footer;
        b.add(Widget::Divider { b: [f[0], f[1], f[2], 1.0] });
        let pending = self.profile_has_pending_changes();
        let label = if pending { "Apply changes" } else { "Applied" };
        b.button([f[0], f[1] + 12.0 * s, 200.0 * s, 36.0 * s], label, pending, pending, Action::Apply);
        let note = match &self.profile_page.status {
            Some((text, tone, _)) => (text.clone(), *tone),
            None if pending => ("Sent to the server when you apply or leave Profile.".to_owned(), Tone::Dim),
            None => (String::new(), Tone::Dim),
        };
        b.text([f[0] + 214.0 * s, f[1] + 12.0 * s, f[2] - 214.0 * s, 36.0 * s], note.0, 11.0, note.1);
    }

    /// The open popup, drawn last. List popups scroll with the wheel.
    fn profile_popup(&mut self, b: &mut Build, frame: &Frame) {
        let Some((kind, anchor)) = self.profile_page.popup.clone() else { return };
        let s = frame.s;
        let mut items: Vec<(String, String, bool, Action)> = Vec::new();
        match &kind {
            PopupKind::ModelColor | PopupKind::SaberColor(_) => {
                self.profile_color_popup(b, frame, &kind, anchor);
                return;
            }
            PopupKind::Multipart(part) => self.profile_multipart_items(*part, &mut items),
            PopupKind::Hilt(hand) => self.profile_hilt_items(*hand, &mut items),
            PopupKind::Cosmetic(group) => self.profile_cosmetic_items(*group, &mut items),
            PopupKind::ForceModel(slot) => self.profile_force_model_items(*slot, &mut items),
            PopupKind::Preset => self.profile_preset_items(&mut items),
            PopupKind::EmoteCategory(id) => self.profile_emote_category_items(id, &mut items),
            PopupKind::EmoteVariant => self.profile_emote_variant_items(&mut items),
        }
        let row = 30.0 * s;
        let visible = items.len().clamp(1, 14);
        let w = anchor[2].max(240.0 * s);
        let h = visible as f32 * row + 8.0 * s;
        let mut y = anchor[1] + anchor[3] + 4.0 * s;
        let bottom = frame.region[1] + frame.region[3];
        if y + h > bottom {
            y = (anchor[1] - h - 4.0 * s).max(frame.region[1]);
        }
        let x = anchor[0].min(frame.region[0] + frame.region[2] - w);
        let pb = [x, y, w, h];
        b.popup = Some(b.w.len());
        b.add(Widget::Popup { b: pb });
        b.area(pb, Action::Block);
        if items.is_empty() {
            b.text([x + 12.0 * s, y + 4.0 * s, w - 24.0 * s, row], "Nothing to choose.", 11.0, Tone::Faint);
            return;
        }
        let max_first = items.len().saturating_sub(visible);
        let first = self.profile_page.popup_first.min(max_first);
        self.profile_page.popup_first = first;
        let list = [x + 4.0 * s, y + 4.0 * s, w - 8.0 * s, h - 8.0 * s];
        for (k, (label, detail, selected, action)) in items.into_iter().enumerate().skip(first).take(visible) {
            let hit = b.act(action);
            let r = (k - first) as f32;
            b.add(Widget::Item { b: [list[0], list[1] + r * row, list[2] - 6.0 * s, row], label, detail, selected, hit });
        }
        b.scrollbar(ListId::Popup, list, first, max_first + visible, visible);
        b.list(pb, ListId::Popup);
    }

    /// Open a list popup scrolled so its selected row shows.
    fn profile_open_popup(&mut self, kind: PopupKind, anchor: Bounds) {
        if self.profile_popup_open(&kind) {
            self.profile_page.popup = None;
            return;
        }
        let mut items = Vec::new();
        match &kind {
            PopupKind::Multipart(part) => self.profile_multipart_items(*part, &mut items),
            PopupKind::Hilt(hand) => self.profile_hilt_items(*hand, &mut items),
            PopupKind::Cosmetic(group) => self.profile_cosmetic_items(*group, &mut items),
            PopupKind::ForceModel(slot) => self.profile_force_model_items(*slot, &mut items),
            PopupKind::Preset => self.profile_preset_items(&mut items),
            PopupKind::EmoteCategory(id) => self.profile_emote_category_items(id, &mut items),
            PopupKind::EmoteVariant => self.profile_emote_variant_items(&mut items),
            PopupKind::ModelColor | PopupKind::SaberColor(_) => {}
        }
        let selected = items.iter().position(|item| item.2).unwrap_or(0);
        self.profile_page.popup_first = selected.saturating_sub(5);
        self.profile_page.popup = Some((kind, anchor));
    }

    // --------------------------------------------------------------- tick --

    pub(in crate::app) fn tick_profile_page(&mut self) {
        let now = Instant::now();
        let visible = self.profile_page_visible();
        if !visible || self.profile_page.wheel.is_some_and(|(_, _, at)| now.duration_since(at) >= WHEEL_REST) {
            self.profile_commit_wheel();
        }
        if !visible {
            let ui = &mut self.profile_page;
            if ui.active {
                ui.active = false;
                ui.editing_face = false;
                ui.clear_body_edit_pause();
                ui.preview_motion = Default::default();
                ui.selected = None;
                ui.selected_area = None;
                ui.highlight.clear();
                ui.view = None;
                ui.popup = None;
                ui.focus = None;
                ui.drag = None;
                ui.scroll_drag = None;
                ui.number = None;
                ui.stage_drag = None;
                ui.hover = None;
                ui.presets = None;
                ui.scene = None;
                ui.preview_mode_sent = None;
                if let Some(session) = self.game_session.as_mut() {
                    session.weapon_fx.set_hidden_saber_entity(None);
                }
                if ui.thumbs.allocated() {
                    ui.thumbs = ThumbSlots::default();
                    if !self.shader_remap_visible() {
                        self.render_command(RenderCommand::RemapThumbsRelease);
                    }
                }
            }
            return;
        }
        if !self.profile_page.active {
            self.profile_page.active = true;
            self.profile_page.preview_mode_sent = None;
            self.profile_page.last_tick = Some(now);
            self.profile_page.popup = None;
            self.profile_page.focus = None;
        }
        self.ensure_profile_catalog();
        if !matches!(self.profile_selected_section, SECTION_LOOK | SECTION_FORCE | SECTION_EMOTES) {
            self.profile_selected_section = SECTION_LOOK;
        }
        let dt = self.profile_page.last_tick.map_or(0.0, |at| now.duration_since(at).as_secs_f32()).clamp(0.0, 0.08);
        self.profile_page.last_tick = Some(now);
        if self.profile_page.status.as_ref().is_some_and(|(_, _, at)| now.duration_since(*at).as_secs_f32() > STATUS_SECS) {
            self.profile_page.status = None;
        }
        // Blades are always shown in Profile.
        if !self.profile_studio_show_saber {
            self.profile_studio_show_saber = true;
            self.profile_preview_key = None;
        }
        self.profile_scene_tick();
        self.profile_stage_tick(dt);
        if self.profile_page.scene.is_none() {
            self.profile_backdrop_tick();
        }
        if self.profile_selected_section == SECTION_EMOTES {
            self.profile_emote_sound_tick();
        }
        let changed = self.refresh_profile_view();
        self.update_profile_preview();
        if changed {
            self.publish_ui();
        }
    }

    /// Stand the character in the live world when there is one; otherwise
    /// keep the isolated preview.
    fn profile_scene_tick(&mut self) {
        let spot = if self.profile_preview_active { self.profile_scene_spot() } else { None };
        // The spot stays fixed while open; only a world appearing or going away changes it.
        let scene = match (self.profile_page.scene, spot) {
            (Some(current), Some(_)) => Some(current),
            (_, spot) => spot,
        };
        if scene != self.profile_page.scene {
            self.profile_page.scene = scene;
            self.profile_preview_key = None;
        }
        // In game the preview stands in for the player: hide their sabers
        // too (their model surfaces are filtered in `render_snapshot`).
        let hidden = scene.and_then(|_| self.game_session.as_ref())
            .and_then(|session| session.client_game.presentation_client_num())
            .and_then(|client| u16::try_from(client).ok());
        if let Some(session) = self.game_session.as_mut() {
            session.weapon_fx.set_hidden_saber_entity(hidden);
        }
        let isolated = scene.is_none();
        if self.profile_preview_active && self.profile_page.preview_mode_sent != Some(isolated) {
            self.profile_page.preview_mode_sent = Some(isolated);
            self.render_command(RenderCommand::SetAssetPreviewMode(isolated));
            if !isolated {
                self.asset_preview_viewport_key = None;
                self.render_command(RenderCommand::SetAssetPreviewViewport(None));
            }
        }
    }

    /// The camera and viewport the character is seen through: the full
    /// window in the world, else the stage.
    pub(super) fn profile_view(&self) -> (crate::app::Camera, Bounds) {
        let camera = self.asset_preview_camera();
        match (self.profile_page.scene, self.window.as_ref()) {
            (Some(_), Some(window)) => {
                let size = window.inner_size();
                (camera, [0.0, 0.0, size.width as f32, size.height as f32])
            }
            _ => (camera, self.profile_page.stage),
        }
    }

    /// Inertial orbit, camera easing and the head following the pointer.
    fn profile_stage_tick(&mut self, dt: f32) {
        if self.profile_page.stage_drag.is_none() && self.profile_studio_spin_velocity.abs() > 0.08 {
            let velocity = self.profile_studio_spin_velocity;
            self.profile_preview_yaw = (self.profile_preview_yaw + velocity * dt).rem_euclid(360.0);
            self.profile_studio_camera.target_yaw = self.profile_preview_yaw;
            self.profile_studio_spin_velocity *= (-3.4 * dt).exp();
            self.profile_preview_key = None;
        }
        self.tick_profile_studio_camera(dt);
        let highlight = self.profile_highlight_areas();
        if self.profile_page.highlight != highlight {
            self.profile_page.highlight = highlight;
            self.profile_preview_key = None;
        }
        let stage = self.profile_page.stage;
        let p = self.profile_page.pointer;
        let over_stage = self.profile_page.stage_drag.is_none()
            && self.profile_page.hover.and_then(|hit| self.profile_page.actions.get(hit as usize)) == Some(&Action::Stage);
        let target = if over_stage && !self.profile_page.editing_face && stage[2] > 1.0 {
            [((p[0] - stage[0] - stage[2] * 0.5) / (stage[2] * 0.5)).clamp(-1.0, 1.0),
             ((p[1] - stage[1] - stage[3] * 0.5) / (stage[3] * 0.5)).clamp(-1.0, 1.0)]
        } else {
            [0.0, 0.0]
        };
        let gain = (dt * 5.5).min(1.0);
        for i in 0..2 {
            let next = self.profile_studio_head_look[i] + (target[i] - self.profile_studio_head_look[i]) * gain;
            if (next - self.profile_studio_head_look[i]).abs() > 0.0004 {
                self.profile_studio_head_look[i] = next;
                self.profile_preview_key = None;
            }
        }
    }

    // -------------------------------------------------------------- input --

    fn profile_hit(&self, p: [f32; 2]) -> Option<(HitId, Bounds)> {
        let view = self.profile_page.view.as_ref()?;
        let start = view.popup.unwrap_or(0);
        // With a popup open only the popup takes clicks.
        if view.popup.is_some() {
            return view.widgets[start..].iter().rev().find_map(|w| w.hit(p).map(|hit| (hit, w.bounds())));
        }
        view.widgets.iter().rev().find_map(|w| w.hit(p).map(|hit| (hit, w.bounds())))
    }

    fn profile_set_pointer(&mut self, p: [f32; 2]) {
        self.profile_page.pointer = p;
        let hover = self.profile_hit(p).map(|(hit, _)| hit);
        let ui = &mut self.profile_page;
        let moved = ui.hover != hover || ui.drag.is_some() || ui.view.as_ref().is_some_and(|v| !v.tips.is_empty());
        ui.hover = hover;
        if let Some(view) = ui.view.as_mut() {
            view.pointer = p;
        }
        if moved {
            self.publish_ui();
        }
    }

    pub(in crate::app) fn native_profile_event(&mut self, event: &WindowEvent) -> bool {
        if !self.profile_page_visible() || self.profile_page.view.is_none() {
            return false;
        }
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let p = [position.x as f32, position.y as f32];
                if let Some((list, drag)) = self.profile_page.scroll_drag {
                    self.cursor_position = (position.x, position.y);
                    self.profile_page.pointer = p;
                    self.profile_scroll_to(list, drag, p[1]);
                    return true;
                }
                if let Some(drag) = self.profile_page.drag {
                    self.profile_slider_drag(drag, p[0]);
                }
                if self.profile_page.picker.is_some_and(|pick| pick.part.is_some()) {
                    self.profile_picker_drag(p);
                }
                if let Some(mut drag) = self.profile_page.stage_drag {
                    let dx = (p[0] - drag.last[0]) / self.profile_frame_scale();
                    let dt = drag.at.elapsed().as_secs_f32().max(0.0001);
                    if (p[0] - drag.start[0]).abs() + (p[1] - drag.start[1]).abs() > 4.0 {
                        drag.moved = true;
                    }
                    if drag.moved && dx.abs() > 0.01 {
                        self.profile_preview_yaw = (self.profile_preview_yaw + dx * 0.42).rem_euclid(360.0);
                        self.profile_studio_camera.target_yaw = self.profile_preview_yaw;
                        self.profile_studio_spin_velocity = (dx * 0.42 / dt).clamp(-560.0, 560.0);
                        self.profile_preview_key = None;
                    }
                    drag.last = p;
                    drag.at = Instant::now();
                    self.profile_page.stage_drag = Some(drag);
                }
                self.profile_set_pointer(p);
                false
            }
            WindowEvent::Focused(false) | WindowEvent::Resized(_) => {
                self.profile_page.scroll_drag = None;
                false
            }
            WindowEvent::CursorLeft { .. } => {
                self.profile_page.hover = None;
                false
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                let p = self.profile_page.pointer;
                match button {
                    MouseButton::Left => self.profile_click(p),
                    MouseButton::Right | MouseButton::Middle => self.profile_alt_click(p, *button),
                    _ => false,
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                let mut used = self.profile_page.scroll_drag.take().is_some();
                if let Some(pick) = self.profile_page.picker.as_mut().filter(|pick| pick.part.is_some()) {
                    pick.part = None;
                    used = true;
                }
                if let Some(drag) = self.profile_page.drag.take() {
                    if let Some(value) = drag.staged {
                        self.profile_slider_set(drag.id, value);
                    }
                    used = true;
                }
                if let Some(drag) = self.profile_page.stage_drag.take() {
                    if !drag.moved {
                        self.profile_stage_click(drag.start);
                    }
                    used = true;
                }
                if used {
                    self.refresh_profile_view();
                    self.publish_ui();
                }
                used
            }
            WindowEvent::MouseWheel { delta, .. } => self.profile_wheel(delta),
            WindowEvent::KeyboardInput { event: key, .. } => self.profile_key(key),
            _ => false,
        }
    }

    fn profile_frame_scale(&self) -> f32 {
        self.profile_frame().map_or(1.0, |f| f.s).max(0.1)
    }

    fn profile_click(&mut self, p: [f32; 2]) -> bool {
        self.profile_commit_wheel();
        let inside = contains(self.profile_page.region, p);
        // A click anywhere commits a focused field (its blur).
        let hit = self.profile_hit(p);
        let focus_action = hit.and_then(|(hit, _)| self.profile_page.actions.get(hit as usize).cloned());
        if self.profile_page.focus.is_some() && !matches!(focus_action, Some(Action::Focus(_))) {
            self.profile_blur();
        }
        if self.profile_page.popup.is_some() && hit.is_none() {
            self.profile_page.popup = None;
            self.refresh_profile_view();
            self.publish_ui();
            return true;
        }
        // A click anywhere but the slider being typed into applies its value.
        let typing = self.profile_page.number.as_ref().map(|(id, ..)| *id);
        if typing.is_some() && !matches!(focus_action, Some(Action::Slider(id)) if Some(id) == typing) {
            self.profile_commit_number();
        }
        let popup = self.profile_page.popup.is_some();
        let scale = self.profile_frame_scale();
        if let Some((list, drag)) = self.profile_page.scrollbars.iter().rev()
            .filter(|(list, _)| (*list == ListId::Popup) == popup)
            .find_map(|(list, bar)| bar.grab(p, 4.0 * scale).map(|drag| (*list, drag)))
        {
            self.profile_page.scroll_drag = Some((list, drag));
            self.profile_scroll_to(list, drag, p[1]);
            return true;
        }
        let Some((hit, bounds)) = hit else { return inside };
        let Some(action) = self.profile_page.actions.get(hit as usize).cloned() else { return inside };
        // Selecting from a list popup closes it.
        let from_popup = self.profile_page.view.as_ref().and_then(|v| v.popup).is_some();
        if from_popup && !matches!(action, Action::Block | Action::Slider(_) | Action::Picker(_)) {
            self.profile_page.popup = None;
        }
        match action {
            Action::Slider(id) => {
                self.profile_select_slider(Some(id));
                let track = self.profile_page.view.as_ref()
                    .and_then(|v| v.widgets.iter().find_map(|w| match w {
                        Widget::Slider { track, hit: h, .. } if *h == hit => Some(*track),
                        _ => None,
                    }))
                    .unwrap_or(bounds);
                // Only the track drags; the value box takes a typed number;
                // the label resets on a double click.
                let s = self.profile_frame_scale();
                if contains(crate::ui::profile_page::slider_value_box(bounds, track, s), p) {
                    if self.profile_page.number.as_ref().is_none_or(|(at, ..)| *at != id) {
                        let spec = self.profile_slider_spec(id);
                        let decimals = if spec.step == crate::profile_wire::SHAPE_STEP { 3 } else if spec.step >= 1.0 { 0 } else { 2 };
                        let text = format!("{:.decimals$}", spec.value);
                        let edit = FieldEdit { caret: text.len(), all_selected: true };
                        self.profile_page.number = Some((id, text, edit));
                    }
                } else if p[0] >= track[0] - 10.0 * s {
                    self.profile_page.number = None;
                    let drag = SliderDrag { id, hit, track, staged: None };
                    self.profile_page.drag = Some(drag);
                    self.profile_slider_drag(drag, p[0]);
                } else {
                    let double = self.profile_page.label_click
                        .is_some_and(|(last, at)| last == id && at.elapsed() < std::time::Duration::from_millis(450));
                    if double {
                        self.profile_page.label_click = None;
                        let spec = self.profile_slider_spec(id);
                        self.profile_slider_set(id, spec.default);
                    } else {
                        self.profile_page.label_click = Some((id, Instant::now()));
                    }
                }
            }
            Action::Picker(target) => {
                let b = self.profile_page.view.as_ref()
                    .and_then(|v| v.widgets.iter().find_map(|w| match w {
                        Widget::ColorPicker { b, hit: h, .. } if *h == hit => Some(*b),
                        _ => None,
                    }))
                    .unwrap_or(bounds);
                let s = self.profile_frame_scale();
                let part = color_picker::part_at(&color_picker::layout(b, s), p, s);
                let hsv = self.profile_picker_hsv(target);
                self.profile_page.picker = Some(PickerDrag { target, hsv, bounds: b, part });
                self.profile_picker_drag(p);
            }
            Action::Stage => {
                self.profile_page.stage_drag = Some(StageDrag { start: p, last: p, at: Instant::now(), moved: false });
                self.profile_studio_spin_velocity = 0.0;
            }
            Action::Open(kind) => self.profile_open_popup(kind, bounds),
            Action::Focus(id) => self.profile_focus(id),
            Action::Clear(id) => {
                self.profile_set_field(id, String::new());
                self.profile_focus(id);
            }
            Action::Block => {}
            action => self.profile_action(action),
        }
        self.refresh_profile_view();
        self.publish_ui();
        true
    }

    /// Right/middle click: reset a slider or swatch, copy a model report, or
    /// (right only) lower a Force power.
    fn profile_alt_click(&mut self, p: [f32; 2], button: MouseButton) -> bool {
        self.profile_commit_wheel();
        if button == MouseButton::Right && self.profile_force_right_click(p) {
            self.refresh_profile_view();
            self.publish_ui();
            return true;
        }
        let Some((hit, _)) = self.profile_hit(p) else { return contains(self.profile_page.region, p) };
        let Some(action) = self.profile_page.actions.get(hit as usize).cloned() else { return false };
        match action {
            Action::Slider(id) => {
                let spec = self.profile_slider_spec(id);
                self.profile_slider_set(id, spec.default);
            }
            Action::Open(PopupKind::SaberColor(hand)) => self.profile_saber_reset(hand),
            Action::Open(PopupKind::ModelColor) => self.profile_action(Action::ModelColorSet([255; 3])),
            Action::Model(value) => self.profile_copy_model_sources(&value),
            Action::Open(PopupKind::Cosmetic(group)) => self.profile_action(Action::CosmeticSet(group, None)),
            _ => return true,
        }
        self.refresh_profile_view();
        self.publish_ui();
        true
    }

    fn profile_scroll_to(&mut self, list: ListId, drag: ScrollDrag, y: f32) {
        *self.profile_page.scroll_mut(list) = drag.first(y);
        self.refresh_profile_view();
        let pointer = self.profile_page.pointer;
        self.profile_page.hover = self.profile_hit(pointer).map(|(hit, _)| hit);
        self.publish_ui();
    }

    fn profile_wheel(&mut self, delta: &MouseScrollDelta) -> bool {
        let p = self.profile_page.pointer;
        if !contains(self.profile_page.region, p) {
            return false;
        }
        let notches = match delta {
            MouseScrollDelta::LineDelta(_, y) => *y,
            MouseScrollDelta::PixelDelta(d) => (d.y / 60.0) as f32,
        };
        if notches.abs() < f32::EPSILON {
            return true;
        }
        let popup_open = self.profile_page.popup.is_some();
        let list = self.profile_page.lists.iter().rev()
            .find(|(b, list)| contains(*b, p) && (!popup_open || *list == ListId::Popup))
            .map(|(_, list)| *list);
        if let Some(list) = list {
            let steps = notches.abs().ceil() as usize * if list == ListId::Popup { 3 } else { 1 };
            let first = self.profile_page.scroll_mut(list);
            *first = if notches < 0.0 { first.saturating_add(steps) } else { first.saturating_sub(steps) };
        } else if self.profile_page.drag.is_some() {
            return true;
        } else if !popup_open && contains(self.profile_page.stage, p) && self.profile_selected_shown() {
            self.profile_wheel_slider(notches);
        } else if !popup_open && contains(self.profile_page.stage, p) {
            self.profile_preview_zoom = (self.profile_preview_zoom * (-notches * 0.12).exp()).clamp(0.45, 2.5);
            self.profile_studio_camera.target_zoom = self.profile_preview_zoom;
            self.profile_preview_key = None;
        }
        self.refresh_profile_view();
        self.profile_page.hover = self.profile_hit(p).map(|(hit, _)| hit);
        self.publish_ui();
        true
    }

    fn profile_key(&mut self, key: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = key.physical_key else {
            return self.profile_page.focus.is_some() || self.profile_page.number.is_some();
        };
        if self.profile_page.number.is_some() {
            if key.state != ElementState::Pressed {
                return code != KeyCode::Backquote;
            }
            let control = self.modifiers.control_key();
            let alt = self.modifiers.alt_key();
            match code {
                KeyCode::Backquote => return false,
                KeyCode::Escape => self.profile_page.number = None,
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Tab => self.profile_commit_number(),
                _ => {
                    if let Some((_, text, edit)) = self.profile_page.number.as_mut() {
                        if edit.key(text, code, control) == EditResult::Ignored && !control && !alt {
                            if let Some(typed) = key.text.as_ref() {
                                edit.insert(text, typed);
                            }
                        }
                    }
                }
            }
            self.refresh_profile_view();
            self.publish_ui();
            return true;
        }
        if let Some(id) = self.profile_page.focus {
            if key.state != ElementState::Pressed {
                return code != KeyCode::Backquote;
            }
            let control = self.modifiers.control_key();
            let alt = self.modifiers.alt_key();
            match code {
                KeyCode::Backquote => return false,
                KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Tab => {
                    let enter = matches!(code, KeyCode::Enter | KeyCode::NumpadEnter);
                    self.profile_blur();
                    if enter && id == FieldId::PresetName {
                        self.profile_action(Action::PresetSave);
                    }
                }
                _ => {
                    let mut text = self.profile_field_text(id);
                    let mut edit = self.profile_page.edit;
                    let mut result = edit.key(&mut text, code, control);
                    if result == EditResult::Ignored && !control && !alt {
                        if let Some(typed) = key.text.as_ref() {
                            edit.insert(&mut text, typed);
                            result = EditResult::Changed;
                        }
                    }
                    self.profile_page.edit = edit;
                    if result == EditResult::Changed {
                        self.profile_set_field(id, text);
                    }
                }
            }
            self.refresh_profile_view();
            self.publish_ui();
            return true;
        }
        if key.state == ElementState::Pressed && code == KeyCode::Escape && self.profile_page.popup.take().is_some() {
            self.refresh_profile_view();
            self.publish_ui();
            return true;
        }
        false
    }

    fn profile_focus(&mut self, id: FieldId) {
        if let FieldId::Category(k) = id {
            self.profile_page.category_text = self.emote_wheel.categories.get(k).map(|c| c.name.clone()).unwrap_or_default();
        }
        let text = self.profile_field_text(id);
        self.profile_page.focus = Some(id);
        self.profile_page.edit = FieldEdit::at_end(&text);
    }

    /// Leave the focused field; a category rename commits here.
    fn profile_blur(&mut self) {
        if let Some(FieldId::Category(k)) = self.profile_page.focus.take() {
            let name = self.profile_page.category_text.trim().to_owned();
            if let Some(category) = self.emote_wheel.categories.get_mut(k) {
                category.name = if name.is_empty() { "Category".to_owned() } else { name.chars().take(64).collect() };
                self.save_emote_favorites();
            }
        }
    }

    fn profile_field_text(&self, id: FieldId) -> String {
        let ui = &self.profile_page;
        match id {
            FieldId::Name => self.profile_name_input.clone(),
            FieldId::ModelSearch => self.profile_model_search.clone(),
            FieldId::PresetName => ui.preset_name.clone(),
            FieldId::EmoteSearch => ui.emote_search.clone(),
            FieldId::Category(_) => ui.category_text.clone(),
        }
    }

    fn profile_set_field(&mut self, id: FieldId, text: String) {
        let ui = &mut self.profile_page;
        match id {
            FieldId::Name => self.profile_name_input = text,
            FieldId::ModelSearch => {
                self.profile_model_search = text;
                ui.library_first = 0;
            }
            FieldId::PresetName => ui.preset_name = text.chars().take(64).collect(),
            FieldId::EmoteSearch => {
                ui.emote_search = text;
                ui.emote_first = 0;
            }
            FieldId::Category(_) => ui.category_text = text,
        }
    }

    // ------------------------------------------------------------ sliders --

    fn profile_slider_drag(&mut self, mut drag: SliderDrag, x: f32) {
        let spec = self.profile_slider_spec(drag.id);
        let t = ((x - drag.track[0]) / drag.track[2].max(1.0)).clamp(0.0, 1.0);
        let mut value = spec.min + (spec.max - spec.min) * t;
        if spec.step > 0.0 {
            value = (value / spec.step).round() * spec.step;
        }
        let value = value.clamp(spec.min, spec.max);
        if spec.defer {
            drag.staged = Some(value);
        } else if (value - spec.value).abs() > f32::EPSILON {
            self.profile_slider_set(drag.id, value);
        }
        self.profile_page.drag = Some(drag);
        self.refresh_profile_view();
    }

    /// Apply the typed slider value (clamped to its range) and end typing;
    /// text that is not a number is dropped.
    fn profile_commit_number(&mut self) {
        let Some((id, text, _)) = self.profile_page.number.take() else { return };
        if let Some(value) = crate::ui::kit::parse_number(&text) {
            let spec = self.profile_slider_spec(id);
            let value = value.clamp(spec.min.min(spec.max), spec.max.max(spec.min));
            if (value - spec.value).abs() > f32::EPSILON {
                self.profile_slider_set(id, value);
            }
        }
        self.refresh_profile_view();
        self.publish_ui();
    }

    /// Drag the held colour-picker part to `p` and apply the colour.
    fn profile_picker_drag(&mut self, p: [f32; 2]) {
        let Some(mut pick) = self.profile_page.picker else { return };
        let Some(part) = pick.part else { return };
        let s = self.profile_frame_scale();
        let shown = self.profile_picker_hsv(pick.target);
        pick.hsv = color_picker::drag(&color_picker::layout(pick.bounds, s), part, p, shown);
        self.profile_page.picker = Some(pick);
        if pick.hsv != shown {
            self.profile_picker_set(pick.target, color_picker::hsv_to_rgb(pick.hsv));
        }
        self.refresh_profile_view();
        self.publish_ui();
    }

    /// The slider's spec, showing a deferred drag's staged value.
    pub(super) fn profile_slider_shown(&self, id: SliderId) -> SliderSpec {
        let mut spec = self.profile_slider_spec(id);
        if let Some(staged) = self.profile_page.drag.filter(|d| d.id == id).and_then(|d| d.staged) {
            spec.value = staged;
        }
        if let Some((_, staged, _)) = self.profile_page.wheel.filter(|(at, ..)| *at == id) {
            spec.value = staged;
        }
        spec
    }

    pub(super) fn profile_select_slider(&mut self, id: Option<SliderId>) {
        if let Some(slider) = id {
            let face = matches!(slider, SliderId::Face(_));
            if face != self.profile_page.editing_face {
                self.focus_profile_studio_camera(if face { "face" } else { "" });
            }
        }
        self.profile_page.selected = id;
        self.profile_page.selected_area = None;
        self.profile_page.wheel_rest = 0.0;
    }

    /// The selected slider is on the page.
    pub(super) fn profile_selected_shown(&self) -> bool {
        self.profile_page.view.as_ref().is_some_and(|view| view.selected.is_some())
    }

    /// Turn the selected slider; `profile_commit_wheel` applies it.
    fn profile_wheel_slider(&mut self, notches: f32) {
        let Some(id) = self.profile_page.selected else { return };
        self.profile_page.wheel_rest += notches;
        let whole = self.profile_page.wheel_rest.trunc();
        self.profile_page.wheel_rest -= whole;
        if whole == 0.0 {
            return;
        }
        self.profile_page.number = None;
        let spec = self.profile_slider_shown(id);
        // About fifty notches from end to end, never less than one step.
        let step = spec.step * ((spec.max - spec.min) / (50.0 * spec.step)).round().max(1.0);
        let value = ((spec.value + whole * step) / spec.step).round() * spec.step;
        self.profile_page.wheel = Some((id, value.clamp(spec.min, spec.max), Instant::now()));
    }

    pub(super) fn profile_commit_wheel(&mut self) {
        let Some((id, value, _)) = self.profile_page.wheel.take() else { return };
        if (value - self.profile_slider_spec(id).value).abs() > f32::EPSILON {
            self.profile_slider_set(id, value);
        }
    }

    /// A click on the stage without a drag: select a slider of the body part
    /// under it, the next one when that part is clicked again. Empty space
    /// clears the selection, so the wheel zooms.
    fn profile_stage_click(&mut self, p: [f32; 2]) {
        if self.profile_selected_section != SECTION_LOOK || self.profile_page.look_others {
            return;
        }
        let area = self.profile_pick_body(p);
        let next = area.and_then(|area| {
            let sliders = self.profile_area_sliders(area);
            let at = sliders.iter().position(|id| Some(*id) == self.profile_page.selected);
            sliders.get(at.map_or(0, |at| (at + 1) % sliders.len())).copied()
        });
        self.profile_select_slider(next);
        self.profile_page.selected_area = area.filter(|_| next.is_some());
    }

    fn profile_pick_body(&self, p: [f32; 2]) -> Option<BodyArea> {
        let (camera, view) = self.profile_view();
        if view[2] < 2.0 || view[3] < 2.0 {
            return None;
        }
        let ndc = glam::Vec3::new(2.0 * (p[0] - view[0]) / view[2] - 1.0, 1.0 - 2.0 * (p[1] - view[1]) / view[3], 0.5);
        let point = camera.view_projection(view[2] as u32, view[3] as u32).inverse().project_point3(ndc);
        let mut direction = crate::scene::jka_position((point - camera.position).normalize_or_zero().to_array());
        let mut origin = crate::scene::jka_position(camera.position.to_array());
        // The presenter posed the body in the preview's local frame.
        if self.profile_page.scene.is_some() {
            origin = self.profile_world_to_local(origin, false)?;
            direction = self.profile_world_to_local(direction, true)?;
        }
        self.asset_preview_player_presenter.as_ref()?.pick_profile_body(origin, direction)
    }

    // ------------------------------------------------------------ actions --

    fn profile_action(&mut self, action: Action) {
        match action {
            Action::Tab(section) => self.profile_select_tab(section),
            Action::Apply => {
                if self.profile_has_pending_changes() {
                    self.apply_profile_changes();
                }
            }
            Action::Stage | Action::Block | Action::Open(_) | Action::Focus(_) | Action::Clear(_) | Action::Slider(_)
            | Action::Picker(_) => {}
            Action::ForceSide(_) | Action::ForcePower(..) | Action::PresetStep(_) | Action::PresetLoad(_)
            | Action::PresetSave | Action::PresetDelete => self.profile_force_action(action),
            Action::EmoteEffects | Action::EmoteStop | Action::EmoteRefresh
            | Action::EmoteFilter(..) | Action::EditCategories
            | Action::CategoryRemove(_) | Action::CategoryAdd | Action::EmotePlay(_) | Action::EmoteStar(_)
            | Action::EmoteCategoryStep(..) | Action::EmoteCategorySet(..) | Action::EmoteVariantSet(_) => {
                self.profile_emote_action(action)
            }
            action => self.profile_look_action(action),
        }
    }

    fn profile_select_tab(&mut self, section: usize) {
        if self.profile_selected_section == section {
            return;
        }
        self.profile_selected_section = section;
        self.profile_page.popup = None;
        self.profile_page.clear_body_edit_pause();
        self.focus_profile_studio_camera("");
        self.profile_preview_key = None;
        if section != SECTION_EMOTES {
            crate::emotes::stop();
            self.profile_stop_emote_audio();
        }
    }

    /// Project a preview anchor (JKA world space) onto the stage.
    pub(super) fn profile_anchor(&self, stage: Bounds, anchor: usize) -> Option<[f32; 2]> {
        let mut point = self.profile_studio_world_anchors.get(anchor).copied().flatten()?;
        if self.profile_page.scene.is_some() {
            point = self.profile_local_to_world(point)?;
        }
        let (camera, view) = self.profile_view();
        let render = crate::scene::render_position(point);
        let local = camera.project_to_screen(view[2].max(1.0) as u32, view[3].max(1.0) as u32, glam::Vec3::from_array(render))?;
        let p = [view[0] + local.x, view[1] + local.y];
        contains(stage, p).then_some(p)
    }
}

/// Neutral tint for a swatch from an RGB byte triple.
pub(super) fn rgb_f(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|v| v as f32 / 255.0)
}

/// Cycle `current` in `choices` by `step` (wrapping); `None` when empty.
pub(super) fn cycle<'a>(choices: &[&'a str], current: &str, step: i32) -> Option<&'a str> {
    if choices.is_empty() {
        return None;
    }
    let n = choices.len() as i32;
    let next = match choices.iter().position(|c| c.eq_ignore_ascii_case(current)) {
        Some(i) => (i as i32 + step).rem_euclid(n),
        None if step > 0 => 0,
        None => n - 1,
    };
    Some(choices[next as usize])
}

/// Strip `^N` color codes for plain native text.
pub(super) fn plain(text: &str) -> String {
    crate::logging::strip_jka_colors(text)
}
