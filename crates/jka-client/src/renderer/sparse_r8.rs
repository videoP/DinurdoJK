//! Bridge to wgpu-hal's Vulkan sparse images (static AO atlas, cached world GI).
//!
//! wgpu-hal only builds its Vulkan backend on Windows, Linux, Android and
//! FreeBSD (the same set `world_progress` and `shader_input` gate on). Elsewhere
//! (macOS/Metal) the types below are uninhabited, so every `Option<SparseR8Image>`
//! is `None` and callers take their existing dense-texture fallback.

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
mod imp {
    pub use wgpu::hal::vulkan::sparse_r8::{SparseBindTicket, SparseR8Image};

    pub fn bind(queue: &wgpu::Queue, sparse: &mut SparseR8Image, rects: &[[u32; 4]]) -> Result<Option<SparseBindTicket>, String> {
        let hal = unsafe { queue.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("not a Vulkan queue")?;
        unsafe { sparse.bind(&hal, rects) }
    }

    pub fn create_r8(
        device: &wgpu::Device,
        hal_desc: &wgpu::hal::TextureDescriptor<'_>,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> Result<(wgpu::Texture, SparseR8Image), String> {
        let (raw, sparse) = {
            let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("not a Vulkan device")?;
            if !hal.sparse_r8_enabled() {
                return Err("sparse residency not enabled on this device".into());
            }
            unsafe { hal.create_sparse_r8_image(hal_desc) }?
        };
        // WGPU treats imported textures as initialized; the first transition is
        // from UNDEFINED, which is harmless before any block holds data.
        let texture = unsafe {
            device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(raw, desc, wgpu::TextureUses::UNINITIALIZED)
        };
        Ok((texture, sparse))
    }

    pub fn create_rgba16f(
        device: &wgpu::Device,
        hal_desc: &wgpu::hal::TextureDescriptor<'_>,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> Result<(wgpu::Texture, SparseR8Image), String> {
        let (raw, sparse) = {
            let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("not Vulkan")?;
            unsafe { hal.create_sparse_rgba16f_image(hal_desc) }?
        };
        let texture = unsafe {
            device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(raw, desc, wgpu::TextureUses::UNINITIALIZED)
        };
        Ok((texture, sparse))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd")))]
mod imp {
    #[derive(Clone, Copy)]
    pub enum SparseBindTicket {}

    pub enum SparseR8Image {}

    impl SparseR8Image {
        pub fn granularity(&self) -> [u32; 2] { match *self {} }
        pub fn resident_bytes(&self) -> u64 { match *self {} }
        pub fn allocated_bytes(&self) -> u64 { match *self {} }
        pub fn is_bound(&self, _x: u32, _y: u32) -> bool { match *self {} }
        pub fn bind_complete(&self, _ticket: SparseBindTicket) -> bool { match *self {} }
    }

    pub fn bind(_queue: &wgpu::Queue, sparse: &mut SparseR8Image, _rects: &[[u32; 4]]) -> Result<Option<SparseBindTicket>, String> {
        match *sparse {}
    }

    pub fn create_r8(
        _device: &wgpu::Device,
        _hal_desc: &wgpu::hal::TextureDescriptor<'_>,
        _desc: &wgpu::TextureDescriptor<'_>,
    ) -> Result<(wgpu::Texture, SparseR8Image), String> {
        Err("Vulkan sparse images are unavailable on this platform".into())
    }

    pub fn create_rgba16f(
        device: &wgpu::Device,
        hal_desc: &wgpu::hal::TextureDescriptor<'_>,
        desc: &wgpu::TextureDescriptor<'_>,
    ) -> Result<(wgpu::Texture, SparseR8Image), String> {
        create_r8(device, hal_desc, desc)
    }
}

pub(in crate::renderer) use imp::*;
