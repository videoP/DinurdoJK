//! Process dedicated-VRAM usage against the OS budget, read from DXGI so it
//! covers Vulkan and DX12 alike (WDDM accounts both). Unlike the allocator
//! report it includes driver and swapchain memory, which is what runs out.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VramBudget {
    pub usage: u64,
    pub budget: u64,
    /// System memory this process has made GPU-visible (DXGI non-local group).
    pub shared_usage: u64,
}

#[cfg(windows)]
pub(in crate::renderer) fn query(info: &wgpu::AdapterInfo) -> Option<VramBudget> {
    use windows::Win32::Graphics::Dxgi::{
        DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
    };
    let adapter = find_adapter(info)?;
    let mut memory = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    let mut shared = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
    // SAFETY: DXGI queries on an owned interface into local structs.
    unsafe {
        adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut memory).ok()?;
        let _ = adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut shared);
    }
    (memory.Budget > 0).then_some(VramBudget {
        usage: memory.CurrentUsage,
        budget: memory.Budget,
        shared_usage: shared.CurrentUsage,
    })
}

#[cfg(not(windows))]
pub(in crate::renderer) fn query(_info: &wgpu::AdapterInfo) -> Option<VramBudget> {
    None
}

/// The same reading for the overlay's 2 Hz refresh. Finding the adapter costs
/// a DXGI factory, so it is kept; only the usage query repeats.
#[derive(Default)]
pub(in crate::renderer) struct VramMonitor {
    #[cfg(windows)]
    adapter: Option<Option<windows::Win32::Graphics::Dxgi::IDXGIAdapter3>>,
}

impl VramMonitor {
    /// `[used, budget]` in bytes.
    #[cfg(windows)]
    pub(in crate::renderer) fn sample(&mut self, adapter: &wgpu::Adapter) -> Option<[u64; 2]> {
        use windows::Win32::Graphics::Dxgi::{DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO};
        let found = self.adapter.get_or_insert_with(|| find_adapter(&adapter.get_info())).as_ref()?;
        let mut memory = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        // SAFETY: a DXGI query on an owned interface into a local struct.
        unsafe { found.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut memory) }.ok()?;
        (memory.Budget > 0).then_some([memory.CurrentUsage, memory.Budget])
    }

    #[cfg(not(windows))]
    pub(in crate::renderer) fn sample(&mut self, _adapter: &wgpu::Adapter) -> Option<[u64; 2]> { None }
}

#[cfg(windows)]
fn find_adapter(info: &wgpu::AdapterInfo) -> Option<windows::Win32::Graphics::Dxgi::IDXGIAdapter3> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    // SAFETY: plain DXGI enumeration on locally owned COM interfaces.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        for index in 0.. {
            let adapter = factory.EnumAdapters1(index).ok()?;
            let desc = adapter.GetDesc1().ok()?;
            if desc.VendorId == info.vendor && desc.DeviceId == info.device {
                return adapter.cast().ok();
            }
        }
    }
    None
}
