//! `s_lowLatency`: a WASAPI shared stream that keeps little more than one
//! engine period queued. CPAL always refills the whole buffer, so a new sound
//! waits behind more than a period of older mix. Where the driver offers
//! shorter shared periods, this asks for one too.
use super::native_mixer::DeviceRender;
use std::{
    sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc::sync_channel, Arc},
    thread::JoinHandle,
};
use windows::{
    core::{w, Error},
    Win32::{
        Foundation::{CloseHandle, E_NOTIMPL, HANDLE, WAIT_OBJECT_0},
        Media::Audio::{
            eConsole, eRender, IAudioClient3, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
            AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, WAVEFORMATEX,
        },
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
            Threading::{AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject},
        },
    },
};

/// Not worth asking a driver for less: the mix needs time too.
const SHORTEST_PERIOD_MS: u32 = 3;
/// Queued beyond one period, and how much more after running dry.
const SPARE_MS: u32 = 2;

static DRY: AtomicU32 = AtomicU32::new(0);
static QUEUE_US: AtomicU32 = AtomicU32::new(0);

/// Client thread: times the device ran dry since the last call, and the
/// milliseconds now kept queued because of it.
pub(super) fn take_dry() -> Option<(u32, f32)> {
    if DRY.load(Relaxed) == 0 { return None; }
    Some((DRY.swap(0, Relaxed), QUEUE_US.load(Relaxed) as f32 / 1000.0))
}

pub(super) struct Stream { stop: Arc<AtomicBool>, thread: Option<JoinHandle<()>> }
impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
    }
}

/// Opens the default output and plays `render`, or gives it back with the
/// reason. The text describes the buffer.
pub(super) fn start(render: DeviceRender, rate: u32, channels: u16) -> Result<(Stream, String), (DeviceRender, String)> {
    let stop = Arc::new(AtomicBool::new(false));
    let (opened_tx, opened_rx) = sync_channel(1);
    let (render_tx, render_rx) = sync_channel::<DeviceRender>(1);
    let stopping = Arc::clone(&stop);
    let thread = std::thread::Builder::new().name("audio low latency".into()).spawn(move || {
        // SAFETY: COM stays initialized on this thread for as long as the
        // client lives; `Client` is dropped before CoUninitialize.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match Client::open(rate, channels) {
            Ok(client) => {
                let _ = opened_tx.send(Ok(client.describe()));
                if let Ok(render) = render_rx.recv() {
                    if let Err(error) = client.run(render, &stopping) { eprintln!("s_lowLatency output error: {error}"); }
                }
            }
            Err(error) => { let _ = opened_tx.send(Err(error.to_string())); }
        }
        if com.is_ok() { unsafe { CoUninitialize() }; }
    });
    let thread = match thread { Ok(thread) => thread, Err(error) => return Err((render, error.to_string())) };
    let stream = Stream { stop, thread: Some(thread) };
    match opened_rx.recv() {
        Ok(Ok(text)) => { let _ = render_tx.send(render); Ok((stream, text)) }
        Ok(Err(error)) => Err((render, error)),
        Err(_) => Err((render, "the audio thread ended".into())),
    }
}

struct Event(HANDLE);
impl Drop for Event { fn drop(&mut self) { let _ = unsafe { CloseHandle(self.0) }; } }
struct Format(*mut WAVEFORMATEX);
impl Drop for Format { fn drop(&mut self) { unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) }; } }

struct Client { client: IAudioClient3, output: IAudioRenderClient, event: Event, rate: u32, channels: usize, period: u32, buffer: u32, queue: u32 }
impl Client {
    fn open(rate: u32, channels: u16) -> Result<Self, Error> {
        // SAFETY: plain WASAPI calls on this thread; every pointer passed is
        // to a live local or to the mix format `format` owns.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let mut client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
            let format = Format(client.GetMixFormat()?);
            let (mix_rate, mix_channels, bits) = ((*format.0).nSamplesPerSec, (*format.0).nChannels, (*format.0).wBitsPerSample);
            if (mix_rate, mix_channels, bits) != (rate, channels, 32) {
                return Err(Error::new(E_NOTIMPL, "the default device changed format"));
            }
            let (mut default, mut step, mut shortest, mut longest) = (0, 0, 0, 0);
            client.GetSharedModeEnginePeriod(format.0, &mut default, &mut step, &mut shortest, &mut longest)?;
            let wanted = (rate * SHORTEST_PERIOD_MS / 1000).next_multiple_of(step.max(1)).max(shortest);
            let mut period = default;
            if wanted < default && client.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, wanted, format.0, None).is_ok() {
                period = wanted;
            } else {
                // Another program can hold the engine at its period.
                if wanted < default { client = device.Activate(CLSCTX_ALL, None)?; }
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 0, 0, format.0, None)?;
            }
            let event = Event(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(event.0)?;
            let buffer = client.GetBufferSize()?;
            let output = client.GetService()?;
            let queue = (period + rate * SPARE_MS / 1000).min(buffer);
            Ok(Self { client, output, event, rate, channels: usize::from(channels), period, buffer, queue })
        }
    }

    fn describe(&self) -> String {
        let ms = |frames: u32| frames as f32 * 1000.0 / self.rate as f32;
        format!("low latency: {:.1} ms queued, {:.1} ms period", ms(self.queue), ms(self.period))
    }

    fn run(mut self, mut render: DeviceRender, stop: &AtomicBool) -> Result<(), Error> {
        let mut task = 0;
        // SAFETY: GetBuffer gives `frames` interleaved f32 frames (checked in
        // `open`), ours until ReleaseBuffer.
        unsafe {
            let boost = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task);
            let result = (|| {
                self.client.Start()?;
                let mut playing = false;
                while !stop.load(Relaxed) {
                    if WaitForSingleObject(self.event.0, 200) != WAIT_OBJECT_0 { continue; }
                    let queued = self.client.GetCurrentPadding()?;
                    if playing && queued == 0 && self.queue < self.buffer {
                        self.queue = (self.queue + self.rate * SPARE_MS / 1000).min(self.buffer);
                        QUEUE_US.store((u64::from(self.queue) * 1_000_000 / u64::from(self.rate)) as u32, Relaxed);
                        DRY.fetch_add(1, Relaxed);
                    }
                    let frames = self.queue.saturating_sub(queued);
                    if frames == 0 { continue; }
                    let data = self.output.GetBuffer(frames)?;
                    render.fill(std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize * self.channels));
                    self.output.ReleaseBuffer(frames, 0)?;
                    playing = true;
                }
                self.client.Stop()
            })();
            if let Ok(boost) = boost { let _ = AvRevertMmThreadCharacteristics(boost); }
            result
        }
    }
}
