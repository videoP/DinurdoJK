//! Opt-in gameplay benchmark leaf. No application registration or production side effects.
//! Worker 09 supplies CLI dispatch, audio clock and capture ownership.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};
use jka_assets::{bsp::Bsp, pk3::AssetSearchPath};
use jka_protocol::server::Snapshot;

fn read_asset(vfs: &mut AssetSearchPath, qpath: &str, limit: usize)
    -> Result<jka_assets::pk3::Asset, String>
{
    vfs.read(qpath, limit).map_err(|e| e.to_string())?
        .ok_or_else(|| format!("missing asset: {qpath}"))
}

fn fingerprint(qpath: &str, asset: &jka_assets::pk3::Asset) -> Value {
    json!({"qpath":qpath, "sha256":format!("{:x}", Sha256::digest(&asset.bytes)),
        "bytes":asset.bytes.len(), "provider":asset.source.to_string_lossy()})
}

/// Inspect the *effective client VFS*, not a guessed PK3 priority. The caller
/// supplies the same base/game/override policy as the benchmark session.
/// `points` are authored JKA positions; no coordinates are manufactured here.
/// This is geometry evidence, not proof of traversability or network PVS.
pub(crate) fn inspect_install(
    base: &Path, game: Option<&Path>, allow_overrides: bool, map: &str,
    points: &BTreeMap<String, [f32; 3]>, assets: &BTreeMap<String, String>,
) -> Result<Value, String> {
    if map.is_empty() || map.split('/').any(|part| part.is_empty() || part == "." || part == "..")
        || !map.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b)) {
        return Err("expected safe map name such as mp/ffa3".into());
    }
    let mut vfs = crate::audiobench_cli::open_bench_vfs(base, game)?;
    vfs.set_allow_asset_overrides(allow_overrides);
    let bsp_path = format!("maps/{map}.bsp");
    let bsp_asset = read_asset(&mut vfs, &bsp_path, 512 * 1024 * 1024)?;
    let bsp_hash = fingerprint(&bsp_path, &bsp_asset);
    let bsp = Bsp::parse(&bsp_asset.bytes).map_err(|e| e.to_string())?;
    let (eal_path, eal) = jka_audio::audio::read_eal_map(&mut vfs, map)?
        .ok_or_else(|| format!("no EAL for {map}"))?;
    let eal_asset = read_asset(&mut vfs, &eal_path, 16 * 1024 * 1024)?;
    if eal.raw_data() != eal_asset.bytes.as_slice() {
        return Err("EAL changed during inspection".into());
    }
    let eal_hash = fingerprint(&eal_path, &eal_asset);
    let vis = bsp.visibility.as_ref().ok_or("BSP has no visibility data")?;
    let mut measured = BTreeMap::new();
    for (id, &pos) in points {
        if !pos.iter().all(|v| v.is_finite()) { return Err(format!("nonfinite point {id}")); }
        let env = eal.environment_at_jka(pos);
        let boxes: Vec<_> = eal.diffraction_boxes.iter().enumerate().filter_map(|(i, b)| {
            (env.as_ref().is_some_and(|e| e.environment == b.zone)
                && (0..3).all(|a| b.mins[a] <= pos[a] && pos[a] <= b.maxs[a])).then_some(i)
        }).collect();
        measured.insert(id, json!({"pos":pos,"cluster":vis.cluster_at(pos),"area":vis.area_at(pos),
            "eal":env.map(|e| json!({"preset":e.id,"cell":e.zone_index,
                "zone":e.environment,"name":e.preset.name})), "diffraction_boxes":boxes}));
    }
    let mut hashes = BTreeMap::new();
    for (id, path) in assets {
        let asset = read_asset(&mut vfs, path, 128 * 1024 * 1024)?;
        hashes.insert(id, fingerprint(path, &asset));
    }
    let entities: Vec<_> = bsp.entities.iter().enumerate().map(|(index, entity)| {
        let properties: BTreeMap<_,_> = entity.properties.iter().map(|(k,v)|
            (String::from_utf8_lossy(k).into_owned(), String::from_utf8_lossy(v).into_owned())).collect();
        json!({"index":index,"properties":properties})
    }).collect();
    let spawns: Vec<_> = bsp.deathmatch_spawns().iter().map(|s|
        json!({"pos":s.origin,"yaw":s.yaw,"initial":s.initial,"no_humans":s.no_humans})).collect();
    let apertures: Vec<_> = eal.apertures.iter().enumerate().map(|(i,a)|
        json!({"index":i,"preset":a.preset,"a":a.a,"b":a.b})).collect();
    let diffraction: Vec<_> = eal.diffraction_boxes.iter().enumerate().map(|(i,b)|
        json!({"index":i,"zone":b.zone,"mins":b.mins,"maxs":b.maxs})).collect();
    Ok(json!({"schema_version":1,"map":map,"bsp":bsp_hash,"eal":eal_hash,
        "eal_version": [eal.version.0,eal.version.1],"allow_overrides":allow_overrides,
        "points":measured,"assets":hashes,"entities":entities,"spawns":spawns,
        "apertures":apertures,"diffraction_boxes":diffraction,
        "steam_units_per_meter":jka_audio::steam_audio::JKA_UNITS_PER_METER,
        "evidence_kind":"client_vfs_geometry_only"}))
}

/// Point-cluster PVS candidate, not SV_BuildClientSnapshot (entity bounds,
/// area portals, broadcast flags and snapshot packet loss also matter).
pub(crate) fn bsp_point_pvs(bsp: &Bsp, viewer: [f32;3], emitter: [f32;3]) -> Option<bool> {
    let vis = bsp.visibility.as_ref()?;
    let from = vis.cluster_at(viewer)?;
    let to = vis.cluster_at(emitter)?;
    Some(vis.visible(Some(from), &[to]))
}

/// Raw decoded snapshot evidence. Call only on live *remote* snapshots BEFORE
/// presentation rewriting/filtering. The integration owns the bounded sink,
/// sample clock, connection epoch and server-side paired evidence.
pub(crate) fn snapshot_evidence(snapshot: &Snapshot, watched: &[u16], sample: u64,
    engine: &str, connection_epoch: &str) -> Value {
    let entities: Vec<_> = watched.iter().map(|&number| {
        match snapshot.entities.iter().find(|e| e.number == number) {
            Some(e) => json!({"number":number,"present":true,"loop_sound":e.field_i32("loopSound"),
                "event":e.field_i32("event"),"event_parm":e.field_i32("eventParm"),
                "entity_type":e.field_i32("eType"),"pos_base":[e.field_f32("pos.trBase[0]"),
                    e.field_f32("pos.trBase[1]"),e.field_f32("pos.trBase[2]")]}),
            None => json!({"number":number,"present":false}),
        }
    }).collect();
    json!({"schema_version":1,"sample":sample,"kind":"event","engine":engine,
        "data":{"extensions":{"gameplay_pvs":{"type":"client_snapshot","origin":"remote_wire",
            "connection_epoch":connection_epoch,"message_num":snapshot.message_num,
            "server_time":snapshot.server_time,"delta_num":snapshot.delta_num,
            "area_mask":snapshot.area_mask,"player_origin":snapshot.player_state.field_vec3("origin"),
            "entities":entities}}}})
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub pos: [f32;3], pub forward: [f32;3], pub up: [f32;3], pub velocity: [f32;3],
}
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub(crate) struct PoseKey {
    pub sample: u64, pub pos: [f32;3], pub forward: [f32;3], pub up: [f32;3],
    #[serde(default)] pub discontinuity: bool,
}
fn mix(a:[f32;3], b:[f32;3], t:f32)->[f32;3] { std::array::from_fn(|i| a[i]+(b[i]-a[i])*t) }
fn unit(v:[f32;3])->Option<[f32;3]> {
    let length = v.iter().map(|x|x*x).sum::<f32>().sqrt();
    (length.is_finite() && length > 1e-6).then(|| v.map(|x|x/length))
}
/// Shared sample-time visual pose adapter. Does not run AI or advance audio.
/// Keys are sorted, unique; discontinuity means hold previous pose until cut.
/// Antipodal/degenerate orientation is rejected, not silently guessed.
pub(crate) fn pose_at(keys: &[PoseKey], sample: u64) -> Option<Pose> {
    if keys.is_empty() || keys.windows(2).any(|w| w[0].sample >= w[1].sample) { return None; }
    let right = keys.partition_point(|k| k.sample <= sample);
    let a = &keys[right.saturating_sub(1)];
    let b = keys.get(right).filter(|_| right > 0 && !keys[right].discontinuity);
    let (t, velocity) = if let Some(b) = b {
        let span = (b.sample-a.sample) as f32;
        ((sample-a.sample) as f32/span, std::array::from_fn(|i| (b.pos[i]-a.pos[i])*48000.0/span))
    } else { (0.0,[0.0;3]) };
    let b = b.unwrap_or(a);
    let pos = mix(a.pos,b.pos,t);
    let forward = unit(mix(a.forward,b.forward,t))?;
    let u = mix(a.up,b.up,t);
    let dot = (0..3).map(|i|u[i]*forward[i]).sum::<f32>();
    let up = unit(std::array::from_fn(|i|u[i]-dot*forward[i]))?;
    let velocity = if a.discontinuity && a.sample == sample { [0.0;3] } else { velocity };
    if !pos.iter().chain(velocity.iter()).all(|v|v.is_finite()) { return None; }
    Some(Pose{pos,forward,up,velocity})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(sample:u64,x:f32,discontinuity:bool)->PoseKey {
        PoseKey{sample,pos:[x,0.,0.],forward:[1.,0.,0.],up:[0.,0.,1.],discontinuity}
    }
    #[test] fn sample_pose_and_cut() {
        let keys=[key(0,0.,false),key(48000,10.,false),key(96000,90.,true),key(144000,100.,false)];
        let mid=pose_at(&keys,24000).unwrap();
        assert_eq!(mid.pos,[5.,0.,0.]); assert_eq!(mid.velocity,[10.,0.,0.]);
        assert_eq!(pose_at(&keys,95999).unwrap().pos,[10.,0.,0.]);
        assert_eq!(pose_at(&keys,96000).unwrap().velocity,[0.;3]);
        assert_eq!(pose_at(&keys,120000).unwrap().pos,[95.,0.,0.]);
    }
}
