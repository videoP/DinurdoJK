//! In-process PresentMon (v2.3.0 PresentData, statically linked on Windows
//! MSVC). The C ABI is defined in `native/bridge.h`; all timestamps are raw
//! QPC ticks. Only the game's PresentMon worker thread calls these.
#![cfg_attr(not(all(windows, target_env = "msvc")), allow(unused))]

/// Mirrors `DinPmSample` in `native/bridge.h` (static_assert'ed to 136 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub now_qpc: u64,
    pub frequency: u64,
    pub present_qpc: u64,
    pub displayed_qpc: u64,
    pub gpu_ticks: u64,
    pub swapchain: u64,
    pub hwnd: u64,
    pub presented: u64,
    pub discarded: u64,
    pub invalid: u64,
    pub mode: u32,
    pub runtime: u32,
    pub result: u32,
    /// Bit 0: GPU duration available. Bit 1: displayed timestamp available.
    /// Bit 2: the latest present supports tearing (immediate path).
    pub flags: u32,
    /// Presents upstream could not follow (missing events, ring wrap).
    pub lost: u64,
    /// Presents whose Present call failed.
    pub failed: u64,
    /// DXGI/D3D9 SyncInterval of the latest present; -1 when unknown (Vulkan).
    pub sync_interval: i32,
    pub present_flags: u32,
    /// Running sum of present start to first scanout, and its sample count.
    pub display_ticks: u64,
    pub display_count: u64,
}
const _: () = assert!(std::mem::size_of::<Sample>() == 136);

/// `DIN_PM_ABI` in `native/bridge.h`.
pub const ABI: u32 = 3;

#[cfg(all(windows, target_env = "msvc"))]
extern "C" {
    pub fn din_pm_abi() -> u32;
    /// Starts an ETW session filtered to `pid` (must be this process).
    /// Returns a Win32 error code; `out` receives an opaque capture handle.
    pub fn din_pm_open(pid: u32, out: *mut *mut std::ffi::c_void) -> u32;
    pub fn din_pm_poll(capture: *mut std::ffi::c_void, out: *mut Sample) -> u32;
    /// Stops this capture's own session and joins its trace thread.
    pub fn din_pm_close(capture: *mut std::ffi::c_void);
}
