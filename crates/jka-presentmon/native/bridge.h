#pragma once
#include <stdint.h>

// Private, versioned C ABI. All timestamps are raw QPC ticks, never wall time.
// Only the Rust worker may call open/poll/close. No C++ allocation crosses ABI.
#define DIN_PM_ABI 3u
#ifdef __cplusplus
extern "C" {
#endif
typedef struct DinPmSample {
    uint64_t now_qpc, frequency, present_qpc, displayed_qpc, gpu_ticks;
    uint64_t swapchain, hwnd, presented, discarded, invalid;
    uint32_t mode, runtime, result, flags;
    uint64_t lost, failed;
    int32_t sync_interval;   // DXGI/D3D9 SyncInterval of the latest present; -1 unknown (e.g. Vulkan)
    uint32_t present_flags;  // DXGI/D3D9 present flags of the latest present
    uint64_t display_ticks;  // running sum of present start to first scanout
    uint64_t display_count;  // displayed presents in that sum
} DinPmSample;
// flags: bit 0 GPU duration available; bit 1 displayed timestamp available;
// bit 2 latest present supports tearing (immediate / allow-tearing path).
// invalid: completed without a final state; lost: upstream could not follow
// the present (missing events / ring wrap); failed: the Present call failed.
// Counts: process-wide completed outcomes since start, not display FPS.
#ifdef __cplusplus
}
#endif
