// Thin adapter around unmodified upstream PresentMon v2.3.0 PresentData
// (vendor/presentmon). Compiled and linked statically by build.rs.
#include <windows.h>
#include <evntrace.h>
#include <condition_variable>
#include <cstdlib>
#include <cwchar>
#include <mutex>
#include <atomic>
#include <thread>
#include <memory>
#include <vector>
#include <string>
#include <algorithm>
#include "PresentMonTraceConsumer.hpp"
#include "PresentMonTraceSession.hpp"
#include "bridge.h"

static_assert(sizeof(DinPmSample) == 136);

static constexpr wchar_t kSessionPrefix[] = L"DinurdoJK-PresentMon-";

// ETW sessions outlive their process: a game killed (or exiting without the
// render thread's teardown) leaves "DinurdoJK-PresentMon-<pid>-<qpc>" running
// until reboot, and only 64 sessions exist system-wide. Stop ours whose owner
// process is gone. Never touches other names, or a live (or unknown) owner.
static void StopOrphanedSessions() noexcept {
    constexpr ULONG kMax = 64;
    constexpr size_t kNameChars = 1024;
    constexpr size_t kBytes = sizeof(EVENT_TRACE_PROPERTIES) + 2 * kNameChars * sizeof(wchar_t);
    try {
        std::vector<std::vector<uint8_t>> storage(kMax, std::vector<uint8_t>(kBytes));
        EVENT_TRACE_PROPERTIES* props[kMax];
        for (ULONG i = 0; i < kMax; ++i) {
            auto* p = reinterpret_cast<EVENT_TRACE_PROPERTIES*>(storage[i].data());
            p->Wnode.BufferSize = static_cast<ULONG>(kBytes);
            p->LoggerNameOffset = sizeof(EVENT_TRACE_PROPERTIES);
            p->LogFileNameOffset = static_cast<ULONG>(sizeof(EVENT_TRACE_PROPERTIES) + kNameChars * sizeof(wchar_t));
            props[i] = p;
        }
        ULONG count = 0;
        if (QueryAllTracesW(props, kMax, &count) != ERROR_SUCCESS && count == 0) return;
        const size_t prefix = wcslen(kSessionPrefix);
        for (ULONG i = 0; i < count && i < kMax; ++i) {
            const auto* name = reinterpret_cast<const wchar_t*>(
                reinterpret_cast<const uint8_t*>(props[i]) + props[i]->LoggerNameOffset);
            if (wcsncmp(name, kSessionPrefix, prefix) != 0) continue;
            wchar_t* end = nullptr;
            const auto owner = static_cast<DWORD>(wcstoul(name + prefix, &end, 10));
            if (!owner || end == name + prefix || *end != L'-' || owner == GetCurrentProcessId()) continue;
            bool gone = false;
            if (HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, owner)) {
                DWORD code = 0;
                gone = GetExitCodeProcess(h, &code) && code != STILL_ACTIVE;
                CloseHandle(h);
            } else {
                gone = GetLastError() == ERROR_INVALID_PARAMETER; // no such process
            }
            if (gone) StopNamedTraceSession(name);
        }
    } catch (...) {}
}

// Sessions this process owns, stopped from a CRT exit hook as well, because a
// normal exit may not run the render thread's PresentMon teardown. A hard
// kill skips this; StopOrphanedSessions on the next start covers that case.
static std::mutex g_sessions_mutex;
static std::vector<std::wstring> g_sessions;
static void StopOwnedSessionsAtExit() noexcept {
    std::lock_guard<std::mutex> lock(g_sessions_mutex);
    for (const auto& name : g_sessions) StopNamedTraceSession(name.c_str());
    g_sessions.clear();
}
static void ForgetSession(const std::wstring& name) noexcept {
    std::lock_guard<std::mutex> lock(g_sessions_mutex);
    g_sessions.erase(std::remove(g_sessions.begin(), g_sessions.end(), name), g_sessions.end());
}
struct Capture {
    PMTraceConsumer consumer;
    PMTraceSession session;
    std::thread trace;
    std::atomic<uint32_t> trace_result{ERROR_IO_PENDING};
    std::vector<std::shared_ptr<PresentEvent>> events;
    std::vector<ProcessEvent> processes;
    DinPmSample latest{};
    uint32_t pid;
    std::wstring name;
    explicit Capture(uint32_t p) : pid(p) {}
    ~Capture() {
        // Stop only our own session. Upstream closes the trace before join.
        session.Stop();
        if (trace.joinable()) trace.join();
        if (!name.empty()) ForgetSession(name);
    }
};

// Statically linked into the game (crates/jka-presentmon); plain C linkage.
#define EXPORT extern "C"
EXPORT uint32_t din_pm_abi() noexcept { return DIN_PM_ABI; }
EXPORT uint32_t din_pm_open(uint32_t pid, void** out) noexcept {
    if (!out || pid != GetCurrentProcessId()) return ERROR_INVALID_PARAMETER;
    *out = nullptr;
    try {
        auto c = std::make_unique<Capture>(pid);
        c->consumer.mTrackDisplay = true;
        c->consumer.mTrackGPU = true;
        c->consumer.mFilteredProcessIds = true;
        c->consumer.AddTrackedProcessForFiltering(pid);
        c->session.mPMConsumer = &c->consumer;
        LARGE_INTEGER qpc{};
        if (!QueryPerformanceCounter(&qpc)) return ERROR_NOT_SUPPORTED;
        StopOrphanedSessions();
        const auto name = std::wstring(kSessionPrefix) + std::to_wstring(pid)
                        + L"-" + std::to_wstring(qpc.QuadPart);
        const auto result = c->session.Start(nullptr, name.c_str());
        if (result != ERROR_SUCCESS) return result;
        c->name = name;
        {
            static std::once_flag hook;
            std::call_once(hook, [] { std::atexit([] { StopOwnedSessionsAtExit(); }); });
            std::lock_guard<std::mutex> lock(g_sessions_mutex);
            g_sessions.push_back(name);
        }
        if (c->session.mTimestampType != PMTraceSession::TIMESTAMP_TYPE_QPC ||
            c->session.mTimestampFrequency.QuadPart <= 0) return ERROR_NOT_SUPPORTED;
        c->consumer.mDeferralTimeLimit = c->session.mTimestampFrequency.QuadPart * 2;
        c->latest.frequency = c->session.mTimestampFrequency.QuadPart;
        c->latest.sync_interval = -1;
        auto* ptr = c.get();
        const auto trace_handle = c->session.mTraceHandle;
        c->trace = std::thread([ptr, trace_handle] {
            SetThreadDescription(GetCurrentThread(), L"JKA PresentMon ETW");
            // Do not inherit upstream console's TIME_CRITICAL priority.
            auto handle = trace_handle;
            ptr->trace_result.store(ProcessTrace(&handle, 1, nullptr, nullptr));
        });
        *out = c.release();
        return ERROR_SUCCESS;
    } catch (...) { return ERROR_GEN_FAILURE; }
}

EXPORT uint32_t din_pm_poll(void* handle, DinPmSample* out) noexcept {
    if (!handle || !out) return ERROR_INVALID_PARAMETER;
    auto& c = *static_cast<Capture*>(handle);
    try {
        const auto trace_status = c.trace_result.load();
        if (trace_status != ERROR_IO_PENDING)
            return trace_status == ERROR_SUCCESS ? ERROR_OPERATION_ABORTED : trace_status;
        c.processes.clear();
        c.consumer.DequeueProcessEvents(c.processes); // don't retain global process events
        c.events.clear();
        c.consumer.DequeuePresentEvents(c.events);
        auto& s = c.latest;
        for (const auto& p : c.events) {
            if (!p || p->ProcessId != c.pid) continue;
            if (p->IsLost) { ++s.lost; continue; }
            if (p->PresentFailed) { ++s.failed; continue; }
            if (!p->IsCompleted || p->FinalState == PresentResult::Unknown) { ++s.invalid; continue; }
            if (p->FinalState == PresentResult::Presented) ++s.presented;
            else if (p->FinalState == PresentResult::Discarded) ++s.discarded;
            uint64_t shown = 0;
            if (p->FinalState == PresentResult::Presented && p->PresentStartTime) {
                for (const auto& display : p->Displayed) {
                    if (display.second >= p->PresentStartTime && (!shown || display.second < shown))
                        shown = display.second;
                }
                if (shown) {
                    s.display_ticks += shown - p->PresentStartTime;
                    ++s.display_count;
                }
            }
            // Separate swapchains may be dequeued out of QPC order.
            if (!p->PresentStartTime || p->PresentStartTime < s.present_qpc) continue;
            s.present_qpc = p->PresentStartTime;
            s.swapchain = p->SwapChainAddress;
            s.hwnd = p->Hwnd;
            s.mode = static_cast<uint32_t>(p->PresentMode);
            s.runtime = static_cast<uint32_t>(p->Runtime);
            s.result = static_cast<uint32_t>(p->FinalState);
            s.sync_interval = p->SyncInterval;
            s.present_flags = p->PresentFlags;
            s.flags = p->SupportsTearing ? 4u : 0u;
            s.gpu_ticks = 0;
            s.displayed_qpc = shown;
            if (p->GpuFrameCompleted && p->GPUStartTime && p->ReadyTime >= p->GPUStartTime && p->GPUDuration) {
                s.gpu_ticks = p->GPUDuration;
                s.flags |= 1;
            }
            if (shown) s.flags |= 2;
        }
        c.events.clear();
        c.processes.clear();
        LARGE_INTEGER now{};
        if (!QueryPerformanceCounter(&now)) return ERROR_NOT_SUPPORTED;
        s.now_qpc = now.QuadPart;
        *out = s;
        return ERROR_SUCCESS;
    } catch (...) { return ERROR_GEN_FAILURE; }
}

EXPORT void din_pm_close(void* handle) noexcept { delete static_cast<Capture*>(handle); }
