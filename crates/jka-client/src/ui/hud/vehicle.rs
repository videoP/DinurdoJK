//! TaystJK cg_draw.c `CG_DrawVehicleHud` and its helpers, natively emitted as
//! UI triangles with the item rectangles of retail `ui/hud.menu`
//! ("swoopvehiclehud", "vehicledamagehud", "enemyvehicledamagehud"). Item
//! rects there are relative to their menu rect (Menu_UpdatePosition).
use crate::ui::{rect, textured_rect_with_source, UiSnapshot, UiVertex, VehicleDamageHud, VehicleHudState};
use super::extensions::{EXT_IMAGE_SHADER_SOURCE_BASE, EXT_IMAGE_TEXTURE_SOURCE};

type Item = (f32, f32, f32, f32);

const SWOOP: (f32, f32) = (0.0, 400.0);
const FRAME: &str = "gfx/hud/vehicle_frame";
const GRID: &str = "gfx/hud/vehicle_grid";
const GRID2: &str = "gfx/hud/vehicle_grid2";
const HEALTH_TICK: &str = "gfx/hud/vehicle_health_tick";
const TURBO_TICK: &str = "gfx/hud/vehicle_turbo_tick";
const ARMOR_TICK: &str = "gfx/hud/vehicle_armor_tick";
const AMMO_TICK: &str = "gfx/hud/vehicle_ammo_tick";

const LEFT_FRAME: Item = (200.0, 30.0, 16.0, 64.0);
const RIGHT_FRAME: Item = (436.0, 30.0, -16.0, 64.0);
const SHIELD_BACKGROUND: Item = (190.0, 32.0, 256.0, 16.0);
const WEAPONS_LINKED: Item = (426.0, 56.0, 3.0, 14.0);
const TURBO_RECHARGE: Item = (207.0, 70.0, 3.0, -14.0);
const SPEED_BACKGROUND: Item = (215.0, 55.0, 115.0, 16.0);
const ARMOR_BACKGROUND: Item = (286.0, 55.0, 115.0, 16.0);
const AMMO_BACKGROUND: Item = (357.0, 55.0, 115.0, 16.0);
const AMMO_UPPER_BACKGROUND: Item = (357.0, 55.0, 115.0, 10.0);
const AMMO_LOWER_BACKGROUND: Item = (357.0, 67.0, 115.0, 10.0);
/// MAX_VHUD_SHIELD_TICS (shield_tic1..12, drawn by CG_DrawVehicleArmor).
const SHIELD_TIC_X: [f32; 12] = [203.0, 221.0, 239.0, 257.0, 275.0, 293.0, 311.0, 329.0, 347.0, 365.0, 383.0, 401.0];
const SPEED_TIC_X: [f32; 5] = [216.0, 228.0, 240.0, 252.0, 264.0];
const ARMOR_TIC_X: [f32; 5] = [287.0, 299.0, 311.0, 323.0, 335.0];
const AMMO_TIC_X: [f32; 5] = [358.0, 370.0, 382.0, 394.0, 406.0];

/// Damage-indicator menus: background, outer_frame, shields and the four
/// vehicle parts all use rect 5 10 100 100.
const OWN_DAMAGE: (f32, f32) = (0.0, 368.0);
const ENEMY_DAMAGE: (f32, f32) = (530.0, 368.0);
const DAMAGE_ITEM: Item = (5.0, 10.0, 100.0, 100.0);

const WHITE: [f32; 4] = [1.0; 4];
const CT_RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const CT_GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const CT_YELLOW: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
const CT_CYAN: [f32; 4] = [0.0, 1.0, 1.0, 1.0];
const CT_DKGREY: [f32; 4] = [0.25, 0.25, 0.25, 1.0];
const CT_LTRED1: [f32; 4] = [0.953, 0.378, 0.250, 1.0];
const CT_HUD_GREEN: [f32; 4] = [0.0, 0.613, 0.097, 1.0];
/// SHIPSURF_DAMAGE_*_LIGHT / *_HEAVY for front, back, left, right.
const DAMAGE_BITS: [(i32, i32); 4] = [(4, 0), (5, 1), (7, 3), (6, 2)];

/// Stock HUD art plus the ridden (and targeted) vehicle's radar images.
pub(crate) fn append_vehicle_hud_images(images: &mut Vec<String>, hud: Option<&VehicleHudState>) {
    let Some(hud) = hud else { return };
    super::append_unique_hud_images(
        images,
        [FRAME, GRID, GRID2, HEALTH_TICK, TURBO_TICK, ARMOR_TICK, AMMO_TICK],
    );
    super::append_unique_hud_images(images, hud.crosshair_shader.iter().map(String::as_str));
    super::append_unique_hud_images(images, ["gfx/menus/radar/lead"]);
    for damage in hud.damage.iter().chain(&hud.target) {
        super::append_unique_hud_images(images, damage.images.iter().flatten().map(String::as_str));
    }
}

struct Painter<'a> {
    out: &'a mut Vec<UiVertex>,
    ui: &'a UiSnapshot,
    width: u32,
    height: u32,
}

impl Painter<'_> {
    /// CG_DrawPic: 640x480 virtual coordinates stretched to the screen.
    fn screen(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        let sx = self.width as f32 / 640.0;
        let sy = self.height as f32 / 480.0;
        (x * sx, y * sy, w * sx, h * sy)
    }

    fn pic(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let images = &self.ui.extension_images;
        let Some(index) = images.iter().position(|slot| slot == name) else { return };
        let shader = self.ui.extension_shader_flags.get(index).copied().unwrap_or(false);
        let (mut uv0, mut uv1) = if shader {
            ([0.0, 0.0], [1.0, 1.0])
        } else {
            self.ui.extension_image_uvs.get(index).copied().unwrap_or(([0.0, 0.0], [0.0, 0.0]))
        };
        // RE_StretchPic with a negative extent mirrors the image.
        if w < 0.0 { std::mem::swap(&mut uv0[0], &mut uv1[0]); }
        if h < 0.0 { std::mem::swap(&mut uv0[1], &mut uv1[1]); }
        let (x, y, w, h) = self.screen(x, y, w, h);
        textured_rect_with_source(
            self.out, x.min(x + w), y.min(y + h), w.abs(), h.abs(), uv0, uv1, color,
            if shader { EXT_IMAGE_SHADER_SOURCE_BASE + index as f32 } else { EXT_IMAGE_TEXTURE_SOURCE },
            self.width, self.height,
        );
    }

    /// CG_DrawPic with cgs.media.whiteShader.
    fn white(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        let (x, y, w, h) = self.screen(x, y, w, h);
        rect(self.out, x.min(x + w), y.min(y + h), w.abs(), h.abs(), color, self.width, self.height);
    }

    fn item(&mut self, name: &str, item: Item, color: [f32; 4]) {
        self.pic(name, SWOOP.0 + item.0, SWOOP.1 + item.1, item.2, item.3, color);
    }

    /// The shared tic loop: full tics, a partial tic faded by alpha, then stop.
    fn tics(&mut self, name: &str, xs: &[f32], y: f32, h: f32, w: f32, value: f32, maximum: f32,
            color: impl Fn() -> [f32; 4]) {
        let inc = maximum / xs.len() as f32;
        let mut current = value;
        for &x in xs {
            let mut tint = color();
            if current <= 0.0 {
                break;
            } else if current < inc {
                tint[3] *= current / inc;
            }
            self.item(name, (x, y, w, h), tint);
            current -= inc;
        }
    }

    /// CG_DrawVehicleAmmo / AmmoUpper / AmmoLower: the warning flash replaces
    /// the colour and keeps drawing every tic.
    fn ammo(&mut self, xs: &[f32], y: f32, h: f32, value: i32, maximum: i32, flash: Option<f32>) {
        let inc = maximum as f32 / 5.0;
        let mut current = value as f32;
        for &x in xs {
            let tint = if let Some(alpha) = flash {
                [CT_RED[0], CT_RED[1], CT_RED[2], alpha]
            } else {
                let mut tint = WHITE;
                if current <= 0.0 {
                    break;
                } else if current < inc {
                    tint[3] *= current / inc;
                }
                tint
            };
            self.item(AMMO_TICK, (x, y, 14.0, h), tint);
            current -= inc;
        }
    }

    /// CG_DrawVehicleDamageHUD + CG_DrawVehicleDamage.
    fn damage(&mut self, menu: (f32, f32), hud: &VehicleDamageHud, coef: f32) {
        let x = menu.0 + DAMAGE_ITEM.0;
        let y = menu.1 + DAMAGE_ITEM.1;
        let (w, h) = (DAMAGE_ITEM.2, DAMAGE_ITEM.3);
        let left = x <= 320.0;
        // TaystJK scales the background and part icons' x by widthRatioCoef on
        // the left side, but not the frame and shield overlays.
        let scaled_x = if left { x * coef } else { 640.0 - (640.0 - x) * coef };
        let plain_x = if left { x } else { 640.0 - (640.0 - x) * coef };
        let [background, frame, shield, front, back, side_left, side_right] = &hud.images;
        if let Some(name) = background {
            let color = match hud.hit_fraction {
                Some(perc) => [WHITE[0], WHITE[1] * perc, WHITE[2] * perc, WHITE[3]],
                None => WHITE,
            };
            self.pic(name, scaled_x, y, w * coef, h, color);
        }
        if let Some(name) = frame {
            self.pic(name, plain_x, y, w * coef, h, WHITE);
        }
        if let Some(name) = shield {
            let mut color = CT_HUD_GREEN;
            color[3] = hud.shield_fraction;
            self.pic(name, plain_x, y, w * coef, h, color);
        }
        for (index, part) in [front, back, side_left, side_right].into_iter().enumerate() {
            let (heavy, light) = DAMAGE_BITS[index];
            let mut color = if hud.broken_limbs & (1 << heavy) != 0 {
                if hud.broken_limbs & (1 << light) != 0 { CT_DKGREY } else { CT_RED }
            } else if hud.broken_limbs & (1 << light) != 0 {
                CT_YELLOW
            } else {
                CT_GREEN
            };
            color[3] = hud.alpha;
            if let Some(name) = part {
                self.pic(name, scaled_x, y, w * coef, h, color);
            }
        }
    }
}

/// CG_DrawVehicleHud. Returns whether the player HUD is still drawn
/// (false for hideRider vehicles).
pub(in crate::ui) fn build(out: &mut Vec<UiVertex>, ui: &UiSnapshot, width: u32, height: u32) -> bool {
    let Some(hud) = ui.vehicle_hud.as_ref() else { return true };
    let coef = crate::lagometer::width_ratio_coef(width, height);
    let mut p = Painter { out, ui, width, height };

    // CG_DrawVehicleTurboRecharge: bottom-up (negative height in hud.menu).
    {
        let diff = hud.time_ms - hud.turbo_time;
        let (percent, color) = if diff > hud.turbo_recharge {
            (1.0, CT_GREEN)
        } else {
            ((diff as f32 / hud.turbo_recharge.max(1) as f32).max(0.0), CT_RED)
        };
        let (x, y, w, h) = TURBO_RECHARGE;
        p.white(SWOOP.0 + x, SWOOP.1 + y, w, (h * percent).trunc(), color);
    }
    if hud.gravity_bar {
        // CG_DrawVehicleGravRecharge (jaPRO racemode) on the weaponslinked item.
        let diff = hud.time_ms - hud.grav_time;
        let (percent, color) = if diff > hud.turbo_recharge {
            (1.0, CT_GREEN)
        } else {
            ((diff as f32 / hud.turbo_recharge.max(1) as f32).max(0.0), CT_RED)
        };
        let (x, y, w, h) = WEAPONS_LINKED;
        p.white(SWOOP.0 + x, SWOOP.1 + y + h, w, (-h * percent).trunc(), color);
    } else if hud.weapons_linked {
        let (x, y, w, h) = WEAPONS_LINKED;
        p.white(SWOOP.0 + x, SWOOP.1 + y, w, h, CT_CYAN);
    }
    p.item(FRAME, LEFT_FRAME, WHITE);
    p.item(FRAME, RIGHT_FRAME, WHITE);

    // CG_DrawVehicleArmor: STAT_HEALTH over vehicleInfo armor, 12 shield tics.
    p.item(GRID, SHIELD_BACKGROUND, WHITE);
    p.tics(HEALTH_TICK, &SHIELD_TIC_X, 32.0, 16.0, 31.0, hud.health as f32, hud.armor_max as f32, || WHITE);
    // CG_DrawVehicleSpeed.
    p.item(GRID2, SPEED_BACKGROUND, WHITE);
    let turbo_color = if hud.turbo_flash { CT_LTRED1 } else { WHITE };
    p.tics(TURBO_TICK, &SPEED_TIC_X, 55.0, 16.0, 14.0, hud.speed, hud.speed_max, || turbo_color);
    // CG_DrawVehicleShields: STAT_ARMOR over vehicleInfo shields.
    p.item(GRID2, ARMOR_BACKGROUND, WHITE);
    p.tics(ARMOR_TICK, &ARMOR_TIC_X, 55.0, 16.0, 14.0, hud.shields as f32, hud.shields_max as f32, || WHITE);

    let flash = |weapon: i32| hud.ammo_warning
        .filter(|&warning| warning == weapon)
        .map(|_| (hud.time_ms as f32 * 0.005).sin() * 0.5 + 0.5);
    if hud.weapon_ids[0] != 0 && hud.weapon_ids[1] == 0 {
        p.item(GRID2, AMMO_BACKGROUND, WHITE);
        p.ammo(&AMMO_TIC_X, 55.0, 16.0, hud.ammo[0], hud.ammo_max[0], flash(0));
    } else if hud.weapon_ids[0] != 0 && hud.weapon_ids[1] != 0 {
        // The upper/lower loops stop before the fifth tic (i < MAX_VHUD_AMMO_TICS).
        p.item(GRID2, AMMO_UPPER_BACKGROUND, WHITE);
        p.ammo(&AMMO_TIC_X[..4], 55.0, 10.0, hud.ammo[0], hud.ammo_max[0], flash(0));
        p.item(GRID2, AMMO_LOWER_BACKGROUND, WHITE);
        p.ammo(&AMMO_TIC_X[..4], 67.0, 10.0, hud.ammo[1], hud.ammo_max[1], flash(1));
    }

    if let Some(damage) = &hud.damage {
        p.damage(OWN_DAMAGE, damage, coef);
        if let Some(target) = &hud.target {
            p.damage(ENEMY_DAMAGE, target, coef);
        }
        return false;
    }
    true
}

/// CG_BracketEntity's eight white-shader segments and ten dotted lead samples.
/// Input points are late-latched framebuffer pixels.
pub(crate) fn build_bracket(out: &mut Vec<UiVertex>, ui: &UiSnapshot, bracket: &crate::ui::VehicleBracket,
    current: [f32; 2], lead: Option<[f32; 2]>, width: u32, height: u32) {
    let sx = width.max(1) as f32 / 640.0;
    let sy = height.max(1) as f32 / 480.0;
    let coef = crate::lagometer::width_ratio_coef(width, height);
    let [x, y] = [current[0] / sx, current[1] / sy];
    let size = bracket.size;
    let len = (size * 0.1).max(0.5);
    let mut p = Painter { out, ui, width, height };
    let (left, top) = (x - size * 0.5 * coef, y - size * 0.5);
    for right in [false, true] {
        for bottom in [false, true] {
            let hx = left + if right { (size - len) * coef } else { 0.0 };
            let hy = top + if bottom { size - 1.0 } else { 0.0 };
            p.white(hx, hy, len * coef, 1.0, bracket.color);
            let vx = left + if right { (size - 1.0) * coef } else { 0.0 };
            let vy = top + if bottom { size - len } else { 0.0 };
            p.white(vx, vy, coef, len, bracket.color);
        }
    }
    if let Some([lx, ly]) = lead {
        let (lx, ly) = (lx / sx, ly / sy);
        for i in 0..10 {
            let t = i as f32 / 10.0;
            p.white(x + (lx - x) * t - 0.5, y + (ly - y) * t - 0.5, coef, 1.0, [1.0, 0.0, 0.0, 0.5]);
        }
        p.pic("gfx/menus/radar/lead", lx - 8.0 * coef, ly - 8.0, 16.0 * coef, 16.0, CT_RED);
    }
}
