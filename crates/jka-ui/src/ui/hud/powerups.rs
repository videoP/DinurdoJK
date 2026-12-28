//! TaystJK CG_DrawPowerupIcons (cg_drawPowerUpIcons): what the viewed player holds,
//! top right, with the seconds that are left. JK2 draws the same.
use super::extensions::{EXT_IMAGE_SHADER_SOURCE_BASE, EXT_IMAGE_TEXTURE_SOURCE};
use crate::ui::kit::Palette;
use crate::ui::text::UiText;
use crate::ui::{textured_rect_with_source, HudElementId, HudRectContext, UiSnapshot, UiVertex};

/// Virtual units, all measured from the height of the screen.
const ICON: f32 = 64.0;
/// From one icon to the next.
pub(in crate::ui) const STEP: f32 = ICON + ICON / 3.0;
pub(in crate::ui) const WIDTH: f32 = ICON;
/// CG_DrawPic at SCREEN_WIDTH - ico_size * 1.1.
pub(in crate::ui) const FROM_RIGHT: f32 = ICON * 1.1;

pub fn append_powerup_images<'a>(images: &mut Vec<String>, icons: impl IntoIterator<Item = &'a str>) {
    super::append_unique_hud_images(images, icons.into_iter().chain(["gfx/hud/mpi_rflag_ys", "gfx/hud/mpi_bflag_ys"]));
}

pub(in crate::ui) fn build_powerups(out: &mut Vec<UiVertex>, ui: &UiSnapshot, w: u32, h: u32) {
    if ui.powerups.is_empty() { return; }
    let unit = h as f32 / 480.0;
    let place = crate::ui::hud_stock_rect(HudElementId::Powerups, &HudRectContext::from_snapshot(ui), w, h);
    let text = UiText::new(ui, None, w, h);
    let mut y = place.y;
    for powerup in &ui.powerups {
        if let Some(index) = ui.extension_images.iter().position(|image| *image == powerup.icon) {
            let shader = ui.extension_shader_flags.get(index).copied().unwrap_or(false);
            let (uv0, uv1) = if shader { ([0.0; 2], [1.0; 2]) }
                else { ui.extension_image_uvs.get(index).copied().unwrap_or(([0.0; 2], [0.0; 2])) };
            let source = if shader { EXT_IMAGE_SHADER_SOURCE_BASE + index as f32 } else { EXT_IMAGE_TEXTURE_SOURCE };
            textured_rect_with_source(out, place.x, y, ICON * unit, ICON * unit, uv0, uv1, [1.0; 4], source, w, h);
        }
        if let Some(seconds) = powerup.seconds {
            let line = [place.x, y + (ICON - 8.0) * unit, ICON * unit, 24.0 * unit];
            text.draw_centered(out, &seconds.to_string(), line, 20.0 * unit, Palette::console().bright);
        }
        y += STEP * unit;
    }
}
