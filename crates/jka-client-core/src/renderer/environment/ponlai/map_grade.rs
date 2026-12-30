//! r_ponlaiMapGrade: Ponlai's display grade approximated in the relit lightmap, so the map follows
//! the graded sky at no frame cost. The compositor runs the real curve
//! (tw_water_grade.slang) on what a grey surface shows under each texel's light; textures do not
//! pass through it, so saturated and very light or dark ones differ from a grade of the whole frame.
use blue_water_gpu::water_grade::Values;
use std::sync::OnceLock;

/// Reflectance of the average grey surface the grade is fitted to; map_grade.slang holds the same.
const SURFACE: f32 = 0.18;

/// `map_graded_light` on the CPU: the light, linear, that shows that surface graded, by the cvar's strength.
fn graded_light(grade: &Values, light: [f32; 3]) -> [f32; 3] {
    let shown = graded(grade, light.map(|v| v * SURFACE));
    std::array::from_fn(|i| light[i] + (shown[i] / SURFACE - light[i]) * grade[0][2])
}

/// Live relighting adds the sun to the ambient, the sky page and the lamp page in the world shader.
/// Each part is graded before that, as what it adds to the graded sum, so the pixels do no more work.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::renderer) struct Live {
    pub grade: Values,
    /// The factor on the live sun; the ambient and the map's minimum light, graded.
    pub sun: [f32; 3],
    pub ambient: [f32; 3],
    pub minlight: [f32; 3],
}
impl Live {
    /// `fill`: the sky light usual under the open sky, beside a sun of radiance `sun`.
    pub(in crate::renderer) fn new(grade: Values, sun: [f32; 3], fill: [f32; 3], ambient: [f32; 3], minlight: [f32; 3]) -> Self {
        let on = |light: [f32; 3]| graded_light(&grade, light);
        let shade: [f32; 3] = std::array::from_fn(|i| ambient[i] + fill[i]);
        // A surface the sun meets at 45 degrees.
        let direct = sun.map(|v| v * 0.7);
        let (dark, lit) = (on(shade), on(std::array::from_fn(|i| shade[i] + direct[i])));
        Self { grade, ambient: on(ambient), minlight: on(minlight),
            sun: std::array::from_fn(|i| if direct[i] > 1e-5 { ((lit[i] - dark[i]) / direct[i]).clamp(0.0, 4.0) } else { 1.0 }) }
    }
}

/// The grade the compositors read: linear output, no exposure, `strength` r_ponlaiMapGrade.
pub(in crate::renderer) fn values(columns: [[f32; 4]; 14], strength: f32) -> Values {
    let mut out = [[0.0; 4]; 15];
    out[0] = [2.0, 1.0, strength, 0.0];
    out[1..].copy_from_slice(&columns);
    out
}

fn lut(at: [f32; 3]) -> [f32; 3] {
    static TABLE: OnceLock<Vec<[f32; 3]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| include_bytes!("../../../../../../vendor/ponlai/grade.rgba16f")
        .chunks_exact(8).map(|t| std::array::from_fn(|i|
            crate::materials::f16_bits_to_f32(u16::from_le_bytes([t[i * 2], t[i * 2 + 1]])))).collect());
    let at = at.map(|v| v.clamp(0.0, 1.0) * 31.0);
    let cell = at.map(|v| (v as usize).min(30));
    let mut out = [0.0; 3];
    for corner in 0..8usize {
        let step = [corner & 1, (corner >> 1) & 1, corner >> 2];
        let weight: f32 = (0..3).map(|i| {
            let f = at[i] - cell[i] as f32;
            if step[i] == 1 { f } else { 1.0 - f }
        }).product();
        let texel = table[(cell[0] + step[0]) + 32 * ((cell[1] + step[1]) + 32 * (cell[2] + step[2]))];
        for i in 0..3 { out[i] += texel[i] * weight; }
    }
    out
}

/// `djkWaterGrade` with a linear output, on the CPU.
fn graded(grade: &Values, color: [f32; 3]) -> [f32; 3] {
    let g = &grade[1..];
    let columns = |at: usize, v: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|i| g[at][i] * v[0] + g[at + 1][i] * v[1] + g[at + 2][i] * v[2])
    };
    let luma = |v: [f32; 3]| v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
    let smooth = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let b = columns(0, color);
    let (hi, lo) = (b[0].max(b[1]).max(b[2]), b[0].min(b[1]).min(b[2]));
    let cool = smooth(g[3][2], g[3][3], (b[2] - b[0]) / (hi - lo).max(1e-6));
    let grey = luma(color);
    let mut rgb = color.map(|v| v + (grey - v) * g[3][0] * (1.0 + (cool - 1.0) * g[3][1]));
    let shade = ((luma(rgb).max(1e-6).log2() - g[12][0].log2()).min(0.0) * g[12][1]).exp2();
    rgb = rgb.map(|v| v * shade);
    let (n, d) = (g[10], g[11]);
    let y = columns(7, columns(4, rgb).map(|x| x.max(0.0))
        .map(|x| ((((x * n[0] + n[1]) * x + n[2]) * x) / (((x * d[0] + d[1]) * x + d[2]) * x + 1.0)).clamp(0.0, 1.0)));
    rgb = lut(y.map(|v| v.clamp(0.0, 1.0).sqrt())).map(|v| v * v);
    let l = luma(rgb);
    let wash = g[13][0] * smooth(g[13][1], g[13][2], l) * g[12][2];
    rgb.map(|v| {
        let v = (v + (l - v) * wash).clamp(0.0, 1.0);
        let code = if v < 0.018 { v * 4.5 } else { v.powf(0.45) * 1.099 - 0.099 };
        if code < 0.04045 { code / 12.92 } else { ((code + 0.055) / 1.055).powf(2.4) }
    })
}

/// The grade of a model's light, `share` of it daylight: each term becomes what it adds to the graded sum.
/// `linear` false: the light is display bytes, which a vertex clamps at 255.
pub(in crate::renderer) fn entity(grade: &Values, linear: bool, share: f32, light: &mut crate::scene::ClassicEntityLight) {
    use crate::renderer::brightness_settings::{srgb_decode, srgb_encode};
    if share <= 0.0 { return; }
    let on = |light: [f32; 3]| {
        let own = light.map(|v| { let v = (v / 255.0).max(0.0); if linear { v } else { srgb_decode(v.min(1.0)) } });
        let shown = graded_light(grade, own);
        std::array::from_fn::<f32, 3, _>(|i| {
            let v = own[i] + (shown[i] - own[i]) * share.min(1.0);
            255.0 * if linear { v } else { srgb_encode(v) }
        })
    };
    let add = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<f32, 3, _>(|i| a[i] + b[i]);
    let less = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<f32, 3, _>(|i| (a[i] - b[i]).max(0.0));
    let shade = add(light.ambient, light.directed);
    let (ambient, shaded, lit) = (on(light.ambient), on(shade), on(add(shade, light.sun_directed)));
    let directed = less(shaded, ambient);
    light.baked_sun = std::array::from_fn(|i| light.baked_sun[i] * directed[i] / light.directed[i].max(1e-3));
    (light.ambient, light.directed, light.sun_directed) = (ambient, directed, less(lit, shaded));
}

/// Whether a model lit by one grade looks different from one lit by the other: half a display level, in
/// shade, daylight or warm sun.
pub(in crate::renderer) fn seen_apart(a: &Values, b: &Values) -> bool {
    let shown = |grade: &Values, light: [f32; 3]| graded_light(grade, light)
        .map(|v| crate::renderer::brightness_settings::srgb_encode(v.max(0.0)));
    [[0.05; 3], [0.4; 3], [1.0, 0.85, 0.6]].into_iter().any(|light| {
        let (a, b) = (shown(a, light), shown(b, light));
        (0..3).any(|i| (a[i] - b[i]).abs() > 0.5 / 255.0)
    })
}

/// What the grade does to `light` on the same grey surface: the live sun is added to and taken
/// from the graded lightmap (moving shadows, cascades), so it takes the factor of a sunlit texel.
pub(in crate::renderer) fn factor(grade: &Values, light: [f32; 3]) -> [f32; 3] {
    let seen = light.map(|v| v.max(1e-4));
    let out = graded_light(grade, seen);
    std::array::from_fn(|i| (out[i] / seen[i]).clamp(0.0, 4.0))
}
