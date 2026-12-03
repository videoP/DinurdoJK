//! The one native colour picker: a saturation/value square beside a hue
//! strip, like the egui picker the menus used before the native rewrite.
//! Settings rows (`settings_page::Control::Color`) and the Profile page's
//! model and blade colours open it in a popup. Colours are display RGB in
//! 0..1, the same values the swatches fill with; the pages convert to and
//! from their storage (bytes, linear floats, hue/saturation).
use super::{
    flex::Bounds,
    kit::{alpha, contains, inset, Painter},
};

/// Nominal picker height (points); the square is as tall.
pub(crate) const HEIGHT: f32 = 150.0;
const HUE_W: f32 = 18.0;
const GAP: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Saturation (x) and value (y).
    Square,
    Hue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picker {
    pub square: Bounds,
    pub hue: Bounds,
}

/// Square and hue strip inside `b` (the strip on the right).
pub(crate) fn layout(b: Bounds, s: f32) -> Picker {
    let hue_w = HUE_W * s;
    Picker {
        square: [b[0], b[1], (b[2] - hue_w - GAP * s).max(1.0), b[3]],
        hue: [b[0] + b[2] - hue_w, b[1], hue_w, b[3]],
    }
}

/// The part under `p`, with a little slop so the edges are easy to grab.
pub(crate) fn part_at(l: &Picker, p: [f32; 2], s: f32) -> Option<Part> {
    if contains(inset(l.square, -4.0 * s, -4.0 * s), p) {
        Some(Part::Square)
    } else if contains(inset(l.hue, -4.0 * s, -4.0 * s), p) {
        Some(Part::Hue)
    } else {
        None
    }
}

/// `hsv` after dragging `part` to `p` (clamped to the part).
pub(crate) fn drag(l: &Picker, part: Part, p: [f32; 2], hsv: [f32; 3]) -> [f32; 3] {
    let frac = |b: Bounds, v: f32, axis: usize| ((v - b[axis]) / b[axis + 2].max(1.0)).clamp(0.0, 1.0);
    match part {
        Part::Square => [hsv[0], frac(l.square, p[0], 0), 1.0 - frac(l.square, p[1], 1)],
        // The strip runs red to red; 1.0 is kept as 0 so the hue is unique.
        Part::Hue => [frac(l.hue, p[1], 1).min(0.9999), hsv[1], hsv[2]],
    }
}

pub(crate) fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let sector = h.floor();
    let f = h - sector;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match sector as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// HSV of `rgb`; grey has no hue, so it keeps `fallback_hue`.
pub(crate) fn rgb_to_hsv(rgb: [f32; 3], fallback_hue: f32) -> [f32; 3] {
    let [r, g, b] = rgb.map(|c| c.clamp(0.0, 1.0));
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    let s = if max > f32::EPSILON { delta / max } else { 0.0 };
    if delta <= 1e-5 {
        return [fallback_hue, s, max];
    }
    let sector = if max == r { ((g - b) / delta).rem_euclid(6.0) }
        else if max == g { (b - r) / delta + 2.0 }
        else { (r - g) / delta + 4.0 };
    [(sector / 6.0).rem_euclid(1.0), s, max]
}

/// The HSV to show for `rgb`. `memo` (the last picked HSV) wins while it
/// still produces `rgb`, so a hue survives dragging through grey or black
/// and byte rounding does not walk the marker.
pub(crate) fn hsv_for(rgb: [f32; 3], memo: Option<[f32; 3]>) -> [f32; 3] {
    if let Some(memo) = memo {
        let back = hsv_to_rgb(memo);
        if back.iter().zip(&rgb).all(|(a, b)| (a - b.clamp(0.0, 1.0)).abs() <= 1.5 / 255.0) {
            return memo;
        }
    }
    rgb_to_hsv(rgb, memo.map_or(0.0, |m| m[0]))
}

pub(crate) fn hex(rgb: [f32; 3]) -> String {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub(crate) fn from_bytes(rgb: [u8; 3]) -> [f32; 3] {
    rgb.map(|c| f32::from(c) / 255.0)
}

pub(crate) fn to_bytes(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The square and strip with their markers.
pub(in crate::ui) fn draw(p: &mut Painter, l: &Picker, hsv: [f32; 3], active: Option<Part>) {
    let c = p.c;
    let s = p.scale;
    let sq = l.square;
    // White to the pure hue across, then black down over it: exactly
    // v * lerp(white, hue, s) with straight alpha, and each layer varies
    // along one axis only, so the quad's diagonal leaves no seam.
    let pure = hsv_to_rgb([hsv[0], 1.0, 1.0]);
    p.hgradient(sq, [1.0, 1.0, 1.0, 1.0], [pure[0], pure[1], pure[2], 1.0]);
    p.vgradient(sq, [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
    p.outline(inset(sq, -1.0, -1.0), 1.0, alpha(c.faint, if active == Some(Part::Square) { 0.9 } else { 0.5 }));

    let hb = l.hue;
    let band = hb[3] / 6.0;
    for k in 0..6 {
        let top = hsv_to_rgb([k as f32 / 6.0, 1.0, 1.0]);
        let bottom = hsv_to_rgb([(k + 1) as f32 / 6.0, 1.0, 1.0]);
        p.vgradient([hb[0], hb[1] + k as f32 * band, hb[2], band + 0.5],
            [top[0], top[1], top[2], 1.0], [bottom[0], bottom[1], bottom[2], 1.0]);
    }
    p.outline(inset(hb, -1.0, -1.0), 1.0, alpha(c.faint, if active == Some(Part::Hue) { 0.9 } else { 0.5 }));

    // Hue marker: a bar across the strip with notches on both sides.
    let y = hb[1] + hb[3] * hsv[0].clamp(0.0, 1.0);
    p.fill([hb[0] - 3.0 * s, y - 2.0 * s, hb[2] + 6.0 * s, 4.0 * s], [0.0, 0.0, 0.0, 0.7]);
    p.fill([hb[0] - 2.0 * s, y - 1.0 * s, hb[2] + 4.0 * s, 2.0 * s], c.bright);

    // Square marker: a ring filled with the picked colour.
    let at = [sq[0] + sq[2] * hsv[1].clamp(0.0, 1.0), sq[1] + sq[3] * (1.0 - hsv[2].clamp(0.0, 1.0))];
    let rgb = hsv_to_rgb(hsv);
    let ring = if active == Some(Part::Square) { 8.0 } else { 7.0 } * s;
    p.dot(at, ring + 1.5 * s, [0.0, 0.0, 0.0, 0.75]);
    p.dot(at, ring, [1.0, 1.0, 1.0, 1.0]);
    p.dot(at, ring - 2.5 * s, [rgb[0], rgb[1], rgb[2], 1.0]);
}

/// Colour field showing the current colour and its hex value: the control
/// a row or panel shows before the picker opens.
pub(in crate::ui) fn draw_field(p: &mut Painter, b: Bounds, rgb: [f32; 3], text: &str, open: bool, hot: bool, enabled: bool) {
    let c = p.c;
    let s = p.scale;
    p.fill(b, c.field);
    p.outline(b, 1.0, if hot || open { alpha(c.cyan, 0.6) } else { alpha(c.faint, 0.45) });
    let sw = [b[0] + 4.0 * s, b[1] + 4.0 * s, (b[3] - 8.0 * s) * 1.6, b[3] - 8.0 * s];
    p.fill(sw, [rgb[0], rgb[1], rgb[2], if enabled { 1.0 } else { 0.35 }]);
    p.outline(sw, 1.0, [0.0, 0.0, 0.0, 0.5]);
    let tx = sw[0] + sw[2] + 10.0 * s;
    p.text([tx, b[1], (b[0] + b[2] - tx - 6.0 * s).max(0.0), b[3]], text, super::kit::size::SMALL + 0.5,
        if !enabled { c.faint } else if hot || open { c.bright } else { c.text });
    if open {
        p.fill([b[0], b[1] + b[3] - 2.0 * s, b[2], 2.0 * s], c.cyan);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_and_keeps_grey_hue() {
        for rgb in [[1.0, 0.0, 0.0], [0.2, 0.6, 0.9], [0.34, 0.66, 0.03], [1.0, 1.0, 0.0]] {
            let back = hsv_to_rgb(rgb_to_hsv(rgb, 0.0));
            assert!(back.iter().zip(&rgb).all(|(a, b)| (a - b).abs() < 1e-4), "{rgb:?} -> {back:?}");
        }
        let memo = [0.6, 0.0, 0.5];
        assert_eq!(hsv_for(hsv_to_rgb(memo), Some(memo)), memo);
        assert_eq!(rgb_to_hsv([0.5; 3], 0.6)[0], 0.6);
    }
}
