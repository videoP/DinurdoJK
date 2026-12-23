//! HUD text in the UI's own font.
//!
//! The HUD keeps TaystJK's layout: every caller still computes the same line
//! box (a top edge and the legacy glyph-cell or font-line height, in pixels).
//! Only the glyphs change, from the JKA charset / fontdat fonts to the UI's
//! TrueType font used by the menus and scoreboard. `^` colour codes, the
//! drop shadow and the dark-glyph halo come from [`UiText`].
use crate::ui::text::UiText;
use crate::ui::{UiSnapshot, UiVertex};

pub(in crate::ui) struct HudFont<'a> {
    txt: UiText<'a>,
}

impl<'a> HudFont<'a> {
    pub(in crate::ui) fn new(ui: &'a UiSnapshot, w: u32, h: u32) -> Self {
        Self { txt: UiText::new(ui, None, w, h) }
    }

    /// For overlays built outside the UI snapshot (the renderer's own caches).
    pub(in crate::ui) fn from_font(clean: Option<&'a crate::ui::ProportionalFont>, w: u32, h: u32) -> Self {
        Self { txt: UiText::from_clean(clean, w, h) }
    }

    /// Nominal font size for a legacy line box `line_h` pixels tall: capitals
    /// fill about the same height the legacy glyphs did.
    fn px(line_h: f32) -> f32 {
        line_h * 1.15
    }

    fn baseline(&self, top: f32, line_h: f32) -> f32 {
        self.txt.baseline_in([0.0, top, 0.0, line_h], Self::px(line_h))
    }

    /// Advance width in pixels, colour codes excluded.
    pub(in crate::ui) fn width(&self, value: &str, line_h: f32) -> f32 {
        self.txt.width(value, Self::px(line_h))
    }

    /// Left-aligned at `x`, vertically centred in the line box at `top`.
    pub(in crate::ui) fn draw(&self, out: &mut Vec<UiVertex>, value: &str, x: f32, top: f32, line_h: f32, color: [f32; 4]) {
        self.txt.draw(out, value, x, self.baseline(top, line_h), Self::px(line_h), color);
    }

    pub(in crate::ui) fn draw_right(&self, out: &mut Vec<UiVertex>, value: &str, right: f32, top: f32, line_h: f32, color: [f32; 4]) {
        self.txt.draw_right(out, value, right, self.baseline(top, line_h), Self::px(line_h), color);
    }

    pub(in crate::ui) fn draw_centered(&self, out: &mut Vec<UiVertex>, value: &str, center: f32, top: f32, line_h: f32, color: [f32; 4]) {
        let x = center - self.width(value, line_h) * 0.5;
        self.draw(out, value, x, top, line_h, color);
    }

    /// Text TaystJK lays out on fixed `advance`-wide cells starting at `x`:
    /// centred on that cell run, so it stays where the stock HUD put it.
    pub(in crate::ui) fn draw_cells(&self, out: &mut Vec<UiVertex>, value: &str, x: f32, top: f32, advance: f32, line_h: f32, color: [f32; 4]) {
        let center = x + crate::ui::visible_jka_chars(value) as f32 * advance * 0.5;
        self.draw_centered(out, value, center, top, line_h, color);
    }

    /// Line height in pixels of a JKA fontdat line drawn at `scale` (640x480
    /// space), or of the charset fallback when the font is not loaded.
    pub(in crate::ui) fn legacy_line(small_font: Option<&crate::ui::ProportionalFont>, scale: f32, sy: f32) -> f32 {
        small_font.map_or(16.0, |font| f32::from(font.height.max(1))) * scale * sy
    }

    /// Multi-line text (`\n`), one `line_h` box per line from `top`.
    pub(in crate::ui) fn draw_lines(&self, out: &mut Vec<UiVertex>, value: &str, x: f32, top: f32, line_h: f32, color: [f32; 4]) {
        for (i, line) in value.split('\n').enumerate() {
            self.draw(out, line, x, top + i as f32 * line_h, line_h, color);
        }
    }
}
