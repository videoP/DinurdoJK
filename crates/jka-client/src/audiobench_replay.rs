//! Encode the lab listener and world sounds as ordinary JKA demo entities.
//! The same recording can be played through any positional audio backend.
use jka_audio::audio::audiobench::Scene;
use jka_protocol::{
    demo,
    demo_bake::{canonicalize_snapshot, synthesize_snapshot_payload},
    entity_event::EntityEvent,
    gamestate::{EntityState, ENTITY_FIELDS},
    server::{Decoder, Snapshot},
};
use std::{collections::BTreeMap, fs::File, io::{BufWriter, Write}, path::Path};

const RATE: u64 = 48_000;
const STEP: u64 = 480; // 10 ms snapshots; the wire clock is in milliseconds.

struct Cue {
    sample: u64,
    source: usize,
    sound: u32, // zero stops a loop
    looping: bool,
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

/// The caller supplies a fresh directory, mounted as fs_homepath. All output
/// stays there, including the sound assets used when replaying the demo.
pub(crate) fn bake(scene: &Scene, game: &str, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let map = scene.raw["map"].as_str().ok_or("a map scene is required")?;
    if !map.split('/').all(safe_name) || !safe_name(&scene.id) || !safe_name(game) {
        return Err("invalid map, scene or mod name".into());
    }
    let listener = scene.track_id("listener").ok_or("missing listener")?;
    let sources: Vec<_> = scene.track_ids("source").collect();
    if scene.track_ids("listener").count() != 1 || sources.is_empty() || sources.len() > 256 {
        return Err("replay requires one listener and 1..256 source tracks".into());
    }
    let mod_dir = out.join(game);
    std::fs::create_dir(&mod_dir)?;
    let mut pak = zip::ZipWriter::new(BufWriter::new(File::create_new(mod_dir.join("audiobench.pk3"))?));
    let mut decoder = Decoder::new();
    decoder.configstrings.insert(0, format!(r"\mapname\{map}\protocol\26\sv_maxclients\32\g_gametype\0").into_bytes());
    decoder.configstrings.insert(1, format!(r"\fs_game\{game}\sv_serverid\1").into_bytes());
    decoder.configstrings.insert(crate::cgame::CS_PLAYERS, br"\n\AudioBench\t\3".to_vec());
    decoder.client_number = 0;
    let mut cues = Vec::new();
    let mut assets = BTreeMap::new();
    // Stop/replacement can truncate a one-shot. The protocol has no generic
    // CHAN_AUTO stop, so clip its asset at the same boundary before encoding.
    let mut next_event = vec![scene.duration; sources.len()];
    for event in scene.events.iter().rev() {
        let e = &event.payload;
        if e["type"] == "marker" { continue; }
        let source = sources.iter().position(|id| Some(*id) == e["source_id"].as_str()).ok_or("unknown event source")?;
        let (sound, looping) = match e["type"].as_str() {
            Some("stop_sound") => (0, false),
            Some("start_sound") => {
                if e["bus"].as_str().unwrap_or("world") != "world" { return Err("replay supports the world bus only".into()); }
                let signal = e["signal_id"].as_str().ok_or("missing signal_id")?;
                let pcm = scene.signals.get(signal).ok_or("missing generated or pinned signal")?;
                let gain = e["gain_linear"].as_f64().filter(|v| (0.0..=1.0).contains(v)).ok_or("gain outside 0..1")? as f32;
                let looping = e["loop"].as_bool().unwrap_or(false);
                let len = if looping { pcm.len() } else { pcm.len().min((next_event[source] - event.sample) as usize) };
                if len == 0 { return Err("zero-length sound interval".into()); }
                let key = (signal, gain.to_bits(), len);
                let index = if let Some(&index) = assets.get(&key) { index } else {
                    let index = assets.len() as u32 + 1;
                    if index > 255 { return Err("demo exceeds the 255 sound configstrings".into()); }
                    let path = format!("sound/audiobench/{}/{index}.wav", scene.id);
                    pak.start_file(&path, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated))?;
                    wav(&mut pak, &pcm[..len], gain)?;
                    decoder.configstrings.insert(crate::cgame::CS_SOUNDS + index as u16, path.into_bytes());
                    assets.insert(key, index);
                    index
                };
                (index, looping)
            }
            other => return Err(format!("unsupported replay event {other:?}").into()),
        };
        next_event[source] = event.sample;
        cues.push(Cue { sample: event.sample, source, sound, looping });
    }
    cues.reverse();
    pak.finish()?.flush()?;

    let mut writer = BufWriter::new(File::create_new(out.join(format!("{}.dm_26", scene.id)))?);
    demo::write_record(&mut writer, 0, &demo::synthesize_gamestate_payload(&decoder, 0)?)?;
    let slot = |name: &str| ENTITY_FIELDS.iter().position(|(field, _)| *field == name).expect("protocol 26 field");
    let origin = [slot("pos.trBase[0]"), slot("pos.trBase[1]"), slot("pos.trBase[2]")];
    let (event_slot, parm, loop_slot, flags) = (slot("event"), slot("eventParm"), slot("loopSound"), slot("eFlags"));
    let mut entities: Vec<_> = (0..sources.len()).map(|i| {
        let mut ent = EntityState { number: 32 + i as u16, fields: [0; ENTITY_FIELDS.len()] };
        ent.fields[slot("pos.trType")] = 1; // TR_INTERPOLATE
        ent
    }).collect();
    let mut previous = None;
    let mut pending = cues.iter().peekable();
    let mut camera_flags = 0;
    // A quiet baseline lets the demo seek rebuild state before any event,
    // including a one-shot at sample zero. Export trims this pre-roll.
    for frame in 0..=scene.duration.div_ceil(STEP) + 1 {
        let sample = frame.saturating_sub(1) * STEP;
        let state = scene.state(sample.min(scene.duration), 0, frame)?;
        let pose = &state.poses[listener];
        let [x,y,z] = pose.forward;
        let yaw = y.atan2(x);
        let pitch = (-z).atan2(x.hypot(y));
        let left0 = [-yaw.sin(), yaw.cos(), 0.];
        let roll = (-(pose.up[0]*left0[0] + pose.up[1]*left0[1])).atan2(
            -pose.up[0]*pitch.sin()*(-yaw.cos()) + pose.up[1]*pitch.sin()*yaw.sin() + pose.up[2]*pitch.cos());
        let time = 10000 + (frame * 10) as i32;
        let mut player = crate::app::camera_player_state(pose.pos, [pitch.to_degrees(),yaw.to_degrees(),roll.to_degrees()], 0, time);
        if pose.discontinuity && frame > 0 { camera_flags ^= 8; }
        player.set_field_bits("eFlags", camera_flags);
        for (&id, entity) in sources.iter().zip(&mut entities) {
            let p = &state.poses[id];
            for (field, value) in origin.into_iter().zip(p.pos) { entity.fields[field] = value.to_bits(); }
            if p.discontinuity && frame > 0 { entity.fields[flags] ^= 8; }
        }
        while frame > 0 && pending.peek().is_some_and(|cue| cue.sample <= sample) {
            let cue = pending.next().unwrap();
            let ent = &mut entities[cue.source];
            ent.fields[loop_slot] = if cue.looping { cue.sound } else { 0 };
            if cue.sound != 0 && !cue.looping {
                ent.fields[event_slot] = ((ent.fields[event_slot] + 256) & 768) | EntityEvent::EV_GENERAL_SOUND.as_i32() as u32;
                ent.fields[parm] = cue.sound;
            }
        }
        let sequence = frame as i32 + 1;
        let mut snap = Snapshot { server_time: time, message_num: sequence, delta_num: sequence-1, snap_flags: 0,
            ping: 0, server_command_num: 0, area_mask: [0;32], player_state: player, vehicle_player_state: None, entities: entities.clone() };
        canonicalize_snapshot(&mut snap);
        let payload = synthesize_snapshot_payload(sequence, 0, previous.as_ref(), &snap, &decoder.baselines, &[])?;
        demo::write_record(&mut writer, sequence, &payload)?;
        previous = Some(snap);
    }
    demo::write_end(&mut writer)?;
    writer.flush()?;
    Ok(())
}
