//! Stylized look cvars (`renderer::post::stylize`).
use super::cvar_prelude::*;

use crate::console::cvars::CvarScalar;

video_scalar_cvars! { DEFINITIONS, commit_stylize_settings;
    APP_R_STYLIZE {
        name: "r_stylize", default: "0", range: "0..2",
        description: "Drawn look over the finished scene, before the HUD. 0 off, 1 pixelated, 2 ukiyo-e woodblock print. Off runs no pass and compiles no shader.",
        kind: CvarType::Int { min: 0, max: 2 }, field: stylize.look, archive: 19982
    }
    APP_R_STYLIZEPIXELSIZE {
        name: "r_stylizePixelSize", default: "5", range: "1..16",
        description: "Side of a pixelated square, in pixels at 1080p (r_stylize 1). It scales with the resolution.",
        kind: CvarType::Float { min: 1.0, max: 16.0 }, field: stylize.pixel_size, archive: 19983
    }
    APP_R_STYLIZEPALETTE {
        name: "r_stylizePalette", default: "1", range: "0..1",
        description: "How far colors move to the look's palette (r_stylize).",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: stylize.palette, archive: 19984
    }
    APP_R_STYLIZEDITHER {
        name: "r_stylizeDither", default: "0.2", range: "0..1",
        description: "Checker pattern between palette colors (r_stylize 1).",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: stylize.dither, archive: 19985
    }
    APP_R_STYLIZEOUTLINE {
        name: "r_stylizeOutline", default: "1", range: "0..2",
        description: "Ink line strength; 1 is the look's own (r_stylize).",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: stylize.outline, archive: 19986
    }
    APP_R_STYLIZEBRUSH {
        name: "r_stylizeBrush", default: "1", range: "0..2",
        description: "Brush size that flattens texture detail; 0 keeps the textures (r_stylize 2).",
        kind: CvarType::Float { min: 0.0, max: 2.0 }, field: stylize.brush, archive: 19987
    }
    APP_R_STYLIZEPAPER {
        name: "r_stylizePaper", default: "1", range: "0..1",
        description: "Wood grain and paper fibres (r_stylize 2).",
        kind: CvarType::Float { min: 0.0, max: 1.0 }, field: stylize.paper, archive: 19988
    }
}
