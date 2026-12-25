//! Aurora layer settings (`r_aurora*`).

/// The look, in `r_auroraStyle` order.
pub const STYLES: [&str; 3] = ["Curtains", "Nimitz", "Arc"];
/// `r_auroraPalette` order. The first keeps the style's own colours, the last uses [`Look::low`] and [`Look::high`].
pub const PALETTES: [&str; 6] = ["Natural", "Green to purple", "Red", "Blue", "Pink", "Custom"];
/// Lower and upper colour (sRGB) of the palettes between the first and the last.
const PALETTE_COLORS: [[[u8; 3]; 2]; 4] = [
    [[60, 255, 130], [170, 60, 255]],
    [[255, 70, 50], [200, 20, 90]],
    [[60, 190, 255], [60, 70, 255]],
    [[255, 90, 190], [130, 70, 255]],
];

/// The settings each style keeps for itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub brightness: f32,
    /// 0 is frozen, 1 the authored pace.
    pub speed: f32,
    /// 0-based index into [`PALETTES`].
    pub palette: u8,
    /// Custom colours (sRGB) at the lower edge and at the top.
    pub low: [u8; 3],
    pub high: [u8; 3],
    pub saturation: f32,
    /// Sine of the elevation at which the layer reaches full strength.
    pub horizon: f32,
    /// Vertical extent of the rays, 1 as authored.
    pub height: f32,
    /// Degrees the whole layer is turned about the zenith.
    pub direction: f32,
}

impl Look {
    pub const DEFAULT: Self = Self {
        brightness: 1.0, speed: 1.0, palette: 0, low: PALETTE_COLORS[0][0], high: PALETTE_COLORS[0][1],
        saturation: 1.0, horizon: 0.1, height: 1.0, direction: 0.0,
    };

    /// Lower and upper colour in linear light; `None` keeps the style's own.
    pub fn colors(&self) -> Option<[[f32; 3]; 2]> {
        let colors = match usize::from(self.palette) {
            0 => return None,
            preset if preset <= PALETTE_COLORS.len() => PALETTE_COLORS[preset - 1],
            _ => [self.low, self.high],
        };
        Some(colors.map(|rgb| rgb.map(|c| (f32::from(c) / 255.0).powf(2.2))))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// 0 off, 1 while the sky is dark, 2 always.
    pub mode: u8,
    /// 1-based index into [`STYLES`].
    pub style: u8,
    /// In [`STYLES`] order.
    pub looks: [Look; 3],
    /// Curtains only: calm 0 .. storm 1.
    pub activity: f32,
    /// Curtains only: a few ribbons 0 .. a full sky 1.
    pub amount: f32,
    /// Curtains only: soft glow 0 .. crisp streaks 1.
    pub sharpness: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { mode: 0, style: 1, looks: [Look::DEFAULT; 3], activity: 0.5, amount: 0.5, sharpness: 0.5 }
    }
}

impl Settings {
    pub const MAX_BRIGHTNESS: f32 = 4.0;
    pub const MAX_SPEED: f32 = 5.0;
    pub const MAX_SATURATION: f32 = 2.0;
    pub const MAX_HORIZON: f32 = 0.8;
    pub const HEIGHT: [f32; 2] = [0.25, 3.0];

    fn style_index(&self) -> usize {
        usize::from(self.style.clamp(1, STYLES.len() as u8)) - 1
    }

    /// The look of the selected style.
    pub fn look(&self) -> &Look {
        &self.looks[self.style_index()]
    }

    pub fn sanitize(mut self) -> Self {
        let d = Self::default();
        let limit = |v: f32, fallback: f32, min: f32, max: f32| if v.is_finite() { v.clamp(min, max) } else { fallback };
        self.mode = self.mode.min(2);
        self.style = self.style.clamp(1, STYLES.len() as u8);
        self.activity = limit(self.activity, d.activity, 0.0, 1.0);
        self.amount = limit(self.amount, d.amount, 0.0, 1.0);
        self.sharpness = limit(self.sharpness, d.sharpness, 0.0, 1.0);
        let d = Look::DEFAULT;
        for look in &mut self.looks {
            look.brightness = limit(look.brightness, d.brightness, 0.0, Self::MAX_BRIGHTNESS);
            look.speed = limit(look.speed, d.speed, 0.0, Self::MAX_SPEED);
            look.palette = look.palette.min(PALETTES.len() as u8 - 1);
            look.saturation = limit(look.saturation, d.saturation, 0.0, Self::MAX_SATURATION);
            look.horizon = limit(look.horizon, d.horizon, 0.0, Self::MAX_HORIZON);
            look.height = limit(look.height, d.height, Self::HEIGHT[0], Self::HEIGHT[1]);
            look.direction = limit(look.direction, d.direction, 0.0, 360.0);
        }
        self
    }

    /// The text of one `r_aurora*` cvar; a per-style one lists its value for every style.
    pub fn text(&self, name: &str) -> String {
        let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
        let each = |value: &dyn Fn(&Look) -> String| self.looks.each_ref().map(value).join(" ");
        match name.to_ascii_lowercase().as_str() {
            "r_aurora" => self.mode.to_string(),
            "r_aurorastyle" => self.style.to_string(),
            "r_auroraactivity" => self.activity.to_string(),
            "r_auroraamount" => self.amount.to_string(),
            "r_aurorasharpness" => self.sharpness.to_string(),
            "r_aurorabrightness" => each(&|l| l.brightness.to_string()),
            "r_auroraspeed" => each(&|l| l.speed.to_string()),
            "r_aurorapalette" => each(&|l| l.palette.to_string()),
            "r_auroralowcolor" => each(&|l| hex(l.low)),
            "r_aurorahighcolor" => each(&|l| hex(l.high)),
            "r_aurorasaturation" => each(&|l| l.saturation.to_string()),
            "r_aurorahorizon" => each(&|l| l.horizon.to_string()),
            "r_auroraheight" => each(&|l| l.height.to_string()),
            "r_auroradirection" => each(&|l| l.direction.to_string()),
            _ => String::new(),
        }
    }

    /// Sets one `r_aurora*` cvar. A per-style one takes three values, or one for the selected style.
    pub fn set_text(&mut self, name: &str, value: &str) -> Result<(), String> {
        let number = |text: &str| text.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{name} expects a number"));
        let color = |text: &str| {
            let text = text.trim_start_matches('#');
            u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)
                .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
                .ok_or_else(|| format!("{name} expects a colour as rrggbb"))
        };
        let mut next = *self;
        let key = name.to_ascii_lowercase();
        match key.as_str() {
            "r_aurora" => next.mode = number(value.trim())? as u8,
            "r_aurorastyle" => next.style = number(value.trim())? as u8,
            "r_auroraactivity" => next.activity = number(value.trim())?,
            "r_auroraamount" => next.amount = number(value.trim())?,
            "r_aurorasharpness" => next.sharpness = number(value.trim())?,
            _ => {
                let parts: Vec<&str> = value.split_whitespace().collect();
                let first = match parts.len() {
                    1 => next.style_index(),
                    3 => 0,
                    _ => return Err(format!("{name} expects one value for the selected style, or three (curtains nimitz arc)")),
                };
                for (look, part) in next.looks[first..].iter_mut().zip(parts) {
                    match key.as_str() {
                        "r_aurorabrightness" => look.brightness = number(part)?,
                        "r_auroraspeed" => look.speed = number(part)?,
                        "r_aurorapalette" => look.palette = number(part)? as u8,
                        "r_auroralowcolor" => look.low = color(part)?,
                        "r_aurorahighcolor" => look.high = color(part)?,
                        "r_aurorasaturation" => look.saturation = number(part)?,
                        "r_aurorahorizon" => look.horizon = number(part)?,
                        "r_auroraheight" => look.height = number(part)?,
                        "r_auroradirection" => look.direction = number(part)?,
                        _ => return Err(format!("{name} is not an aurora setting")),
                    }
                }
            }
        }
        *self = next.sanitize();
        Ok(())
    }
}
