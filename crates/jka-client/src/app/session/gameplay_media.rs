//! Selective gameplay-media barrier. The app only snapshots rules, integrates
//! CPU results and polls bounded GPU batches. Network/input remain on the app
//! thread; no worker waits, sleeps, or archive/codec work on that thread.
use crate::app::{App, Instant};
use crate::cgame::{entity_presenter::EntityMediaPrepared, player_presenter::PlayerMediaPrepared};
use crate::materials::TextureData;
use crate::renderer::{DynamicModelAlphaMode, RenderCommand};
use std::{collections::{HashSet, VecDeque}, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}, mpsc::{self, Receiver, TryRecvError}}, time::Duration};

type Upload = (Vec<Arc<TextureData>>, Vec<Arc<TextureData>>, bool);
struct PreparedMedia {
    entity: Result<EntityMediaPrepared, String>,
    player: Result<PlayerMediaPrepared, String>,
    audio: Option<jka_audio::audio::SoundAssets>,
    warnings: bool,
    summary: String,
}

pub(in crate::app) struct GameplayMediaLoad {
    request_id: u64,
    map: String,
    cancel: Arc<AtomicBool>,
    // FX, MD3, GLM, entity materials, player materials, audio.
    cpu_progress: Arc<[AtomicU32; 6]>,
    cpu: Option<Receiver<PreparedMedia>>,
    uploads: VecDeque<Upload>,
    upload_reply: Option<(Receiver<Result<bool, String>>, usize, bool)>,
    next_upload_poll: Instant,
    last_cpu_progress: u32,
    gpu_done: usize,
    gpu_total: usize,
    modes: Vec<DynamicModelAlphaMode>,
    pipeline_reply: Option<Receiver<(u32, u32, u32)>>,
    pipeline_progress: u32,
    blood_ready: bool,
    blood_reply: Option<Receiver<Result<bool, String>>>,
    next_blood_poll: Instant,
    next_pipeline_poll: Instant,
    last_progress: Instant,
    last_publish: Instant,
    started: Instant,
    warnings: bool,
    summary: String,
}
impl Drop for GameplayMediaLoad {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}
impl GameplayMediaLoad {
    pub(in crate::app) fn progress(&self) -> (u32, &'static str) {
        if self.cpu.is_some() {
            let v = |i: usize| self.cpu_progress[i].load(Ordering::Relaxed);
            let done = v(0) + (v(1) + v(2))/2 + (v(3) + v(4))/2 + v(5);
            let label = if v(0) < 100 { "Registering gameplay effects..." }
                else if v(1) < 100 || v(2) < 100 { "Preparing gameplay models and sounds..." }
                else if v(3) < 100 || v(4) < 100 { "Preparing gameplay materials and sounds..." }
                else { "Registering gameplay sounds..." };
            return (done, label);
        }
        if self.gpu_done < self.gpu_total {
            return (400 + fraction(self.gpu_done, self.gpu_total), "Uploading gameplay textures...");
        }
        let done = 500 + self.pipeline_progress + if self.blood_ready { 100 } else { 0 };
        let label = if self.pipeline_progress == 100 && !self.blood_ready {
            "Preparing blood effects..."
        } else { "Preparing gameplay shader pipelines..." };
        (done, label)
    }
}
fn fraction(done: usize, total: usize) -> u32 {
    if total == 0 { 100 } else { (100 * done.min(total) / total) as u32 }
}

impl App {
    /// Returns true only when the session may enter play. Called for live,
    /// local, demo, worldless and already-resident map entry paths.
    pub(in crate::app) fn preload_session_combat(&mut self) -> bool {
        let Some(session) = self.game_session.as_mut() else { return true; };
        if session.gameplay_media_finished { return true; }
        let map = session.map_name.clone().unwrap_or_else(|| self.map_name.clone());
        let request_id = self.latest_request_id;
        if session.gameplay_media_load.as_ref().is_some_and(|load| load.request_id == request_id && load.map == map) {
            return false;
        }
        session.gameplay_media_load = None;
        let cancel = Arc::new(AtomicBool::new(false));
        let cpu_progress: Arc<[AtomicU32; 6]> = Arc::new(std::array::from_fn(|_| AtomicU32::new(0)));
        let game = &session.client_game;
        let info = game.configstring(crate::cgame::CS_SERVERINFO).unwrap_or_default();
        let mask = game.weapon_disable_mask();
        let force_mask = jka_protocol::commands::info_value(info, b"g_forcePowerDisable")
            .map(jka_protocol::commands::atoi).unwrap_or(0) as u32;
        let jk2 = jka_assets::pk3::active_jk2().is_some();
        let mut weapons = std::collections::BTreeSet::new();
        let mut models = std::collections::BTreeSet::new();
        let mut view_models = Vec::new();
        let mut sounds = std::collections::BTreeSet::new();
        for index in 1..crate::items::item_count() {
            let Some(item) = crate::items::item(index) else { continue; };
            let registered = game.server_registers_item(index as usize);
            let enabled = item.item_type == 1 && item.tag > 0 && item.tag < 32 && {
                let bit = if jk2 { jka_protocol::jk2::presentation::wire_weapon(item.tag) } else { Some(item.tag) };
                bit.is_some_and(|bit| mask & (1i32 << bit) == 0)
            };
            if item.item_type == 1 && (enabled || registered) { weapons.insert(item.tag); }
            if enabled || registered {
                if !item.world_model.is_empty() { models.insert(item.world_model.clone()); }
                if !item.view_model.is_empty() && item.tag != 3 && item.item_type == 1 {
                    view_models.push((item.tag, item.view_model.clone()));
                }
                if let Some(path) = crate::items::item_pickup_sound(index) { sounds.insert(path); }
            }
        }
        let weapons: Vec<_> = weapons.into_iter().collect();
        let flipkick = game.is_japro() && !crate::app::restrictions::ServerRestrictions::from_server_info(info)
            .contains(crate::app::restrictions::FLIPKICK);
        let sabers = if weapons.contains(&3) {
            session.player_presenter.preload_equipped_sabers(game, &session.siege_classes)
        } else { Vec::new() };
        let (mut media, fx_rx) = session.weapon_fx.preload_combat(game, &weapons, force_mask, flipkick,
            self.audio.game.g2_marks != 0, i32::from(self.japro_cg.drain_fx), &sabers, cancel.clone());
        media.models.extend(models);
        media.sounds.extend(sounds);
        // Server-registered sound names can carry a mod-specific force or kick
        // sound outside the normal asset family. Player-relative *sounds stay lazy.
        for index in 1..256 {
            if let Some(path) = game.sound_qpath(index) {
                if !path.starts_with('*') && !path.is_empty() { media.sounds.insert(path); }
            }
        }
        // Skin gore and spurt mesh decoding run on the GLM lane.
        let blood = self.audio.game.blood != 0 && !jk2;
        let icons = !weapons.is_empty() || force_mask & 0x3ffff != 0x3ffff;
        let entity = session.entity_presenter.gameplay_media_source();
        let player = session.player_presenter.gameplay_media_source();
        let audio = session.sound_presenter.as_ref().map(|sound| sound.gameplay_media_source());
        let (tx, rx) = mpsc::sync_channel(1);
        let worker_cancel = cancel.clone();
        let worker_progress = cpu_progress.clone();
        let spawned = std::thread::Builder::new().name("gameplay-media".into()).spawn(move || {
            // EFX dependencies are required before the three CPU lanes can
            // resolve the complete plan. Only this background coordinator waits.
            let mut warnings = false;
            loop {
                if worker_cancel.load(Ordering::Relaxed) { return; }
                match fx_rx.recv_timeout(Duration::from_millis(25)) {
                    Ok(registered) => {
                        media.shaders.extend(registered.shaders);
                        media.models.extend(registered.models);
                        media.sounds.extend(registered.sounds);
                        media.effects_registered = registered.effects_registered;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => { warnings = true; break; }
                }
            }
            worker_progress[0].store(100, Ordering::Relaxed);
            let (entity, player, audio, sound_count) = std::thread::scope(|scope| {
                let progress = &worker_progress;
                let cancel = &worker_cancel;
                let models = &media.models;
                let shaders = &media.shaders;
                let sounds = &media.sounds;
                let glm = scope.spawn(move || player.prepare(models, &sabers, shaders, blood, cancel,
                    |stage, done, total| progress[if stage == 0 { 2 } else { 4 }].store(fraction(done,total), Ordering::Relaxed)));
                let sound = scope.spawn(move || {
                    let mut count = 0;
                    let mut audio = audio;
                    if let Some(cache) = audio.as_mut() {
                        for (i, path) in sounds.iter().enumerate() {
                            if cancel.load(Ordering::Relaxed) { break; }
                            if cache.register(path).is_ok() { count += 1; }
                            progress[5].store(fraction(i+1,sounds.len()), Ordering::Relaxed);
                        }
                    }
                    progress[5].store(100, Ordering::Relaxed);
                    (audio, count)
                });
                let entity = entity.prepare(models, &view_models, shaders, cancel,
                    |stage, done, total| progress[if stage == 0 { 1 } else { 3 }].store(fraction(done,total), Ordering::Relaxed));
                let player = glm.join().unwrap_or_else(|_| Err("GLM worker panicked".into()));
                let (audio, sound_count) = sound.join().unwrap_or((None, 0));
                (entity, player, audio, sound_count)
            });
            if worker_cancel.load(Ordering::Relaxed) { return; }
            warnings |= entity.is_err() || player.is_err();
            let summary = format!("weapons {:?}, force disable {:#x}, flipkick {}, {} FX roots, {} shaders, {} model paths, {}/{} sounds",
                weapons, force_mask, flipkick, media.effects_registered, media.shaders.len(), media.models.len(), sound_count, media.sounds.len());
            let _ = tx.send(PreparedMedia { entity, player, audio, warnings, summary });
        });
        if let Err(error) = spawned {
            cancel.store(true, Ordering::Relaxed);
            log::warn!("GAMEPLAY MEDIA: cannot start worker: {error}");
            session.gameplay_media_finished = true;
            return true;
        }
        let now = Instant::now();
        let mut load = GameplayMediaLoad {
            request_id, map: map.clone(), cancel, cpu_progress, cpu: Some(rx), uploads: VecDeque::new(),
            upload_reply: None, next_upload_poll: now, last_cpu_progress: 0, gpu_done: 0, gpu_total: 0, modes: Vec::new(), pipeline_reply: None,
            pipeline_progress: 0, blood_ready: !blood || !crate::ninja_blood::enabled(),
            blood_reply: None, next_blood_poll: now,
            next_pipeline_poll: now, last_progress: now, last_publish: now,
            started: now, warnings: false, summary: String::new(),
        };
        // Atlas is shared by the HUD; queue it behind the CPU preparation.
        if icons { load.uploads.push_back((Vec::new(), Vec::new(), true)); load.gpu_total = 1; }
        session.gameplay_media_load = Some(load);
        if self.loading.is_none() {
            let mut state = crate::app::map_loading::MapLoadingState::new(request_id, map, self.game.as_deref());
            state.apply_prepare_options(&self.current_map_prepare_options());
            state.begin_upload();
            state.world_uploaded = true;
            if self.live_without_world || self.demo_without_world {
                for bar in &mut state.bars { if !bar.skipped { bar.no_work = true; } }
            }
            self.loading = Some(state);
        }
        self.publish_ui();
        false
    }

    /// Poll once per app tick. A single in-flight render command prevents a
    /// backlog of uploads or shader polls, even if render stalls/Alt+Tab.
    pub(in crate::app) fn poll_gameplay_media(&mut self) {
        let Some(session) = self.game_session.as_mut() else { return; };
        let Some(mut load) = session.gameplay_media_load.take() else { return; };
        if load.request_id != self.latest_request_id || session.map_name.as_deref() != Some(load.map.as_str())
            || session.phase != crate::app::SessionPhase::WaitingForMap {
            return; // Drop signals cancellation; never install stale results.
        }
        let now = Instant::now();
        let mut finished = false;
        // The blood worker starts in parallel with CPU media preparation.
        // Its completion is part of the same loading-screen barrier.
        if !load.blood_ready {
            if let Some(rx) = load.blood_reply.as_ref() {
                match rx.try_recv() {
                    Ok(Ok(ready)) => {
                        load.blood_reply = None;
                        load.blood_ready = ready;
                        if ready { load.last_progress = now; }
                    }
                    Ok(Err(error)) => {
                        log::warn!("GAMEPLAY MEDIA: blood preparation: {error}");
                        load.blood_reply = None;
                        load.blood_ready = true;
                        load.warnings = true;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => {
                        load.blood_reply = None;
                        load.blood_ready = true;
                        load.warnings = true;
                    }
                }
            }
            if !load.blood_ready && load.blood_reply.is_none() && now >= load.next_blood_poll {
                if let Some(render) = self.render.as_ref() {
                    let (reply, rx) = mpsc::sync_channel(1);
                    if render.try_command(RenderCommand::PollGameplayBlood { cancel: load.cancel.clone(), reply }).is_ok() {
                        load.blood_reply = Some(rx);
                        load.next_blood_poll = now + Duration::from_millis(16);
                    } else { load.blood_ready = true; load.warnings = true; }
                } else { load.blood_ready = true; load.warnings = true; }
            }
        }
        if let Some(rx) = load.cpu.as_ref() {
            match rx.try_recv() {
                Ok(prepared) => {
                    load.cpu = None;
                    load.warnings |= prepared.warnings;
                    load.summary = prepared.summary;
                    let mut textures = Vec::new();
                    let mut screen = Vec::new();
                    match prepared.entity {
                        Ok(mut entity) => {
                            let uploads = std::mem::take(&mut entity.uploads);
                            let modes = std::mem::take(&mut entity.modes);
                            let screen_uploads = std::mem::take(&mut entity.screen);
                            if session.entity_presenter.install_gameplay_media(entity) {
                                textures.extend(uploads); screen.extend(screen_uploads); load.modes = modes;
                            } else { load.warnings = true; }
                        }
                        Err(error) => { load.warnings = true; log::warn!("GAMEPLAY MEDIA: {error}"); }
                    }
                    match prepared.player {
                        Ok(mut player) => {
                            let uploads = std::mem::take(&mut player.uploads);
                            let spurt = player.spurt.take();
                            if session.player_presenter.install_gameplay_media(player) {
                                textures.extend(uploads);
                                match spurt {
                                    Some(Ok(clip)) => session.weapon_fx.install_spurt_clip(clip),
                                    Some(Err(error)) => { load.warnings = true; log::warn!("[BLOOD] {error}"); }
                                    None => {}
                                }
                            }
                            else { load.warnings = true; }
                        }
                        Err(error) => { load.warnings = true; log::warn!("GAMEPLAY MEDIA: {error}"); }
                    }
                    if let (Some(sound), Some(audio)) = (session.sound_presenter.as_mut(), prepared.audio) {
                        load.warnings |= !sound.install_gameplay_media(audio);
                    }
                    let mut seen = HashSet::new();
                    textures.retain(|t| seen.insert(Arc::as_ptr(t) as usize));
                    seen.clear(); screen.retain(|t| seen.insert(Arc::as_ptr(t) as usize));
                    load.gpu_total += textures.len() + screen.len();
                    load.uploads.extend(textures.chunks(16).map(|chunk| (chunk.to_vec(), Vec::new(), false)));
                    load.uploads.extend(screen.chunks(16).map(|chunk| (Vec::new(), chunk.to_vec(), false)));
                    load.last_progress = now;
                }
                Err(TryRecvError::Empty) => {
                    let completed = load.progress().0;
                    if completed != load.last_cpu_progress {
                        load.last_cpu_progress = completed;
                        load.last_progress = now;
                    }
                    if now.duration_since(load.last_progress) >= Duration::from_secs(120) {
                        log::warn!("GAMEPLAY MEDIA: CPU preparation stalled; keeping runtime fallbacks");
                        load.warnings = true; finished = true;
                    }
                }
                Err(TryRecvError::Disconnected) => { load.warnings = true; finished = true; }
            }
        } else if let Some(render) = self.render.as_ref() {
            if let Some((rx, count, icons)) = load.upload_reply.as_ref() {
                match rx.try_recv() {
                    Ok(Ok(true)) => { load.gpu_done += *count; load.upload_reply = None; load.last_progress = now; }
                    Ok(Ok(false)) => {
                        debug_assert!(*icons);
                        // Atlas worker is still decoding. Retry only the icon
                        // batch, not uploads already acknowledged by renderer.
                        load.uploads.push_back((Vec::new(), Vec::new(), true));
                        load.upload_reply = None;
                        load.next_upload_poll = now + Duration::from_millis(16);
                    }
                    Ok(Err(error)) => {
                        log::warn!("GAMEPLAY MEDIA: {error}");
                        load.gpu_done += *count;
                        load.upload_reply = None;
                        load.warnings = true;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => { load.warnings = true; finished = true; }
                }
            }
            if !finished && load.upload_reply.is_none() && now >= load.next_upload_poll {
                if let Some((textures, screen, icons)) = load.uploads.pop_front() {
                    let count = textures.len() + screen.len() + usize::from(icons);
                    let (reply, rx) = mpsc::sync_channel(1);
                    if render.try_command(RenderCommand::PreloadCombatMedia { textures, screen, icons, cancel: load.cancel.clone(), reply }).is_ok() {
                        load.upload_reply = Some((rx,count,icons));
                    } else { load.warnings = true; finished = true; }
                } else {
                    if let Some(rx) = load.pipeline_reply.as_ref() {
                        match rx.try_recv() {
                            Ok((ready, failed, total)) => {
                                load.pipeline_reply = None;
                                let done = ready + failed;
                                let progress = fraction(done as usize, total as usize);
                                if progress != load.pipeline_progress { load.last_progress = now; }
                                load.pipeline_progress = progress;
                                if done == total { load.warnings |= failed != 0; finished = load.blood_ready; }
                            }
                            Err(TryRecvError::Empty) => {}
                            Err(TryRecvError::Disconnected) => { load.warnings = true; finished = true; }
                        }
                    }
                    if load.pipeline_progress == 100 && load.blood_ready { finished = true; }
                    if !finished && load.pipeline_progress != 100 && load.pipeline_reply.is_none() && now >= load.next_pipeline_poll {
                        let (reply, rx) = mpsc::sync_channel(1);
                        if render.try_command(RenderCommand::PollGameplayMediaPipelines { modes: load.modes.clone(), cancel: load.cancel.clone(), reply }).is_ok() {
                            load.pipeline_reply = Some(rx);
                            load.next_pipeline_poll = now + Duration::from_millis(16);
                        } else { load.warnings = true; finished = true; }
                    }
                }
            }
            if !finished && now.duration_since(load.last_progress) >= Duration::from_secs(120) {
                log::warn!("GAMEPLAY MEDIA: GPU preparation stalled; keeping runtime fallbacks");
                load.warnings = true; finished = true;
            }
        } else { load.warnings = true; finished = true; }
        if !finished {
            let publish = now.duration_since(load.last_publish) >= Duration::from_millis(50);
            if publish { load.last_publish = now; }
            session.gameplay_media_load = Some(load);
            if publish { self.publish_ui(); }
            return;
        }
        session.gameplay_media_finished = true;
        let map = load.map.clone();
        self.push_console_line(format!("^6[GAMEPLAY MEDIA]^7 {} | {} | {:.1} ms", load.summary,
            if load.warnings { "finished with warnings; runtime fallbacks retained" } else { "ready" },
            load.started.elapsed().as_secs_f64()*1000.0));
        self.start_demo_after_map_load(&map);
        if self.loading.as_ref().is_some_and(|state| state.world_uploaded && state.request_id == load.request_id) {
            self.loading = None;
        }
        self.publish_ui();
    }
}
