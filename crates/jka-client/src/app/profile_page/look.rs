//! Profile -> Look: the model library and skins on the card, and the name,
//! model colour, cosmetics, sabers and body shape on the stage. Every
//! control writes the real userinfo/renderer cvars; the model itself is
//! staged and committed when Profile closes (`sync_profile_preview_mode`).
use super::{
    cycle, plain, rgb_f, Action, Build, FieldId, Frame, JigglePart, ListId, PickerTarget, PopupKind, SliderId,
    SliderSpec,
};
use crate::app::{App, ProfileModelEntry};
use crate::ui::color_picker;
use crate::ui::flex::Bounds;
use crate::ui::kit::{Thumb, Tone};
use crate::ui::profile_page::{Align, Widget};
use crate::ui::settings::video::RemoteBodyCustomization;
use jka_assets::body_shape::procedural::BodyArea;
use std::collections::BTreeMap;

const SKIN_FILTERS: [&str; 4] = ["Original", "Red", "Blue", "RGB"];
const PARTS: [(&str, &str); 3] = [("head_", "Head"), ("torso_", "Torso"), ("lower_", "Legs")];
const COSMETIC_GROUPS: [(u8, &str, &str); 3] = [(1, "Headwear", "cosmetic:head"), (2, "Face", "cosmetic:face"), (3, "Back", "cosmetic:back")];
/// Stock saber shaders (cg_saberColor 0-5 and Black); never a canned RGB.
const STOCK: [(i32, &str, [u8; 3]); 7] = [
    (0, "Red", [255, 51, 51]),
    (1, "Orange", [255, 128, 26]),
    (2, "Yellow", [255, 255, 51]),
    (3, "Green", [51, 255, 51]),
    (4, "Blue", [51, 102, 255]),
    (5, "Purple", [230, 51, 255]),
    (crate::cgame::SABER_BLACK, "Black", [0, 0, 0]),
];
const MODEL_COLORS: [[u8; 3]; 10] = [
    [255, 255, 255], [255, 96, 96], [255, 170, 80], [255, 236, 110], [120, 230, 120],
    [90, 210, 230], [100, 140, 255], [190, 120, 255], [255, 120, 200], [110, 110, 120],
];
/// Profile controls in the same order as the Antonia face grid.
const FACE_SLIDERS: [(SliderId, &str, &str, f32); 8] = [
    (SliderId::Face(0), "r_faceNoseSize", "Nose size", 0.5),
    (SliderId::Face(1), "r_faceNoseWidth", "Nose width", 0.5),
    (SliderId::Face(2), "r_faceMouthSize", "Mouth size", 0.5),
    (SliderId::Face(3), "r_faceLips", "Lip fullness", 0.5),
    (SliderId::Face(4), "r_faceEyeSize", "Eye size", 0.5),
    (SliderId::Face(5), "r_faceEyeSpacing", "Eye spacing", 0.5),
    (SliderId::Face(6), "r_faceChinWidth", "Chin width", 0.5),
    (SliderId::Face(7), "r_faceCheekbones", "Cheekbones", 0.5),
];

const BODY_SLIDERS: [(SliderId, &str, &str, f32); 19] = [
    (SliderId::Age, "r_bodyAge", "Age", 0.5),
    (SliderId::Height, "r_bodyHeight", "Height", 0.5),
    (SliderId::Head, "r_bodyHead", "Head size", 0.5),
    (SliderId::Shoulders, "r_bodyShoulders", "Shoulder width", 0.5),
    (SliderId::Torso, "r_bodyTorso", "Ribcage width", 0.5),
    (SliderId::Arms, "r_bodyArms", "Arm thickness", 0.5),
    (SliderId::Hands, "r_bodyHands", "Hand size", 0.5),
    (SliderId::Calves, "r_bodyCalves", "Calf size", 0.5),
    (SliderId::Feet, "r_bodyFeet", "Foot size", 0.5),
    (SliderId::Fat, "r_bodyWeight", "Body fat", 0.5),
    (SliderId::Muscle, "r_bodyMuscle", "Muscle", 0.5),
    (SliderId::Belly, "r_bodyBelly", "Belly", 0.0),
    (SliderId::Waist, "r_bodyWaist", "Waist", 0.5),
    (SliderId::Hips, "r_bodyHips", "Hips", 0.5),
    (SliderId::Thighs, "r_bodyThighs", "Thighs", 0.5),
    (SliderId::Glute, "r_jiggleGluteSize", "Glute size", 0.0),
    (SliderId::GluteCrease, "r_jiggleGluteCrease", "Glute crease", 0.4),
    (SliderId::Breast, "r_jiggleBreastSize", "Breast size", 0.0),
    (SliderId::BreastShape, "r_jiggleBreastShape", "Breast shape", 0.5),
];

/// A part's two bits of `r_jigglePhysics`, in menu order.
const JIGGLE_WHO: [(u8, &str); 4] = [(0, "Off"), (2, "Male"), (1, "Female"), (3, "Both")];

/// A part's strength and softness cvars.
fn jiggle_cvars(part: JigglePart) -> [&'static str; 2] {
    match part {
        JigglePart::Breast => ["r_jiggleBreastAmount", "r_jiggleBreastSoftness"],
        JigglePart::Glute => ["r_jiggleGluteAmount", "r_jiggleGluteSoftness"],
        JigglePart::Stomach => ["r_jiggleStomachAmount", "r_jiggleStomachSoftness"],
    }
}

fn slider_label(id: SliderId) -> Option<&'static str> {
    match id {
        SliderId::JiggleStrength(_) => Some("jiggle strength"),
        SliderId::JiggleFirmness(_) => Some("jiggle firmness"),
        _ => BODY_SLIDERS.iter().chain(&FACE_SLIDERS).find(|(slider, ..)| *slider == id).map(|(_, _, label, _)| *label),
    }
}

/// One row of the body panel.
enum BodyRow {
    Slider(SliderId, &'static str),
    Jiggle(JigglePart),
}

/// Whether a slider is offered for this body.
fn body_slider_shown(id: SliderId, young: bool) -> bool {
    match id {
        SliderId::Breast | SliderId::BreastShape | SliderId::Glute | SliderId::GluteCrease | SliderId::Belly
        | SliderId::Head => !young,
        _ => true,
    }
}

impl App {
    /// The offered sliders that shape a body part, most direct first.
    pub(super) fn profile_area_sliders(&self, area: BodyArea) -> Vec<SliderId> {
        let female = self.profile_page.body_model.as_ref().is_some_and(|(_, female)| *female);
        let sliders: &[SliderId] = match area {
            BodyArea::Head => return FACE_SLIDERS.iter().map(|&(id, ..)| id).collect(),
            BodyArea::Shoulder => &[SliderId::Shoulders, SliderId::Torso],
            BodyArea::Hand => &[SliderId::Hands],
            BodyArea::Foot => &[SliderId::Feet],
            // A male chest picks Muscle first.
            BodyArea::Chest if female => &[SliderId::Breast, SliderId::BreastShape, SliderId::Torso, SliderId::Muscle],
            BodyArea::Chest => &[SliderId::Muscle, SliderId::Torso, SliderId::Breast, SliderId::BreastShape],
            BodyArea::Back => &[SliderId::Torso, SliderId::Shoulders, SliderId::Muscle, SliderId::Fat],
            BodyArea::Arm => &[SliderId::Arms, SliderId::Muscle, SliderId::Fat],
            BodyArea::Stomach => &[SliderId::Belly, SliderId::Fat],
            BodyArea::Side => &[SliderId::Waist, SliderId::Fat],
            BodyArea::Hips => &[SliderId::Hips, SliderId::Waist],
            BodyArea::Seat => &[SliderId::Glute, SliderId::GluteCrease, SliderId::Hips],
            BodyArea::Thigh => &[SliderId::Thighs],
            BodyArea::LowerLeg => &[SliderId::Calves, SliderId::Height],
        };
        let young = self.video.body_age < 0.5;
        if young && matches!(area, BodyArea::Chest | BodyArea::Hips | BodyArea::Seat) {
            return Vec::new();
        }
        sliders.iter().copied().filter(|id| body_slider_shown(*id, young)).collect()
    }

    /// The body parts to tint: the clicked one, or those the selected slider
    /// shapes most directly.
    pub(super) fn profile_highlight_areas(&self) -> Vec<BodyArea> {
        use BodyArea::*;
        let Some(id) = self.profile_page.selected.filter(|_| self.profile_selected_shown()) else {
            return Vec::new();
        };
        // Tinting the face would obscure the features being edited.
        if matches!(id, SliderId::Face(_)) { return Vec::new(); }
        if matches!(id, SliderId::Age | SliderId::Head) { return vec![Head]; }
        if let SliderId::JiggleStrength(part) | SliderId::JiggleFirmness(part) = id {
            return vec![match part {
                JigglePart::Breast => Chest,
                JigglePart::Glute => Seat,
                JigglePart::Stomach => Stomach,
            }];
        }
        let offered = |area: BodyArea| self.profile_area_sliders(area);
        if let Some(area) = self.profile_page.selected_area.filter(|area| offered(*area).contains(&id)) {
            return vec![area];
        }
        // Its sides alone barely show from the front.
        if id == SliderId::Waist {
            return vec![Stomach, Side];
        }
        if id == SliderId::Torso { return vec![Chest, Back]; }
        let all = [Head, Shoulder, Chest, Back, Stomach, Side, Hips, Seat, Arm, Hand, Thigh, LowerLeg, Foot];
        let direct: Vec<_> = all.into_iter().filter(|area| offered(*area).first() == Some(&id)).collect();
        if direct.is_empty() {
            all.into_iter().filter(|area| offered(*area).contains(&id)).collect()
        } else {
            direct
        }
    }

    fn profile_current_model(&self) -> String {
        self.profile_model_staged.clone().unwrap_or_else(|| self.solo_client_info.model_cvar())
    }

    /// Head, torso and lower skins of a multipart (Jedi) model.
    fn profile_parts(&self, model: &str) -> Option<[Vec<String>; 3]> {
        let mut parts: [Vec<String>; 3] = Default::default();
        for entry in self.profile_models.iter().filter(|e| e.model_name.eq_ignore_ascii_case(model)) {
            for (i, (prefix, _)) in PARTS.iter().enumerate() {
                if entry.skin_name.starts_with(prefix) {
                    parts[i].push(entry.skin_name.clone());
                }
            }
        }
        parts.iter().all(|p| !p.is_empty()).then_some(parts)
    }

    /// The selected head/torso/legs: the userinfo `model/|head|torso|lower`.
    fn profile_part_selection(&self, current: &str, parts: &[Vec<String>; 3]) -> [String; 3] {
        let skin = current.split_once('/').map_or("", |(_, skin)| skin);
        let fields: Vec<&str> = if skin.contains('|') { skin.trim_start_matches('|').split('|').collect() } else { Vec::new() };
        std::array::from_fn(|i| {
            fields.get(i).filter(|f| parts[i].iter().any(|p| p == *f)).map(|f| (*f).to_owned())
                .unwrap_or_else(|| parts[i][0].clone())
        })
    }

    fn profile_thumb(&mut self, b: &mut Build, entry: &ProfileModelEntry) -> Thumb {
        let key = entry.value.to_ascii_lowercase();
        let mut request = false;
        let thumb = self.profile_page.thumbs.cell(&key, &mut request);
        if request {
            b.requests.push((key, entry.model_name.clone(), entry.skin_name.clone()));
        }
        thumb
    }

    /// TaystJK supplies icon_*_unknown portraits; without them a coloured
    /// class label stands in.
    fn profile_fallback(entry: &ProfileModelEntry) -> (String, [f32; 4]) {
        if entry.skin_name.eq_ignore_ascii_case("red") {
            ("RED".to_owned(), [0.88, 0.41, 0.43, 1.0])
        } else if entry.skin_name.eq_ignore_ascii_case("blue") {
            ("BLUE".to_owned(), [0.40, 0.64, 0.94, 1.0])
        } else if crate::app::frontend::profile_is_rgb_skin(&entry.model_name, &entry.skin_name)
            || entry.skin_name.eq_ignore_ascii_case("sp") {
            ("RGB".to_owned(), [0.49, 0.78, 1.0, 1.0])
        } else {
            (entry.model_name.chars().take(2).collect::<String>().to_ascii_uppercase(), [0.56, 0.64, 0.72, 1.0])
        }
    }

    // ---------------------------------------------------------------- page --

    pub(super) fn profile_look_page(&mut self, b: &mut Build, f: &Frame) {
        let s = f.s;
        let a = f.content;
        let others = self.profile_page.look_others;
        let half = (a[2] - 8.0 * s) * 0.5;
        b.chip([a[0], a[1], half, 30.0 * s], "Your character", !others, Action::LookView(false));
        b.chip([a[0] + half + 8.0 * s, a[1], half, 30.0 * s], "Other players", others, Action::LookView(true));
        let y = a[1] + 46.0 * s;
        if others {
            self.profile_others(b, f, y);
        } else {
            self.profile_library(b, f, y);
        }
        self.profile_stage_panels(b, f);
    }

    fn profile_library(&mut self, b: &mut Build, f: &Frame, mut y: f32) {
        let s = f.s;
        let a = f.content;
        let bottom = a[1] + a[3];
        if let Some(error) = self.profile_catalog_error.clone() {
            b.add(Widget::Paragraph { b: [a[0], y, a[2], 36.0 * s], text: error, size: 11.0, tone: Tone::Warning });
            y += 40.0 * s;
        }
        let current = self.profile_current_model();
        let current_model = current.split('/').next().unwrap_or_default().to_owned();
        let parts = self.profile_parts(&current_model);
        if let Some(parts) = &parts {
            b.heading([a[0], y, a[2], 22.0 * s], "JEDI CUSTOMIZATION", "");
            y += 28.0 * s;
            let selected = self.profile_part_selection(&current, parts);
            for (i, (_, label)) in PARTS.iter().enumerate() {
                b.text([a[0], y, 80.0 * s, 30.0 * s], *label, 11.5, Tone::Dim);
                let open = self.profile_popup_open(&PopupKind::Multipart(i));
                b.select([a[0] + 80.0 * s, y, a[2] - 80.0 * s, 30.0 * s], &selected[i], open, true,
                    PopupKind::Multipart(i), Action::MultipartStep(i, -1), Action::MultipartStep(i, 1));
                y += 36.0 * s;
            }
            y += 8.0 * s;
        }

        // Filter skins before grouping, so a character stays listed while one
        // of its categories is hidden. Store catalog indices only.
        let needle = self.profile_model_search.trim().to_ascii_lowercase();
        let mut models = BTreeMap::<String, Vec<usize>>::new();
        for (index, entry) in self.profile_models.iter().enumerate() {
            let class = crate::app::frontend::profile_skin_category(&entry.model_name, &entry.skin_name);
            if self.profile_studio_skin_visible[class] {
                models.entry(entry.model_name.clone()).or_default().push(index);
            }
        }
        let variants_here: Vec<usize> = models.get(&current_model).cloned().unwrap_or_default();
        models.retain(|name, variants| {
            needle.is_empty() || name.to_ascii_lowercase().contains(&needle)
                || variants.iter().any(|&i| {
                    let e = &self.profile_models[i];
                    e.skin_name.to_ascii_lowercase().contains(&needle) || e.value.to_ascii_lowercase().contains(&needle)
                })
        });
        b.heading([a[0], y, a[2], 22.0 * s], "MODEL LIBRARY", format!("{} characters", models.len()));
        y += 28.0 * s;
        let search = self.profile_model_search.clone();
        self.profile_field_widget(b, [a[0], y, a[2], 32.0 * s], FieldId::ModelSearch, &search, "Search models or skins...");
        y += 40.0 * s;
        let cw = (a[2] - 3.0 * 6.0 * s) / 4.0;
        for (i, label) in SKIN_FILTERS.iter().enumerate() {
            b.chip([a[0] + i as f32 * (cw + 6.0 * s), y, cw, 28.0 * s], label, self.profile_studio_skin_visible[i],
                Action::SkinFilter(i));
        }
        y += 38.0 * s;

        // Skins of the selected (single-part) character, under the model grid.
        let show_skins = parts.is_none() && variants_here.len() > 1;
        let skins_h = if show_skins { 138.0 * s } else { 0.0 };
        if show_skins {
            let mut y = bottom - 130.0 * s;
            b.heading([a[0], y, a[2], 22.0 * s], "SKINS", format!("{} \u{b7} {}", current_model, variants_here.len()));
            y += 26.0 * s;
            let (tw, th, gap) = (72.0 * s, 88.0 * s, 6.0 * s);
            let visible = (((a[2] + gap) / (tw + gap)).floor() as usize).max(1);
            let max_first = variants_here.len().saturating_sub(visible);
            let first = self.profile_page.variant_first.min(max_first);
            self.profile_page.variant_first = first;
            for (k, &index) in variants_here.iter().enumerate().skip(first).take(visible) {
                let entry = self.profile_models[index].clone();
                let thumb = self.profile_thumb(b, &entry);
                let hit = b.act(Action::Model(entry.value.clone()));
                let x = a[0] + (k - first) as f32 * (tw + gap);
                b.add(Widget::Tile { b: [x, y, tw, th], thumb, label: entry.skin_name.clone(), badge: None,
                    selected: entry.value.eq_ignore_ascii_case(&current), fallback: Self::profile_fallback(&entry), hit });
            }
            let strip = [a[0], y, a[2], th];
            b.list(strip, ListId::Variants);
            if variants_here.len() > visible {
                b.text_at([a[0], y + th + 1.0 * s, a[2], 14.0 * s],
                    format!("{}-{} of {}  \u{b7}  wheel to scroll", first + 1, (first + visible).min(variants_here.len()), variants_here.len()),
                    9.5, Tone::Faint, Align::Right);
            }
        }

        if self.ui_catalog.pending.profile {
            b.text([a[0], y, a[2], 24.0 * s], "Scanning game and mod archives...", 11.0, Tone::Dim);
            return;
        }
        if models.is_empty() {
            b.text([a[0], y, a[2], 24.0 * s], "No characters match this search.", 11.0, Tone::Dim);
            return;
        }
        let grid_h = (bottom - skins_h - y).max(60.0 * s);
        let gap = 8.0 * s;
        let cols = (((a[2] + gap) / (104.0 * s)).floor() as usize).max(1);
        let tile_w = (a[2] - (cols - 1) as f32 * gap) / cols as f32;
        let tile_h = tile_w * 1.22;
        let rows_visible = (((grid_h + gap) / (tile_h + gap)).floor() as usize).max(1);
        let groups: Vec<Vec<usize>> = models.into_values().collect();
        let total_rows = groups.len().div_ceil(cols);
        let first = self.profile_page.library_first.min(total_rows.saturating_sub(rows_visible));
        self.profile_page.library_first = first;
        for (k, variants) in groups.iter().enumerate().skip(first * cols).take(rows_visible * cols) {
            let entries: Vec<&ProfileModelEntry> = variants.iter().map(|&i| &self.profile_models[i]).collect();
            let found: [Option<&&ProfileModelEntry>; 3] =
                std::array::from_fn(|i| entries.iter().find(|e| e.skin_name.starts_with(PARTS[i].0)));
            let multipart = found.iter().all(Option::is_some);
            let shown = if multipart {
                *found[0].unwrap()
            } else {
                entries.iter().find(|e| e.value.eq_ignore_ascii_case(&current))
                    .or_else(|| entries.iter().find(|e| e.skin_name.eq_ignore_ascii_case("default")))
                    .copied()
                    .unwrap_or(entries[0])
            };
            let value = if multipart {
                format!("{}/{}|{}|{}", shown.model_name, found[0].unwrap().skin_name,
                    found[1].unwrap().skin_name, found[2].unwrap().skin_name)
            } else {
                shown.value.clone()
            };
            let shown = shown.clone();
            let count = if multipart { 0 } else { entries.len() };
            let thumb = self.profile_thumb(b, &shown);
            let hit = b.act(Action::Model(value));
            let r = (k / cols - first) as f32;
            let c = (k % cols) as f32;
            b.add(Widget::Tile {
                b: [a[0] + c * (tile_w + gap), y + r * (tile_h + gap), tile_w, tile_h],
                thumb,
                label: shown.model_name.clone(),
                badge: (count > 1).then(|| count.to_string()),
                selected: shown.model_name.eq_ignore_ascii_case(&current_model),
                fallback: Self::profile_fallback(&shown),
                hit,
            });
        }
        let grid = [a[0], y, a[2] + 14.0 * s, grid_h];
        b.list(grid, ListId::Library);
        b.scrollbar(ListId::Library, grid, first, total_rows, rows_visible);
    }

    fn profile_others(&mut self, b: &mut Build, f: &Frame, mut y: f32) {
        let s = f.s;
        let a = f.content;
        let (mode, ally, enemy) = self.profile_force_model_state();
        b.heading([a[0], y, a[2], 22.0 * s], "PLAYER MODELS", "cg_forceModel");
        y += 28.0 * s;
        let cw = (a[2] - 12.0 * s) / 3.0;
        for (m, label) in ["Original", "Force all", "Ally / enemy"].into_iter().enumerate() {
            b.chip([a[0] + m as f32 * (cw + 6.0 * s), y, cw, 30.0 * s], label, mode == m as u8, Action::ForceModelMode(m as u8));
        }
        y += 42.0 * s;
        if mode != 0 {
            for (slot, label, value) in [(0u8, if mode == 1 { "All" } else { "Ally" }, ally), (1, "Enemy", enemy)] {
                if slot == 1 && mode != 2 {
                    continue;
                }
                b.text([a[0], y, 80.0 * s, 30.0 * s], label, 11.5, Tone::Dim);
                let open = self.profile_popup_open(&PopupKind::ForceModel(slot));
                b.select([a[0] + 80.0 * s, y, a[2] - 80.0 * s, 30.0 * s], &value, open, true, PopupKind::ForceModel(slot),
                    Action::ForceModelStep(slot, -1), Action::ForceModelStep(slot, 1));
                y += 38.0 * s;
            }
        }
        y += 12.0 * s;
        b.heading([a[0], y, a[2], 22.0 * s], "Player Body Customization", "");
        y += 28.0 * s;
        for (k, (mode, label)) in [
            (RemoteBodyCustomization::Off, "Off"),
            (RemoteBodyCustomization::AllExceptHeight, "All except Height"),
            (RemoteBodyCustomization::All, "All"),
        ].into_iter().enumerate() {
            let chip = [a[0] + k as f32 * (cw + 6.0 * s), y, cw, 30.0 * s];
            b.chip(chip, label, self.video.remote_body_customization == mode, Action::RemoteBodyCustomization(mode));
        }
        y += 48.0 * s;
        b.heading([a[0], y, a[2], 22.0 * s], "COSMETICS", "cg_stylePlayer");
        y += 30.0 * s;
        const HIDE: u32 = 65536;
        const SEASONAL: u32 = 1_048_576;
        let flags = self.japro_cg.style_player;
        b.check([a[0], y, a[2], 30.0 * s], "Hide other players' cosmetics", flags & HIDE != 0, Action::HideCosmetics);
        y += 36.0 * s;
        b.check([a[0], y, a[2], 30.0 * s], "Seasonal cosmetics", flags & SEASONAL != 0, Action::Seasonal);
        y += 48.0 * s;
        b.heading([a[0], y, a[2], 22.0 * s], "JIGGLE PHYSICS", "");
        y += 28.0 * s;
        b.text([a[0], y, a[2], 22.0 * s], "Show jiggle physics for other players?", 11.5, Tone::Dim);
        y += 28.0 * s;
        let others = self.video.jiggle_others;
        for (k, (value, label, tip)) in [
            (1u8, "Inherit", "The parts you turned on, at natural strength and firmness"),
            (2, "Inherit (full)", "The parts you turned on, with your strength and firmness too"),
            (0, "Off", "Only your character jiggles"),
        ].into_iter().enumerate() {
            let chip = [a[0] + k as f32 * (cw + 6.0 * s), y, cw, 30.0 * s];
            b.chip(chip, label, others == value, Action::JiggleOthers(value));
            b.tip(chip, &[tip]);
        }
    }

    fn profile_force_model_state(&self) -> (u8, String, String) {
        let parsed = crate::cgame::ForcedPlayerModels::parse(&self.force_model).ok().flatten();
        let own = self.solo_client_info.model_cvar();
        match parsed {
            None => (0, own.clone(), own),
            Some(v) => (if v.split { 2 } else { 1 }, v.ally.clone(), v.enemy.clone()),
        }
    }

    fn profile_model_choices(&self) -> Vec<String> {
        let mut choices: Vec<String> = self.profile_models.iter().map(|m| m.value.clone()).collect();
        choices.sort_by_key(|v| v.to_ascii_lowercase());
        choices.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        choices
    }

    fn profile_write_force_model(&mut self, mode: u8, ally: &str, enemy: &str) {
        let requested = match mode {
            0 => "0".to_owned(),
            1 => ally.to_owned(),
            _ => format!("{ally},{enemy}"),
        };
        if !requested.eq_ignore_ascii_case(&self.force_model) {
            if let Err(error) = self.set_console_cvar("cg_forceModel", &requested) {
                self.console_status = error;
            }
        }
    }

    // --------------------------------------------------------------- stage --

    fn profile_stage_panels(&mut self, b: &mut Build, f: &Frame) {
        let s = f.s;
        let st = f.stage;
        let x = st[0] + 16.0 * s;
        let lw = 300.0 * s;
        // Name.
        let y = st[1] + 16.0 * s;
        let name_h = 72.0 * s;
        b.add(Widget::Plate { b: [x, y, lw, name_h] });
        b.area([x, y, lw, name_h], Action::Block);
        b.heading([x + 12.0 * s, y + 8.0 * s, lw - 24.0 * s, 20.0 * s], "PLAYER NAME", "");
        let name = self.profile_name_input.clone();
        self.profile_field_widget(b, [x + 12.0 * s, y + 30.0 * s, lw - 24.0 * s, 32.0 * s], FieldId::Name, &name, "Player name");

        // One box for the three cosmetic slots, each row wired to the
        // animated bolt it dresses (jaPRO cp_cosmetics; TaystJK hat/cape).
        let bw = lw;
        let row = 34.0 * s;
        let bh = 32.0 * s + COSMETIC_GROUPS.len() as f32 * row;
        let by = (st[1] + st[3] * 0.36 - bh * 0.5).max(y + name_h + 12.0 * s);
        b.add(Widget::Plate { b: [x, by, bw, bh] });
        b.area([x, by, bw, bh], Action::Block);
        b.heading([x + 10.0 * s, by + 4.0 * s, bw - 20.0 * s, 18.0 * s], "COSMETICS", "");
        for (k, ((group, label, _), joint)) in COSMETIC_GROUPS.into_iter().zip([0usize, 1, 2]).enumerate() {
            let ry = by + 28.0 * s + k as f32 * row;
            if let Some(anchor) = self.profile_anchor(st, joint).filter(|_| !self.profile_page.editing_face) {
                b.add(Widget::Callout { from: [x + bw, ry + 14.0 * s], to: anchor });
            }
            b.text([x + 10.0 * s, ry, 74.0 * s, 28.0 * s], label, 11.5, Tone::Dim);
            let value = crate::japro_cg::cosmetics_in_group(group)
                .find(|item| self.network.cosmetics & item.bit != 0)
                .map_or("None", |item| item.label);
            let open = self.profile_popup_open(&PopupKind::Cosmetic(group));
            b.select([x + 84.0 * s, ry, bw - 94.0 * s, 28.0 * s], value, open, true, PopupKind::Cosmetic(group),
                Action::CosmeticStep(group, -1), Action::CosmeticStep(group, 1));
        }

        // Body shape owns the right column.
        let rw = 330.0 * s;
        let rx = st[0] + st[2] - 16.0 * s - rw;
        self.profile_body_panel(b, s, [rx, st[1] + 16.0 * s, rw, st[3] - 32.0 * s]);

        // Both saber hands in one box at the bottom of the left column; the
        // left hand (dual sabers only) under the right.
        let (mode, dual, _) = self.profile_saber_mode_state();
        let hw = bw;
        let hands = if dual { 2 } else { 1 };
        let row = 38.0 * s;
        let sh = 64.0 * s + hands as f32 * row;
        let top = st[1] + st[3] - 16.0 * s - sh;
        let right_edge = x + hw;
        b.add(Widget::Plate { b: [x, top, hw, sh] });
        b.area([x, top, hw, sh], Action::Block);
        b.heading([x + 10.0 * s, top + 4.0 * s, hw - 20.0 * s, 18.0 * s], if dual { "SABERS" } else { "SABER" }, "");
        let cw = (hw - 20.0 * s - 12.0 * s) / 3.0;
        for (m, label) in ["Single", "Dual", "Staff"].into_iter().enumerate() {
            b.chip([x + 10.0 * s + m as f32 * (cw + 6.0 * s), top + 26.0 * s, cw, 28.0 * s], label, mode == m as u8,
                Action::SaberMode(m as u8));
        }
        for hand in 0..hands {
            let ry = top + 64.0 * s + hand as f32 * row;
            let current = if hand == 0 { self.network.saber1.clone() } else { self.network.saber2.clone() };
            let shown = plain(self.profile_sabers.iter().find(|e| e.name.eq_ignore_ascii_case(&current))
                .map(Self::profile_saber_label).unwrap_or(current.as_str()));
            let sw = 80.0 * s;
            let open = self.profile_popup_open(&PopupKind::Hilt(hand));
            b.select([x + 10.0 * s, ry, hw - 30.0 * s - sw, 32.0 * s], &shown, open, true, PopupKind::Hilt(hand),
                Action::HiltStep(hand, -1), Action::HiltStep(hand, 1));
            let (color_mode, rgb) = self.profile_saber_color(hand);
            let label = STOCK.iter().find(|(v, _, _)| *v == color_mode).map_or_else(
                || format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]), |(_, name, _)| (*name).to_owned());
            let hit = b.act(Action::Open(PopupKind::SaberColor(hand)));
            let sb = [x + hw - 10.0 * s - sw, ry + 3.0 * s, sw, 26.0 * s];
            b.add(Widget::Swatch { b: sb, rgb: rgb_f(rgb), label, selected: self.profile_popup_open(&PopupKind::SaberColor(hand)), hit });
            b.tip(sb, &["Blade colour", "Right-click resets to blue"]);
        }

        // Model name and the stage hint, beside the right-hand box.
        let tx = right_edge + 24.0 * s;
        let tw = (rx - tx - 24.0 * s).max(120.0 * s);
        let model = self.profile_current_model();
        let model = model.split('/').next().unwrap_or_default().to_ascii_uppercase();
        b.text([tx, st[1] + st[3] - 50.0 * s, tw, 34.0 * s], model, 22.0, Tone::Text);
        let selected = self.profile_page.selected.filter(|_| self.profile_selected_shown());
        let hint = match selected.and_then(slider_label) {
            Some(label) => format!("Wheel changes {label} \u{b7} click empty space to zoom"),
            None => "Drag to turn \u{b7} wheel to zoom \u{b7} click a body part to pick its slider".to_owned(),
        };
        b.text([tx, st[1] + st[3] - 72.0 * s, tw, 20.0 * s], hint, 11.0, Tone::Accent);
    }

    fn profile_body_panel(&mut self, b: &mut Build, s: f32, at: [f32; 4]) {
        let model = self.profile_current_model();
        let info = crate::cgame::ClientInfo::solo_model(&model);
        let female = self.asset_preview_player_presenter.as_ref()
            .and_then(|presenter| presenter.profile_body_female(&info));
        if let Some(female) = female {
            self.profile_page.body_model = Some((model.clone(), female));
        }
        if self.profile_page.body_model.as_ref().is_none_or(|(shown, _)| *shown != model) {
            let panel = [at[0], at[1], at[2], 40.0 * s];
            b.add(Widget::Plate { b: panel });
            b.area(panel, Action::Block);
            self.profile_body_heading(b, s, [panel[0] + 12.0 * s, panel[1] + 8.0 * s, panel[2] - 24.0 * s]);
            return;
        }
        let young = self.video.body_age < 0.5;
        let rows = self.profile_body_rows(young);
        let row = (28.0 * s).min((at[3] - 84.0 * s) / rows.len() as f32);
        let panel = [at[0], at[1], at[2], 84.0 * s + rows.len() as f32 * row];
        let (x, w) = (panel[0] + 12.0 * s, panel[2] - 24.0 * s);
        let indent = 18.0 * s;
        let mut y = panel[1] + 8.0 * s;
        b.add(Widget::Plate { b: panel });
        b.area(panel, Action::Block);
        self.profile_body_heading(b, s, [x, y, w]);
        y += 28.0 * s;
        for body_row in rows {
            match body_row {
                BodyRow::Slider(id, label) => {
                    let spec = self.profile_slider_shown(id);
                    let text = if spec.step == crate::profile_wire::SHAPE_STEP {
                        format!("{:.3}", spec.value)
                    } else if spec.min < 0.0 {
                        format!("{:+.1}", spec.value)
                    } else {
                        format!("{:.2}", spec.value)
                    };
                    let inset = match id {
                        SliderId::JiggleStrength(_) | SliderId::JiggleFirmness(_) => indent,
                        _ => 0.0,
                    };
                    b.slider([x + inset, y, w - inset, row], id, label, spec, text);
                }
                BodyRow::Jiggle(part) => {
                    let lx = x + indent + 10.0 * s;
                    let cx = lx + 58.0 * s;
                    let gap = 4.0 * s;
                    let cw = (x + w - cx - 3.0 * gap) / 4.0;
                    b.text([lx, y, 58.0 * s, row], "Jiggle", 11.0, Tone::Dim);
                    let who = self.profile_jiggle_who(part);
                    for (k, (value, label)) in JIGGLE_WHO.into_iter().enumerate() {
                        b.chip([cx + k as f32 * (cw + gap), y + 3.0 * s, cw, row - 6.0 * s], label, who == value,
                            Action::JiggleWho(part, value));
                    }
                    b.tip([lx, y, x + w - lx, row], &[
                        "Which characters jiggle, by their model's sex",
                        "Other players: see the Other players tab",
                        if part == JigglePart::Stomach { "The stomach only moves on a body with some fat" }
                        else { "Strength and firmness below are for your character" },
                    ]);
                }
            }
            y += row;
        }
        if self.profile_page.editing_face {
            b.button([x, y + 8.0 * s, w, 30.0 * s], "Reset face", false, true, Action::ResetBody);
            return;
        }
        let bw = (w - 8.0 * s) * 0.5;
        b.button([x, y + 8.0 * s, bw, 30.0 * s], "Reset body", false, true, Action::ResetBody);
        let off = [x + bw + 8.0 * s, y + 8.0 * s, bw, 30.0 * s];
        b.button(off, "All jiggle off", false, self.video.jiggle_physics != 0, Action::JiggleAllOff);
        b.tip(off, &["r_jigglePhysics 0", "For every character; your choices are cleared"]);
    }

    /// The body box title with the model's RGB colour (`char_color_*`).
    fn profile_body_heading(&self, b: &mut Build, s: f32, [x, y, w]: [f32; 3]) {
        let sw = 100.0 * s;
        let tab = (w - sw - 12.0 * s) * 0.5;
        let face = self.profile_page.editing_face;
        b.chip([x, y - 2.0 * s, tab, 24.0 * s], "Body", !face, Action::EditFace(false));
        b.chip([x + tab + 4.0 * s, y - 2.0 * s, tab, 24.0 * s], "Face", face, Action::EditFace(true));
        let rgb = self.network.char_color;
        let hit = b.act(Action::Open(PopupKind::ModelColor));
        let sb = [x + w - sw, y - 2.0 * s, sw, 24.0 * s];
        b.add(Widget::Swatch { b: sb, rgb: rgb_f(rgb), label: "RGB Color".to_owned(),
            selected: self.profile_popup_open(&PopupKind::ModelColor), hit });
        b.tip(sb, &["char_color_red/green/blue", "Right-click restores the original colours"]);
    }

    fn profile_jiggle_who(&self, part: JigglePart) -> u8 {
        (self.video.jiggle_physics >> (2 * part as u8)) & 3
    }

    fn profile_set_jiggle_mask(&mut self, mask: u8) {
        if let Err(error) = self.set_console_cvar("r_jigglePhysics", &mask.to_string()) {
            self.console_status = error;
        }
        self.profile_preview_key = None;
    }

    /// The body sliders, each jiggling part followed by its jiggle settings.
    fn profile_body_rows(&self, young: bool) -> Vec<BodyRow> {
        if self.profile_page.editing_face {
            return FACE_SLIDERS.iter().map(|&(id, _, label, _)| BodyRow::Slider(id, label)).collect();
        }
        let mut rows = Vec::new();
        let jiggle = |rows: &mut Vec<BodyRow>, part| {
            rows.push(BodyRow::Jiggle(part));
            if self.profile_jiggle_who(part) != 0 {
                rows.push(BodyRow::Slider(SliderId::JiggleStrength(part), "Strength"));
                rows.push(BodyRow::Slider(SliderId::JiggleFirmness(part), "Firmness"));
            }
        };
        for (id, _, label, _) in BODY_SLIDERS {
            if body_slider_shown(id, young) {
                rows.push(BodyRow::Slider(id, label));
            }
            if young {
                continue;
            }
            match id {
                SliderId::Belly => jiggle(&mut rows, JigglePart::Stomach),
                SliderId::GluteCrease => jiggle(&mut rows, JigglePart::Glute),
                SliderId::BreastShape => jiggle(&mut rows, JigglePart::Breast),
                _ => {}
            }
        }
        rows
    }

    // -------------------------------------------------------------- popups --

    pub(super) fn profile_multipart_items(&self, part: usize, items: &mut Vec<(String, String, bool, Action)>) {
        let current = self.profile_current_model();
        let model = current.split('/').next().unwrap_or_default().to_owned();
        let Some(parts) = self.profile_parts(&model) else { return };
        let selected = self.profile_part_selection(&current, &parts);
        for name in &parts[part] {
            items.push((name.clone(), String::new(), *name == selected[part], Action::MultipartSet(part, name.clone())));
        }
    }

    fn profile_hilt_choices(&self, hand: usize) -> Vec<(String, String)> {
        let (_, _, staff) = self.profile_saber_mode_state();
        let mut out = Vec::new();
        if hand == 1 {
            out.push(("none".to_owned(), "None".to_owned()));
        }
        for saber in &self.profile_sabers {
            let fits = if hand == 0 && staff { Self::profile_saber_is_staff(saber) } else { Self::profile_saber_is_single(saber) };
            if fits {
                out.push((saber.name.clone(), plain(Self::profile_saber_label(saber))));
            }
        }
        out
    }

    pub(super) fn profile_hilt_items(&self, hand: usize, items: &mut Vec<(String, String, bool, Action)>) {
        let (_, dual, _) = self.profile_saber_mode_state();
        let current = if hand == 0 { &self.network.saber1 } else { &self.network.saber2 };
        for (name, label) in self.profile_hilt_choices(hand) {
            let selected = if hand == 1 && !dual { name == "none" } else { name.eq_ignore_ascii_case(current) };
            let detail = if label.eq_ignore_ascii_case(&name) { String::new() } else { name.clone() };
            items.push((label, detail, selected, Action::HiltSet(hand, name)));
        }
    }

    pub(super) fn profile_cosmetic_items(&self, group: u8, items: &mut Vec<(String, String, bool, Action)>) {
        let none = !crate::japro_cg::cosmetics_in_group(group).any(|item| self.network.cosmetics & item.bit != 0);
        items.push(("None".to_owned(), String::new(), none, Action::CosmeticSet(group, None)));
        for item in crate::japro_cg::cosmetics_in_group(group) {
            items.push((item.label.to_owned(), String::new(), self.network.cosmetics & item.bit != 0,
                Action::CosmeticSet(group, Some(item.bit))));
        }
    }

    pub(super) fn profile_force_model_items(&self, slot: u8, items: &mut Vec<(String, String, bool, Action)>) {
        let (_, ally, enemy) = self.profile_force_model_state();
        let current = if slot == 0 { ally } else { enemy };
        for model in self.profile_model_choices() {
            let selected = model.eq_ignore_ascii_case(&current);
            items.push((model.clone(), String::new(), selected, Action::ForceModelSet(slot, model)));
        }
    }

    /// Model colour or blade colour: preset swatches and the colour picker.
    pub(super) fn profile_color_popup(&mut self, b: &mut Build, f: &Frame, kind: &PopupKind, anchor: Bounds) {
        let s = f.s;
        let w = 320.0 * s;
        let saber = match kind { PopupKind::SaberColor(hand) => Some(*hand), _ => None };
        let swatch_rows = if saber.is_some() { 1.0 } else { 2.0 };
        let h = 12.0 * s + 24.0 * s + swatch_rows * 34.0 * s + 26.0 * s + color_picker::HEIGHT * s + 14.0 * s;
        let mut x = anchor[0] + anchor[2] - w;
        if x < f.region[0] {
            x = anchor[0];
        }
        let mut y = anchor[1] + anchor[3] + 6.0 * s;
        if y + h > f.region[1] + f.region[3] {
            y = anchor[1] - h - 6.0 * s;
        }
        let pb = [x, y, w, h];
        b.popup = Some(b.w.len());
        b.add(Widget::Popup { b: pb });
        b.area(pb, Action::Block);
        let (ix, iw) = (x + 12.0 * s, w - 24.0 * s);
        let mut cy = y + 10.0 * s;
        b.heading([ix, cy, iw, 20.0 * s], if saber.is_some() { "STOCK BLADES" } else { "PRESETS" }, "");
        cy += 26.0 * s;
        match saber {
            Some(hand) => {
                let (mode, _) = self.profile_saber_color(hand);
                let sw = (iw - 6.0 * 6.0 * s) / 7.0;
                for (k, (value, name, rgb)) in STOCK.iter().enumerate() {
                    let hit = b.act(Action::SaberStock(hand, *value));
                    let sb = [ix + k as f32 * (sw + 6.0 * s), cy, sw, 28.0 * s];
                    b.add(Widget::Swatch { b: sb, rgb: rgb_f(*rgb), label: String::new(), selected: mode == *value, hit });
                    b.tip(sb, &[name, "Original saber shader"]);
                }
                cy += 34.0 * s;
            }
            None => {
                let current = self.network.char_color;
                let sw = (iw - 4.0 * 6.0 * s) / 5.0;
                for (k, rgb) in MODEL_COLORS.iter().enumerate() {
                    let hit = b.act(Action::ModelColorSet(*rgb));
                    let (r, c) = ((k / 5) as f32, (k % 5) as f32);
                    b.add(Widget::Swatch { b: [ix + c * (sw + 6.0 * s), cy + r * 34.0 * s, sw, 28.0 * s], rgb: rgb_f(*rgb),
                        label: if k == 0 { "Original".to_owned() } else { String::new() }, selected: current == *rgb, hit });
                }
                cy += 68.0 * s;
            }
        }
        let target = saber.map_or(PickerTarget::Model, PickerTarget::Saber);
        let rgb = color_picker::from_bytes(self.profile_picker_rgb(target));
        b.heading([ix, cy, iw, 20.0 * s], "CUSTOM", color_picker::hex(rgb));
        cy += 26.0 * s;
        let hsv = self.profile_picker_hsv(target);
        let hit = b.act(Action::Picker(target));
        b.add(Widget::ColorPicker { b: [ix, cy, iw, color_picker::HEIGHT * s], hsv, hit });
    }

    /// The colour a picker edits, as bytes.
    pub(super) fn profile_picker_rgb(&self, target: PickerTarget) -> [u8; 3] {
        match target {
            PickerTarget::Model => self.network.char_color,
            PickerTarget::Saber(hand) => self.profile_saber_color(hand).1,
        }
    }

    /// The HSV a picker shows: its last pick while that still matches.
    pub(super) fn profile_picker_hsv(&self, target: PickerTarget) -> [f32; 3] {
        let memo = self.profile_page.picker.filter(|pick| pick.target == target).map(|pick| pick.hsv);
        color_picker::hsv_for(color_picker::from_bytes(self.profile_picker_rgb(target)), memo)
    }

    /// Apply a picked colour (display RGB 0..1); unchanged bytes write nothing.
    pub(super) fn profile_picker_set(&mut self, target: PickerTarget, rgb: [f32; 3]) {
        let bytes = color_picker::to_bytes(rgb);
        // A stock blade still switches to custom RGB on its first pick.
        let stock_blade = match target {
            PickerTarget::Saber(hand) => self.profile_saber_color(hand).0 != crate::net::SABER_RGB,
            PickerTarget::Model => false,
        };
        if bytes == self.profile_picker_rgb(target) && !stock_blade {
            return;
        }
        match target {
            PickerTarget::Model => self.profile_action(Action::ModelColorSet(bytes)),
            PickerTarget::Saber(hand) => self.profile_saber_custom(hand, bytes),
        }
    }

    // ------------------------------------------------------------- sliders --

    pub(super) fn profile_slider_spec(&self, id: SliderId) -> SliderSpec {
        let video = &self.video;
        let shape_step = crate::profile_wire::SHAPE_STEP;
        let (min, max, step, default, value) = match id {
            SliderId::Face(index) => (0.0, 1.0, crate::profile_wire::face_step(index), 0.5, video.face_shape[index]),
            SliderId::Fat => (0.0, 1.0, shape_step, 0.5, video.body_weight),
            SliderId::Muscle => (0.0, 1.0, shape_step, 0.5, video.body_muscle),
            SliderId::Belly => (0.0, 1.0, shape_step, 0.0, video.body_belly),
            SliderId::Waist => (0.0, 1.0, shape_step, 0.5, video.body_waist),
            SliderId::Hips => (0.0, 1.0, shape_step, 0.5, video.body_hips),
            SliderId::Thighs => (0.0, 1.0, shape_step, 0.5, video.body_thighs),
            SliderId::Shoulders => (0.0, 1.0, shape_step, 0.5, video.body_shoulders),
            SliderId::Torso => (0.0, 1.0, shape_step, 0.5, video.body_torso),
            SliderId::Arms => (0.0, 1.0, shape_step, 0.5, video.body_arms),
            SliderId::Hands => (0.0, 1.0, shape_step, 0.5, video.body_hands),
            SliderId::Calves => (0.0, 1.0, shape_step, 0.5, video.body_calves),
            SliderId::Feet => (0.0, 1.0, shape_step, 0.5, video.body_feet),
            SliderId::Head => (0.0, 1.0, shape_step, 0.5, video.body_head),
            SliderId::BreastShape => (0.0, 1.0, crate::profile_wire::BREAST_SHAPE_STEP, 0.5, video.jiggle_breast_shape),
            SliderId::Height => (0.0, 1.0, shape_step, 0.5, video.body_height),
            SliderId::Age => (0.0, 1.0, crate::profile_wire::AGE_STEP, 0.5, video.body_age),
            SliderId::Breast => (-2.0, 3.0, crate::profile_wire::SIZE_STEP, 0.0, video.jiggle_breast_size),
            SliderId::Glute => (-2.0, 4.0, crate::profile_wire::SIZE_STEP, 0.0, video.jiggle_glute_size),
            SliderId::GluteCrease => (0.0, 1.0, 0.05, 0.4, video.jiggle_glute_crease),
            SliderId::JiggleStrength(part) => (0.0, 2.0, 0.05, 1.0, match part {
                JigglePart::Breast => video.jiggle_breast_amount,
                JigglePart::Glute => video.jiggle_glute_amount,
                JigglePart::Stomach => video.jiggle_stomach_amount,
            }),
            // Firmness is the softness cvar turned around; subtracting from 0
            // never shows "-0.0".
            SliderId::JiggleFirmness(part) => (-1.0, 1.0, 0.1, 0.0, 0.0 - match part {
                JigglePart::Breast => video.jiggle_breast_softness,
                JigglePart::Glute => video.jiggle_glute_softness,
                JigglePart::Stomach => video.jiggle_stomach_softness,
            }),
        };
        // Jiggle settings apply while dragging; body shape waits for release.
        let defer = !matches!(id, SliderId::JiggleStrength(_) | SliderId::JiggleFirmness(_));
        SliderSpec { min, max, step, default, value, defer }
    }

    pub(super) fn profile_slider_set(&mut self, id: SliderId, value: f32) {
        let (cvar, value) = match id {
            SliderId::JiggleStrength(part) => (jiggle_cvars(part)[0], value),
            SliderId::JiggleFirmness(part) => (jiggle_cvars(part)[1], 0.0 - value),
            _ => {
                let Some((_, cvar, ..)) = BODY_SLIDERS.iter().chain(&FACE_SLIDERS).find(|(slider, ..)| *slider == id) else { return };
                (*cvar, value)
            }
        };
        let result = self.set_console_cvar(cvar, &value.to_string());
        if let Err(error) = result {
            self.console_status = error;
        } else if !matches!(id, SliderId::Face(_)) {
            self.profile_page.body_edit_at = Some(std::time::Instant::now());
        }
        self.profile_preview_key = None;
    }

    // -------------------------------------------------------------- sabers --

    /// (mode 0 single / 1 dual / 2 staff, dual, staff).
    fn profile_saber_mode_state(&self) -> (u8, bool, bool) {
        let dual = !self.network.saber2.is_empty()
            && !self.network.saber2.eq_ignore_ascii_case("none")
            && !self.network.saber2.eq_ignore_ascii_case("remove");
        let staff = self.profile_sabers.iter().any(|e| e.name.eq_ignore_ascii_case(&self.network.saber1) && Self::profile_saber_is_staff(e));
        (if dual { 1 } else if staff { 2 } else { 0 }, dual, staff)
    }

    /// The blade's shader mode and its RGB (custom or the stock tint).
    fn profile_saber_color(&self, hand: usize) -> (i32, [u8; 3]) {
        use crate::net::{base_saber_rgb_packed, SABER_RGB};
        let color = if hand == 0 { self.network.color1 } else { self.network.color2 };
        let packed = if hand == 0 { self.network.sb_rgb1 } else { self.network.sb_rgb2 };
        let packed = if i32::from(color) == SABER_RGB && packed != 0 { packed }
            else if i32::from(color) == crate::cgame::SABER_BLACK { 0 }
            else { base_saber_rgb_packed(color) };
        (i32::from(color), [(packed & 255) as u8, ((packed >> 8) & 255) as u8, ((packed >> 16) & 255) as u8])
    }

    fn profile_saber_custom(&mut self, hand: usize, rgb: [u8; 3]) {
        let packed = u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16);
        let cosmetic = if hand == 0 { &self.network.global_hat } else { &self.network.global_cape };
        let value = crate::global_cosmetics::encode(crate::net::SABER_RGB as u8, cosmetic);
        let (color_cvar, rgb_cvar) = if hand == 0 { ("color1", "cp_sbRGB1") } else { ("color2", "cp_sbRGB2") };
        for (cvar, value) in [(rgb_cvar, packed.to_string()), (color_cvar, value)] {
            if let Err(error) = self.profile_set_cvar(cvar, &value) {
                self.console_status = error;
            }
        }
        self.focus_profile_studio_camera(if hand == 0 { "saber:right" } else { "saber:left" });
    }

    /// A stock shader keeps the cosmetic suffix and the last custom RGB.
    fn profile_saber_stock(&mut self, hand: usize, mode: i32) {
        let cosmetic = if hand == 0 { &self.network.global_hat } else { &self.network.global_cape };
        let value = crate::global_cosmetics::encode(mode as u8, cosmetic);
        if let Err(error) = self.profile_set_cvar(if hand == 0 { "color1" } else { "color2" }, &value) {
            self.console_status = error;
        }
        self.focus_profile_studio_camera(if hand == 0 { "saber:right" } else { "saber:left" });
        self.profile_preview_key = None;
    }

    pub(super) fn profile_saber_reset(&mut self, hand: usize) {
        self.profile_saber_stock(hand, 4);
        if let Err(error) = self.profile_set_cvar(if hand == 0 { "cp_sbRGB1" } else { "cp_sbRGB2" }, "0") {
            self.console_status = error;
        }
    }

    fn profile_set_saber_mode(&mut self, mode: u8) {
        self.focus_profile_studio_camera("saber:both");
        let (active, dual, staff) = self.profile_saber_mode_state();
        if mode == active {
            return;
        }
        let first_of = |staffs: bool| self.profile_sabers.iter()
            .filter(|e| if staffs { Self::profile_saber_is_staff(e) } else { Self::profile_saber_is_single(e) })
            .find(|e| e.name.eq_ignore_ascii_case(if staffs { "dual_1" } else { "single_1" }))
            .or_else(|| self.profile_sabers.iter().find(|e| if staffs { Self::profile_saber_is_staff(e) } else { Self::profile_saber_is_single(e) }))
            .map(|e| e.name.clone());
        let primary = if mode == 2 { first_of(true) } else if staff { first_of(false) } else { None };
        if let Some(primary) = primary {
            if let Err(error) = self.profile_set_cvar("saber1", &primary) {
                self.console_status = error;
            }
        }
        let secondary = if mode == 1 {
            if dual { self.network.saber2.clone() } else { self.network.saber1.clone() }
        } else {
            "none".to_owned()
        };
        if let Err(error) = self.profile_set_cvar("saber2", &secondary) {
            self.console_status = error;
        }
        self.profile_preview_key = None;
    }

    fn profile_set_hilt(&mut self, hand: usize, name: &str) {
        let (_, _, staff) = self.profile_saber_mode_state();
        self.focus_profile_studio_camera(if hand == 0 { "saber:right" } else { "saber:left" });
        // A second hilt turns a staff back into a single saber.
        if hand == 1 && staff && name != "none" {
            let single = self.profile_sabers.iter().filter(|e| Self::profile_saber_is_single(e))
                .find(|e| e.name.eq_ignore_ascii_case("single_1"))
                .or_else(|| self.profile_sabers.iter().find(|e| Self::profile_saber_is_single(e)))
                .map(|e| e.name.clone());
            if let Some(single) = single {
                if let Err(error) = self.profile_set_cvar("saber1", &single) {
                    self.console_status = error;
                }
            }
        }
        if let Err(error) = self.profile_set_cvar(if hand == 0 { "saber1" } else { "saber2" }, name) {
            self.console_status = error;
        }
        self.profile_preview_key = None;
    }

    // ----------------------------------------------------------- cosmetics --

    /// jaPRO `cp_cosmetics`; on other servers the same item is also sent
    /// as the TaystJK global hat/cape on `color1`/`color2`.
    fn profile_set_cosmetic(&mut self, group: u8, bit: Option<u32>) -> Result<(), String> {
        let new = crate::japro_cg::toggle_cosmetic(self.network.cosmetics, group, bit);
        self.profile_set_cvar("cp_cosmetics", &(new as i32).to_string())?;
        if self.active_server_mod() != crate::net::mod_support::ServerMod::Japro {
            let slot = if group == 3 { crate::global_cosmetics::Slot::Cape } else { crate::global_cosmetics::Slot::Hat };
            let selected = bit.filter(|value| new & value != 0)
                .and_then(|value| crate::japro_cg::COSMETICS.iter().find(|item| item.bit == value))
                .and_then(|item| std::path::Path::new(item.model).file_stem())
                .and_then(|stem| stem.to_str()).unwrap_or("");
            let (cvar, color, current) = match slot {
                crate::global_cosmetics::Slot::Hat => ("color1", self.network.color1, self.network.global_hat.as_str()),
                crate::global_cosmetics::Slot::Cape => ("color2", self.network.color2, self.network.global_cape.as_str()),
            };
            // Clearing one jaPRO group must not clear another group's item
            // that shares the TaystJK hat slot.
            let should_clear = bit.is_none() && crate::japro_cg::cosmetics_in_group(group)
                .any(|item| std::path::Path::new(item.model).file_stem()
                    .and_then(|stem| stem.to_str()).is_some_and(|stem| stem.eq_ignore_ascii_case(current)));
            if !selected.is_empty() || should_clear {
                self.profile_set_cvar(cvar, &crate::global_cosmetics::encode(color, selected))?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------- actions --

    fn profile_stage_model(&mut self, value: &str) {
        self.focus_profile_studio_camera("");
        self.profile_model_staged = if value.eq_ignore_ascii_case(&self.solo_client_info.model_cvar()) {
            None
        } else {
            Some(value.to_owned())
        };
        self.profile_preview_key = None;
    }

    fn profile_reset_body(&mut self) {
        let sliders = if self.profile_page.editing_face { &FACE_SLIDERS[..] } else { &BODY_SLIDERS[..] };
        for &(_, cvar, _, authored) in sliders {
            if let Err(error) = self.set_console_cvar(cvar, &authored.to_string()) {
                self.console_status = error;
            }
        }
        self.profile_preview_key = None;
    }

    pub(super) fn profile_look_action(&mut self, action: Action) {
        match action {
            Action::LookView(others) => {
                self.profile_page.look_others = others;
                self.profile_page.popup = None;
            }
            Action::SkinFilter(i) => {
                self.profile_studio_skin_visible[i] = !self.profile_studio_skin_visible[i];
                self.profile_page.library_first = 0;
                self.profile_page.variant_first = 0;
            }
            Action::Model(value) => {
                self.profile_stage_model(&value);
                self.profile_page.variant_first = 0;
            }
            Action::MultipartStep(part, step) => {
                let current = self.profile_current_model();
                let model = current.split('/').next().unwrap_or_default().to_owned();
                if let Some(parts) = self.profile_parts(&model) {
                    let selected = self.profile_part_selection(&current, &parts);
                    let names: Vec<&str> = parts[part].iter().map(String::as_str).collect();
                    if let Some(next) = cycle(&names, &selected[part], step) {
                        let next = next.to_owned();
                        self.profile_action_multipart(part, next);
                    }
                }
            }
            Action::MultipartSet(part, name) => self.profile_action_multipart(part, name),
            Action::ModelColorSet(rgb) => {
                for (k, cvar) in ["char_color_red", "char_color_green", "char_color_blue"].into_iter().enumerate() {
                    if let Err(error) = self.profile_set_cvar(cvar, &rgb[k].to_string()) {
                        self.console_status = error;
                    }
                }
                self.profile_preview_key = None;
            }
            Action::SaberMode(mode) => self.profile_set_saber_mode(mode),
            Action::HiltStep(hand, step) => {
                let choices = self.profile_hilt_choices(hand);
                let (_, dual, _) = self.profile_saber_mode_state();
                let current = if hand == 1 && !dual { "none".to_owned() }
                    else if hand == 0 { self.network.saber1.clone() } else { self.network.saber2.clone() };
                let names: Vec<&str> = choices.iter().map(|(n, _)| n.as_str()).collect();
                if let Some(next) = cycle(&names, &current, step).map(str::to_owned) {
                    self.profile_set_hilt(hand, &next);
                }
            }
            Action::HiltSet(hand, name) => self.profile_set_hilt(hand, &name),
            Action::SaberStock(hand, mode) => self.profile_saber_stock(hand, mode),
            Action::CosmeticStep(group, step) => {
                let choices: Vec<Option<u32>> = std::iter::once(None)
                    .chain(crate::japro_cg::cosmetics_in_group(group).map(|item| Some(item.bit))).collect();
                let current = choices.iter().position(|bit| bit.is_some_and(|bit| self.network.cosmetics & bit != 0)).unwrap_or(0);
                let next = (current as i32 + step).rem_euclid(choices.len() as i32) as usize;
                if next != current {
                    self.profile_action_cosmetic(group, choices[next]);
                }
            }
            Action::CosmeticSet(group, bit) => self.profile_action_cosmetic(group, bit),
            Action::EditFace(face) => {
                self.profile_select_slider(None);
                self.focus_profile_studio_camera(if face { "face" } else { "" });
            }
            Action::ResetBody => self.profile_reset_body(),
            Action::JiggleWho(part, who) => {
                let shift = 2 * part as u8;
                let mask = (self.video.jiggle_physics & !(3 << shift)) | (who << shift);
                self.profile_set_jiggle_mask(mask);
            }
            Action::JiggleAllOff => self.profile_set_jiggle_mask(0),
            Action::JiggleOthers(mode) => {
                if let Err(error) = self.set_console_cvar("r_jiggleOtherPlayers", &mode.to_string()) {
                    self.console_status = error;
                }
            }
            Action::RemoteBodyCustomization(mode) => {
                if let Err(error) = self.set_console_cvar("r_bodyOtherPlayers", &(mode as i32).to_string()) {
                    self.console_status = error;
                }
            }
            Action::ForceModelMode(mode) => {
                let (old, ally, enemy) = self.profile_force_model_state();
                let own = self.solo_client_info.model_cvar();
                let (ally, enemy) = if old == 0 { (own.clone(), own) } else { (ally, enemy) };
                self.profile_write_force_model(mode, &ally, &enemy);
            }
            Action::ForceModelStep(slot, step) => {
                let (mode, ally, enemy) = self.profile_force_model_state();
                let choices = self.profile_model_choices();
                let names: Vec<&str> = choices.iter().map(String::as_str).collect();
                let current = if slot == 0 { &ally } else { &enemy };
                if let Some(next) = cycle(&names, current, step).map(str::to_owned) {
                    let (a, e) = if slot == 0 { (next, enemy.clone()) } else { (ally.clone(), next) };
                    self.profile_write_force_model(mode, &a, &e);
                }
            }
            Action::ForceModelSet(slot, model) => {
                let (mode, ally, enemy) = self.profile_force_model_state();
                let (a, e) = if slot == 0 { (model, enemy) } else { (ally, model) };
                self.profile_write_force_model(mode, &a, &e);
            }
            Action::HideCosmetics | Action::Seasonal => {
                let bit: u32 = if action == Action::HideCosmetics { 65536 } else { 1_048_576 };
                let next = self.japro_cg.style_player ^ bit;
                if let Err(error) = self.set_console_cvar("cg_stylePlayer", &next.to_string()) {
                    self.console_status = error;
                }
            }
            _ => {}
        }
    }

    fn profile_action_multipart(&mut self, part: usize, name: String) {
        let current = self.profile_current_model();
        let model = current.split('/').next().unwrap_or_default().to_owned();
        let Some(parts) = self.profile_parts(&model) else { return };
        let mut selected = self.profile_part_selection(&current, &parts);
        selected[part] = name;
        self.profile_stage_model(&format!("{model}/{}|{}|{}", selected[0], selected[1], selected[2]));
    }

    fn profile_action_cosmetic(&mut self, group: u8, bit: Option<u32>) {
        let focus = COSMETIC_GROUPS.iter().find(|(g, _, _)| *g == group).map_or("", |(_, _, focus)| *focus);
        self.focus_profile_studio_camera(focus);
        if let Err(error) = self.profile_set_cosmetic(group, bit) {
            self.console_status = error;
        }
        self.profile_preview_key = None;
    }

    /// Right-click on a library tile: the VFS providers of the model's
    /// portrait, meshes, skins and animation config, to the clipboard.
    pub(super) fn profile_copy_model_sources(&mut self, value: &str) {
        let model = value.split('/').next().unwrap_or(value);
        let Some(entry) = self.profile_models.iter()
            .find(|e| e.value.eq_ignore_ascii_case(value))
            .or_else(|| self.profile_models.iter().find(|e| e.model_name.eq_ignore_ascii_case(model)))
            .cloned() else { return };
        let report = model_sources(&self.base, self.game.as_deref(), self.video.allow_asset_overrides, &entry);
        let _ = crate::clipboard::set_text(&report);
        self.profile_status(format!("Copied the asset sources of {}.", entry.model_name), Tone::Accent);
    }
}

/// The real VFS providers of a model's files, in priority order.
fn model_sources(base: &std::path::Path, game: Option<&std::path::Path>, allow_overrides: bool, entry: &ProfileModelEntry) -> String {
    let Ok(mut assets) = jka_assets::pk3::AssetSearchPath::open_game(base, game) else {
        return "Unable to inspect the current asset search path".into();
    };
    assets.set_allow_asset_overrides(allow_overrides);
    let folder = format!("models/players/{}/", entry.model_name);
    let mut lines = vec![format!("Model: {}    Skin: {}", entry.model_name, entry.skin_name),
        format!("Userinfo model: {}", entry.value), String::new()];
    let fallback = if crate::app::frontend::profile_is_rgb_skin(&entry.model_name, &entry.skin_name)
        || entry.skin_name.eq_ignore_ascii_case("sp") { "icons/icon_rgb_unknown" }
        else if entry.skin_name.eq_ignore_ascii_case("red") { "icons/icon_red_unknown" }
        else if entry.skin_name.eq_ignore_ascii_case("blue") { "icons/icon_blue_unknown" }
        else { "icons/icon_default_unknown" };
    // Same jpg/jpeg/png/tga priority as frontend::read_profile_icon.
    let icon = [format!("{folder}icon_{}", entry.skin_name), fallback.to_owned()].into_iter()
        .flat_map(|stem| ["jpg", "jpeg", "png", "tga"].map(|ext| format!("{stem}.{ext}")))
        .find(|path| assets.contains_qpath(path));
    match &icon {
        Some(icon) => {
            lines.push(format!("PORTRAIT: {icon}"));
            for (i, info) in assets.indexed_providers(icon).into_iter().enumerate() {
                lines.push(format!("  {} {}{}", if info.selected { "ACTIVE" } else { "SHADOWED" },
                    info.source.display(), if i == 0 { "" } else { " (override candidate)" }));
            }
        }
        None => lines.push("PORTRAIT: no image; the UI draws a placeholder".into()),
    }
    lines.push(String::new());
    lines.push("MODEL FILES / PROVIDERS (VFS priority):".into());
    let skin = entry.skin_name.to_ascii_lowercase();
    let mut total = 0usize;
    let names: Vec<String> = assets.names().filter(|name| name.starts_with(&folder)).map(str::to_owned).collect();
    for qpath in names {
        let leaf = qpath.rsplit('/').next().unwrap_or("");
        let relevant = leaf == format!("model_{skin}.skin") || leaf == format!("{skin}.skin")
            || (leaf == "model_default.skin" && entry.source_model)
            || leaf == "source_model.json" || leaf == "animation.cfg"
            || [".glm", ".gla", ".md3", ".mdr", ".iqm"].iter().any(|ext| leaf.ends_with(ext));
        if !relevant {
            continue;
        }
        total += 1;
        if total > 70 {
            continue;
        }
        lines.push(format!("{qpath}:"));
        for info in assets.indexed_providers(&qpath) {
            lines.push(format!("  {} {}{}", if info.selected { "ACTIVE" } else { "SHADOWED" },
                info.source.display(), if info.archive { " [PK3/ZIP]" } else { " [loose]" }));
        }
    }
    if total > 70 {
        lines.push(format!("... {} more model files", total - 70));
    }
    if total == 0 {
        lines.push("No matching mesh/skin/animation files indexed".into());
    }
    lines.push(String::new());
    lines.push("Textures and shader scripts referenced by .skin files may be in other PK3s.".into());
    lines.push("Use /which <qpath> all to check any dependency and its overrides.".into());
    lines.join("\n")
}
