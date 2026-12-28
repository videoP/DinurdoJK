//! Selective gameplay-media barrier. The app only snapshots rules, integrates
//! CPU results and polls bounded GPU batches. Network/input remain on the app
//! thread; no worker waits, sleeps, or archive/codec work on that thread.
//!
//! Configstrings that register media after the barrier (`RegisteredMedia`) run
//! through the same worker without holding up the game.
use crate::app::{App, GameSession, Instant};
use crate::cgame::{
    ambient_sets::{CS_AMBIENT_SET, CS_GLOBAL_AMBIENT_SET},
    entity_presenter::{EntityMediaPrepared, EntityMediaSource},
    media_plan::ServerModel,
    player_presenter::{GameplayModelRequest, PlayerMediaPrepared, PlayerMediaSource},
    sound_presenter::{VoicePlan, VoiceProfiles, PREDECODE_BATCH},
    weapon_fx::CombatMedia,
    ClientGameState, CS_EFFECTS, CS_MODELS, CS_PLAYERS, CS_SIEGE_STATE, CS_SOUNDS,
};
use crate::materials::TextureData;
use crate::renderer::{DynamicModelAlphaMode, RenderCommand};
use std::{collections::{BTreeSet, HashSet, VecDeque}, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}, mpsc::{self, Receiver, TryRecvError}}, time::Duration};

/// How long the barrier waits for character models once all else is ready. The
/// rest keep loading in the background, with the usual stand-in bodies.
const MODEL_WAIT: Duration = Duration::from_secs(5);
/// Textures per render command while the game is running.
const BACKGROUND_UPLOAD_BATCH: usize = 4;

type Upload = (Vec<Arc<TextureData>>, Vec<Arc<TextureData>>, bool);
struct PreparedMedia {
    entity: Result<EntityMediaPrepared, String>,
    player: Result<PlayerMediaPrepared, String>,
    audio: Option<(jka_audio::audio::SoundAssets, VoiceProfiles)>,
    warnings: bool,
    summary: String,
}

/// Alpha modes whose pipelines the loaded media draws with.
#[derive(Default)]
struct PipelineModes {
    /// FX materials: sprites and rigid models.
    fx: Vec<DynamicModelAlphaMode>,
    models: Vec<DynamicModelAlphaMode>,
    skins: Vec<DynamicModelAlphaMode>,
}
impl PipelineModes {
    fn count(&self) -> usize { self.fx.len() + self.models.len() + self.skins.len() }
    fn add(&mut self, other: Self) {
        for (own, new) in [(&mut self.fx, other.fx), (&mut self.models, other.models), (&mut self.skins, other.skins)] {
            for mode in new { if !own.contains(&mode) { own.push(mode); } }
        }
    }
    fn poll(&self, render: &crate::renderer::RenderThread, cancel: &Arc<AtomicBool>) -> Option<Receiver<(u32, u32, u32)>> {
        let (reply, rx) = mpsc::sync_channel(1);
        render.try_command(RenderCommand::PollGameplayMediaPipelines { modes: self.fx.clone(), models: self.models.clone(),
            skins: self.skins.clone(), cancel: cancel.clone(), reply }).is_ok().then_some(rx)
    }
}

/// Media configstrings sorted by how each one registers.
#[derive(Default)]
struct Registrations {
    media: CombatMedia,
    effects: Vec<i32>,
    characters: Vec<String>,
    vehicles: Vec<String>,
    npc_sabers: Vec<String>,
    npc_banks: BTreeSet<String>,
    ambient_sets: Vec<u16>,
    clients: Vec<usize>,
}
impl Registrations {
    fn add(&mut self, game: &ClientGameState, index: u16) {
        let slot = |base: u16, count: u16| index.checked_sub(base).filter(|slot| (1..count).contains(slot)).map(i32::from);
        if let Some(slot) = slot(CS_MODELS, 512) {
            match game.model_qpath(slot).as_deref().and_then(ServerModel::parse) {
                Some(ServerModel::Vehicle(name)) => self.vehicles.push(name),
                Some(ServerModel::Saber(name)) => self.npc_sabers.push(name),
                Some(ServerModel::Character(path)) => self.characters.push(path),
                Some(ServerModel::Static(path)) => { self.media.models.insert(path); }
                None => {}
            }
        } else if let Some(slot) = slot(CS_SOUNDS, 256) {
            // `*$dir` is an NPC voice bank; other `*` names are player-relative
            // and covered by the voices of each client.
            let Some(path) = game.sound_qpath(slot).filter(|path| !path.is_empty()) else { return; };
            if let Some(bank) = path.strip_prefix("*$") { self.npc_banks.insert(bank.to_owned()); }
            else if !path.starts_with('*') { self.media.sounds.insert(path); }
        } else if let Some(slot) = slot(CS_EFFECTS, 64) {
            self.effects.push(slot);
        } else if (CS_PLAYERS..CS_PLAYERS + 32).contains(&index) {
            self.clients.push(usize::from(index - CS_PLAYERS));
        } else if index == CS_GLOBAL_AMBIENT_SET || (CS_AMBIENT_SET + 1..CS_SIEGE_STATE).contains(&index) {
            self.ambient_sets.push(index);
        }
    }

    /// Everything the gamestate lists. Effects are ordered by `preload_combat`.
    fn gamestate(game: &ClientGameState) -> Self {
        let mut all = Self::default();
        for index in (CS_MODELS..CS_MODELS + 512).chain(CS_SOUNDS..CS_SOUNDS + 256)
            .chain(CS_PLAYERS..CS_PLAYERS + 32).chain(CS_AMBIENT_SET + 1..CS_SIEGE_STATE)
            .chain([CS_GLOBAL_AMBIENT_SET]) {
            if game.configstring(index).is_some_and(|value| !value.is_empty()) { all.add(game, index); }
        }
        all
    }
}

/// What decides a client's body, hilts and voice; other userinfo changes load nothing.
fn client_media_key(game: &ClientGameState, client: usize, siege: &[jka_assets::siege::SiegeClassVisual]) -> Option<String> {
    let info = game.client_info(client, siege)?;
    Some(format!("{client}|{}|{}|{}|{}|{}", info.model_name, info.skin_name, info.team, info.saber_name, info.saber2_name))
}

/// One CPU preparation: effects first, then models, materials and sounds in parallel.
struct MediaWork {
    media: CombatMedia,
    fx: Option<Receiver<CombatMedia>>,
    view_models: Vec<(i32, String)>,
    sabers: Vec<jka_assets::saber::SaberDefinition>,
    voices: VoicePlan,
    blood: bool,
    entity: EntityMediaSource,
    player: PlayerMediaSource,
    audio: Option<jka_audio::audio::SoundAssets>,
    cancel: Arc<AtomicBool>,
    progress: Arc<[AtomicU32; 6]>,
    label: String,
}
impl MediaWork {
    fn spawn(self) -> std::io::Result<Receiver<PreparedMedia>> {
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("gameplay-media".into()).spawn(move || self.run(&tx))?;
        Ok(rx)
    }

    fn run(self, tx: &mpsc::SyncSender<PreparedMedia>) {
        let Self { mut media, fx, view_models, sabers, voices, blood, entity, player, audio, cancel, progress, label } = self;
        // EFX dependencies are required before the three CPU lanes can
        // resolve the complete plan. Only this background coordinator waits.
        let started = Instant::now();
        let ms = |since: Instant| since.elapsed().as_secs_f64() * 1000.0;
        let mut warnings = false;
        while let Some(fx) = &fx {
            if cancel.load(Ordering::Relaxed) { return; }
            match fx.recv_timeout(Duration::from_millis(25)) {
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
        progress[0].store(100, Ordering::Relaxed);
        let fx_ms = ms(started);
        let lanes_started = Instant::now();
        let (entity, player, audio, sound_count, voice_count, sound_bytes) = std::thread::scope(|scope| {
            let progress = &progress;
            let cancel = &cancel;
            let models = &media.models;
            let shaders = &media.shaders;
            let sounds = &media.sounds;
            let (sabers, voices) = (&sabers, &voices);
            let glm = scope.spawn(move || {
                let player = player.prepare(models, sabers, shaders, blood, cancel,
                    |stage, done, total| progress[if stage == 0 { 2 } else { 4 }].store(fraction(done,total), Ordering::Relaxed));
                (player, ms(lanes_started))
            });
            let sound = scope.spawn(move || {
                let mut count = 0;
                let mut voice_count = 0;
                let mut bytes = 0;
                let audio = audio.map(|mut cache| {
                    let share = if voices.is_empty() { 100 } else { 50 };
                    let lines: Vec<_> = sounds.iter().map(|path| vec![path.clone()]).collect();
                    for (i, path) in sounds.iter().enumerate() {
                        if cancel.load(Ordering::Relaxed) { break; }
                        if i % PREDECODE_BATCH == 0 {
                            cache.predecode(&lines[i..lines.len().min(i + PREDECODE_BATCH)], cancel);
                        }
                        if cache.register(path).is_ok() { count += 1; }
                        progress[5].store(fraction(i+1,sounds.len()) * share / 100, Ordering::Relaxed);
                    }
                    let (profiles, resident) = voices.register(&mut cache, cancel,
                        |done, total| progress[5].store(share + fraction(done, total) * (100 - share) / 100, Ordering::Relaxed));
                    voice_count = resident;
                    bytes = cache.cache_memory().1;
                    (cache, profiles)
                });
                progress[5].store(100, Ordering::Relaxed);
                (audio, count, voice_count, bytes, ms(lanes_started))
            });
            let entity = entity.prepare(models, &view_models, shaders, cancel,
                |stage, done, total| progress[if stage == 0 { 1 } else { 3 }].store(fraction(done,total), Ordering::Relaxed));
            let entity_ms = ms(lanes_started);
            let (player, player_ms) = glm.join().unwrap_or_else(|_| (Err("GLM worker panicked".into()), 0.0));
            let (audio, sound_count, voice_count, sound_bytes, sound_ms) = sound.join().unwrap_or((None, 0, 0, 0, 0.0));
            rverbose!(2, "[GAMEPLAY MEDIA] CPU: effects {fx_ms:.1} ms | then together: entity models and materials {entity_ms:.1}, player models {player_ms:.1}, sounds {sound_ms:.1}");
            (entity, player, audio, sound_count, voice_count, sound_bytes)
        });
        if cancel.load(Ordering::Relaxed) { return; }
        warnings |= entity.is_err() || player.is_err();
        let summary = format!("{label}{} FX roots, {} shaders, {} model paths, {}/{} sounds, {} voice and ambient sounds, sound cache {} MB",
            media.effects_registered, media.shaders.len(), media.models.len(), sound_count, media.sounds.len(), voice_count, sound_bytes >> 20);
        let _ = tx.send(PreparedMedia { entity, player, audio, warnings, summary });
    }
}

struct InstalledMedia {
    textures: Vec<Arc<TextureData>>,
    screen: Vec<Arc<TextureData>>,
    modes: PipelineModes,
    warnings: bool,
}

/// Hand a finished preparation to the session's own caches.
fn install_prepared(session: &mut GameSession, prepared: PreparedMedia) -> InstalledMedia {
    let mut installed = InstalledMedia { textures: Vec::new(), screen: Vec::new(), modes: PipelineModes::default(),
        warnings: prepared.warnings };
    match prepared.entity {
        Ok(mut entity) => {
            let uploads = std::mem::take(&mut entity.uploads);
            let screen = std::mem::take(&mut entity.screen);
            let modes = PipelineModes { fx: std::mem::take(&mut entity.modes),
                models: std::mem::take(&mut entity.model_modes), skins: Vec::new() };
            if session.entity_presenter.install_gameplay_media(entity) {
                installed.textures.extend(uploads);
                installed.screen.extend(screen);
                installed.modes.add(modes);
            } else { installed.warnings = true; }
        }
        Err(error) => { installed.warnings = true; log::warn!("GAMEPLAY MEDIA: {error}"); }
    }
    match prepared.player {
        Ok(mut player) => {
            let uploads = std::mem::take(&mut player.uploads);
            let skins = std::mem::take(&mut player.modes);
            let spurt = player.spurt.take();
            if session.player_presenter.install_gameplay_media(player) {
                installed.textures.extend(uploads);
                installed.modes.add(PipelineModes { skins, ..Default::default() });
                match spurt {
                    Some(Ok(clip)) => session.weapon_fx.install_spurt_clip(clip),
                    Some(Err(error)) => { installed.warnings = true; log::warn!("[BLOOD] {error}"); }
                    None => {}
                }
            } else { installed.warnings = true; }
        }
        Err(error) => { installed.warnings = true; log::warn!("GAMEPLAY MEDIA: {error}"); }
    }
    if let (Some(sound), Some((audio, profiles))) = (session.sound_presenter.as_mut(), prepared.audio) {
        installed.warnings |= !sound.install_gameplay_media(audio, profiles);
    }
    let mut seen = HashSet::new();
    installed.textures.retain(|t| seen.insert(Arc::as_ptr(t) as usize));
    seen.clear();
    installed.screen.retain(|t| seen.insert(Arc::as_ptr(t) as usize));
    installed
}

/// Media registered by configstrings after the barrier. One preparation, one
/// upload batch and one pipeline poll are in flight at a time.
#[derive(Default)]
pub(in crate::app) struct RegisteredMedia {
    pending: BTreeSet<u16>,
    /// `client_media_key`s already requested in this session.
    seen_clients: HashSet<String>,
    models: Vec<GameplayModelRequest>,
    cancel: Arc<AtomicBool>,
    cpu: Option<Receiver<PreparedMedia>>,
    uploads: VecDeque<Arc<TextureData>>,
    upload_reply: Option<Receiver<Result<bool, String>>>,
    modes: PipelineModes,
    /// `modes.count()` of the last completed pipeline poll.
    modes_ready: usize,
    pipeline_reply: Option<(Receiver<(u32, u32, u32)>, usize)>,
    next_pipeline_poll: Option<Instant>,
}
impl Drop for RegisteredMedia {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}
impl RegisteredMedia {
    fn idle(&self) -> bool {
        self.pending.is_empty() && self.models.is_empty() && self.cpu.is_none() && self.uploads.is_empty()
            && self.upload_reply.is_none() && self.pipeline_reply.is_none() && self.modes_ready == self.modes.count()
    }

    /// Whether this client brings a body, hilt or voice not requested before.
    fn new_client(&mut self, key: Option<String>) -> bool {
        // 32 clients rarely reach this; a reset only repeats cached lookups.
        if self.seen_clients.len() >= 1024 { self.seen_clients.clear(); }
        key.is_some_and(|key| self.seen_clients.insert(key))
    }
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
    modes: PipelineModes,
    /// Character and vehicle models loading on the asset workers.
    models: Vec<GameplayModelRequest>,
    model_wait: Option<Instant>,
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
    /// All done; only the world upload is still missing.
    done: bool,
    /// When the CPU work, texture uploads, pipelines and blood media were ready.
    ready_at: [Option<Instant>; 4],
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
        if self.waiting_for_models() { return (500, "Loading player models..."); }
        let done = 500 + self.pipeline_progress + if self.blood_ready { 100 } else { 0 };
        let label = if self.pipeline_progress == 100 && !self.blood_ready {
            "Preparing blood effects..."
        } else { "Preparing gameplay shader pipelines..." };
        (done, label)
    }
    fn waiting_for_models(&self) -> bool {
        !self.models.is_empty() && self.model_wait.is_none_or(|since| since.elapsed() < MODEL_WAIT)
    }
}
fn fraction(done: usize, total: usize) -> u32 {
    if total == 0 { 100 } else { (100 * done.min(total) / total) as u32 }
}

impl App {
    /// The client whose body carries the local profile, as presentation decides it.
    fn local_body_owner(&self) -> Option<usize> {
        let session = self.game_session.as_ref()?;
        if session.local { return Some(0); }
        if !session.live { return None; }
        self.net.as_ref().and_then(|net| usize::try_from(net.session().client_num()).ok())
    }

    /// Returns true only when the session may enter play. Called for live,
    /// local, demo, worldless and already-resident map entry paths.
    pub(in crate::app) fn preload_session_combat(&mut self) -> bool {
        let local_body_owner = self.local_body_owner();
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
        // The gamestate read below already holds every change queued so far.
        session.client_game.drain_media_registrations();
        session.registered_media = RegisteredMedia::default();
        // A changed body tuning drops all player models, so apply it before
        // requesting them rather than on the first frame.
        Self::apply_video_jiggle_config(&self.video, &mut session.player_presenter);
        let game = &session.client_game;
        let mut registered = Registrations::gamestate(game);
        for &client in &registered.clients {
            session.registered_media.new_client(client_media_key(game, client, &session.siege_classes));
        }
        let models_requested = session.player_presenter.request_gameplay_models(game, &session.siege_classes,
            session.forced_player_models.as_ref(), registered.clients.iter().copied(), &registered.characters,
            &registered.vehicles, local_body_owner);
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
        let saber_clients = if weapons.contains(&3) { registered.clients.clone() } else { Vec::new() };
        let sabers = session.player_presenter.preload_equipped_sabers(game, &session.siege_classes,
            saber_clients, &registered.npc_sabers);
        let (mut media, fx_rx) = session.weapon_fx.preload_combat(game, &weapons, force_mask, flipkick,
            self.audio.game.g2_marks != 0, i32::from(self.japro_cg.drain_fx), &sabers, cancel.clone());
        media.models.extend(models);
        media.sounds.extend(sounds);
        // Server-registered models (breakables, props, turrets) and sounds that
        // carry map- or mod-specific names outside the normal asset families.
        media.models.append(&mut registered.media.models);
        media.sounds.append(&mut registered.media.sounds);
        let voices = session.sound_presenter.as_ref().map(|sound| sound.voice_plan(game, &session.siege_classes,
            &registered.clients, registered.npc_banks.into_iter().collect(), &registered.ambient_sets)).unwrap_or_default();
        // Skin gore and spurt mesh decoding run on the GLM lane.
        let blood = self.audio.game.blood != 0 && !jk2;
        let icons = !weapons.is_empty() || force_mask & 0x3ffff != 0x3ffff;
        let spawned = MediaWork {
            media, fx: Some(fx_rx), view_models, sabers, voices, blood,
            entity: session.entity_presenter.gameplay_media_source(),
            player: session.player_presenter.gameplay_media_source(),
            audio: session.sound_presenter.as_ref().map(|sound| sound.gameplay_media_source()),
            cancel: cancel.clone(), progress: cpu_progress.clone(),
            label: format!("weapons {weapons:?}, force disable {force_mask:#x}, flipkick {flipkick}, {} character models, ",
                models_requested.len()),
        }.spawn();
        let rx = match spawned {
            Ok(rx) => rx,
            Err(error) => {
                cancel.store(true, Ordering::Relaxed);
                log::warn!("GAMEPLAY MEDIA: cannot start worker: {error}");
                session.gameplay_media_finished = true;
                return true;
            }
        };
        let now = Instant::now();
        let mut load = GameplayMediaLoad {
            request_id, map: map.clone(), cancel, cpu_progress, cpu: Some(rx), uploads: VecDeque::new(),
            upload_reply: None, next_upload_poll: now, last_cpu_progress: 0, gpu_done: 0, gpu_total: 0, modes: PipelineModes::default(),
            models: models_requested, model_wait: None, pipeline_reply: None,
            pipeline_progress: 0, blood_ready: !blood || !crate::ninja_blood::enabled(),
            blood_reply: None, next_blood_poll: now,
            next_pipeline_poll: now, last_progress: now, last_publish: now,
            started: now, warnings: false, summary: String::new(), done: false, ready_at: [None; 4],
        };
        // The Force Push/Pull shockwave and the refracting cloak draw in the
        // glass pass. No loaded material names it, so ask for it here.
        // So do the player spheres: powerups, spawn protection and cg_forceBoonStyle.
        if self.japro_cg.render_to_texture_fx != 0 || self.force_boon_style != 0 {
            load.modes.add(PipelineModes { models: vec![DynamicModelAlphaMode::Glass],
                skins: vec![DynamicModelAlphaMode::Glass], ..Default::default() });
        }
        const GRIP: u32 = 1 << 6;
        const RAGE: u32 = 1 << 8;
        const PROTECT: u32 = 1 << 9;
        const ABSORB: u32 = 1 << 10;
        // Dune reads the finished picture. Other modern shells share a pipeline.
        for (enabled, mode) in [
            (self.force_protect_style == 3 && force_mask & PROTECT == 0, DynamicModelAlphaMode::Glass),
            ((matches!(self.force_protect_style, 1 | 2) && force_mask & PROTECT == 0)
                || (self.force_absorb_style != 0 && force_mask & ABSORB == 0)
                || (self.force_grip_style == 2 && force_mask & GRIP == 0)
                || (self.force_rage_style != 0 && force_mask & RAGE == 0), DynamicModelAlphaMode::ForceProtect),
        ] {
            if !enabled { continue; }
            load.modes.add(PipelineModes { models: vec![mode], skins: vec![mode], ..Default::default() });
        }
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

    /// The session often exists well before its map is up. What the gamestate
    /// registers is known by then, so prepare it beside the map.
    fn start_gameplay_media_early(&mut self) {
        let Some(session) = self.game_session.as_ref() else { return; };
        if session.gameplay_media_finished || session.phase != crate::app::SessionPhase::WaitingForMap
            || !self.loading.as_ref().is_some_and(|state| !state.world_uploaded && state.request_id == self.latest_request_id) {
            return;
        }
        let Some(map) = session.map_name.clone().filter(|map| self.loading_map_matches(map)) else { return; };
        // Materials resolve through the server's remaps, as `MapPrepared` does.
        self.consume_server_shader_remaps();
        devprintln!(1, "[GAMEPLAY MEDIA] {map}: preparing beside the map load");
        self.preload_session_combat();
    }

    /// Poll once per app tick. A single in-flight render command prevents a
    /// backlog of uploads or shader polls, even if render stalls/Alt+Tab.
    pub(in crate::app) fn poll_gameplay_media(&mut self) {
        let Some(session) = self.game_session.as_mut() else { return; };
        let Some(mut load) = session.gameplay_media_load.take() else { return self.start_gameplay_media_early(); };
        if load.request_id != self.latest_request_id || session.map_name.as_deref() != Some(load.map.as_str())
            || session.phase != crate::app::SessionPhase::WaitingForMap {
            return; // Drop signals cancellation; never install stale results.
        }
        let now = Instant::now();
        let loading = self.loading.as_ref().filter(|state| state.request_id == load.request_id && !state.world_uploaded);
        let world_pending = loading.is_some();
        // Pipelines and blood media belong to the scene the map upload sets up:
        // ask for them only once `LoadMap` is queued ahead of the request.
        let scene_queued = loading.is_none_or(|state| state.preparation_finished);
        let mut finished = load.done;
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
            if !load.blood_ready && scene_queued && load.blood_reply.is_none() && now >= load.next_blood_poll {
                if let Some(render) = self.render.as_ref() {
                    let (reply, rx) = mpsc::sync_channel(1);
                    if render.try_command(RenderCommand::PollGameplayBlood { cancel: load.cancel.clone(), reply }).is_ok() {
                        load.blood_reply = Some(rx);
                        load.next_blood_poll = now + Duration::from_millis(16);
                    } else { load.blood_ready = true; load.warnings = true; }
                } else { load.blood_ready = true; load.warnings = true; }
            }
        }
        if !load.models.is_empty() {
            let waiting = load.models.len();
            let mut textures = Vec::new();
            session.player_presenter.poll_gameplay_models(&mut load.models, &mut textures, &mut load.modes.skins);
            if load.models.len() != waiting { load.last_progress = now; }
            load.gpu_total += textures.len();
            load.uploads.extend(textures.chunks(16).map(|chunk| (chunk.to_vec(), Vec::new(), false)));
        }
        if let Some(rx) = load.cpu.as_ref() {
            match rx.try_recv() {
                Ok(mut prepared) => {
                    load.cpu = None;
                    load.summary = std::mem::take(&mut prepared.summary);
                    let InstalledMedia { textures, screen, modes, warnings } = install_prepared(session, prepared);
                    load.warnings |= warnings;
                    load.modes.add(modes);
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
                }
            }
            let uploads_done = load.uploads.is_empty() && load.upload_reply.is_none();
            if load.waiting_for_models() {
                // Their alpha modes complete the pipeline list below.
                if uploads_done { load.model_wait.get_or_insert(now); }
            } else if !scene_queued {
                load.last_progress = now;
            } else if !finished {
                // Compiled on workers, so they overlap the remaining uploads.
                if let Some(rx) = load.pipeline_reply.as_ref() {
                    match rx.try_recv() {
                        Ok((ready, failed, total)) => {
                            load.pipeline_reply = None;
                            let done = ready + failed;
                            let progress = fraction(done as usize, total as usize);
                            if progress != load.pipeline_progress { load.last_progress = now; }
                            load.pipeline_progress = progress;
                            if done == total { load.warnings |= failed != 0; }
                        }
                        Err(TryRecvError::Empty) => {}
                        Err(TryRecvError::Disconnected) => { load.warnings = true; finished = true; }
                    }
                }
                if load.pipeline_progress == 100 {
                    finished |= load.blood_ready && uploads_done;
                } else if !finished && load.pipeline_reply.is_none() && now >= load.next_pipeline_poll {
                    if let Some(rx) = load.modes.poll(render, &load.cancel) {
                        load.pipeline_reply = Some(rx);
                        load.next_pipeline_poll = now + Duration::from_millis(16);
                    } else { load.warnings = true; finished = true; }
                }
            }
            if !finished && now.duration_since(load.last_progress) >= Duration::from_secs(120) {
                log::warn!("GAMEPLAY MEDIA: GPU preparation stalled; keeping runtime fallbacks");
                load.warnings = true; finished = true;
            }
        } else { load.warnings = true; finished = true; }
        let pipelines_ready = load.pipeline_progress == 100;
        let ready = [load.cpu.is_none(), load.cpu.is_none() && load.uploads.is_empty() && load.upload_reply.is_none(),
            pipelines_ready, load.blood_ready];
        for (at, ready) in load.ready_at.iter_mut().zip(ready) { if ready { at.get_or_insert(now); } }
        load.done = finished;
        if !finished || world_pending {
            let publish = now.duration_since(load.last_publish) >= Duration::from_millis(50);
            if publish { load.last_publish = now; }
            session.gameplay_media_load = Some(load);
            if publish { self.publish_ui(); }
            return;
        }
        session.gameplay_media_finished = true;
        let ready_ms = load.ready_at.map(|at| at.map_or(f64::NAN, |at| at.duration_since(load.started).as_secs_f64() * 1000.0));
        rverbose!(2, "[GAMEPLAY MEDIA] ready at: CPU {:.1} ms | textures {:.1} | pipelines {:.1} | blood {:.1} | entering {:.1}",
            ready_ms[0], ready_ms[1], ready_ms[2], ready_ms[3], load.started.elapsed().as_secs_f64() * 1000.0);
        // Whatever is left loads in the background: models past the wait, their
        // textures and pipelines (one more poll confirms the ready ones).
        let late_models = load.models.len();
        session.registered_media.models = std::mem::take(&mut load.models);
        session.registered_media.modes = std::mem::take(&mut load.modes);
        session.registered_media.uploads = load.uploads.drain(..).flat_map(|(textures, _, _)| textures).collect();
        let map = load.map.clone();
        self.push_console_line(format!("^6[GAMEPLAY MEDIA]^7 {}{} | {} | {:.1} ms", load.summary,
            if late_models == 0 { String::new() } else { format!(", {late_models} models still loading") },
            if load.warnings { "finished with warnings; runtime fallbacks retained" } else { "ready" },
            load.started.elapsed().as_secs_f64()*1000.0));
        self.start_demo_after_map_load(&map);
        if self.loading.as_ref().is_some_and(|state| state.world_uploaded && state.request_id == load.request_id) {
            self.loading = None;
        }
        self.publish_ui();
    }

    /// TaystJK `CG_ConfigStringModified`: load media the server registers during
    /// play. Decoding runs on the workers; this only moves results along.
    pub(in crate::app) fn poll_registered_media(&mut self) {
        let Some(session) = self.game_session.as_mut() else { return; };
        if !session.gameplay_media_finished || session.seeking_demo { return; }
        let changed = session.client_game.drain_media_registrations();
        session.registered_media.pending.extend(changed);
        if session.registered_media.idle() { return; }

        let state = &mut session.registered_media;
        let mut textures = Vec::new();
        session.player_presenter.poll_gameplay_models(&mut state.models, &mut textures, &mut state.modes.skins);
        state.uploads.extend(textures);
        match state.cpu.as_ref().map(Receiver::try_recv) {
            Some(Ok(prepared)) => {
                state.cpu = None;
                devprintln!(1, "[GAMEPLAY MEDIA] registered in play: {}", prepared.summary);
                let installed = install_prepared(session, prepared);
                let state = &mut session.registered_media;
                state.uploads.extend(installed.textures);
                state.modes.add(installed.modes);
            }
            Some(Err(TryRecvError::Disconnected)) => state.cpu = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        let state = &mut session.registered_media;
        if state.upload_reply.as_ref().is_some_and(|rx| !matches!(rx.try_recv(), Err(TryRecvError::Empty))) {
            state.upload_reply = None;
        }
        if let Some((result, count)) = state.pipeline_reply.as_ref().map(|(rx, count)| (rx.try_recv(), *count)) {
            match result {
                Ok((ready, failed, total)) => {
                    state.pipeline_reply = None;
                    if ready + failed >= total { state.modes_ready = count; }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => { state.pipeline_reply = None; state.modes_ready = count; }
            }
        }
        if let Some(render) = self.render.as_ref() {
            let now = Instant::now();
            if state.upload_reply.is_none() && !state.uploads.is_empty() {
                let batch = state.uploads.len().min(BACKGROUND_UPLOAD_BATCH);
                let textures = state.uploads.drain(..batch).collect();
                let (reply, rx) = mpsc::sync_channel(1);
                if render.try_command(RenderCommand::PreloadCombatMedia { textures, screen: Vec::new(), icons: false,
                    cancel: state.cancel.clone(), reply }).is_ok() { state.upload_reply = Some(rx); }
            }
            if state.pipeline_reply.is_none() && state.modes_ready != state.modes.count()
                && state.next_pipeline_poll.is_none_or(|next| now >= next) {
                let count = state.modes.count();
                state.pipeline_reply = state.modes.poll(render, &state.cancel).map(|rx| (rx, count));
                state.next_pipeline_poll = Some(now + Duration::from_millis(100));
            }
        }
        if state.cpu.is_none() && !state.pending.is_empty() { self.start_registered_media(); }
    }

    fn start_registered_media(&mut self) {
        let local_body_owner = self.local_body_owner();
        let Some(session) = self.game_session.as_mut() else { return; };
        let game = &session.client_game;
        let siege = &session.siege_classes;
        let state = &mut session.registered_media;
        let mut registered = Registrations::default();
        for index in std::mem::take(&mut state.pending) { registered.add(game, index); }
        registered.clients.retain(|&client| state.new_client(client_media_key(game, client, siege)));
        state.models.extend(session.player_presenter.request_gameplay_models(game, siege,
            session.forced_player_models.as_ref(), registered.clients.iter().copied(), &registered.characters,
            &registered.vehicles, local_body_owner));
        let sabers = session.player_presenter.preload_equipped_sabers(game, siege,
            registered.clients.iter().copied(), &registered.npc_sabers);
        let mut media = registered.media;
        let vehicles: Vec<_> = registered.vehicles.iter()
            .map(|name| name.trim_start_matches('$').split('*').next().unwrap_or_default().to_owned()).collect();
        let fx = session.weapon_fx.preload_registrations(game, registered.effects, &vehicles, &sabers,
            self.audio.game.g2_marks != 0, &mut media, state.cancel.clone());
        let voices = session.sound_presenter.as_ref().map(|sound| sound.voice_plan(game, siege, &registered.clients,
            registered.npc_banks.into_iter().collect(), &registered.ambient_sets)).unwrap_or_default();
        if fx.is_none() && sabers.is_empty() && voices.is_empty()
            && media.models.is_empty() && media.sounds.is_empty() && media.shaders.is_empty() { return; }
        let spawned = MediaWork {
            media, fx, view_models: Vec::new(), sabers, voices, blood: false,
            entity: session.entity_presenter.gameplay_media_source(),
            player: session.player_presenter.gameplay_media_source(),
            audio: session.sound_presenter.as_ref().map(|sound| sound.gameplay_media_source()),
            cancel: state.cancel.clone(), progress: Arc::new(std::array::from_fn(|_| AtomicU32::new(0))),
            label: String::new(),
        }.spawn();
        match spawned {
            Ok(rx) => state.cpu = Some(rx),
            Err(error) => log::warn!("GAMEPLAY MEDIA: cannot start worker: {error}"),
        }
    }
}
