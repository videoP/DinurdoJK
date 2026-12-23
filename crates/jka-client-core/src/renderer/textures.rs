//! Textures.
use crate::renderer::{
    ui, AssetSearchPath, BlendFactor, Instant, Path, TextureData, TextureFilter,
};
use wgpu::util::DeviceExt;

/// Fluid Ninja clump mesh and images (`r_grassStyle 3` and 1). Lookup tables (the
/// displacement mask and the solver inputs) keep one mip.
pub(in crate::renderer) fn load_ninja_clump_media(
    device: &wgpu::Device, queue: &wgpu::Queue, base: &Path, game: Option<&Path>, source: &jka_ninja::GrassClumpAssets,
) -> Result<crate::grass::ClumpMedia, String> {
    let mut assets = AssetSearchPath::open_game(base, game).map_err(|error| error.to_string())?;
    let mesh = assets.read(source.mesh, 16 * 1024 * 1024).map_err(|error| error.to_string())?
        .ok_or_else(|| format!("required mesh missing: {} (update dinurdo-assets.pk4)", source.mesh))?.bytes.to_vec();
    let mut load = |spec: &jka_ninja::GrassImage, mipmaps| {
        let asset = assets.read(spec.qpath, 16 * 1024 * 1024).map_err(|error| error.to_string())?
            .ok_or_else(|| format!("required texture missing: {}", spec.qpath))?;
        let data = crate::materials::decode_texture_data_with_color_space(spec.qpath, &asset.bytes, true, mipmaps, spec.srgb)?;
        if [data.width, data.height] != spec.size {
            return Err(format!("{} has unexpected dimensions {}x{}", spec.qpath, data.width, data.height));
        }
        Ok::<_, String>(data)
    };
    let view = |data: &TextureData| upload_texture(device, queue, data).view.clone();
    let [albedo, normal, mask, noise, wind] = &source.material;
    let [painter, density, amplitude] = &source.simulation;
    Ok(crate::grass::ClumpMedia {
        mesh,
        material: [view(&load(albedo, true)?), view(&load(normal, true)?), view(&load(mask, false)?), view(&load(noise, true)?), view(&load(wind, true)?)],
        debris: view(&load(&source.debris, true)?),
        simulation: [view(&load(painter, false)?), view(&load(density, false)?), view(&load(amplitude, false)?)],
    })
}

/// The bonfire's images for flames over burning grass (`r_grassBurning`).
pub(in crate::renderer) fn load_grass_fire_media(
    device: &wgpu::Device, queue: &wgpu::Queue, base: &Path, game: Option<&Path>,
) -> Result<crate::grass::fire::FireMedia, String> {
    let mut assets = AssetSearchPath::open_game(base, game).map_err(|error| error.to_string())?;
    let mut view = |spec| decode_ninja_fluid_image(&mut assets, spec)
        .map(|image| upload_texture(device, queue, &image).view.clone());
    let images = jka_ninja::flame_input_images(jka_ninja::FlamePreset::Bonfire);
    let mut simulation = [const { None }; jka_ninja::FLAME_SIM_IMAGES];
    for (slot, spec) in simulation.iter_mut().zip(images.simulation) { *slot = spec.map(&mut view).transpose()?; }
    let detail = view(images.detail.ok_or("the bonfire has no detail texture")?)?;
    Ok(crate::grass::fire::FireMedia { simulation, detail })
}

/// Required fluid-simulation input. Preserve the input size, color-space and
/// mip contract and fail before allocating the GPU material on a bad asset.
pub(in crate::renderer) fn decode_ninja_fluid_image(
    search: &mut AssetSearchPath,
    spec: jka_ninja::FlameImage,
) -> Result<TextureData, String> {
    let asset = search
        .read(spec.qpath, 16 * 1024 * 1024)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("required local texture missing: {}", spec.qpath))?;
    let image = crate::materials::decode_texture_data_with_color_space(
        spec.qpath,
        &asset.bytes,
        false,
        spec.mipmaps,
        spec.srgb,
    )?;
    if [image.width, image.height] != spec.size {
        return Err(format!(
            "{} is {}x{}, expected {}x{}",
            spec.qpath, image.width, image.height, spec.size[0], spec.size[1]
        ));
    }
    Ok(image)
}

#[derive(Clone)]
pub(in crate::renderer) struct GpuImage(pub(in crate::renderer) std::sync::Arc<GpuImageInner>);

pub(in crate::renderer) struct GpuImageInner {
    pub(in crate::renderer) _texture: wgpu::Texture,
    pub(in crate::renderer) view: wgpu::TextureView,
    pub(in crate::renderer) _pixels: Option<super::image_cache::Pixels>,
    shared: bool,
    /// Non-sRGB view format this allocation registered, if any.
    pub(in crate::renderer) encoded_format: Option<wgpu::TextureFormat>,
    encoded_view: std::sync::OnceLock<wgpu::TextureView>,
}
impl GpuImageInner {
    pub(in crate::renderer) fn new(
        texture: wgpu::Texture, view: wgpu::TextureView,
        pixels: Option<super::image_cache::Pixels>,
        shared: bool,
        encoded_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        Self { _texture: texture, view, _pixels: pixels, shared, encoded_format, encoded_view: Default::default() }
    }
    /// Samples the stored 8-bit values without sRGB decoding: the texel vanilla
    /// modulates in its encoded framebuffer. Same allocation, created once.
    /// Allocations without a registered raw format (already non-sRGB) use `view`.
    pub(in crate::renderer) fn encoded_view(&self) -> &wgpu::TextureView {
        let Some(format) = self.encoded_format else { return &self.view };
        self.encoded_view.get_or_init(|| self._texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("JKA encoded texel view"),
            format: Some(format),
            ..Default::default()
        }))
    }
}
/// Raw-byte view format registered by sRGB uploads that legacy stages may sample.
pub(in crate::renderer) fn encoded_view_format(format: wgpu::TextureFormat) -> Option<wgpu::TextureFormat> {
    match format {
        wgpu::TextureFormat::Rgba8UnormSrgb
        | wgpu::TextureFormat::Bc1RgbaUnormSrgb
        | wgpu::TextureFormat::Bc3RgbaUnormSrgb => Some(format.remove_srgb_suffix()),
        _ => None,
    }
}
impl std::ops::Deref for GpuImage {
    type Target = GpuImageInner;
    fn deref(&self) -> &Self::Target { &self.0 }
}
impl GpuImage {
    pub(in crate::renderer) fn new(texture: wgpu::Texture, view: wgpu::TextureView) -> Self {
        Self(std::sync::Arc::new(GpuImageInner::new(texture, view, None, false, None)))
    }
    /// For allocations created with `encoded_view_format` in `view_formats`.
    pub(in crate::renderer) fn new_encodable(texture: wgpu::Texture, view: wgpu::TextureView) -> Self {
        let format = encoded_view_format(texture.format());
        Self(std::sync::Arc::new(GpuImageInner::new(texture, view, None, false, format)))
    }
    pub(in crate::renderer) fn is_shared(&self) -> bool { self.shared }
    pub(in crate::renderer) fn detach_for_write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if !self.is_shared() { return false; }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Private mutable asset copy"), size: self._texture.size(),
            mip_level_count: self._texture.mip_level_count(), sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: self._texture.format(),
            usage: self._texture.usage(), view_formats: self.encoded_format.as_slice(),
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        for mip in 0..self._texture.mip_level_count() {
            let mut from = self._texture.as_image_copy(); from.mip_level = mip;
            let mut to = texture.as_image_copy(); to.mip_level = mip;
            encoder.copy_texture_to_texture(from, to, wgpu::Extent3d {
                width: (texture.width() >> mip).max(1), height: (texture.height() >> mip).max(1), depth_or_array_layers: 1,
            });
        }
        queue.submit(Some(encoder.finish()));
        let view = texture.create_view(&Default::default());
        let encoded_format = self.encoded_format;
        *self = Self(std::sync::Arc::new(GpuImageInner::new(texture, view, None, false, encoded_format)));
        true
    }
}

pub(in crate::renderer) fn upload_cached_texture(cache: &super::image_cache::DeviceImages, data: &TextureData) -> GpuImage {
    upload_cached_texture_picmip(cache, data, 0)
}

pub(in crate::renderer) fn upload_cached_texture_picmip(
    cache: &super::image_cache::DeviceImages, data: &TextureData, picmip: u32,
) -> GpuImage {
    use super::image_cache::{get_or_upload, ImageSpec, Pixels};
    let (width, height, mips, offset) = if data.rgba16f.is_some() { (data.width, data.height, data.mip_level_count, 0) }
        else { mip_upload_window(data, picmip, 4) };
    let (format, pixels) = match &data.rgba16f {
        Some(p) => (wgpu::TextureFormat::Rgba16Float, Pixels::U16(p.interned())),
        None => (if data.srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm }, Pixels::U8(data.rgba.interned(), offset)),
    };
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST
        | if data.srgb && data.rgba16f.is_none() { wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() };
    get_or_upload(cache, ImageSpec {width, height, mips, format, usage}, pixels,
        |device, queue| upload_texture_picmip(device, queue, data, picmip))
}

pub(in crate::renderer) fn create_texture_sampler(
    device: &wgpu::Device,
    clamp: bool,

    filter: TextureFilter,
) -> wgpu::Sampler {
    let address = if clamp {
        wgpu::AddressMode::ClampToEdge
    } else {
        wgpu::AddressMode::Repeat
    };
    let (mag_filter, min_filter, mipmap_filter, lod_max_clamp) = match filter {
        TextureFilter::Nearest => (
            wgpu::FilterMode::Nearest,
            wgpu::FilterMode::Nearest,
            wgpu::MipmapFilterMode::Nearest,
            0.0,
        ),
        TextureFilter::Bilinear => (
            wgpu::FilterMode::Linear,
            wgpu::FilterMode::Linear,
            wgpu::MipmapFilterMode::Nearest,
            32.0,
        ),
        TextureFilter::Trilinear
        | TextureFilter::Anisotropic2x
        | TextureFilter::Anisotropic4x
        | TextureFilter::Anisotropic8x
        | TextureFilter::Anisotropic16x => (
            wgpu::FilterMode::Linear,
            wgpu::FilterMode::Linear,
            wgpu::MipmapFilterMode::Linear,
            32.0,
        ),
    };
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(filter.label()),
        address_mode_u: address,
        address_mode_v: address,
        address_mode_w: address,
        mag_filter,
        min_filter,
        mipmap_filter,
        lod_min_clamp: 0.0,
        lod_max_clamp,
        anisotropy_clamp: filter.anisotropy_clamp(),
        ..Default::default()
    })
}

pub(in crate::renderer) fn normalize_ui_font(mut data: TextureData) -> TextureData {
    // JKA charset atlases are coverage textures. Some repacks preserve coverage in
    // alpha while others flatten it into grayscale; normalize both cases to
    // white RGB + alpha coverage once at load.
    let alpha_has_transparency = data.rgba.chunks_exact(4).any(|p| p[3] < 250);
    for pixel in data.rgba.chunks_exact_mut(4) {
        let coverage = if alpha_has_transparency {
            pixel[3]
        } else {
            pixel[0].max(pixel[1]).max(pixel[2])
        };
        pixel[0] = 255;
        pixel[1] = 255;
        pixel[2] = 255;
        pixel[3] = coverage;
    }
    data.srgb = false;
    data
}

pub(in crate::renderer) fn try_load_ui_font_asset(
    assets: &mut AssetSearchPath,
    path: &str,
) -> Option<TextureData> {
    let stem = path
        .rsplit_once('.')
        .filter(|(_, ext)| ["tga", "jpg", "jpeg", "png"].contains(ext))
        .map(|(stem, _)| stem)
        .unwrap_or(path);
    let mut candidates = vec![path.to_owned()];
    for ext in ["tga", "jpg", "png"] {
        let candidate = format!("{stem}.{ext}");
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    for name in candidates {
        let asset = match assets.read(&name, 8 * 1024 * 1024) {
            Ok(Some(asset)) => asset,
            Ok(None) => continue,
            Err(error) => {
                eprintln!("UI font {name}: {error}");
                continue;
            }
        };
        match crate::materials::decode_texture_data(&name, &asset.bytes, true, false) {
            Ok(data) => {
                let data = normalize_ui_font(data);
                if crate::logging::renderer_verbose_enabled(3) {
                    crate::logging::write_line_with_path(
                        crate::logging::Level::Info,
                        format_args!(
                            "UI font: {}x{} {} from {}",
                            data.width,
                            data.height,
                            name,
                            asset.source.display()
                        ),
                        asset.source.clone(),
                    );
                }
                return Some(data);
            }
            Err(error) => eprintln!("UI font {name}: {error}"),
        }
    }
    None
}

pub(in crate::renderer) fn try_load_texture_asset_from_search_path(
    assets: &mut AssetSearchPath,
    path: &str,
    clamp: bool,
    mipmaps: bool,
    srgb: bool,
    log_prefix: &str,
) -> Option<TextureData> {
    let stem = path
        .rsplit_once('.')
        .filter(|(_, ext)| ["tga", "jpg", "jpeg", "png"].contains(ext))
        .map(|(stem, _)| stem)
        .unwrap_or(path);
    let mut candidates = vec![path.to_owned()];
    for ext in ["png", "tga", "jpg"] {
        let candidate = format!("{stem}.{ext}");
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    for name in candidates {
        let asset = match assets.read(&name, 16 * 1024 * 1024) {
            Ok(Some(asset)) => asset,
            Ok(None) => continue,
            Err(error) => {
                eprintln!("{log_prefix} {name}: {error}");
                continue;
            }
        };
        match crate::materials::decode_texture_data_with_color_space(
            &name,
            &asset.bytes,
            clamp,
            mipmaps,
            srgb,
        ) {
            Ok(data) => {
                if crate::logging::renderer_verbose_enabled(3) {
                    crate::logging::write_line_with_path(
                        crate::logging::Level::Info,
                        format_args!(
                            "{log_prefix}: {}x{} {} from {}",
                            data.width,
                            data.height,
                            name,
                            asset.source.display()
                        ),
                        asset.source.clone(),
                    );
                }
                return Some(data);
            }
            Err(error) => eprintln!("{log_prefix} {name}: {error}"),
        }
    }
    None
}

pub(in crate::renderer) fn try_load_texture_asset(
    base: &Path,
    game: Option<&Path>,
    path: &str,
    clamp: bool,
    mipmaps: bool,
    srgb: bool,
    log_prefix: &str,
) -> Option<TextureData> {
    let mut assets = match AssetSearchPath::open_game(base, game) {
        Ok(assets) => assets,
        Err(error) => {
            eprintln!("{log_prefix} asset search: {error}");
            return None;
        }
    };
    try_load_texture_asset_from_search_path(&mut assets, path, clamp, mipmaps, srgb, log_prefix)
}

/// Runs one startup step and logs it when it is slow enough to matter. Used for
/// pipeline compiles, which run on worker threads where the per-phase marks in
/// `Renderer::new` cannot see them.
pub(in crate::renderer) fn timed_init_step<T>(name: &str, step: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let value = step();
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    if ms >= 4.0 {
        rverbose!(1, "[RENDER INIT] {name} {ms:.1} ms");
    }
    value
}

/// `Device::create_shader_module` that logs modules slow enough to matter at
/// startup (naga parse + validation of large WGSL), so the "[RENDER INIT]" lines
/// show which module to split, trim or build off-thread.
pub(in crate::renderer) fn create_shader_module_timed(
    device: &wgpu::Device,
    descriptor: wgpu::ShaderModuleDescriptor<'_>,
) -> wgpu::ShaderModule {
    let label = descriptor.label.unwrap_or("unlabeled").to_owned();
    let started = Instant::now();
    let module = device.create_shader_module(descriptor);
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    if ms >= 4.0 {
        rverbose!(1, "[RENDER INIT] shader module '{label}' {ms:.1} ms");
    }
    module
}

/// Packs the 27 `gfx/hud/keys/*` images `DF_DrawMovementKeys` draws into one
/// `ui::KEY_ATLAS_COLUMNS`-wide atlas, in `ui::MOVEMENT_KEY_ART` order. They come
/// from `japro-assets.pk3`, which is required in base, so the normal asset
/// search path finds them for every mod. A missing image leaves its cell
/// transparent.
pub(in crate::renderer) fn load_ui_key_atlas(base: &Path, game: Option<&Path>) -> TextureData {
    let cell = ui::KEY_ART_SIZE;
    let columns = ui::KEY_ATLAS_COLUMNS;
    let rows = (ui::MOVEMENT_KEY_ART.len() as u32).div_ceil(columns);
    let (width, height) = (columns * cell, rows * cell);
    let mut rgba = vec![0u8; (width * height * 4) as usize];

    let mut missing = 0usize;
    match AssetSearchPath::open_game(base, game) {
        Ok(mut assets) => {
            for (index, name) in ui::MOVEMENT_KEY_ART.iter().enumerate() {
                let path = format!("gfx/hud/keys/{name}");
                let Some(image) = try_load_texture_asset_from_search_path(
                    &mut assets,
                    &path,
                    true,
                    false,
                    true,
                    "UI movement key",
                ) else {
                    missing += 1;
                    continue;
                };
                // jaPRO/TaystJK packs have shipped this art at different source
                // resolutions.  CG_DrawPic scales it anyway, so requiring an
                // exact 128x128 source made the whole overlay silently transparent.
                let (source_w, source_h) = (image.width, image.height);
                let Some(source) = image::RgbaImage::from_raw(source_w, source_h, image.rgba.into_vec())
                else {
                    eprintln!("UI movement key {path}: unexpected pixel format");
                    missing += 1;
                    continue;
                };
                let cell_image = if source_w == cell && source_h == cell {
                    source
                } else {
                    image::imageops::resize(
                        &source,
                        cell,
                        cell,
                        image::imageops::FilterType::Triangle,
                    )
                };
                let pixels = cell_image.as_raw();
                let row_bytes = (cell * 4) as usize;
                let (column, row) = (index as u32 % columns, index as u32 / columns);
                for y in 0..cell {
                    let src = y as usize * row_bytes;
                    let dst = (((row * cell + y) * width + column * cell) * 4) as usize;
                    rgba[dst..dst + row_bytes].copy_from_slice(&pixels[src..src + row_bytes]);
                }
            }
        }
        Err(error) => {
            eprintln!("UI movement keys asset search: {error}");
            missing = ui::MOVEMENT_KEY_ART.len();
        }
    }
    if missing > 0 {
        eprintln!("UI movement keys: {missing} gfx/hud/keys image(s) not found (japro-assets.pk3 belongs in base)");
    }
    TextureData {
        label: "JKA UI movement key atlas".into(),
        source: None,
        width,
        height,
        rgba: (rgba).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    }
}

pub(in crate::renderer) fn rgb565(rgb: [u8; 3]) -> u16 {
    (u16::from(rgb[0] >> 3) << 11) | (u16::from(rgb[1] >> 2) << 5) | u16::from(rgb[2] >> 3)
}

pub(in crate::renderer) fn rgb565_expand(value: u16) -> [u8; 3] {
    let r = ((value >> 11) & 31) as u8;
    let g = ((value >> 5) & 63) as u8;
    let b = (value & 31) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

pub(in crate::renderer) fn encode_bc3_block(pixels: &[[u8; 4]; 16], output: &mut Vec<u8>) {
    encode_bc3_alpha_block(pixels, output);
    encode_bc3_data_color_block(pixels, output);
}

/// DXT5/BC3 alpha block (8 bytes).
pub(in crate::renderer) fn encode_bc3_alpha_block(pixels: &[[u8; 4]; 16], output: &mut Vec<u8>) {
    let alpha_max = pixels.iter().map(|p| p[3]).max().unwrap_or(255);
    let alpha_min = pixels.iter().map(|p| p[3]).min().unwrap_or(0);
    output.push(alpha_max);
    output.push(alpha_min);
    let mut alpha_palette = [0u8; 8];
    alpha_palette[0] = alpha_max;
    alpha_palette[1] = alpha_min;
    if alpha_max > alpha_min {
        for i in 1..=6usize {
            alpha_palette[i + 1] =
                (((7 - i) as u16 * u16::from(alpha_max) + i as u16 * u16::from(alpha_min) + 3) / 7)
                    as u8;
        }
    } else {
        for i in 1..=4usize {
            alpha_palette[i + 1] =
                (((5 - i) as u16 * u16::from(alpha_max) + i as u16 * u16::from(alpha_min) + 2) / 5)
                    as u8;
        }
        alpha_palette[6] = 0;
        alpha_palette[7] = 255;
    }
    let mut alpha_bits = 0u64;
    for (i, pixel) in pixels.iter().enumerate() {
        let mut best = 0usize;
        let mut best_error = u16::MAX;
        for (candidate, value) in alpha_palette.iter().enumerate() {
            let error = (i16::from(pixel[3]) - i16::from(*value)).unsigned_abs();
            if error < best_error {
                best_error = error;
                best = candidate;
            }
        }
        alpha_bits |= (best as u64) << (3 * i);
    }
    for byte in 0..6 {
        output.push(((alpha_bits >> (8 * byte)) & 0xff) as u8);
    }
}

fn encode_bc3_data_color_block(pixels: &[[u8; 4]; 16], output: &mut Vec<u8>) {
    // BC3's RGB block always uses the four-colour BC1 interpolation mode.
    // Companion maps are data, not photographs, so preserve the full per-channel
    // range rather than choosing endpoints only from luminance extrema.
    let mut minimum = [255u8; 3];
    let mut maximum = [0u8; 3];
    for pixel in pixels {
        for channel in 0..3 {
            minimum[channel] = minimum[channel].min(pixel[channel]);
            maximum[channel] = maximum[channel].max(pixel[channel]);
        }
    }
    let mut color0 = rgb565(maximum);
    let mut color1 = rgb565(minimum);
    if color0 < color1 {
        std::mem::swap(&mut color0, &mut color1);
    }
    output.extend_from_slice(&color0.to_le_bytes());
    output.extend_from_slice(&color1.to_le_bytes());
    let c0 = rgb565_expand(color0);
    let c1 = rgb565_expand(color1);
    let palette = [
        c0,
        c1,
        [
            ((2 * u16::from(c0[0]) + u16::from(c1[0]) + 1) / 3) as u8,
            ((2 * u16::from(c0[1]) + u16::from(c1[1]) + 1) / 3) as u8,
            ((2 * u16::from(c0[2]) + u16::from(c1[2]) + 1) / 3) as u8,
        ],
        [
            ((u16::from(c0[0]) + 2 * u16::from(c1[0]) + 1) / 3) as u8,
            ((u16::from(c0[1]) + 2 * u16::from(c1[1]) + 1) / 3) as u8,
            ((u16::from(c0[2]) + 2 * u16::from(c1[2]) + 1) / 3) as u8,
        ],
    ];
    let mut color_bits = 0u32;
    for (i, pixel) in pixels.iter().enumerate() {
        let mut best = 0usize;
        let mut best_error = u32::MAX;
        for (candidate, color) in palette.iter().enumerate() {
            let dr = i32::from(pixel[0]) - i32::from(color[0]);
            let dg = i32::from(pixel[1]) - i32::from(color[1]);
            let db = i32::from(pixel[2]) - i32::from(color[2]);
            let error = (dr * dr + dg * dg + db * db) as u32;
            if error < best_error {
                best_error = error;
                best = candidate;
            }
        }
        color_bits |= (best as u32) << (2 * i);
    }
    output.extend_from_slice(&color_bits.to_le_bytes());
}

pub(in crate::renderer) fn mip_upload_window(
    data: &TextureData,
    picmip: u32,
    bytes_per_texel: usize,
) -> (u32, u32, u32, usize) {
    let levels = data.mip_level_count.max(1);
    let skip = picmip.min(levels.saturating_sub(1));
    let mut width = data.width.max(1);
    let mut height = data.height.max(1);
    let mut offset = 0usize;
    for _ in 0..skip {
        offset = offset.saturating_add(width as usize * height as usize * bytes_per_texel);
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    (width, height, levels - skip, offset)
}

pub(in crate::renderer) fn encode_bc3_mip_chain(data: &TextureData, picmip: u32) -> Vec<u8> {
    let mut encoded = Vec::new();
    let (mut width, mut height, mip_level_count, mut source_offset) =
        mip_upload_window(data, picmip, 4);
    for _ in 0..mip_level_count {
        let source_len = width as usize * height as usize * 4;
        let source = &data.rgba[source_offset..source_offset + source_len];
        for block_y in 0..height.div_ceil(4) {
            for block_x in 0..width.div_ceil(4) {
                let mut block = [[0u8; 4]; 16];
                for py in 0..4u32 {
                    for px in 0..4u32 {
                        let x = (block_x * 4 + px).min(width - 1);
                        let y = (block_y * 4 + py).min(height - 1);
                        let src = ((y * width + x) * 4) as usize;
                        let dst = (py * 4 + px) as usize;
                        block[dst].copy_from_slice(&source[src..src + 4]);
                    }
                }
                encode_bc3_block(&block, &mut encoded);
            }
        }
        source_offset += source_len;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    encoded
}

pub(in crate::renderer) fn upload_texture_bc3_picmip(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &TextureData,
    picmip: u32,
) -> GpuImage {
    let (width, height, mip_level_count, _) = mip_upload_window(data, picmip, 4);
    let encoded = encode_bc3_mip_chain(data, picmip);
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(&format!("{} [BC3 companion]", data.label)),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bc3RgbaUnorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &encoded,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuImage::new(texture, view)
}

pub(in crate::renderer) fn upload_texture_picmip(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &TextureData,
    picmip: u32,
) -> GpuImage {
    // `r_picmip` is a map colour/material texture setting here (TaystJK's
    // default smart-picmip policy). FP16 lightmaps and other explicit renderer
    // resources continue through upload_texture without picmip.
    if data.rgba16f.is_some() {
        return upload_texture(device, queue, data);
    }
    let (width, height, mip_level_count, offset) = mip_upload_window(data, picmip, 4);
    let format = if data.srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let bytes = data.rgba.get(offset..).unwrap_or(&data.rgba);
    upload_texture_bytes(device, queue, &data.label, width, height, mip_level_count, format, bytes)
}

pub(in crate::renderer) fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &TextureData,
) -> GpuImage {
    let format = if data.rgba16f.is_some() {
        wgpu::TextureFormat::Rgba16Float
    } else if data.srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let bytes: &[u8] = data
        .rgba16f
        .as_deref()
        .map(|pixels| bytemuck::cast_slice(pixels.as_slice()))
        .unwrap_or(&data.rgba);
    upload_texture_bytes(
        device, queue, &data.label, data.width, data.height, data.mip_level_count, format, bytes,
    )
}

// Both upload entry points share the encoded-space view/usage policy.
// Keep picmip selection and FP16 byte selection in their respective callers.
fn upload_texture_bytes(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    mip_level_count: u32,
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> GpuImage {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | if format == wgpu::TextureFormat::Rgba8UnormSrgb {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            // A native encoded-space material can reinterpret the exact same RGBA
            // allocation without sRGB decoding. No second texture or upload.
            view_formats: if format == wgpu::TextureFormat::Rgba8UnormSrgb {
                &[wgpu::TextureFormat::Rgba8Unorm]
            } else { &[] },
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytes,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    GpuImage::new_encodable(texture, view)
}

pub(in crate::renderer) fn gpu_blend_factor(factor: BlendFactor) -> wgpu::BlendFactor {
    match factor {
        BlendFactor::Zero => wgpu::BlendFactor::Zero,
        BlendFactor::One => wgpu::BlendFactor::One,
        BlendFactor::SrcColor => wgpu::BlendFactor::Src,
        BlendFactor::OneMinusSrcColor => wgpu::BlendFactor::OneMinusSrc,
        BlendFactor::SrcAlpha => wgpu::BlendFactor::SrcAlpha,
        BlendFactor::OneMinusSrcAlpha => wgpu::BlendFactor::OneMinusSrcAlpha,
        BlendFactor::DstColor => wgpu::BlendFactor::Dst,
        BlendFactor::OneMinusDstColor => wgpu::BlendFactor::OneMinusDst,
        BlendFactor::DstAlpha => wgpu::BlendFactor::DstAlpha,
        BlendFactor::OneMinusDstAlpha => wgpu::BlendFactor::OneMinusDstAlpha,
        BlendFactor::SrcAlphaSaturate => wgpu::BlendFactor::SrcAlphaSaturated,
    }
}
