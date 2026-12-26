use super::ScreenshotFormat;
use plan::{CapturePlan,PlanInputs};
#[path = "photo_plan.rs"]
pub mod plan;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PhotoProjection { Equirectangular, Cross, Faces, Planet, Tunnel, Cylindrical, Fisheye }
impl PhotoProjection {
    pub const ALL: [Self; 7] = [Self::Equirectangular, Self::Cross, Self::Faces, Self::Planet, Self::Tunnel, Self::Cylindrical, Self::Fisheye];
    pub fn name(self) -> &'static str { match self {
        Self::Equirectangular => "equirectangular", Self::Cross => "cross", Self::Faces => "cubemap", Self::Planet => "planet", Self::Tunnel => "tunnel", Self::Cylindrical => "cylindrical", Self::Fisheye => "fisheye",
    }}
    pub fn label(self) -> &'static str { match self {
        Self::Equirectangular => "Equirectangular", Self::Cross => "Cubemap cross", Self::Faces => "Cubemap faces", Self::Planet => "Little planet", Self::Tunnel => "Inverted planet", Self::Cylindrical => "Cylindrical", Self::Fisheye => "Dual fisheye",
    }}
    pub fn parse(value: &str) -> Option<Self> { Self::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(value)) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhotoOptions {
    pub panorama: bool,
    pub projection: PhotoProjection,
    pub width: u32,
    pub panorama_width: u32,
    pub format: ScreenshotFormat,
    pub supersample: u32,
    pub max_msaa: bool,
    pub hide_ui: bool,
    pub hide_weapon: bool,
    pub hide_player: bool,
    /// Write server, player names and scoreboard into screenshot XMP
    /// (all screenshot paths, including `/screenshot`).
    pub embed_game_metadata: bool,
}
impl Default for PhotoOptions {
    fn default() -> Self { Self { panorama: false, projection: PhotoProjection::Equirectangular, width: 0, panorama_width: 8192, format: ScreenshotFormat::Png, supersample: 1, max_msaa: true, hide_ui: true, hide_weapon: true, hide_player: false, embed_game_metadata: true } }
}
impl PhotoOptions {
    pub const WIDTHS: [u32; 5] = [2048,4096,8192,12288,16384];
    /// libjpeg's JPEG_MAX_DIMENSION; every JPEG path uses this limit so the
    /// files open in libjpeg-based viewers and tools.
    pub const JPEG_MAX_DIMENSION: u32 = 65500;
    pub const MAX_JPEG_PANORAMA_WIDTH: u32 = Self::JPEG_MAX_DIMENSION;
    pub const EQUIRECT_WIDTHS: [u32; 10] = [2048,4096,8192,12288,16384,32768,65500,65536,100000,131072];
    pub fn valid_panorama_width(projection: PhotoProjection, width: u32) -> bool {
        if projection == PhotoProjection::Equirectangular { (2048..=131072).contains(&width) && width % 2 == 0 }
        else { Self::WIDTHS.contains(&width) }
    }
    /// Menu estimate of the automatic capture plan (nominal GPU limits).
    /// The worker re-plans from the device's limits and free VRAM.
    pub fn estimated_plan(self) -> Option<Result<CapturePlan, String>> {
        self.panorama.then(|| plan::plan(self, PlanInputs::nominal(self)))
    }
    pub fn parse_format(value: &str) -> Option<ScreenshotFormat> { match value.to_ascii_lowercase().as_str() { "png" => Some(ScreenshotFormat::Png), "jpg" | "jpeg" => Some(ScreenshotFormat::Jpeg), _ => None } }
    pub fn archive(self) -> String { format!("{},{},{},{},{},{},{},{},{},{},{}", self.panorama as u8, self.projection.name(), self.width, self.panorama_width, if self.format == ScreenshotFormat::Png {"png"} else {"jpg"}, self.supersample, self.hide_ui as u8, self.hide_weapon as u8, self.hide_player as u8, self.max_msaa as u8, self.embed_game_metadata as u8) }
    pub fn parse(value: &str) -> Option<Self> {
        let fields = value.split(',').collect::<Vec<_>>();
        // Shorter archives predate trailing fields; missing ones default on.
        let (legacy, max_msaa, embed) = match fields.as_slice() {
            [_, _, _, _, _, _, _, _, _] => (fields.as_slice(), "1", "1"),
            [_, _, _, _, _, _, _, _, _, msaa] => (&fields[..9], *msaa, "1"),
            [_, _, _, _, _, _, _, _, _, msaa, embed] => (&fields[..9], *msaa, *embed),
            _ => return None,
        };
        let [mode, projection, width, pano, format, sample, ui, weapon, player] = legacy else { return None; };
        let boolean = |v: &str| match v { "0" => Some(false), "1" => Some(true), _ => None };
        let width = width.parse::<u32>().ok()?;
        let panorama_width = pano.parse::<u32>().ok()?;
        let supersample = sample.parse::<u32>().ok()?;
        if (width != 0 && !Self::WIDTHS.contains(&width)) || !Self::valid_panorama_width(PhotoProjection::parse(projection)?, panorama_width) || ![1,2,4].contains(&supersample) { return None; }
        Some(Self { panorama: boolean(mode)?, projection: PhotoProjection::parse(projection)?, width, panorama_width, format: Self::parse_format(format)?, supersample, max_msaa: boolean(max_msaa)?, hide_ui: boolean(ui)?, hide_weapon: boolean(weapon)?, hide_player: boolean(player)?, embed_game_metadata: boolean(embed)? })
    }
    pub fn render_size(self, display: [u32;2]) -> Option<[u32;2]> {
        let base = if self.panorama {
            [if self.projection == PhotoProjection::Equirectangular {
                (f64::from(self.panorama_width) / std::f64::consts::PI).ceil() as u32
            } else { self.panorama_width / 4 }; 2]
        } else {
            self.output_size(display)
        };
        Some([base[0].checked_mul(self.supersample)?, base[1].checked_mul(self.supersample)?])
    }
    pub fn output_size(self, display: [u32;2]) -> [u32;2] {
        if !self.panorama {
            if self.width == 0 { return display; }
            return [self.width, ((u64::from(self.width)*u64::from(display[1])+u64::from(display[0])/2)/u64::from(display[0].max(1))).clamp(1,u64::from(u32::MAX)) as u32];
        }
        let w = self.panorama_width;
        match self.projection {
            PhotoProjection::Cross => [w, w*3/4], PhotoProjection::Faces => [w/4,w/4],
            PhotoProjection::Planet | PhotoProjection::Tunnel => [w,w],
            PhotoProjection::Cylindrical => [w, (w as f32 / std::f32::consts::PI).round() as u32],
            _ => [w,w/2],
        }
    }
}
