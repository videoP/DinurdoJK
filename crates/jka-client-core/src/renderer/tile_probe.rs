use std::sync::atomic::{AtomicU64, Ordering};
/// Probe rectangle in surface pixels: x | y << 16 | w << 32 | h << 48; 0 = off.
static PROBE_RECT: AtomicU64 = AtomicU64::new(0);
/// Surface size the rectangle is expressed in: width | height << 32.
static PROBE_SURFACE: AtomicU64 = AtomicU64::new(0);

pub fn set_probe(rect: Option<[u32; 4]>, surface: [u32; 2]) {
    match rect {
        Some([x, y, w, h]) => {
            PROBE_SURFACE.store(u64::from(surface[0]) | (u64::from(surface[1]) << 32), Ordering::Relaxed);
            let packed = u64::from(x & 0xffff) | (u64::from(y & 0xffff) << 16)
                | (u64::from(w.max(1) & 0xffff) << 32) | (u64::from(h.max(1) & 0xffff) << 48);
            PROBE_RECT.store(packed, Ordering::Relaxed);
        }
        None => PROBE_RECT.store(0, Ordering::Relaxed),
    }
}

/// The probe tile scaled to a `width` x `height` target. None outside a probe.
#[inline]
pub fn probe_rect(width: u32, height: u32) -> Option<[u32; 4]> {
    let packed = PROBE_RECT.load(Ordering::Relaxed);
    if packed == 0 {
        return None;
    }
    let surface = PROBE_SURFACE.load(Ordering::Relaxed);
    let rect = [
        (packed & 0xffff) as u32,
        ((packed >> 16) & 0xffff) as u32,
        ((packed >> 32) & 0xffff) as u32,
        (packed >> 48) as u32,
    ];
    scale_rect(rect, [(surface & 0xffff_ffff) as u32, (surface >> 32) as u32], width, height)
}

/// `rect` in `surface` pixels mapped onto a `width` x `height` target covering
/// the same screen: never empty, always inside the target.
pub fn scale_rect(rect: [u32; 4], surface: [u32; 2], width: u32, height: u32) -> Option<[u32; 4]> {
    let [x, y, w, h] = rect.map(u64::from);
    let [sw, sh] = surface.map(u64::from);
    if sw == 0 || sh == 0 || width == 0 || height == 0 {
        return None;
    }
    let (tw, th) = (u64::from(width), u64::from(height));
    let x0 = (x * tw / sw).min(tw - 1);
    let y0 = (y * th / sh).min(th - 1);
    let x1 = ((x + w) * tw).div_ceil(sw).clamp(x0 + 1, tw);
    let y1 = ((y + h) * th).div_ceil(sh).clamp(y0 + 1, th);
    Some([x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
}

/// Restrict a screen-space render pass whose attachments are `width` x `height`
/// to the probe tile. No-op outside a `gputilecost` run.
#[inline]
pub fn scissor(pass: &mut wgpu::RenderPass<'_>, width: u32, height: u32) {
    if let Some([x, y, w, h]) = probe_rect(width, height) {
        pass.set_scissor_rect(x, y, w, h);
    }
}

/// `scissor` for a pass whose attachments are exactly the probed surface size
/// (the scene color/depth and same-sized copies). The probe pauses itself
/// while the window size differs from the size it was armed at.
#[inline]
pub fn scissor_surface(pass: &mut wgpu::RenderPass<'_>) {
    let surface = PROBE_SURFACE.load(Ordering::Relaxed);
    scissor(pass, (surface & 0xffff_ffff) as u32, (surface >> 32) as u32);
}

/// For passes that set their own scissor: the intersection with the probe tile
/// (a 1x1 rect at the tile corner when they do not overlap).
pub fn constrain(own: [u32; 4], width: u32, height: u32) -> [u32; 4] {
    let Some([px, py, pw, ph]) = probe_rect(width, height) else { return own };
    let x0 = own[0].max(px);
    let y0 = own[1].max(py);
    let x1 = (own[0] + own[2]).min(px + pw);
    let y1 = (own[1] + own[3]).min(py + ph);
    if x1 <= x0 || y1 <= y0 {
        return [px, py, 1, 1];
    }
    [x0, y0, x1 - x0, y1 - y0]
}

