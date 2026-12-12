//! Device-local immutable uploads, shared by asset content rather than map.
//! Renderers sharing a device pass the same cache to their upload workers.
//! Image entries are weak, so the cache never keeps an unused GPU asset alive.
//!
//! Interned pixels are keyed by their content hash, so a cached GPU image does
//! not keep its CPU pixels alive and a later decode of the same image still
//! finds it. Only pixels modified since interning (no content hash) fall back
//! to an address key, and those are pinned so the address cannot be reused.
use super::textures::{GpuImage, GpuImageInner};
use crate::materials::SharedPixels;
use std::{collections::HashMap, sync::{Arc, Mutex, Weak}};

#[derive(Clone)]
pub(in crate::renderer) enum Pixels {
    U8(SharedPixels<u8>, usize),
    U16(SharedPixels<u16>),
}
impl Pixels {
    /// (kind, content hash or address, length, offset, keyed by content)
    fn identity(&self) -> (u8, u64, usize, usize, bool) {
        let (kind, offset) = match self { Self::U8(_, offset) => (0, *offset), Self::U16(_) => (1, 0) };
        let (content, address, len) = match self {
            Self::U8(p, _) => (p.content_key(), p.identity(), p.len()),
            Self::U16(p) => (p.content_key(), p.identity(), p.len()),
        };
        match content {
            Some((hash, len)) => (kind, hash, len, offset, true),
            None => (kind, address as u64, len, offset, false),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::renderer) struct ImageSpec {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
}
#[derive(PartialEq, Eq, Hash)]
struct Key { spec: ImageSpec, pixels: (u8, u64, usize, usize, bool) }
#[derive(Default)]
struct Entries { images: HashMap<Key, Weak<GpuImageInner>>, misses: usize }
pub(in crate::renderer) struct DeviceImages {
    pub(in crate::renderer) device: wgpu::Device,
    pub(in crate::renderer) queue: wgpu::Queue,
    entries: Mutex<Entries>,
}

impl DeviceImages {
    /// Create with the device. wgpu handle IDs can coincide across instances,
    /// so a restart must get a fresh cache even while old uploads are alive.
    pub(in crate::renderer) fn new(device: wgpu::Device, queue: wgpu::Queue) -> Arc<Self> {
        Arc::new(Self { device, queue, entries: Mutex::default() })
    }
}

pub(in crate::renderer) fn get_or_upload(
    cache: &DeviceImages,
    spec: ImageSpec,
    pixels: Pixels,
    upload: impl FnOnce(&wgpu::Device, &wgpu::Queue) -> GpuImage,
) -> GpuImage {
    let key = Key { spec, pixels: pixels.identity() };
    let mut entries = cache.entries.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(image) = entries.images.get(&key).and_then(Weak::upgrade) { return GpuImage(image); }
    entries.misses += 1;
    if entries.misses >= 64 {
        entries.images.retain(|_, image| image.strong_count() != 0);
        entries.misses = 0;
    }
    let uploaded = upload(&cache.device, &cache.queue);
    // An address key is only valid while that allocation lives, so pin it
    // for as long as the GPU image does. Content keys need no pixels.
    let pinned = (!key.pixels.4).then_some(pixels);
    let image = Arc::new(GpuImageInner::new(
        uploaded._texture.clone(), uploaded.view.clone(),
        pinned, true, uploaded.encoded_format,
    ));
    entries.images.insert(key, Arc::downgrade(&image));
    GpuImage(image)
}

/// Unique CPU pixel buffers kept alive by the cache's live GPU images (count, bytes).
pub(in crate::renderer) fn pinned_pixel_bytes(cache: &DeviceImages) -> (usize, usize) {
    let entries = cache.entries.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen = std::collections::HashSet::new();
    let (mut count, mut bytes) = (0usize, 0usize);
    for image in entries.images.values().filter_map(Weak::upgrade) {
        let Some(pixels) = image._pixels.as_ref() else { continue };
        let (identity, size) = match pixels {
            Pixels::U8(p, _) => (p.identity(), p.capacity()),
            Pixels::U16(p) => (p.identity(), p.capacity() * 2),
        };
        if seen.insert(identity) { count += 1; bytes += size; }
    }
    (count, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{materials::TextureData, renderer::textures::{upload_cached_texture, upload_texture}};

    fn image(label: &str) -> TextureData {
        TextureData { label: label.into(), source: Some(std::path::PathBuf::from(label)),
            width: 4, height: 4, rgba: vec![17; 64].into(), rgba16f: None,
            mip_level_count: 1, clamp: false, srgb: true }
    }

    fn first_pixel(device: &wgpu::Device, queue: &wgpu::Queue, image: &GpuImage) -> Vec<u8> {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(image._texture.as_image_copy(), wgpu::TexelCopyBufferInfo {
            buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None },
        }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        queue.submit(Some(encoder.finish()));
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| { tx.send(r).unwrap(); });
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        rx.recv().unwrap().unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        let pixel = bytes[..4].to_vec();
        drop(bytes);
        buffer.unmap();
        pixel
    }

    #[test]
    #[ignore = "requires a Vulkan GPU"]
    fn immutable_asset_cache_crosses_maps_and_preserves_mutable_isolation() {
        crate::renderer::block_on(async {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() });
            let adapter = instance.request_adapter(&Default::default()).await.unwrap();
            let bc = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
            let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: bc, ..Default::default() }).await.unwrap();
            let cache = DeviceImages::new(device.clone(), queue.clone());
            let a = image("maps/a/pak0.pk3/stone");
            let b = image("maps/b/custom.pk3/another-name");
            assert!(a.rgba.ptr_eq(&b.rgba));
            let gpu_a = upload_cached_texture(&cache, &a);
            let gpu_b = upload_cached_texture(&cache, &b);
            assert_eq!(gpu_a._texture, gpu_b._texture, "map/name/provider must not block identical uploads");
            let mut changed = b.clone(); changed.rgba[0] = 92;
            let different = upload_cached_texture(&cache, &changed);
            assert_ne!(gpu_a._texture, different._texture);
            let mut linear = a.clone(); linear.srgb = false;
            assert_ne!(gpu_a._texture, upload_cached_texture(&cache, &linear)._texture);
            let mut dimensions = a.clone(); dimensions.width = 2; dimensions.height = 8;
            assert_ne!(gpu_a._texture, upload_cached_texture(&cache, &dimensions)._texture);

            let mutable = upload_texture(&device, &queue, &a);
            assert_ne!(gpu_a._texture, mutable._texture, "streaming/writable uploads must stay private");
            let mut detached = gpu_b.clone();
            assert!(detached.detach_for_write(&device, &queue));
            queue.write_texture(detached._texture.as_image_copy(), &[99; 64],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16), rows_per_image: Some(4) },
                wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 });
            assert_eq!(first_pixel(&device, &queue, &gpu_a), [17; 4]);
            assert_eq!(first_pixel(&device, &queue, &detached), [99; 4]);
            assert_eq!(upload_cached_texture(&cache, &a)._texture, gpu_a._texture,
                "a private edit must not poison the immutable asset cache");

            if !bc.is_empty() {
                let encoded_a = crate::renderer::texture_compression::encode_texture(&a, 0).unwrap();
                let encoded_b = crate::renderer::texture_compression::encode_texture(&b, 0).unwrap();
                let x = crate::renderer::texture_compression::upload_cached_encoded_texture(&cache, &a.label, &encoded_a);
                let y = crate::renderer::texture_compression::upload_cached_encoded_texture(&cache, &b.label, &encoded_b);
                assert_eq!(x._texture, y._texture, "identical BC payloads must share too");
            }
            let restarted = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() });
            let restarted_adapter = restarted.request_adapter(&Default::default()).await.unwrap();
            let (new_device, new_queue) = restarted_adapter.request_device(&Default::default()).await.unwrap();
            let new_cache = DeviceImages::new(new_device, new_queue);
            let new_image = upload_cached_texture(&new_cache, &a);
            assert!(!Arc::ptr_eq(&gpu_a.0, &new_image.0), "a restart must never retrieve the previous device's image");
            assert_eq!(first_pixel(&new_cache.device, &new_cache.queue, &new_image), [17; 4]);
            let weak = Arc::downgrade(&gpu_a.0);
            drop((gpu_a, gpu_b));
            assert!(weak.upgrade().is_none(), "the GPU cache must not retain unused assets");
        });
    }
}
