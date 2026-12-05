//! Encode lab scenes as ordinary JKA demo entities: the listener is the
//! spectator camera, each source an entity with a loop sound or a one-shot
//! event. Several scenes on one map are stitched into one demo, each followed
//! by a silent tail and a camera cut, so the same recording can be replayed
//! through any positional audio backend and settings.
use jka_audio::audio::audiobench::Scene;
use jka_protocol::{
    demo,
    demo_bake::{canonicalize_snapshot, synthesize_snapshot_payload},
    entity_event::EntityEvent,
    gamestate::{EntityState, ENTITY_FIELDS},
    server::{Decoder, Snapshot},
};
use serde_json::json;
use std::{collections::BTreeMap, fs::File, io::{BufWriter, Write}, path::Path};

const RATE: u64 = 48_000;
const STEP: u64 = 480; // 10 ms snapshots; the wire clock is in milliseconds.
/// Silence after each scene, before the cut, so its reverb decays in place.
const TAIL: u64 = 2 * RATE;
/// Server time of the quiet pre-roll snapshot; scene sample 0 is one step later.
const FIRST_SERVER_TIME: i32 = 10_000;

// What a source looks like (its track's "visual"; the sound entity is
// separate and unchanged):
// - "npc" (default): a stock NPC (track "model", default kyle) talking while
//   its sound plays, standing on the track's "floor_z" (or the bake's default
//   floor), else with its mouth at the source point. Its sounds play on
//   CHAN_VOICE, so a new line replaces the last.
// - "effect": only the exact-point marker, for sources that are play_effect
//   events (an EFX with its own sound) or need no stand-in.
// Generated test signals also get silent marker effects: a burst per one-shot,
// rings every half second while a loop plays.
const NPC_MODEL: &str = "kyle/default";
const NPC_MOUTH_HEIGHT: f32 = 30.0;
const NPC_ORIGIN_ABOVE_FLOOR: f32 = 24.0;
const NPC_TALK_MIN: u64 = RATE / 2;
const CHAN_VOICE: u32 = 3;
const SOUND_ENTITY_BASE: u16 = 32;
const MARKER_ENTITY_BASE: u16 = 320;
/// `"kind": "mover"` tracks: a map brush model ("model": "*N", e.g. a
/// func_door) placed by the demo along the track, as the game places movers.
const MOVER_ENTITY_BASE: u16 = 600;
const ET_MOVER: u32 = 6;
const SOLID_BMODEL: u32 = 0x00ff_ffff;
const ENTITYNUM_WORLD: u32 = 1022;
/// NPC legs: walk above this speed (units/s), run above the next.
const NPC_WALK_SPEED: f32 = 8.0;
const NPC_RUN_SPEED: f32 = 160.0;
const IMPULSE_FX: (u32, &str) = (1, "sparks/spark_exp_nosnd");
const LOOP_FX: (u32, &str) = (2, "misc/genrings");
const LOOP_FX_PERIOD: u64 = RATE / 2;
/// JKA effect configstrings 1..63; 1 and 2 are the marker effects above.
const MAX_EFFECTS: u32 = 63;

enum Action {
    Sound { index: u32, looping: bool, length: u64, generated: bool },
    Stop,
    Effect(u32),
}

struct Cue {
    sample: u64,
    source: usize,
    action: Action,
}

/// The JSON of one track, for replay-only options the bench parser ignores.
fn track_json<'a>(scene: &'a Scene, id: &str) -> &'a serde_json::Value {
    scene.raw["tracks"].as_array().and_then(|tracks| tracks.iter().find(|t| t["id"] == id)).unwrap_or(&serde_json::Value::Null)
}

fn is_npc(scene: &Scene, id: &str) -> bool {
    track_json(scene, id)["visual"].as_str().unwrap_or("npc") == "npc"
}

/// A `"kind": "asset"` signal's game path.
fn asset_signal<'a>(scene: &'a Scene, signal: &str) -> Option<&'a str> {
    scene.raw["signals"].as_array()?.iter()
        .find(|s| s["id"] == signal && s["kind"] == "asset")?["path"].as_str()
}

/// A mover track's inline brush model number ("*N").
fn mover_model(scene: &Scene, id: &str) -> Option<u32> {
    track_json(scene, id)["model"].as_str()?.strip_prefix('*')?.parse().ok().filter(|n| *n > 0)
}

/// Pitch/yaw (degrees) of a direction.
fn dir_angles(dir: [f32; 3]) -> (f32, f32) {
    ((-dir[2]).atan2(dir[0].hypot(dir[1])).to_degrees(), dir[1].atan2(dir[0]).to_degrees())
}

fn safe_qpath(path: &str) -> bool {
    !path.is_empty() && path.len() < 64 && !path.contains("..") && !path.contains('\\')
        && path.bytes().all(|b| b.is_ascii_graphic())
}

/// Toggle the event bits so a repeated event still fires (EV_EVENT_BITS).
fn set_event(entity: &mut EntityState, slots: (usize, usize), event: EntityEvent, parm: u32) {
    entity.fields[slots.0] = ((entity.fields[slots.0] + 256) & 768) | event.as_i32() as u32;
    entity.fields[slots.1] = parm;
}

fn wav(mut out: impl Write, pcm: &[f32], gain: f32) -> std::io::Result<()> {
    let size = pcm.len() as u32 * 2;
    out.write_all(b"RIFF")?;
    out.write_all(&(size + 36).to_le_bytes())?;
    out.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0")?;
    out.write_all(&(RATE as u32).to_le_bytes())?;
    out.write_all(&(RATE as u32 * 2).to_le_bytes())?;
    out.write_all(b"\x02\0\x10\0data")?;
    out.write_all(&size.to_le_bytes())?;
    let mut buffer = [0u8; 4096];
    for chunk in pcm.chunks(buffer.len() / 2) {
        for (bytes, &sample) in buffer.chunks_exact_mut(2).zip(chunk) {
            let value = (sample * gain * 32768.).round().clamp(-32768., 32767.) as i16;
            bytes.copy_from_slice(&value.to_le_bytes());
        }
        out.write_all(&buffer[..chunk.len() * 2])?;
    }
    Ok(())
}

pub(crate) fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// Demo seconds (after the first snapshot, as `demo_seek`/`demo_export` use)
/// at which the stitched timeline reaches `sample`.
fn demo_seconds(sample: u64) -> f64 {
    (STEP + sample) as f64 / RATE as f64
}

/// Why `scene` cannot be replayed, or cannot join a demo of `map`.
pub(crate) fn check(scene: &Scene, map: Option<&str>) -> Result<(), String> {
    let scene_map = scene.raw["map"].as_str().ok_or("a map scene is required")?;
    if !scene_map.split('/').all(safe_name) || !safe_name(&scene.id) {
        return Err("invalid map or scene name".into());
    }
    if let Some(map) = map.filter(|map| *map != scene_map) {
        return Err(format!("map {scene_map} differs from {map}"));
    }
    for id in scene.track_ids("mover") {
        if mover_model(scene, id).is_none() { return Err(format!("mover {id} needs \"model\": \"*N\"")); }
    }
    let sources = scene.track_ids("source").count();
    if scene.track_ids("listener").count() != 1 || sources == 0 || sources > 256 {
        return Err("replay requires one listener and 1..256 source tracks".into());
    }
    for event in &scene.events {
        let e = &event.payload;
        match e["type"].as_str() {
            Some("marker") => continue,
            Some("stop_sound") => {}
            Some("start_sound") => {
                if e["bus"].as_str().unwrap_or("world") != "world" {
                    return Err("replay supports the world bus only".into());
                }
                let signal = e["signal_id"].as_str().ok_or("missing signal_id")?;
                match asset_signal(scene, signal) {
                    Some(path) if !safe_qpath(path) || !path.starts_with("sound/") => return Err(format!("bad asset path {path}")),
                    Some(_) => {}
                    None if !scene.signals.contains_key(signal) => return Err(format!("missing generated or pinned signal {signal}")),
                    None => if !e["gain_linear"].as_f64().is_some_and(|v| (0.0..=1.0).contains(&v)) {
                        return Err("gain outside 0..1".into());
                    },
                }
            }
            Some("play_effect") => {
                let effect = e["effect"].as_str().ok_or("play_effect needs effect")?;
                if !safe_qpath(effect) { return Err(format!("bad effect name {effect}")); }
            }
            other => return Err(format!("unsupported replay event {other:?}")),
        }
        if !scene.track_ids("source").any(|id| Some(id) == e["source_id"].as_str()) {
            return Err("unknown event source".into());
        }
    }
    Ok(())
}

/// Write `<out>/<name>.dm_26`, `<out>/<name>.chapters.json` and the scenes'
/// sounds in `<out>/<game>/audiobench.pk3`. The caller supplies a fresh
/// directory; every scene must pass [`check`] for the first scene's map.
/// `default_floor` places NPCs whose track gives no "floor_z".
pub(crate) fn bake(scenes: &[Scene], name: &str, game: &str, out: &Path, default_floor: Option<f32>) -> Result<(), Box<dyn std::error::Error>> {
    let map = scenes.first().ok_or("no scenes")?.raw["map"].as_str().ok_or("a map scene is required")?;
    if !safe_name(name) || !safe_name(game) {
        return Err("invalid demo or mod name".into());
    }
    for scene in scenes {
        check(scene, Some(map)).map_err(|e| format!("{}: {e}", scene.id))?;
    }
    let mod_dir = out.join(game);
    std::fs::create_dir(&mod_dir)?;
    let mut pak = zip::ZipWriter::new(BufWriter::new(File::create_new(mod_dir.join("audiobench.pk3"))?));
    let mut decoder = Decoder::new();
    decoder.configstrings.insert(0, format!(r"\mapname\{map}\protocol\26\sv_maxclients\32\g_gametype\0").into_bytes());
    decoder.configstrings.insert(1, format!(r"\fs_game\{game}\sv_serverid\1").into_bytes());
    decoder.configstrings.insert(crate::cgame::CS_PLAYERS, br"\n\AudioBench\t\3".to_vec());
    decoder.client_number = 0;
    for (index, effect) in [IMPULSE_FX, LOOP_FX] {
        decoder.configstrings.insert(crate::cgame::CS_EFFECTS + index as u16, effect.as_bytes().to_vec());
    }

    let scene_sources: Vec<Vec<&str>> = scenes.iter().map(|s| s.track_ids("source").collect()).collect();
    let max_sources = scene_sources.iter().map(Vec::len).max().unwrap_or(0);
    // NPC client slots 1..=31, shared by scenes: the n-th NPC of one model in
    // a scene reuses the slot of the n-th NPC of that model in any other.
    let mut slot_of: BTreeMap<(String, usize), u16> = BTreeMap::new();
    let mut npc_slots: Vec<Vec<Option<u16>>> = Vec::with_capacity(scenes.len());
    for (scene, sources) in scenes.iter().zip(&scene_sources) {
        let mut ordinal: BTreeMap<String, usize> = BTreeMap::new();
        let mut slots = Vec::with_capacity(sources.len());
        for &id in sources {
            if !is_npc(scene, id) { slots.push(None); continue; }
            let model = track_json(scene, id)["model"].as_str().unwrap_or(NPC_MODEL).to_owned();
            if !safe_qpath(&model) { return Err(format!("{}: bad model {model}", scene.id).into()); }
            let n = ordinal.entry(model.clone()).or_default();
            let key = (model, *n);
            *n += 1;
            let next = slot_of.len() as u16 + 1;
            let slot = *slot_of.entry(key).or_insert(next);
            slots.push((slot < 32).then_some(slot));
        }
        npc_slots.push(slots);
    }
    for ((model, _), &slot) in slot_of.iter().filter(|(_, &slot)| slot < 32) {
        decoder.configstrings.insert(crate::cgame::CS_PLAYERS + slot,
            format!(r"\n\Source {slot}\t\0\model\{model}\c1\4\c2\4").into_bytes());
    }
    let mut effects: BTreeMap<String, u32> = BTreeMap::new();
    let mut sound_paths: BTreeMap<String, u32> = BTreeMap::new();
    let mut cues = Vec::new();
    let mut assets = BTreeMap::new();
    let mut offsets = Vec::with_capacity(scenes.len());
    let mut chapters = Vec::with_capacity(scenes.len());
    let mut offset = 0u64;
    for (k, (scene, sources)) in scenes.iter().zip(&scene_sources).enumerate() {
        offsets.push(offset);
        // Stop/replacement can truncate a one-shot. The protocol has no generic
        // CHAN_AUTO stop, so clip its asset at the same boundary before encoding.
        let mut next_event = vec![scene.duration; sources.len()];
        let mut scene_cues = Vec::new();
        for event in scene.events.iter().rev() {
            let e = &event.payload;
            if e["type"] == "marker" { continue; }
            let source = sources.iter().position(|id| Some(*id) == e["source_id"].as_str()).ok_or("unknown event source")?;
            if e["type"] == "play_effect" {
                let effect = e["effect"].as_str().ok_or("play_effect needs effect")?;
                let next = effects.len() as u32 + 3;
                let index = *effects.entry(effect.to_owned()).or_insert(next);
                if index > MAX_EFFECTS { return Err("demo exceeds the 63 effect configstrings".into()); }
                decoder.configstrings.insert(crate::cgame::CS_EFFECTS + index as u16, effect.as_bytes().to_vec());
                scene_cues.push(Cue { sample: offset + event.sample, source, action: Action::Effect(index) });
                continue;
            }
            let action = if e["type"] == "start_sound" {
                let signal = e["signal_id"].as_str().ok_or("missing signal_id")?;
                let looping = e["loop"].as_bool().unwrap_or(false);
                if let Some(path) = asset_signal(scene, signal) {
                    let next = assets.len() as u32 + sound_paths.len() as u32 + 1;
                    let index = *sound_paths.entry(path.to_owned()).or_insert(next);
                    if index > 255 { return Err("demo exceeds the 255 sound configstrings".into()); }
                    decoder.configstrings.insert(crate::cgame::CS_SOUNDS + index as u16, path.as_bytes().to_vec());
                    let declared = scene.raw["signals"].as_array().and_then(|all| all.iter().find(|s| s["id"] == signal))
                        .and_then(|s| s["length_s"].as_f64()).map_or(0, |s| (s * RATE as f64) as u64);
                    let length = declared.min(next_event[source].saturating_sub(event.sample));
                    next_event[source] = event.sample;
                    scene_cues.push(Cue { sample: offset + event.sample, source, action: Action::Sound { index, looping, length, generated: false } });
                    continue;
                }
                let pcm = scene.signals.get(signal).ok_or("missing generated or pinned signal")?;
                let gain = e["gain_linear"].as_f64().ok_or("gain outside 0..1")? as f32;
                let len = if looping { pcm.len() } else { pcm.len().min(next_event[source].saturating_sub(event.sample) as usize) };
                if len == 0 { return Err(format!("{}: zero-length sound interval", scene.id).into()); }
                // Signals are generated per scene, so equal ids need not be equal PCM.
                let key = (k, signal, gain.to_bits(), len);
                let index = if let Some(&index) = assets.get(&key) { index } else {
                    let index = assets.len() as u32 + sound_paths.len() as u32 + 1;
                    if index > 255 { return Err("demo exceeds the 255 sound configstrings".into()); }
                    let path = format!("sound/audiobench/{}/{index}.wav", scene.id);
                    pak.start_file(&path, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
                    wav(&mut pak, &pcm[..len], gain)?;
                    decoder.configstrings.insert(crate::cgame::CS_SOUNDS + index as u16, path.into_bytes());
                    assets.insert(key, index);
                    index
                };
                Action::Sound { index, looping, length: if looping { 0 } else { len as u64 }, generated: true }
            } else {
                Action::Stop // stop_sound; check() rejected every other type
            };
            next_event[source] = event.sample;
            scene_cues.push(Cue { sample: offset + event.sample, source, action });
        }
        scene_cues.reverse();
        cues.extend(scene_cues);
        // Whatever the events did, every loop of this scene ends with it.
        cues.extend((0..sources.len()).map(|source| Cue { sample: offset + scene.duration, source, action: Action::Stop }));
        chapters.push(json!({
            "scene_id": scene.id,
            "start_s": demo_seconds(offset),
            "end_s": demo_seconds(offset + scene.duration),
            "tail_end_s": demo_seconds(offset + scene.duration + TAIL),
        }));
        offset += scene.duration + TAIL;
    }
    let total = offset;
    pak.finish()?.flush()?;

    let mut writer = BufWriter::new(File::create_new(out.join(format!("{name}.dm_26")))?);
    demo::write_record(&mut writer, 0, &demo::synthesize_gamestate_payload(&decoder, 0)?)?;
    let slot = |name: &str| ENTITY_FIELDS.iter().position(|(field, _)| *field == name).expect("protocol 26 field");
    let origin = [slot("pos.trBase[0]"), slot("pos.trBase[1]"), slot("pos.trBase[2]")];
    let (event_slot, parm, loop_slot, flags) = (slot("event"), slot("eventParm"), slot("loopSound"), slot("eFlags"));
    let events = (event_slot, parm);
    let entity = |number: u16, kind: u32| {
        let mut ent = EntityState { number, fields: [0; ENTITY_FIELDS.len()] };
        ent.fields[slot("pos.trType")] = 1; // TR_INTERPOLATE
        ent.fields[slot("eType")] = kind;
        ent
    };
    let mut entities: Vec<_> = (0..max_sources).map(|i| entity(SOUND_ENTITY_BASE + i as u16, 0)).collect();
    let mut markers: Vec<_> = (0..max_sources).map(|i| entity(MARKER_ENTITY_BASE + i as u16, 0)).collect();
    let mut npc_entities: Vec<_> = (1..32u16).map(|client| {
        let mut ent = entity(client, 1); // ET_PLAYER
        ent.fields[slot("clientNum")] = u32::from(client);
        ent.fields[slot("apos.trType")] = 1;
        ent
    }).collect();
    let voice_slot = slot("saberEntityNum");
    let anim = |name: &str| jka_assets::animation::animation_index(name).unwrap_or(0) as u32;
    let (stand, talk) = (anim("BOTH_STAND1"), anim("BOTH_TALK1"));
    let scene_movers: Vec<Vec<(&str, u32)>> = scenes.iter()
        .map(|s| s.track_ids("mover").filter_map(|id| Some((id, mover_model(s, id)?))).collect()).collect();
    let mut movers: Vec<EntityState> = (0..scene_movers.iter().map(Vec::len).max().unwrap_or(0)).map(|j| {
        let mut ent = entity(MOVER_ENTITY_BASE + j as u16, ET_MOVER);
        ent.fields[slot("solid")] = SOLID_BMODEL;
        ent
    }).collect();
    let (walk, run) = (anim("BOTH_WALK1"), anim("BOTH_RUN1"));
    let mut talk_until = vec![0u64; max_sources];
    let mut next_ring: Vec<Option<u64>> = vec![None; max_sources];
    let mut previous = None;
    let mut pending = cues.iter().peekable();
    let mut camera_flags = 0;
    let mut current_scene = 0;
    // A quiet baseline lets the demo seek rebuild state before any event,
    // including a one-shot at sample zero. Export trims this pre-roll.
    for frame in 0..=total.div_ceil(STEP) + 1 {
        let sample = (frame.saturating_sub(1) * STEP).min(total - 1);
        let k = offsets.partition_point(|&o| o <= sample) - 1;
        let (scene, sources, slots) = (&scenes[k], &scene_sources[k], &npc_slots[k]);
        // The tail holds the scene's final poses; the next scene starts with a cut.
        let cut = k != current_scene;
        current_scene = k;
        let local = (sample - offsets[k]).min(scene.duration);
        let state = scene.state(local, 0, frame)?;
        // One step ahead, for NPC walking speed and heading.
        let ahead = scene.state((local + STEP).min(scene.duration), 0, frame)?;
        let mut moving = vec![None; sources.len()];
        let pose = &state.poses[scene.track_id("listener").expect("checked")];
        let [x,y,z] = pose.forward;
        let yaw = y.atan2(x);
        let pitch = (-z).atan2(x.hypot(y));
        let left0 = [-yaw.sin(), yaw.cos(), 0.];
        let roll = (-(pose.up[0]*left0[0] + pose.up[1]*left0[1])).atan2(
            -pose.up[0]*pitch.sin()*(-yaw.cos()) + pose.up[1]*pitch.sin()*yaw.sin() + pose.up[2]*pitch.cos());
        let time = FIRST_SERVER_TIME + (frame * 10) as i32;
        let mut player = crate::app::camera_player_state(pose.pos, [pitch.to_degrees(),yaw.to_degrees(),roll.to_degrees()], 0, time);
        if frame > 0 && (cut || pose.discontinuity) { camera_flags ^= 8; }
        player.set_field_bits("eFlags", camera_flags);
        for (index, entity) in entities.iter_mut().enumerate() {
            let jump = match sources.get(index) {
                Some(&id) => {
                    let p = &state.poses[id];
                    // Face the listener: NPC yaw, marker yaw and pitch (fx direction).
                    let to = [pose.pos[0] - p.pos[0], pose.pos[1] - p.pos[1], pose.pos[2] - p.pos[2]];
                    let face_yaw = to[1].atan2(to[0]).to_degrees();
                    let face_pitch = (-to[2]).atan2(to[0].hypot(to[1])).to_degrees();
                    for (field, value) in origin.into_iter().zip(p.pos) {
                        entity.fields[field] = value.to_bits();
                        markers[index].fields[field] = value.to_bits();
                    }
                    // Effects point at the listener unless the track gives "fx_dir".
                    let fx_dir = track_json(scene, id)["fx_dir"].as_array()
                        .and_then(|d| Some([d.first()?.as_f64()? as f32, d.get(1)?.as_f64()? as f32, d.get(2)?.as_f64()? as f32]));
                    let (fx_pitch, fx_yaw) = fx_dir.map_or((face_pitch, face_yaw), dir_angles);
                    markers[index].fields[slot("angles[0]")] = fx_pitch.to_bits();
                    markers[index].fields[slot("angles[1]")] = fx_yaw.to_bits();
                    let next = ahead.poses[id].pos;
                    let step = [next[0] - p.pos[0], next[1] - p.pos[1]];
                    let speed = step[0].hypot(step[1]) * (RATE / STEP) as f32;
                    moving[index] = (speed > NPC_WALK_SPEED).then(|| (speed, step[1].atan2(step[0]).to_degrees()));
                    if let Some(npc) = slots[index].map(|s| &mut npc_entities[usize::from(s) - 1]) {
                        let floor = track_json(scene, id)["floor_z"].as_f64().map(|z| z as f32).or(default_floor);
                        let z = floor.map_or(p.pos[2] - NPC_MOUTH_HEIGHT, |floor| floor + NPC_ORIGIN_ABOVE_FLOOR);
                        for (field, value) in origin.into_iter().zip([p.pos[0], p.pos[1], z]) { npc.fields[field] = value.to_bits(); }
                        // Walkers face their way; others face the listener.
                        let yaw = moving[index].map_or(face_yaw, |(_, heading)| heading);
                        npc.fields[slot("apos.trBase[1]")] = yaw.to_bits();
                        npc.fields[slot("angles[1]")] = yaw.to_bits();
                        npc.fields[slot("groundEntityNum")] = ENTITYNUM_WORLD;
                        if frame > 0 && (cut || p.discontinuity) { npc.fields[flags] ^= 8; }
                    }
                    cut || p.discontinuity
                }
                None => cut,
            };
            if frame > 0 && jump {
                for ent in [&mut *entity, &mut markers[index]] { ent.fields[flags] ^= 8; }
            }
        }
        while frame > 0 && pending.peek().is_some_and(|cue| cue.sample <= sample) {
            let cue = pending.next().unwrap();
            let ent = &mut entities[cue.source];
            match cue.action {
                Action::Effect(index) => set_event(&mut markers[cue.source], events, EntityEvent::EV_PLAY_EFFECT_ID, index),
                Action::Stop => {
                    ent.fields[loop_slot] = 0;
                    next_ring[cue.source] = None;
                    talk_until[cue.source] = talk_until[cue.source].min(sample);
                }
                Action::Sound { index, looping: true, generated, .. } => {
                    ent.fields[loop_slot] = index;
                    next_ring[cue.source] = generated.then_some(sample);
                    talk_until[cue.source] = u64::MAX;
                }
                Action::Sound { index, looping: false, length, generated } => {
                    ent.fields[loop_slot] = 0;
                    // Dialogue lines replace each other; test signals keep CHAN_AUTO.
                    ent.fields[voice_slot] = if !generated && is_npc(scene, sources[cue.source]) { CHAN_VOICE } else { 0 };
                    next_ring[cue.source] = None;
                    set_event(ent, events, EntityEvent::EV_GENERAL_SOUND, index);
                    if generated { set_event(&mut markers[cue.source], events, EntityEvent::EV_PLAY_EFFECT_ID, IMPULSE_FX.0); }
                    talk_until[cue.source] = sample + length.max(NPC_TALK_MIN);
                }
            }
        }
        for index in 0..sources.len() {
            if let Some(due) = next_ring[index].filter(|due| *due <= sample) {
                set_event(&mut markers[index], events, EntityEvent::EV_PLAY_EFFECT_ID, LOOP_FX.0);
                next_ring[index] = Some(due + LOOP_FX_PERIOD);
            }
            if let Some(npc) = slots[index].map(|s| &mut npc_entities[usize::from(s) - 1]) {
                let legs = match moving[index] {
                    Some((speed, _)) if speed > NPC_RUN_SPEED => run,
                    Some(_) => walk,
                    None => stand,
                };
                npc.fields[slot("legsAnim")] = legs;
                npc.fields[slot("torsoAnim")] = if sample < talk_until[index] { talk } else { legs };
            }
        }
        // Stand-ins exist only for the current scene's sources.
        let mut visible = entities.clone();
        visible.extend(markers.iter().take(sources.len()).cloned());
        visible.extend(slots.iter().flatten().map(|&s| npc_entities[usize::from(s) - 1].clone()));
        for (j, &(id, model)) in scene_movers[k].iter().enumerate() {
            let mover = &mut movers[j];
            mover.fields[slot("modelindex")] = model;
            for (field, value) in origin.into_iter().zip(state.poses[id].pos) { mover.fields[field] = value.to_bits(); }
            if frame > 0 && cut { mover.fields[flags] ^= 8; }
            visible.push(mover.clone());
        }
        visible.sort_unstable_by_key(|entity| entity.number);
        let sequence = frame as i32 + 1;
        let mut snap = Snapshot { server_time: time, message_num: sequence, delta_num: sequence-1, snap_flags: 0,
            ping: 0, server_command_num: 0, area_mask: [0;32], player_state: player, vehicle_player_state: None, entities: visible };
        canonicalize_snapshot(&mut snap);
        let payload = synthesize_snapshot_payload(sequence, 0, previous.as_ref(), &snap, &decoder.baselines, &[])?;
        demo::write_record(&mut writer, sequence, &payload)?;
        previous = Some(snap);
    }
    demo::write_end(&mut writer)?;
    writer.flush()?;

    let index = json!({
        "schema_version": 1,
        "demo": format!("{name}.dm_26"),
        "map": map,
        "game": game,
        "preroll_s": demo_seconds(0),
        "tail_s": TAIL as f64 / RATE as f64,
        "end_s": demo_seconds(total),
        "scenes": chapters,
    });
    std::fs::write(out.join(format!("{name}.chapters.json")), serde_json::to_vec_pretty(&index)?)?;
    Ok(())
}
