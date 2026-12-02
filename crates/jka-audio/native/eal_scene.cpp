// Per-source EAGLE/EAX scene. EalMan and OpenAL are confined to one worker.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include "eal_scene.h"
#include "EalMan.h"
#include "OpenAL/al.h"
#include "OpenAL/alc.h"
#include "OpenAL/alext.h"
#define OPENAL
#include "eax/eax.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <cctype>
#include <cstring>
#include <map>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

static_assert(sizeof(DjkEalVoice)==1152);
static_assert(sizeof(DjkEalFrame)==110640);
static_assert(sizeof(DjkEalStats)==72);
static_assert(sizeof(DjkEchoSlot)==108);
static_assert(sizeof(DjkEchoVoice)==80);
static_assert(sizeof(DjkEchoPath)==24);
static_assert(sizeof(DjkEchoFrame)==11216);
static_assert(sizeof(DjkEalDebugVoice)==120);
static_assert(sizeof(DjkEalDebugRoom)==76);
static_assert(sizeof(DjkEalDebugAperture)==28);
static_assert(sizeof(DjkEalDebug)==15424);

namespace {
const GUID slots[4] = {
 {0xc4d79f1e,0xf1ac,0x436b,{0xa8,0x1d,0xa7,0x38,0xe7,0x04,0x54,0x69}},
 {0x08c00e96,0x74be,0x4491,{0x93,0xaa,0xe8,0xad,0x35,0xa4,0x91,0x17}},
 {0x1d433b88,0xf0f6,0x4637,{0x91,0x9f,0x60,0xe7,0xe0,0x6b,0x5e,0xdd}},
 {0xefff08ea,0xc7d8,0x44ab,{0x93,0xad,0x6d,0xbd,0x5f,0x91,0x00,0x64}}};
const GUID context_id={0x1d4870ad,0x0def,0x43c0,{0xa4,0x0c,0x52,0x36,0x32,0x29,0x63,0x42}};
const GUID source_id={0x1b86b823,0x22df,0x4eae,{0x8b,0x3c,0x12,0x78,0xce,0x54,0x42,0x27}};
const GUID reverb_id={0xcf95c8f,0xa3cc,0x4849,{0xb0,0xb6,0x83,0x2e,0xcc,0x18,0x22,0xdf}};
const GUID primary_id={0xf317866d,0x924c,0x450c,{0x86,0x1b,0xe6,0xda,0xa2,0x5e,0x7c,0x20}};
const GUID null_id={};

EMPoint eagle(const float* p) { return {p[0],p[2],p[1]}; }
std::array<float,3> openal(const float* p) { return {p[0],p[2],-p[1]}; }
float distance(EMPoint a, EMPoint b) { return std::sqrt((a.fX-b.fX)*(a.fX-b.fX)+(a.fY-b.fY)*(a.fY-b.fY)+(a.fZ-b.fZ)*(a.fZ-b.fZ)); }
float length(const std::array<float,3>& a) { return std::sqrt(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]); }
void error_text(char* out, uint32_t cap, const char* text) {
    if(cap) { std::strncpy(out,text,cap-1); out[cap-1]=0; }
}

struct Aperture { EMPoint a,b,center; };
// The ALC_SOFT_loopback renderer is synchronous. Source PCM callbacks execute
// on this same native worker during alcRenderSamplesSOFT (no audio callback
// thread, mutex, or allocation). AL_SOFT_callback_buffer avoids the repeated
// short AL streaming queue drain/restart seen in the diagnostic tone test.
constexpr size_t CALLBACK_FIFO = size_t(DJK_EAL_FRAMES) * 8;
struct CallbackTelemetry {
    uint64_t starves=0;
    uint64_t underfeed_samples=0;
    uint64_t dropped_samples=0;
};
struct Source {
    ALuint source=0;
    std::array<ALuint,5> echo_filters{};
    DjkEchoVoice echo_last{};
    bool echo_valid=false;
    std::array<ALuint,3> buffers{};
    uint64_t id=0;
    uint32_t next=0;
    int queued=0;
    EAXSOURCEPROPERTIES properties{};
    bool properties_valid=false;
    EAXSOURCEALLSENDPROPERTIES send{};
    bool send_valid=false;
    std::array<bool,3> buffer_queued{};
    bool ever_started=false;
    bool relative_mode=false;
    bool callback_mode=false;
    bool callback_draining=false;
    size_t callback_tail=0;
    bool callback_tone=false;
    uint64_t callback_tone_sample=0;
    uint32_t callback_rate=48000;
    std::array<float,CALLBACK_FIFO> callback_fifo{};
    size_t callback_read=0;
    size_t callback_used=0;
    CallbackTelemetry* telemetry=nullptr;
    bool pcm_previous_valid=false;
    float last_pcm=0.0f;
    uint64_t tone_sample_index=0;
    EAXACTIVEFXSLOTS active_sends{};
    bool active_sends_valid=false;
    SourceAttributes model{};
    EAXSOURCEPROPERTIES base{};
    // Echofield: the direction it is heard from, gliding toward the target
    // (s_echoFieldDirectionSmoothing). A satellite's last direct gain, so it
    // is faded to silence for one block before it stops.
    std::array<float,3> heard{};
    bool heard_valid=false;
    bool heard_redirected=false;
    float satellite_gain=0.0f;
    size_t reflection_delay=0;
};

// Keep in sync with the Echofield setting.
constexpr uint32_t MAX_EARLY_REFLECTION_MS=250;
// One PCM history per game voice, shared by all its reflected directions.
struct ReflectionHistory {
    std::vector<float> samples;
    uint64_t id=0;
    size_t next=0, valid=0, silent=0;

    void ensure_capacity(size_t capacity) {
        if(samples.size()>=capacity) return;
        std::vector<float> expanded(capacity);
        if(valid) {
            const auto start=(next+samples.size()-valid)%samples.size();
            const auto first=std::min(valid,samples.size()-start);
            std::copy_n(samples.data()+start,first,expanded.data());
            std::copy_n(samples.data(),valid-first,expanded.data()+first);
        }
        samples.swap(expanded);
        next=valid;
    }

    void push(const float* pcm) {
        const auto first=std::min<size_t>(DJK_EAL_FRAMES,samples.size()-next);
        const auto rest=DJK_EAL_FRAMES-first;
        if(pcm) {
            std::copy_n(pcm,first,samples.data()+next);
            std::copy_n(pcm+first,rest,samples.data());
        } else {
            std::fill_n(samples.data()+next,first,0.0f);
            std::fill_n(samples.data(),rest,0.0f);
        }
        next=(next+DJK_EAL_FRAMES)%samples.size();
        valid=std::min(valid+DJK_EAL_FRAMES,samples.size());
        silent=pcm?0:silent+DJK_EAL_FRAMES;
    }
    void read(size_t delay,float* out) const {
        const auto count=std::min<size_t>(DJK_EAL_FRAMES,valid>delay?valid-delay:0);
        const auto missing=DJK_EAL_FRAMES-count;
        std::fill_n(out,missing,0.0f);
        if(!count) return;
        const auto start=(next+samples.size()-delay-count)%samples.size();
        const auto first=std::min(count,samples.size()-start);
        std::copy_n(samples.data()+start,first,out+missing);
        std::copy_n(samples.data(),count-first,out+missing+first);
    }
};
// Called only while Scene::process is synchronously rendering its loopback
// block. Full-sized reads keep the AL source alive through brief FIFO gaps.
ALsizei AL_APIENTRY source_pcm_callback(ALvoid* user, ALvoid* samples, ALsizei bytes) noexcept {
    auto& s=*static_cast<Source*>(user);
    if(bytes<=0) return 0;
    const auto wanted=size_t(bytes)/sizeof(float);
    auto* dst=static_cast<float*>(samples);
    if(s.callback_tone && !s.callback_draining) {
        constexpr double pi=3.14159265358979323846;
        for(size_t i=0;i<wanted;++i)
            dst[i]=0.025f*float(std::sin(2.0*pi*440.0*double(s.callback_tone_sample++)/double(s.callback_rate)));
        return bytes;
    }
    size_t copied=0;
    while(copied<wanted && s.callback_used) {
        const auto chunk=std::min({wanted-copied,s.callback_used,CALLBACK_FIFO-s.callback_read});
        std::memcpy(dst+copied,s.callback_fifo.data()+s.callback_read,chunk*sizeof(float));
        s.callback_read=(s.callback_read+chunk)%CALLBACK_FIFO;
        s.callback_used-=chunk;
        copied+=chunk;
    }
    if(s.callback_draining) {
        // OpenAL extends the last returned sample across its resampler read
        // window at EOF. Finish with actual silence, so an exact-block sound
        // ending on a nonzero sample is not stretched into an audible plateau.
        const auto zeros=std::min(wanted-copied,s.callback_tail);
        std::fill(dst+copied,dst+copied+zeros,0.0f);
        s.callback_tail-=zeros;
        return ALsizei((copied+zeros)*sizeof(float));
    }
    if(copied<wanted) {
        std::fill(dst+copied,dst+wanted,0.0f);
        ++s.telemetry->starves;
        s.telemetry->underfeed_samples+=wanted-copied;
    }
    return ALsizei(wanted*sizeof(float));
}
void callback_append(Source& s,const float* pcm) {
    if(CALLBACK_FIFO-s.callback_used < DJK_EAL_FRAMES) {
        s.telemetry->dropped_samples+=DJK_EAL_FRAMES;
        return; // Never overwrite data the OpenAL callback has not consumed.
    }
    size_t tail=(s.callback_read+s.callback_used)%CALLBACK_FIFO;
    for(size_t i=0;i<DJK_EAL_FRAMES;++i) {
        s.callback_fifo[tail]=pcm[i];
        tail=(tail+1)%CALLBACK_FIFO;
    }
    s.callback_used+=DJK_EAL_FRAMES;
}
struct Scene {
    HMODULE module=nullptr;
    ALCdevice* device=nullptr;
    ALCcontext* context=nullptr;
    uint32_t rate=0;
    int requested_hrtf=-1;
    int hrtf=0;
    ALCint hrtf_status=ALC_HRTF_DISABLED_SOFT;
    CallbackTelemetry telemetry;
    EalMan manager;
    bool echo_mode=false;
    std::array<float,3> echo_listener{};
    const DjkEchoFrame* echo_frame=nullptr;
    std::array<ALuint,4> echo_effects{},echo_slots{};
    std::array<DjkEchoSlot,4> echo_last_slots{};
    bool echo_slots_valid=false;
    // Core EFX extension entry points resolved from the existing OpenAL context.
    using Gen = void (AL_APIENTRY *)(ALsizei,ALuint*);
    using Delete = void (AL_APIENTRY *)(ALsizei,const ALuint*);
    using Int = void (AL_APIENTRY *)(ALuint,ALenum,ALint);
    using Float = void (AL_APIENTRY *)(ALuint,ALenum,ALfloat);
    using Floats = void (AL_APIENTRY *)(ALuint,ALenum,const ALfloat*);
    using Source3i = void (AL_APIENTRY *)(ALuint,ALenum,ALint,ALint,ALint);
    Gen gen_effects=nullptr,gen_slots=nullptr,gen_filters=nullptr;
    Delete delete_effects=nullptr,delete_slots=nullptr,delete_filters=nullptr;
    Int effect_i=nullptr,slot_i=nullptr,filter_i=nullptr;
    Float effect_f=nullptr,filter_f=nullptr,slot_f=nullptr;
    std::array<float,4> echo_last_slot_gain{{-1,-1,-1,-1}};
    Floats effect_fv=nullptr;
    Source3i source_3i=nullptr;
    template<class T> T al_extension(const char* name) {
        auto p=p_alGetProcAddress(name);if(!p) throw std::runtime_error(std::string("OpenAL EFX missing ")+name);return reinterpret_cast<T>(p);
    }
    void echo_init() {
        gen_effects=al_extension<Gen>("alGenEffects");delete_effects=al_extension<Delete>("alDeleteEffects");
        gen_slots=al_extension<Gen>("alGenAuxiliaryEffectSlots");delete_slots=al_extension<Delete>("alDeleteAuxiliaryEffectSlots");
        gen_filters=al_extension<Gen>("alGenFilters");delete_filters=al_extension<Delete>("alDeleteFilters");
        effect_i=al_extension<Int>("alEffecti");effect_f=al_extension<Float>("alEffectf");effect_fv=al_extension<Floats>("alEffectfv");
        slot_f=al_extension<Float>("alAuxiliaryEffectSlotf");slot_i=al_extension<Int>("alAuxiliaryEffectSloti");filter_i=al_extension<Int>("alFilteri");filter_f=al_extension<Float>("alFilterf");
        source_3i=symbol<Source3i>("alSource3i");
        gen_effects(4,echo_effects.data());gen_slots(4,echo_slots.data());
        for(auto id:echo_effects) effect_i(id,0x8001,0x8000); // AL_EFFECT_TYPE / AL_EFFECT_EAXREVERB
        p_alDistanceModel(AL_NONE);p_alDopplerFactor(0.0f);
        symbol<decltype(&alListenerf)>("alListenerf")(0x20004,1.0f/32.0f); // AL_METERS_PER_UNIT
        check("EchoField EFX initialization");
    }
    static float bounded(float value,float low,float high) {return std::isfinite(value)?std::clamp(value,low,high):low;}
    static int32_t gain_millibels(float gain) {
        return int32_t(std::lround(2000.0f * std::log10(bounded(gain, 1e-5f, 1.0f))));
    }
    void echo_rooms(DjkEalStats& stats) {
        if(!echo_frame) throw std::runtime_error("Missing EchoField snapshot");
        for(size_t i=0;i<4;++i) {
            const auto& r=echo_frame->slots[i]; const auto id=echo_effects[i];
            if(!echo_slots_valid || std::memcmp(&r,&echo_last_slots[i],sizeof(r))) {
                // EFX EAXREVERB tokens and legal ranges (EFX specification).
                auto f=[&](ALenum p,float v,float lo,float hi){effect_f(id,p,bounded(v,lo,hi));};
                f(1,r.density,0,1);f(2,r.diffusion,0,1);f(3,r.gain,0,1);f(4,r.gain_hf,0,1);f(5,r.gain_lf,0,1);
                f(6,r.decay_time,0.1f,20);f(7,r.decay_hf_ratio,0.1f,2);f(8,r.decay_lf_ratio,0.1f,2);
                f(9,r.reflections_gain,0,3.16f);f(10,r.reflections_delay,0,0.3f);effect_fv(id,11,r.reflections_pan);
                f(12,r.late_gain,0,10);f(13,r.late_delay,0,0.1f);effect_fv(id,14,r.late_pan);
                f(15,r.echo_time,0.075f,0.25f);f(16,r.echo_depth,0,1);f(17,r.modulation_time,0.04f,4);f(18,r.modulation_depth,0,1);
                f(19,r.air_absorption_gain_hf,0.892f,1);f(20,r.hf_reference,1000,20000);f(21,r.lf_reference,20,1000);f(22,r.room_rolloff,0,10);
                effect_i(id,AL_EAXREVERB_DECAY_HFLIMIT,r.decay_hf_limit ? AL_TRUE : AL_FALSE);
                slot_i(echo_slots[i],1,ALint(id));echo_last_slots[i]=r;
            }
            const float gain=acoustic_stem==1?0.0f:bounded(echo_frame->slot_gain[i],0,1);
            if(!echo_slots_valid || gain!=echo_last_slot_gain[i]) {
                slot_f(echo_slots[i],0x0002,gain); // AL_EFFECTSLOT_GAIN
                echo_last_slot_gain[i]=gain;
            }
            ++stats.rooms;
        }
        echo_slots_valid=true;
    }
    void echo_source(Source& s,const DjkEalVoice& voice,DjkEalStats& stats) {
        DjkEchoVoice value{};value.id=voice.id;value.direct_gain=value.direct_cutoff=1;
        std::fill_n(value.send_cutoff,4,1.0f);
        const auto index=size_t(&s-sources.data());
        if(!dry_reference() && echo_frame && echo_frame->voices[index].id==voice.id) value=echo_frame->voices[index];
        if(voice.active==3 || acoustic_stem==2) value.direct_gain=0.0f; // dry remains on gameplay mixer
        if(!dry_reference() && voice.ambience_gain_hf > 0.0f) {
            const float hf=bounded(voice.ambience_gain_hf,0.0f,1.0f);
            value.direct_cutoff *= hf;
            for(float& cutoff:value.send_cutoff) cutoff *= hf;
        }
        if(!s.echo_filters[0]) {p_alSourcei(s.source,0x2000A,AL_FALSE);p_alSourcei(s.source,0x2000B,AL_FALSE);p_alSourcei(s.source,0x2000C,AL_FALSE);gen_filters(5,s.echo_filters.data());for(auto f:s.echo_filters) filter_i(f,0x8001,1);s.echo_valid=false;}
        if(!s.echo_valid || value.id!=s.echo_last.id || std::memcmp(&value.direct_gain,&s.echo_last.direct_gain,10*sizeof(float))) {
            auto filter=[&](ALuint id,float gain,float cutoff){filter_f(id,1,bounded(gain,0,1));filter_f(id,2,bounded(cutoff,0,1));};
            filter(s.echo_filters[0],value.direct_gain,value.direct_cutoff);p_alSourcei(s.source,0x20005,ALint(s.echo_filters[0]));
            for(int i=0;i<4;++i) {filter(s.echo_filters[i+1],value.send_gain[i],value.send_cutoff[i]);source_3i(s.source,0x20006,ALint(echo_slots[i]),3-i,ALint(s.echo_filters[i+1]));}
            // Echofield provides the atmospheric gain and cutoff in the
            // snapshot. Additional OpenAL air absorption would overlap it.
            p_alSourcef(s.source,0x20007,0.0f);
            s.echo_last=value;s.echo_valid=true;
        }
        if(value.direct_gain<0.999f || value.direct_cutoff<0.999f) ++stats.filtered_sources;
        bool relative=voice.active==3 || current_debug_mode==4 || current_debug_mode==8;
        if(relative!=s.relative_mode){p_alSourcei(s.source,AL_SOURCE_RELATIVE,relative?AL_TRUE:AL_FALSE);s.relative_mode=relative;}
        std::array<float,3> live_pos{voice.position[0],voice.position[1],voice.position[2]};
        {
            float distance=0; for(int i=0;i<3;++i){const auto d=voice.position[i]-echo_listener[i]; distance+=d*d;}
            distance=std::sqrt(distance);
            if(distance>1e-3f) {
                std::array<float,3> target{};
                for(int i=0;i<3;++i) target[i]=value.redirected?value.position[i]:(voice.position[i]-echo_listener[i])/distance;
                // A sound heard from where it is follows it at once; a
                // rerouted one (and the change to or from it) glides.
                const bool smooth=value.redirected!=0 || s.heard_redirected;
                s.heard_redirected=value.redirected!=0;
                std::array<float,3> dir=target;
                if(smooth) dir=glide(s,target); else {s.heard=target;s.heard_valid=true;}
                for(int i=0;i<3;++i) live_pos[i]=echo_listener[i]+dir[i]*distance;
            }
        }
        const auto pos=openal(live_pos.data());p_alSource3f(s.source,AL_POSITION,relative?0.0f:pos[0],relative?0.0f:pos[1],relative?0.0f:pos[2]);
        if(debug_enabled) {
            auto& d=debug_voices[index];
            d.id=voice.id; d.environment=-1; d.room=-1;
            d.direct_mb=gain_millibels(value.direct_gain); d.direct_hf_mb=gain_millibels(value.direct_cutoff);
            d.diffracted=value.redirected?1u:0u;
            d.echo_source_rays=value.source_rays;
            std::copy(live_pos.begin(),live_pos.end(),d.virtual_position);
            const auto* send=std::max_element(value.send_gain,value.send_gain+4);
            d.send_gain=*send;
            if(d.send_gain>0.0f) d.room=int32_t(send-value.send_gain);
        }
    }
    /// The heard-from direction of `s` moved toward `target` (unit vectors).
    std::array<float,3> glide(Source& s,const std::array<float,3>& target) {
        const float seconds=echo_frame?echo_frame->direction_smoothing:0.0f;
        if(!s.heard_valid || !(seconds>0.0f)) { s.heard=target; s.heard_valid=true; return target; }
        const float a=1.0f-std::exp(-float(DJK_EAL_FRAMES)/float(rate)/seconds);
        std::array<float,3> next{};float length=0;
        for(int i=0;i<3;++i){next[i]=s.heard[i]+(target[i]-s.heard[i])*a;length+=next[i]*next[i];}
        length=std::sqrt(length);
        // Turning right round passes near the listener: take the target then.
        if(length<0.05f) next=target; else for(auto& c:next) c/=length;
        s.heard=next;
        return next;
    }
    /// Stop a source at once and forget its stream (its gain is already 0).
    void hard_stop(Source& s) {
        if(!s.source) return;
        p_alSourceStop(s.source);p_alSourcei(s.source,AL_BUFFER,0);
        s.id=0;s.queued=0;s.next=0;s.buffer_queued.fill(false);
        s.callback_mode=false;s.callback_draining=false;s.callback_read=s.callback_used=0;
        s.ever_started=false;s.pcm_previous_valid=false;s.heard_valid=false;s.satellite_gain=0.0f;s.reflection_delay=0;
    }
    /// A satellite of voice `index`: the same PCM heard from one more
    /// direction, through its own direct filter and no reverb send.
    void satellite(Source& t,const DjkEalVoice& voice,const DjkEchoPath& path,float cutoff,const ReflectionHistory& history) {
        if(!t.source) {
            p_alGenSources(1,&t.source);p_alGenBuffers(3,t.buffers.data());p_alSourcef(t.source,AL_ROLLOFF_FACTOR,0.0f);
            gen_filters(1,t.echo_filters.data());filter_i(t.echo_filters[0],0x8001,1);
            for(int i=0;i<4;++i) source_3i(t.source,0x20006,0,i,0); // AL_AUXILIARY_SEND_FILTER: no slot
            p_alSourcei(t.source,0x2000A,AL_FALSE);p_alSourcei(t.source,0x2000B,AL_FALSE);p_alSourcei(t.source,0x2000C,AL_FALSE);
            p_alSourcef(t.source,0x20007,0.0f);
        }
        if(t.callback_draining) hard_stop(t);
        if(t.id!=voice.id) {
            begin_transport(t,voice.id);
            t.reflection_delay=0;
            t.heard_valid=false;
        }
        filter_f(t.echo_filters[0],1,bounded(path.gain,0,1));filter_f(t.echo_filters[0],2,bounded(cutoff,0,1));
        p_alSourcei(t.source,0x20005,ALint(t.echo_filters[0]));
        t.satellite_gain=path.gain;
        float distance=0; for(int i=0;i<3;++i){const auto d=voice.position[i]-echo_listener[i]; distance+=d*d;}
        distance=std::max(std::sqrt(distance),1.0f);
        const auto heard=glide(t,{path.direction[0],path.direction[1],path.direction[2]});
        std::array<float,3> at{};for(int i=0;i<3;++i) at[i]=echo_listener[i]+heard[i]*distance;
        const auto pos=openal(at.data());p_alSource3f(t.source,AL_POSITION,pos[0],pos[1],pos[2]);
        const auto delay=size_t(std::round(bounded(path.delay,0.0f,float(MAX_EARLY_REFLECTION_MS)/1000.0f)*float(rate)));
        if(delay || t.reflection_delay) {
            std::array<float,DJK_EAL_FRAMES> delayed;
            if(delay) history.read(delay,delayed.data());
            else std::copy_n(voice.pcm,DJK_EAL_FRAMES,delayed.data());
            // A moving path can change its delay between geometry snapshots.
            if(t.reflection_delay && delay!=t.reflection_delay) {
                std::array<float,DJK_EAL_FRAMES> old;
                history.read(t.reflection_delay,old.data());
                for(size_t i=0;i<delayed.size();++i) {
                    const float blend=float(i+1)/float(delayed.size());
                    delayed[i]=old[i]+(delayed[i]-old[i])*blend;
                }
            }
            feed(t,delayed.data(),nullptr);
        } else {
            feed(t,voice.pcm,nullptr);
        }
        t.reflection_delay=delay;
    }
    /// Release a stopped satellite for reuse, retaining its OpenAL resources.
    void recycle_satellite(std::vector<std::unique_ptr<Source>>& voice) {
        hard_stop(*voice.back());
        free_satellites.push_back(std::move(voice.back()));
        voice.pop_back();
    }
    void stop_satellites() {
        for(auto& voice:satellite_sources) while(!voice.empty()) recycle_satellite(voice);
        for(auto& history:reflection_history) history.id=0;
    }
    /// Feed extra directions from the shared pool and fade obsolete ones.
    void satellites_for(size_t index,const DjkEalVoice* voice) {
        const DjkEchoVoice* value=(voice && echo_frame && !dry_reference() && echo_frame->voices[index].id==voice->id)?&echo_frame->voices[index]:nullptr;
        const size_t start=value?std::min<size_t>(value->path_start,DJK_ECHO_PATHS):0;
        const size_t wanted=value?std::min<size_t>(value->paths,DJK_ECHO_PATHS-start):0;
        auto& satellites=satellite_sources[index];
        auto& history=reflection_history[index];
        const auto window=echo_frame?std::min(echo_frame->early_reflection_window_ms,MAX_EARLY_REFLECTION_MS):0u;
        const bool record=voice && window && !dry_reference();
        if(record) {
            if(history.id!=voice->id) {
                history.id=voice->id;
                history.next=history.valid=0;
            }
            history.ensure_capacity((size_t(rate)*window+999)/1000+DJK_EAL_FRAMES+1);
            history.push(voice->pcm);
        } else if(!voice && history.id && !satellites.empty() && history.silent<history.samples.size()+2*DJK_EAL_FRAMES) {
            history.push(nullptr);
        }
        while(satellites.size()>wanted && satellites.back()->satellite_gain==0.0f) recycle_satellite(satellites);
        while(satellites.size()<wanted) {
            if(satellites_allocated-free_satellites.size()>=satellite_limit) break;
            if(!free_satellites.empty()) {
                satellites.push_back(std::move(free_satellites.back()));
                free_satellites.pop_back();
            } else {
                satellites.push_back(std::make_unique<Source>());
                ++satellites_allocated;
            }
        }
        static const std::array<float,DJK_EAL_FRAMES> silence{};
        for(size_t k=0;k<satellites.size();++k) {
            auto& t=*satellites[k];
            if(k<wanted) {
                const auto& path=echo_frame->paths[start+k];
                float cutoff=path.cutoff;
                if(voice->ambience_gain_hf>0.0f) cutoff*=bounded(voice->ambience_gain_hf,0.0f,1.0f);
                satellite(t,*voice,path,cutoff,history);
            } else if(!voice && t.reflection_delay && history.id==t.id && history.silent<=t.reflection_delay+2*DJK_EAL_FRAMES) {
                std::array<float,DJK_EAL_FRAMES> delayed;
                history.read(t.reflection_delay,delayed.data());
                feed(t,delayed.data(),nullptr);
            } else if(t.satellite_gain>0.0f) {
                filter_f(t.echo_filters[0],1,0.0f);p_alSourcei(t.source,0x20005,ALint(t.echo_filters[0]));
                t.satellite_gain=0.0f;
                feed(t,voice?voice->pcm:silence.data(),nullptr);
            }
        }
        if(voice && !record) history.id=0;
        if(debug_enabled) debug_voices[index].echo_paths=uint32_t(std::min(wanted,satellites.size()));
    }
    std::array<Source,DJK_EAL_VOICES> sources{};
    // OpenAL's PCM callback retains the Source address while it plays.
    std::array<std::vector<std::unique_ptr<Source>>,DJK_EAL_VOICES> satellite_sources{};
    std::array<ReflectionHistory,DJK_EAL_VOICES> reflection_history{};
    std::vector<std::unique_ptr<Source>> free_satellites;
    size_t satellites_allocated=0;
    size_t satellite_limit=0;
    // s_positionalAudioDebug: written only while debug_enabled.
    bool debug_enabled=false;
    std::array<DjkEalDebugVoice,DJK_EAL_VOICES> debug_voices{};
    std::array<EMPoint,4> debug_room_aperture{};
    std::array<bool,4> debug_room_has_aperture{};
    static void jka(const EMPoint& p,float* out) { out[0]=p.fX; out[1]=p.fZ; out[2]=p.fY; }
    void debug(DjkEalDebug& out) {
        out={};
        out.listener_environment=listener_environment;
        out.echo_mode=echo_mode?1u:0u;
        const auto primary=std::find(environments.begin(),environments.end(),listener_environment)-environments.begin();
        for(size_t i=0;i<4;++i) {
            auto& r=out.rooms[i];
            r.environment=echo_mode?int32_t(i):environments[i];
            r.active=echo_mode?(echo_slots_valid?1u:0u):(room_active[i]?1u:0u);
            r.primary=(!echo_mode && ptrdiff_t(i)==primary)?1u:0u;
            r.has_aperture=debug_room_has_aperture[i]?1u:0u;
            jka(debug_room_aperture[i],r.aperture);
            if(last_pan_valid[i]) { r.pan[0]=last_pan[i].x; r.pan[1]=last_pan[i].y; r.pan[2]=last_pan[i].z; }
            if(echo_mode) {
                const auto& e=echo_last_slots[i];
                r.decay_time=e.decay_time; r.decay_hf_ratio=e.decay_hf_ratio;
                r.reflections_delay=e.reflections_delay; r.reverb_delay=e.late_delay;
                r.room_mb=gain_millibels(e.gain); r.room_hf_mb=gain_millibels(e.gain_hf);
                r.reflections_mb=gain_millibels(std::min(e.reflections_gain,1.0f)); r.reverb_mb=gain_millibels(std::min(e.late_gain,1.0f));
            } else if(r.active && environments[i]>=-1) {
                EAXListenerProperties p{};
                if(manager.GetEnvironmentAttributes(environments[i],p)==0) {
                    r.size=p.flEnvironmentSize; r.decay_time=p.flDecayTime; r.decay_hf_ratio=p.flDecayHFRatio;
                    r.reflections_delay=p.flReflectionsDelay; r.reverb_delay=p.flReverbDelay;
                    r.room_mb=p.lRoom; r.room_hf_mb=p.lRoomHF; r.reflections_mb=p.lReflections; r.reverb_mb=p.lReverb;
                }
            }
        }
        std::copy(debug_voices.begin(),debug_voices.end(),out.voices);
        for(const auto& [env,list]:apertures) for(const auto& a:list) {
            if(out.aperture_count==DJK_EAL_DEBUG_APERTURES) break;
            auto& d=out.apertures[out.aperture_count++];
            d.environment=env; jka(a.a,d.a); jka(a.b,d.b);
        }
        out.reserved=1; // snapshot completed; exception path clears this
    }
    std::array<int,4> environments{{-999,-998,-999,-999}};
    std::map<int,std::vector<Aperture>> apertures;
    SourceAttributes default_model{};
    EAXSOURCEPROPERTIES default_properties{};
    std::map<std::string,int32_t> file_models;
    std::array<bool,4> room_active{};
    int listener_environment=-1;
    // Lifetime counters reset on a debug-mode switch (not every render block).
    uint32_t queue_starves=0;
    uint32_t unexpected_restarts=0;
    uint32_t multiple_processed=0;
    uint32_t buffer_reuse=0;
    float max_pcm_edge=0.0f;
    float max_output_edge=0.0f;
    std::array<float,2> previous_output{};
    bool previous_output_valid=false;
    uint32_t acoustic_stem=0;
    uint32_t current_debug_mode=0;
    uint32_t last_debug_mode=UINT32_MAX;
    int last_primary=-1;
    std::array<int32_t,4> last_volume{{INT32_MIN,INT32_MIN,INT32_MIN,INT32_MIN}};
    std::array<EAXVECTOR,4> last_pan{};
    std::array<bool,4> last_pan_valid{};
    // Dynamic loading keeps native EAL optional; absence preserves legacy audio.
#define AL_FN(name) decltype(&name) p_##name=nullptr
    AL_FN(alGetError); AL_FN(alIsExtensionPresent); AL_FN(alGetProcAddress);
    AL_FN(alGenSources); AL_FN(alDeleteSources); AL_FN(alGenBuffers); AL_FN(alDeleteBuffers);
    AL_FN(alSourcei); AL_FN(alSourcef); AL_FN(alSource3f); AL_FN(alSourcePlay); AL_FN(alSourceStop);
    AL_FN(alGetSourcei); AL_FN(alSourceQueueBuffers); AL_FN(alSourceUnqueueBuffers); AL_FN(alBufferData);
    AL_FN(alListenerfv); AL_FN(alDistanceModel); AL_FN(alDopplerFactor);
    AL_FN(alcGetProcAddress); AL_FN(alcCreateContext); AL_FN(alcDestroyContext); AL_FN(alcCloseDevice); AL_FN(alcGetError); AL_FN(alcGetIntegerv);
#undef AL_FN
    LPALCLOOPBACKOPENDEVICESOFT loop_open=nullptr;
    LPALCRENDERSAMPLESSOFT render=nullptr;
    LPALBUFFERCALLBACKSOFT callback_buffer=nullptr;
    PFNALCSETTHREADCONTEXTPROC make=nullptr;
    LPALCRESETDEVICESOFT reset=nullptr;
    EAXSet set=nullptr;
    EAXGet get=nullptr;

    template<class T> T symbol(const char* name) {
        auto value=GetProcAddress(module,name);
        if(!value) throw std::runtime_error(std::string("OpenAL missing ")+name);
        return reinterpret_cast<T>(value);
    }
    template<class T> T extension(const char* name) {
        auto value=p_alcGetProcAddress(device,name);
        if(!value) throw std::runtime_error(std::string("OpenAL missing ")+name);
        return reinterpret_cast<T>(value);
    }
    template<class T> void eax(const GUID& guid, ALuint property, ALuint source, const T& value) {
        auto result=set(&guid,property,source,const_cast<T*>(&value),sizeof(value));
        if(result!=AL_NO_ERROR) throw std::runtime_error("OpenAL EAX property "+std::to_string(property)+" failed: "+std::to_string(result));
    }
    void check(const char* operation) {
        auto al=p_alGetError(); auto alc=p_alcGetError(device);
        if(al || alc) throw std::runtime_error(std::string(operation)+": AL "+std::to_string(al)+", ALC "+std::to_string(alc));
    }
    ~Scene() {
        if(context && make) {
            make(context);
            for(auto& s:sources) if(s.source) {
                p_alSourceStop(s.source); p_alDeleteSources(1,&s.source);
                p_alDeleteBuffers(3,s.buffers.data());
                if(echo_mode && delete_filters && s.echo_filters[0]) delete_filters(5,s.echo_filters.data());
            }
            const auto delete_satellite=[&](const Source& t) {
                if(!t.source) return;
                p_alSourceStop(t.source); p_alDeleteSources(1,&t.source);
                p_alDeleteBuffers(3,t.buffers.data());
                if(delete_filters && t.echo_filters[0]) delete_filters(1,t.echo_filters.data());
            };
            for(const auto& voice:satellite_sources) for(const auto& t:voice) delete_satellite(*t);
            for(const auto& t:free_satellites) delete_satellite(*t);
            if(echo_mode && delete_slots && echo_slots[0]) delete_slots(4,echo_slots.data());
            if(echo_mode && delete_effects && echo_effects[0]) delete_effects(4,echo_effects.data());
            make(nullptr); p_alcDestroyContext(context);
        }
        if(device && p_alcCloseDevice) p_alcCloseDevice(device);
        if(module) FreeLibrary(module);
    }
    std::array<ALCint,13> context_attributes(bool hrtf_enabled) const {
        return {ALC_FORMAT_CHANNELS_SOFT,ALC_STEREO_SOFT,ALC_FORMAT_TYPE_SOFT,ALC_FLOAT_SOFT,
            ALC_FREQUENCY,static_cast<ALCint>(rate),ALC_MAX_AUXILIARY_SENDS,4,ALC_HRTF_SOFT,hrtf_enabled?ALC_TRUE:ALC_FALSE,
            echo_mode?ALC_MONO_SOURCES:0,DJK_EAL_VOICES+DJK_ECHO_PATHS,0};
    }
    void update_satellite_limit() {
        if(!echo_mode) return;
        ALCint mono_sources=0;
        p_alcGetIntegerv(device,ALC_MONO_SOURCES,1,&mono_sources);
        satellite_limit=std::clamp(mono_sources-DJK_EAL_VOICES,0,DJK_ECHO_PATHS);
    }
    void initialize(const uint16_t* path,const uint8_t* bytes,uint32_t size,uint32_t sample_rate) {
        rate=sample_rate;
        module=LoadLibraryExW(reinterpret_cast<const wchar_t*>(path),nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
        if(!module) throw std::runtime_error("OpenALSoft.x86_64.dll or its Microsoft runtime dependencies are unavailable");
#define LOAD(name) p_##name=symbol<decltype(p_##name)>(#name)
        LOAD(alGetError);LOAD(alIsExtensionPresent);LOAD(alGetProcAddress);
        LOAD(alGenSources);LOAD(alDeleteSources);LOAD(alGenBuffers);LOAD(alDeleteBuffers);
        LOAD(alSourcei);LOAD(alSourcef);LOAD(alSource3f);LOAD(alSourcePlay);LOAD(alSourceStop);
        LOAD(alGetSourcei);LOAD(alSourceQueueBuffers);LOAD(alSourceUnqueueBuffers);LOAD(alBufferData);
        LOAD(alListenerfv);LOAD(alDistanceModel);LOAD(alDopplerFactor);
        LOAD(alcGetProcAddress);LOAD(alcCreateContext);LOAD(alcDestroyContext);LOAD(alcCloseDevice);LOAD(alcGetError);LOAD(alcGetIntegerv);
#undef LOAD
        loop_open=extension<LPALCLOOPBACKOPENDEVICESOFT>("alcLoopbackOpenDeviceSOFT");
        device=loop_open(nullptr);
        if(!device) throw std::runtime_error("OpenAL loopback device unavailable");
        make=extension<PFNALCSETTHREADCONTEXTPROC>("alcSetThreadContext");
        render=extension<LPALCRENDERSAMPLESSOFT>("alcRenderSamplesSOFT");
        reset=extension<LPALCRESETDEVICESOFT>("alcResetDeviceSOFT");
        echo_mode=size==0 && bytes==nullptr;
        const auto attributes=context_attributes(false);
        context=p_alcCreateContext(device,attributes.data());
        if(!context || !make(context)) throw std::runtime_error("OpenAL EAL context unavailable");
        if(p_alIsExtensionPresent("AL_SOFT_callback_buffer"))
            callback_buffer=reinterpret_cast<LPALBUFFERCALLBACKSOFT>(p_alGetProcAddress("alBufferCallbackSOFT"));
        if(echo_mode) {
            free_satellites.reserve(DJK_ECHO_PATHS);
            update_satellite_limit();
            echo_init();
            return;
        }
        if(!p_alIsExtensionPresent("EAX4.0")) throw std::runtime_error("OpenAL runtime lacks EAX 4.0");
        get=reinterpret_cast<EAXGet>(p_alGetProcAddress("EAXGet"));
        set=reinterpret_cast<EAXSet>(p_alGetProcAddress("EAXSet"));
        if(!set || !get) throw std::runtime_error("OpenAL missing EAXSet");
        std::istringstream data(std::string(reinterpret_cast<const char*>(bytes),size),std::ios::binary);
        if(manager.LoadDataSetFromMemory(data)!=0) throw std::runtime_error("EalMan rejected the EAL dataset (JKA EAL 3.0 required)");
        manager.GetSourceAttributes(-1,default_model);
        // dsrc is the editor template for authored models, not an instruction
        // to replace the runtime defaults of every game-created source.
        ALuint probe=0; p_alGenSources(1,&probe);
        if(get(&source_id,EAXSOURCE_ALLPARAMETERS,probe,&default_properties,sizeof(default_properties))!=AL_NO_ERROR)
            throw std::runtime_error("OpenAL EAX default source query failed");
        p_alDeleteSources(1,&probe);
        read_file_models(bytes,size);
        p_alDistanceModel(AL_NONE); // JKA distance/channel gain is in the PCM send.
        p_alDopplerFactor(0.0f); // Demo/source pitch is already in the PCM clock.
        EAXFXSLOTPROPERTIES slot{reverb_id,0,EAXFXSLOT_LOCKED,EAXFXSLOTFLAGS_ENVIRONMENT};
        // EAX4 reserves slot 0 for reverb and slot 1 for chorus. Soft rejects
        // reloading those legacy slots; rooms use the existing slot 0 plus 2/3.
        for(int i=2;i<4;++i) eax(slots[i],EAXFXSLOT_ALLPARAMETERS,0,slot);
        eax(slots[0],EAXFXSLOT_FLAGS,0,uint32_t(EAXFXSLOTFLAGS_ENVIRONMENT));
        read_apertures();
        check("EAL scene initialization");
    }
    static std::string canonical(std::string name) {
        std::replace(name.begin(),name.end(),'\\','/');
        std::transform(name.begin(),name.end(),name.begin(),[](unsigned char c){return char(std::tolower(c));});
        return name;
    }
    void read_file_models(const uint8_t* bytes,uint32_t size) {
        // EalMan exposes model names but not the associated FILS paths.
        // Read only bounded source-list paths; geometry remains EalMan-owned.
        auto word=[&](size_t i) { uint32_t n=0;std::memcpy(&n,bytes+i,4);return n; };
        for(size_t at=12;at+8<=size;) {
            size_t end=at+8+word(at+4); if(end>size) break;
            if(end>=at+12 && !std::memcmp(bytes+at,"LIST",4) && !std::memcmp(bytes+at+8,"srcp",4)) {
                uint32_t count=0;
                for(size_t p=at+12;p+8<=end;) {
                    size_t n=word(p+4),next=p+8+n; if(next>end) break;
                    if(!std::memcmp(bytes+p,"num ",4) && n==4) count=word(p+8);
                    if(!std::memcmp(bytes+p,"fils",4) && count<=n/260) for(uint32_t i=0;i<count;++i) {
                        const char* text=reinterpret_cast<const char*>(bytes+p+8+i*260);
                        auto path=canonical(std::string(text,strnlen(text,260)));
                        if(!path.empty()) file_models.emplace(path,int32_t(i));
                    }
                    p=next+(n&1);
                }
            }
            at=end+(word(at+4)&1);
        }
    }
    void sanitize(EAXSOURCEPROPERTIES& p) {
        auto f=[](float v,float lo,float hi,float fallback){return std::isfinite(v)?std::clamp(v,lo,hi):fallback;};
        for(auto v:{&p.lDirect,&p.lRoom}) *v=std::clamp(*v,-10000,1000);
        for(auto v:{&p.lDirectHF,&p.lRoomHF,&p.lObstruction,&p.lOcclusion,&p.lExclusion,&p.lOutsideVolumeHF}) *v=std::clamp(*v,-10000,0);
        p.flObstructionLFRatio=f(p.flObstructionLFRatio,0,1,0);
        p.flOcclusionLFRatio=f(p.flOcclusionLFRatio,0,1,.25f);
        p.flOcclusionRoomRatio=f(p.flOcclusionRoomRatio,0,10,1.5f);
        p.flOcclusionDirectRatio=f(p.flOcclusionDirectRatio,0,10,1);
        p.flExclusionLFRatio=f(p.flExclusionLFRatio,0,1,1);
        p.flRoomRolloffFactor=f(p.flRoomRolloffFactor,0,10,0);
        p.flAirAbsorptionFactor=f(p.flAirAbsorptionFactor,0,10,0);
        p.ulFlags &= EAXSOURCEFLAGS_DIRECTHFAUTO | EAXSOURCEFLAGS_ROOMHFAUTO;
    }
    void read_apertures() {
        // Pair aperture endpoints by their acoustic environment, not instance order.
        for(int i=0;i<64;++i) {
            std::map<int,std::vector<EMPoint>> ends[2];
            bool valid=true;
            for(int side=0;side<2;++side) {
                int32_t id=0,count=0;
                const auto name="Aperture"+std::to_string(i)+(side?"b":"a");
                if(manager.GetSourceID(name,id)!=0 || manager.GetSourceNumInstances(id,count)!=0) { valid=false; break; }
                for(int j=0;j<count;++j) {
                    EMPoint p{}; int32_t env=-1;
                    if(manager.GetSourceInstancePos(id,j,p)!=0 || manager.GetListenerDynamicAttributes(0,p,env,0)!=0) continue;
                    ends[side][env].push_back(p);
                }
            }
            if(!valid) break;
            for(const auto& [env,a_list]:ends[0]) {
                auto found=ends[1].find(env); if(found==ends[1].end()) continue;
                // Several acoustic subspaces may share a preset ID. Retain
                // every instance pair in authored order instead of rejecting
                // duplicate preset IDs (present in retail t3_byss).
                const auto& b_list=found->second;
                for(size_t j=0;j<std::min(a_list.size(),b_list.size());++j) {
                    const auto a=a_list[j],b=b_list[j];
                    apertures[env].push_back({a,b,{(a.fX+b.fX)*.5f,(a.fY+b.fY)*.5f,(a.fZ+b.fZ)*.5f}});
                }
            }
        }
    }
    const Aperture* nearest_aperture(int env,EMPoint listener) const {
        auto it=apertures.find(env); if(it==apertures.end()) return nullptr;
        const Aperture* nearest=nullptr; float closest=1e30f;
        for(const auto& a:it->second) { const auto d=distance(a.center,listener); if(d<closest) { closest=d; nearest=&a; } }
        return nearest;
    }
    void rooms(const DjkEalFrame& frame,DjkEalStats& stats) {
        const auto listener=eagle(frame.listener);
        if(manager.GetListenerDynamicAttributes(0,listener,listener_environment,EMFLAG_LOCKPOSITION)!=0)
            throw std::runtime_error("EalMan listener query failed");
        std::vector<std::pair<float,int>> nearby;
        for(const auto& [env,_]:apertures) if(env!=listener_environment) {
            if(auto a=nearest_aperture(env,listener)) nearby.emplace_back(distance(a->center,listener),env);
        }
        // A room may have no aperture tags. Still give its audible sources
        // their own reverb whenever the finite EAX4 room budget permits.
        for(const auto& voice:frame.voices) if(voice.active) {
            int32_t env=-1;
            if(manager.GetListenerDynamicAttributes(0,eagle(voice.position),env,0)!=0 || env==listener_environment) continue;
            if(std::any_of(nearby.begin(),nearby.end(),[&](auto item){return item.second==env;})) continue;
            nearby.emplace_back(distance(eagle(voice.position),listener),env);
        }
        std::sort(nearby.begin(),nearby.end());
        std::array<int,3> wanted{{listener_environment,-999,-999}};
        for(size_t i=0;i<std::min<size_t>(2,nearby.size());++i) wanted[i+1]=nearby[i].second;
        for(int env:wanted) if(env!=-999 && std::find(environments.begin(),environments.end(),env)==environments.end()) {
            auto free=std::find_if(environments.begin(),environments.end(),[&](int e){return e==-999 || (e!=-998 && std::find(wanted.begin(),wanted.end(),e)==wanted.end());});
            if(free==environments.end()) throw std::runtime_error("No EAX room slot available");
            EAXListenerProperties properties{};
            if(manager.GetEnvironmentAttributes(env,properties)!=0) throw std::runtime_error("EalMan reverb query failed");
            static_assert(sizeof(properties)==sizeof(EAXREVERBPROPERTIES));
            const auto index=std::distance(environments.begin(),free);
            eax(slots[index],EAXREVERB_ALLPARAMETERS,0,properties);
            last_pan_valid[index]=false;
            *free=env;
        }
        auto primary=std::find(environments.begin(),environments.end(),listener_environment)-environments.begin();
        if(current_debug_mode!=3 || last_primary!=int(primary)) {
            eax(context_id,EAXCONTEXT_PRIMARYFXSLOTID,0,slots[primary]);
            last_primary=int(primary);
        }
        for(size_t i=0;i<environments.size();++i) {
            const int env=environments[i]; const bool active=env!=-999 && std::find(wanted.begin(),wanted.end(),env)!=wanted.end();
            const int32_t volume=active?0:-10000;
            if(current_debug_mode!=3 || last_volume[i]!=volume) {
                eax(slots[i],EAXFXSLOT_VOLUME,0,volume);
                last_volume[i]=volume;
            }
            room_active[i]=active;
            if(debug_enabled) debug_room_has_aperture[i]=false;
            if(!active) continue;
            ++stats.rooms;
            auto aperture=nearest_aperture(env,listener);
            if(!aperture) continue; // Retain the authored preset pan in rooms without apertures.
            if(debug_enabled) { debug_room_has_aperture[i]=true; debug_room_aperture[i]=aperture->center; }
            const float p1[3]={aperture->a.fX-listener.fX,aperture->a.fZ-listener.fZ,aperture->a.fY-listener.fY};
            const float p2[3]={aperture->b.fX-listener.fX,aperture->b.fZ-listener.fZ,aperture->b.fY-listener.fY};
            const float l1=std::sqrt(p1[0]*p1[0]+p1[1]*p1[1]+p1[2]*p1[2]);
            const float l2=std::sqrt(p2[0]*p2[0]+p2[1]*p2[1]+p2[2]*p2[2]);
            const float cosine=(l1*l2>1e-6f)?(p1[0]*p2[0]+p1[1]*p2[1]+p1[2]*p2[2])/(l1*l2):1.0f;
            const float angle=std::acos(std::clamp(cosine,-1.0f,1.0f));
            const float spread=angle>1e-5f?2.0f*std::sin(angle*0.5f)/angle:1.0f;
            const float magnitude=env==listener_environment?-(1.0f-spread):spread;
            const float delta[3]={aperture->center.fX-listener.fX,aperture->center.fZ-listener.fZ,aperture->center.fY-listener.fY};
            const float right[3]={frame.ahead[1]*frame.up[2]-frame.ahead[2]*frame.up[1],frame.ahead[2]*frame.up[0]-frame.ahead[0]*frame.up[2],frame.ahead[0]*frame.up[1]-frame.ahead[1]*frame.up[0]};
            auto dot=[&](const float* a){return delta[0]*a[0]+delta[1]*a[1]+delta[2]*a[2];};
            std::array<float,3> pan{{dot(right),dot(frame.up),-dot(frame.ahead)}};
            const float len=length(pan); if(len>1e-6f) for(auto& v:pan) v*=magnitude/len;
            else pan.fill(0.0f);
            EAXVECTOR value{pan[0],pan[1],pan[2]};
            if(current_debug_mode!=3 || !last_pan_valid[i] || std::memcmp(&last_pan[i],&value,sizeof(value))) {
                eax(slots[i],EAXREVERB_REFLECTIONSPAN,0,value);
                eax(slots[i],EAXREVERB_REVERBPAN,0,value);
                last_pan[i]=value;
                last_pan_valid[i]=true;
            }
            ++stats.directional_rooms;
        }
    }
    // Production EAX (mode 0) uses the clean callback transport when available.
    // Mode 9 explicitly retains the original queue for A/B regression testing.
    // Gracefully retain legacy queuing if an older OpenAL Soft lacks the extension.
    bool callback_reference() const { return current_debug_mode==7 || current_debug_mode==8 || (current_debug_mode==0 && callback_buffer); }
    bool dry_reference() const { return current_debug_mode==2 || current_debug_mode==4 || current_debug_mode==5 || current_debug_mode==6 || current_debug_mode==8; }
    void mark_unqueued(Source& s,ALuint b) {
        for(size_t i=0;i<s.buffers.size();++i) if(s.buffers[i]==b) {
            s.buffer_queued[i]=false;
            return;
        }
        throw std::runtime_error("EAL received unknown OpenAL buffer ID");
    }
    /// A new stream on `s`: its OpenAL queue (or callback FIFO) starts over
    /// with one block of silence ahead of the game PCM.
    void begin_transport(Source& s,uint64_t id) {
            p_alSourceStop(s.source); p_alSourcei(s.source,AL_BUFFER,0); s.queued=0; s.next=0; s.id=id;
            s.buffer_queued.fill(false); s.ever_started=false; s.pcm_previous_valid=false; s.tone_sample_index=0;
            s.callback_mode=callback_reference();
            s.callback_draining=false;
            s.callback_tail=0;
            s.callback_tone=current_debug_mode==8;
            s.callback_tone_sample=0;
            s.callback_rate=rate;
            s.callback_read=s.callback_used=0;
            s.telemetry=&telemetry;
            std::array<float,DJK_EAL_FRAMES> silence{};
            if(s.callback_mode) {
                // Keep EAX and positional AL rendering; only substitute the
                // input transport. Callback buffers are supported by OpenAL
                // Soft builds that also implement the current EAX backend.
                if(!callback_buffer) throw std::runtime_error("OpenAL Soft lacks AL_SOFT_callback_buffer; cannot run EAL debug mode 7/8");
                callback_buffer(s.buffers[0],AL_FORMAT_MONO_FLOAT32,ALsizei(rate),source_pcm_callback,&s);
                p_alSourcei(s.source,AL_BUFFER,ALint(s.buffers[0]));
                if(!s.callback_tone) callback_append(s,silence.data()); // Preserve one-block preroll for game PCM.
            } else {
                // Clear a prior callback registration before using this buffer
                // with the ordinary queue path again.
                // Modes 0-5 keep one queued silent block. Mode 6 keeps two.
                const unsigned preroll = current_debug_mode==6 ? 2u : 1u;
                for(unsigned i=0;i<preroll;++i) {
                    p_alBufferData(s.buffers[i],AL_FORMAT_MONO_FLOAT32,silence.data(),sizeof(silence),rate);
                    p_alSourceQueueBuffers(s.source,1,&s.buffers[i]);
                    s.buffer_queued[i]=true;
                    ++s.queued;
                }
                s.next=preroll;
            }
            s.heard_valid=false;
    }
    void stream(Source& s,const DjkEalVoice& voice,DjkEalStats& stats) {
        if(!s.source) { p_alGenSources(1,&s.source); p_alGenBuffers(3,s.buffers.data()); p_alSourcef(s.source,AL_ROLLOFF_FACTOR,0.0f); }
        if(s.id!=voice.id) {
            begin_transport(s,voice.id);
            s.properties_valid=false; s.send_valid=false; s.active_sends_valid=false; s.model={}; s.model.ulInsideConeAngle=360; s.model.ulOutsideConeAngle=360; s.model.fConeZdir=-1; s.base=default_properties;
            s.echo_valid=false;
            if(!echo_mode) {
            int32_t id=0;
            const auto name=canonical(std::string(voice.name,strnlen(voice.name,sizeof(voice.name))));
            const auto model=file_models.find(name);
            if(model!=file_models.end()) id=model->second;
            if(model!=file_models.end() || manager.GetSourceID(name,id)==0) {
                if(manager.GetSourceAttributes(id,s.model)==0) std::memcpy(&s.base,&s.model.eaxAttributes,sizeof(s.base));
            }
            }
        }
        if(echo_mode) echo_source(s,voice,stats);
        else {
        auto props=s.base;
        static_assert(sizeof(props)==sizeof(s.model.eaxAttributes));
        // PCM already carries JKA distance/volume and presentation pitch.
        props.flRolloffFactor=0.0f; props.flDopplerFactor=0.0f;
        sanitize(props);
        if(dry_reference()) {
            // Reference dry path: retain native OpenAL buffering, panning and
            // source time, but remove EAX sends and authored EAX filtering.
            props=default_properties;
            props.flRolloffFactor=0.0f;
            props.flDopplerFactor=0.0f;
            sanitize(props);
        }
        EMPoint virtual_position{};
        const auto position=eagle(voice.position);
        auto authored=props;
        const uint32_t diffraction_flags = echo_frame && echo_frame->disable_authored_diffraction
            ? EMFLAG_NODIFFRACTION : 0;
        if(!dry_reference() && manager.GetSourceDynamicAttributes(0,position,props.lObstruction,props.flObstructionLFRatio,
            props.lOcclusion,props.flOcclusionLFRatio,props.flOcclusionRoomRatio,virtual_position,diffraction_flags)!=0)
            throw std::runtime_error("EalMan source query failed");
        if(debug_enabled && !dry_reference()) {
            auto& raw=debug_voices[size_t(&s-sources.data())];
            raw.raw_valid=1;
            raw.raw_obstruction_mb=props.lObstruction;
            raw.raw_occlusion_mb=props.lOcclusion;
            raw.raw_obstruction_lf=props.flObstructionLFRatio;
            raw.raw_occlusion_lf=props.flOcclusionLFRatio;
            raw.raw_occlusion_room=props.flOcclusionRoomRatio;
            jka(virtual_position,raw.raw_virtual_position);
            raw.raw_diffraction_flags=diffraction_flags;
        }
        props.lObstruction=std::min(props.lObstruction,authored.lObstruction);
        props.lOcclusion=std::min(props.lOcclusion,authored.lOcclusion);
        if(authored.lObstruction) props.flObstructionLFRatio=std::max(props.flObstructionLFRatio,authored.flObstructionLFRatio);
        if(authored.lOcclusion) {
            props.flOcclusionLFRatio=std::max(props.flOcclusionLFRatio,authored.flOcclusionLFRatio);
            props.flOcclusionRoomRatio=std::max(props.flOcclusionRoomRatio,authored.flOcclusionRoomRatio);
        }
        // Compare only for diagnostics; rendering always uses diffraction-enabled results.
        int32_t ob=0,oc=0;float ob_lf=0,oc_lf=0,room=0;EMPoint ignored{};
        if(!dry_reference())
            manager.GetSourceDynamicAttributes(0,position,ob,ob_lf,oc,oc_lf,room,ignored,EMFLAG_NODIFFRACTION);
        const bool authored_diffraction = std::min(oc,authored.lOcclusion)!=props.lOcclusion
            || std::min(ob,authored.lObstruction)!=props.lObstruction;
        if(authored_diffraction) ++stats.diffracted_sources;
        // EalMan owns the direct path whenever it resolves authored blocking
        // or diffraction. Supplement otherwise with live mover/liquid results.
        // The authored room sends are still taken from EalMan below.
        if(!dry_reference() && echo_frame && !authored_diffraction && !props.lObstruction && !props.lOcclusion) {
            const auto& dynamic = echo_frame->voices[size_t(&s-sources.data())];
            if(dynamic.id==voice.id) {
                props.lDirect = std::clamp(props.lDirect + gain_millibels(dynamic.direct_gain), -10000, 1000);
                props.lDirectHF = std::clamp(props.lDirectHF + gain_millibels(dynamic.direct_cutoff), -10000, 0);
            }
        }
        if(!dry_reference() && voice.ambience_gain_hf > 0.0f) {
            props.lDirectHF = std::clamp(props.lDirectHF + gain_millibels(voice.ambience_gain_hf), -10000, 0);
        }
        int32_t env=-1;
        if(!dry_reference()) manager.GetListenerDynamicAttributes(0,position,env,0);
        int routed=-1;
        for(int i=0;i<4;++i) if(room_active[i] && environments[i]==env) routed=i;
        const auto slot=routed<0?primary_id:slots[routed];
        EAXACTIVEFXSLOTS sends{};
        if(!dry_reference()) sends.guidActiveFXSlots[0]=slot;
        if(current_debug_mode!=3 || !s.active_sends_valid || std::memcmp(&sends,&s.active_sends,sizeof(sends))) {
            eax(source_id,EAXSOURCE_ACTIVEFXSLOTID,s.source,sends);
            s.active_sends=sends;
            s.active_sends_valid=true;
        }
        props.lExclusion=std::clamp(props.lExclusion+(env==listener_environment?0:-1000),-10000,0);
        if(props.lObstruction || props.lOcclusion || props.lDirectHF || props.lRoomHF || props.lExclusion) ++stats.filtered_sources;
        // Global EAX occlusion/exclusion only affect the primary send. Put
        // those attributes on the actual receiving room, including its direct
        // path ratio, so separate room routing cannot bypass the filters.
        if(!dry_reference()) {
            const auto primary=std::find(environments.begin(),environments.end(),listener_environment)-environments.begin();
            EAXSOURCEALLSENDPROPERTIES send{slots[routed<0?primary:routed],0,0,
                props.lOcclusion,props.flOcclusionLFRatio,props.flOcclusionRoomRatio,props.flOcclusionDirectRatio,
                props.lExclusion,props.flExclusionLFRatio};
            if(!s.send_valid || std::memcmp(&send,&s.send,sizeof(send))) {
                eax(source_id,EAXSOURCE_ALLSENDPARAMETERS,s.source,send);s.send=send;s.send_valid=true;
            }
        }
        if(debug_enabled) {
            auto& d=debug_voices[size_t(&s-sources.data())];
            const auto primary=int(std::find(environments.begin(),environments.end(),listener_environment)-environments.begin());
            d.id=voice.id; d.environment=env; d.room=routed<0?primary:routed;
            d.direct_mb=props.lDirect; d.direct_hf_mb=props.lDirectHF;
            d.obstruction_mb=props.lObstruction; d.obstruction_lf=props.flObstructionLFRatio;
            d.occlusion_mb=props.lOcclusion; d.occlusion_lf=props.flOcclusionLFRatio; d.occlusion_room=props.flOcclusionRoomRatio;
            d.exclusion_mb=props.lExclusion;
            d.diffracted=authored_diffraction?1u:0u;
            if(authored_diffraction) jka(virtual_position,d.virtual_position);
        }
        props.lOcclusion=0;props.lExclusion=0;
        if(!s.properties_valid || std::memcmp(&props,&s.properties,sizeof(props))) {
            eax(source_id,EAXSOURCE_ALLPARAMETERS,s.source,props); s.properties=props; s.properties_valid=true;
        }
        // Mode 4 leaves OpenAL queue/loopback intact but removes spatialization.
        if(s.relative_mode!=(current_debug_mode==4 || current_debug_mode==8)) {
            p_alSourcei(s.source,AL_SOURCE_RELATIVE,(current_debug_mode==4 || current_debug_mode==8)?AL_TRUE:AL_FALSE);
            s.relative_mode=current_debug_mode==4 || current_debug_mode==8;
        }
        const auto alpos=openal(voice.position);
        p_alSource3f(s.source,AL_POSITION,(current_debug_mode==4 || current_debug_mode==8)?0.0f:alpos[0],(current_debug_mode==4 || current_debug_mode==8)?0.0f:alpos[1],(current_debug_mode==4 || current_debug_mode==8)?0.0f:alpos[2]);
        p_alSourcef(s.source,AL_CONE_INNER_ANGLE,dry_reference()?360.0f:std::clamp(float(s.model.ulInsideConeAngle),0.0f,360.0f));
        p_alSourcef(s.source,AL_CONE_OUTER_ANGLE,dry_reference()?360.0f:std::clamp(float(s.model.ulOutsideConeAngle),0.0f,360.0f));
        p_alSourcef(s.source,AL_CONE_OUTER_GAIN,dry_reference()?1.0f:std::clamp(std::pow(10.0f,s.model.lConeOutsideVolume/2000.0f),0.0f,1.0f));
        p_alSource3f(s.source,AL_DIRECTION,s.model.fConeXdir,s.model.fConeYdir,-s.model.fConeZdir);
        }
        feed(s,voice.pcm,&stats);
    }
    /// One block of PCM into the source's queue or callback FIFO; starts it.
    void feed(Source& s,const float* input,DjkEalStats* stats) {
        if(s.callback_mode) {
            const float* pcm=input;
            std::array<float,DJK_EAL_FRAMES> tone{};
            if(current_debug_mode==8) {
                constexpr double pi=3.14159265358979323846;
                for(auto& sample:tone)
                    sample=0.025f*float(std::sin(2.0*pi*440.0*double(s.tone_sample_index++)/double(rate)));
                pcm=tone.data();
            }
            if(s.pcm_previous_valid)
                max_pcm_edge=std::max(max_pcm_edge,std::abs(pcm[0]-s.last_pcm));
            s.last_pcm=pcm[DJK_EAL_FRAMES-1];
            s.pcm_previous_valid=true;
            if(!s.callback_tone) callback_append(s,pcm);
            ALint state=0;p_alGetSourcei(s.source,AL_SOURCE_STATE,&state);
            if(state!=AL_PLAYING) {
                if(s.ever_started) ++unexpected_restarts;
                p_alSourcePlay(s.source);
                s.ever_started=true;
            }
            if(stats) ++stats->sources;
            return;
        }
        ALint processed=0;p_alGetSourcei(s.source,AL_BUFFERS_PROCESSED,&processed);
        if(processed>1) ++multiple_processed;
        while(processed-->0 && s.queued>0) {
            ALuint b=0;
            p_alSourceUnqueueBuffers(s.source,1,&b);
            mark_unqueued(s,b);
            --s.queued;
        }
        if(s.ever_started && s.queued==0) ++queue_starves;
        if(s.queued>=3) throw std::runtime_error("EAX source streaming queue did not advance");
        const auto index=s.next;
        const auto buffer=s.buffers[index];s.next=(s.next+1)%3;
        if(s.buffer_queued[index]) ++buffer_reuse;
        const float* pcm=input;
        std::array<float,DJK_EAL_FRAMES> tone{};
        if(current_debug_mode==5) {
            // A phase-continuous, deliberately low-amplitude source eliminates
            // decoder, asset-loop and upstream PCM-boundary variables.
            constexpr double pi=3.14159265358979323846;
            for(auto& sample:tone) {
                sample=0.025f*float(std::sin(2.0*pi*440.0*double(s.tone_sample_index++)/double(rate)));
            }
            pcm=tone.data();
        }
        if(s.pcm_previous_valid) max_pcm_edge=std::max(max_pcm_edge,std::abs(pcm[0]-s.last_pcm));
        s.last_pcm=pcm[DJK_EAL_FRAMES-1];
        s.pcm_previous_valid=true;
        p_alBufferData(buffer,AL_FORMAT_MONO_FLOAT32,pcm,DJK_EAL_FRAMES*sizeof(float),rate);
        p_alSourceQueueBuffers(s.source,1,&buffer);s.buffer_queued[index]=true;++s.queued;
        ALint state=0;p_alGetSourcei(s.source,AL_SOURCE_STATE,&state);
        if(state!=AL_PLAYING) {
            if(s.ever_started) ++unexpected_restarts;
            p_alSourcePlay(s.source);
            s.ever_started=true;
        }
        if(stats) ++stats->sources;
    }
    void process(const DjkEalFrame& frame,float* out,DjkEalStats& stats) {
        if(!make(context)) throw std::runtime_error("Cannot activate EAX scene context");
        if(requested_hrtf!=int(frame.hrtf)) {
            const auto attributes=context_attributes(frame.hrtf!=0);
            if(!reset(device,attributes.data())) throw std::runtime_error("OpenAL could not apply EAL headphone positioning");
            update_satellite_limit();
            requested_hrtf=frame.hrtf?1:0;
            echo_slots_valid=false;
            for(auto& s:sources) s.echo_valid=false;
            stop_satellites();
            ALCint active=ALC_FALSE;
            p_alcGetIntegerv(device,ALC_HRTF_SOFT,1,&active);
            p_alcGetIntegerv(device,ALC_HRTF_STATUS_SOFT,1,&hrtf_status);
            hrtf=active==ALC_TRUE?1:0;
        }
        if(last_debug_mode!=frame.debug_mode) {
            // Discard stale PCM from the old mode. Particularly important after
            // mode 1, which intentionally bypasses OpenAL render progression.
            for(auto& s:sources) if(s.source) {
                p_alSourceStop(s.source);
                p_alSourcei(s.source,AL_BUFFER,0);
                s.id=0; s.queued=0; s.next=0;
                s.buffer_queued.fill(false);
                s.callback_mode=false; s.callback_draining=false;
                s.callback_read=s.callback_used=0;
                s.telemetry=&telemetry;
                s.ever_started=false; s.pcm_previous_valid=false;
            }
            stop_satellites();
            telemetry={};
            queue_starves=unexpected_restarts=multiple_processed=buffer_reuse=0;
            max_pcm_edge=max_output_edge=0.0f;
            previous_output_valid=false;
            current_debug_mode=frame.debug_mode;
            last_debug_mode=frame.debug_mode;
            last_primary=-1;
            last_volume.fill(INT32_MIN);
            last_pan_valid.fill(false);
            for(auto& src:sources) {
                src.echo_valid=false;
                src.active_sends_valid=false;
                src.send_valid=false;
                src.properties_valid=false;
            }
        }
        acoustic_stem=echo_mode?std::min(frame.acoustic_stem,2u):0u;
        stats={}; stats.hrtf=hrtf; stats.hrtf_status=uint32_t(hrtf_status);
        if(debug_enabled) debug_voices.fill(DjkEalDebugVoice{});
        stats.transport=callback_reference()?1u:2u;
        std::copy_n(frame.listener,3,echo_listener.begin());
        const auto pos=openal(frame.listener);p_alListenerfv(AL_POSITION,pos.data());
        const auto ahead=openal(frame.ahead),up=openal(frame.up);
        const float orientation[]={ahead[0],ahead[1],ahead[2],up[0],up[1],up[2]};p_alListenerfv(AL_ORIENTATION,orientation);
        if(!dry_reference()) {if(echo_mode) echo_rooms(stats);else rooms(frame,stats);}
        for(size_t i=0;i<sources.size();++i) {
            if(echo_mode) satellites_for(i,frame.voices[i].active?&frame.voices[i]:nullptr);
            if(frame.voices[i].active) stream(sources[i],frame.voices[i],stats);
            else if(sources[i].id) {
                // Keep the final queued PCM eligible for Vercidium reverb
                // when the first acoustic result arrives during drain.
                if(echo_mode && echo_frame && echo_frame->update_draining_sources
                    && frame.voices[i].id==sources[i].id && echo_frame->voices[i].id==sources[i].id) {
                    echo_source(sources[i],frame.voices[i],stats);
                }
                if(sources[i].callback_mode) {
                    // Let the final submitted samples drain before disposing
                    // this native source, just as the legacy queue path does.
                    auto& s=sources[i];
                    if(!s.callback_draining) {
                        s.callback_draining=true;
                        s.callback_tail=DJK_EAL_FRAMES;
                    }
                    ALint state=0;p_alGetSourcei(s.source,AL_SOURCE_STATE,&state);
                    // FIFO consumption is not playback completion: OpenAL may
                    // have prefetched the final PCM. Let the callback return
                    // EOF and let AL finish before detaching its buffer.
                    if(state==AL_STOPPED) {
                        p_alSourcei(s.source,AL_BUFFER,0);
                        s.id=0;s.callback_mode=false;
                    }
                    continue;
                }
                // An inactive input still has its final PCM block queued.
                // Drain it before clearing this source; reverb keeps its tail.
                auto& s=sources[i];ALint processed=0;p_alGetSourcei(s.source,AL_BUFFERS_PROCESSED,&processed);
                while(processed-->0 && s.queued>0) {
                    ALuint b=0;p_alSourceUnqueueBuffers(s.source,1,&b);
                    mark_unqueued(s,b);--s.queued;
                }
                if(s.queued==0) {
                    p_alSourceStop(s.source);p_alSourcei(s.source,AL_BUFFER,0);
                    s.id=0;s.buffer_queued.fill(false);
                }
            }
        }
        render(device,out,DJK_EAL_FRAMES);check("EAX scene rendering");
        for(size_t i=0;i<DJK_EAL_FRAMES*2;++i) if(!std::isfinite(out[i])) throw std::runtime_error("EAX produced non-finite audio");
        if(previous_output_valid) for(int channel=0;channel<2;++channel)
            max_output_edge=std::max(max_output_edge,std::abs(out[channel]-previous_output[channel]));
        previous_output[0]=out[(DJK_EAL_FRAMES-1)*2];
        previous_output[1]=out[(DJK_EAL_FRAMES-1)*2+1];
        previous_output_valid=true;
        stats.queue_starves=uint32_t(std::min<uint64_t>(uint64_t(queue_starves)+telemetry.starves,UINT32_MAX));
        stats.callback_underfeed_samples=telemetry.underfeed_samples;
        stats.callback_dropped_samples=telemetry.dropped_samples;
        stats.restarts=unexpected_restarts;
        stats.multi_processed=multiple_processed;
        stats.buffer_reuse=buffer_reuse;
        stats.input_edge_max=max_pcm_edge;
        stats.output_edge_max=max_output_edge;
    }
};
}

extern "C" void* djk_eal_create(const uint16_t* dll,const uint8_t* bytes,uint32_t size,uint32_t rate,char* error,uint32_t capacity) {
    try { auto scene=std::make_unique<Scene>();scene->initialize(dll,bytes,size,rate);return scene.release(); }
    catch(const std::exception& e) { error_text(error,capacity,e.what());return nullptr; }
    catch(...) { error_text(error,capacity,"Unknown EAL initialization failure");return nullptr; }
}
extern "C" int djk_eal_render(void* scene,const DjkEalFrame* frame,float* stereo,DjkEalStats* stats,char* error,uint32_t capacity) {
    try { static_cast<Scene*>(scene)->process(*frame,stereo,*stats);return 1; }
    catch(const std::exception& e) { std::fill(stereo,stereo+DJK_EAL_FRAMES*2,0.0f);error_text(error,capacity,e.what());return 0; }
    catch(...) { std::fill(stereo,stereo+DJK_EAL_FRAMES*2,0.0f);error_text(error,capacity,"Unknown EAL render failure");return 0; }
}
extern "C" int djk_echo_render(void* scene,const DjkEalFrame* frame,const DjkEchoFrame* echo,float* stereo,DjkEalStats* stats,char* error,uint32_t capacity) {
    auto* s=static_cast<Scene*>(scene);s->echo_frame=echo;
    int ok=djk_eal_render(scene,frame,stereo,stats,error,capacity);s->echo_frame=nullptr;return ok;
}
extern "C" void djk_eal_destroy(void* scene) { delete static_cast<Scene*>(scene); }
extern "C" void djk_eal_set_debug(void* scene,uint32_t enabled) { static_cast<Scene*>(scene)->debug_enabled=enabled!=0; }
extern "C" void djk_eal_debug(void* scene,DjkEalDebug* out) {
    try { static_cast<Scene*>(scene)->debug(*out); } catch(...) { *out={}; }
}
