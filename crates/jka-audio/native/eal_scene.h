#pragma once
#include <stdint.h>

#define DJK_EAL_VOICES 96
#define DJK_EAL_FRAMES 256

// Fixed-layout, bounded block transport. Coordinates at this boundary are JKA.
struct DjkEalVoice {
    uint64_t id;
    float position[3];
    uint32_t active;
    char name[96];
    float pcm[DJK_EAL_FRAMES];
    float max_distance;
    float ambience_gain_hf;
};
struct DjkEalFrame {
    float listener[3];
    float ahead[3];
    float up[3];
    uint32_t hrtf;
    uint32_t debug_mode;
    uint32_t acoustic_stem;
    struct DjkEalVoice voices[DJK_EAL_VOICES];
};
struct DjkEalStats {
    uint32_t sources;
    uint32_t rooms;
    uint32_t filtered_sources;
    uint32_t diffracted_sources;
    uint32_t directional_rooms;
    uint32_t hrtf;
    // Cumulative since the most recent diagnostic mode switch.
    uint32_t queue_starves;
    uint32_t restarts;
    uint32_t multi_processed;
    uint32_t buffer_reuse;
    float input_edge_max;
    float output_edge_max;
    uint64_t callback_underfeed_samples;
    uint64_t callback_dropped_samples;
    uint32_t transport; // 0=raw PCM, 1=callback, 2=legacy queued
    uint32_t hrtf_status; // ALC_HRTF_STATUS_SOFT, queried from the device
};

// Independent EFX snapshot ABI; the existing EAL frame is unchanged.
struct DjkEchoSlot { float density,diffusion,gain,gain_hf,gain_lf,decay_time,decay_hf_ratio,decay_lf_ratio,reflections_gain,reflections_delay,reflections_pan[3],late_gain,late_delay,late_pan[3],echo_time,echo_depth,modulation_time,modulation_depth,air_absorption_gain_hf,hf_reference,lf_reference,room_rolloff; uint32_t decay_hf_limit; };
// Shared satellite source budget, in sync with Rust ECHO_PATHS.
#define DJK_ECHO_PATHS 128
struct DjkEchoPath { float direction[3], gain, cutoff, delay; };
struct DjkEchoVoice { uint64_t id; float position[3],direct_gain,direct_cutoff,send_gain[4],send_cutoff[4]; uint32_t redirected;
    uint32_t paths, path_start, source_rays; };
struct DjkEchoFrame {
    struct DjkEchoSlot slots[4];
    float slot_gain[4];
    struct DjkEchoVoice voices[DJK_EAL_VOICES];
    struct DjkEchoPath paths[DJK_ECHO_PATHS];
    uint32_t disable_authored_diffraction;
    // s_echoFieldDirectionSmoothing: seconds a heard-from direction takes to
    // follow a change (0: at once).
    float direction_smoothing;
    uint32_t early_reflection_window_ms;
    uint32_t update_draining_sources;
};
// s_positionalAudioDebug only. The scene records nothing of this unless
// djk_eal_set_debug(scene,1); djk_eal_debug copies its latest block. JKA coords.
#define DJK_EAL_DEBUG_APERTURES 128
struct DjkEalDebugVoice {
    uint64_t id;
    int32_t environment;      // preset ID of the zone the sound is in (-1 default)
    int32_t room;             // room slot (0..3) whose reverb it feeds
    int32_t direct_mb, direct_hf_mb;
    int32_t obstruction_mb, occlusion_mb, exclusion_mb;
    float obstruction_lf, occlusion_lf, occlusion_room;
    uint32_t diffracted;      // EalMan (or Echofield) hears it from elsewhere
    float virtual_position[3];// where it is heard from when diffracted
    float send_gain;          // Echofield: strongest reverb send, 0..1
    uint32_t echo_paths, echo_source_rays;
    // Raw dynamic EalMan output before bridge merges or OpenAL routing.
    uint32_t raw_valid;
    int32_t raw_obstruction_mb, raw_occlusion_mb;
    float raw_obstruction_lf, raw_occlusion_lf, raw_occlusion_room;
    float raw_virtual_position[3]; // JKA axes
    uint32_t raw_diffraction_flags;
};
struct DjkEalDebugRoom {
    int32_t environment;      // preset ID; -999/-998 unused slot
    uint32_t active, primary, has_aperture;
    float aperture[3];        // centre of the opening its reverb is panned from
    float pan[3];             // reverb pan applied (listener space: right, up, behind)
    float size, decay_time, decay_hf_ratio, reflections_delay, reverb_delay;
    int32_t room_mb, room_hf_mb, reflections_mb, reverb_mb;
};
struct DjkEalDebugAperture { int32_t environment; float a[3], b[3]; };
struct DjkEalDebug {
    int32_t listener_environment;
    uint32_t echo_mode;
    uint32_t aperture_count;
    uint32_t reserved;
    struct DjkEalDebugRoom rooms[4];
    struct DjkEalDebugVoice voices[DJK_EAL_VOICES];
    struct DjkEalDebugAperture apertures[DJK_EAL_DEBUG_APERTURES];
};
#ifdef __cplusplus
extern "C" {
#endif
void* djk_eal_create(const uint16_t* dll, const uint8_t* data, uint32_t bytes, uint32_t rate, char* error, uint32_t capacity);
int djk_eal_render(void* scene, const struct DjkEalFrame* frame, float* stereo, struct DjkEalStats* stats, char* error, uint32_t capacity);
int djk_echo_render(void* scene, const struct DjkEalFrame* frame, const struct DjkEchoFrame* echo, float* stereo, struct DjkEalStats* stats, char* error, uint32_t capacity);
void djk_eal_destroy(void* scene);
void djk_eal_set_debug(void* scene, uint32_t enabled);
void djk_eal_debug(void* scene, struct DjkEalDebug* out);
#ifdef __cplusplus
}
#endif
