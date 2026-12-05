//! Explicit, headless AUDIOBENCH dispatch before application/config/device startup.
use jka_audio::audio::audiobench::{run_offline, RunConfig, VanillaAdapter, NativeAdapter, SteamAdapter};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::{Read, Write}, path::Path, sync::Arc};
const BASELINE: &str = "8cbcec37cb2b907683ab1838950f0bd4a454aab17b47d8be3582968788bb1b5e";

fn digest(path: &Path) -> Result<String, String> {
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut sha = Sha256::new();
    let mut buf = [0u8; 65536];
    loop { let n = f.read(&mut buf).map_err(|e| e.to_string())?; if n == 0 { break; } sha.update(&buf[..n]); }
    Ok(format!("{:x}", sha.finalize()))
}
fn new_json(path: &Path, value: &Value) -> Result<(), String> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut f, value).map_err(|e| e.to_string())?;
    f.write_all(b"\n").map_err(|e| e.to_string())
}
fn options(args: &[String], allowed: &[&str]) -> Result<BTreeMap<String,String>, String> {
    if args.len() % 2 != 0 { return Err("expected flag/value pairs".into()); }
    let mut out = BTreeMap::new();
    for pair in args.chunks_exact(2) {
        if !allowed.contains(&pair[0].as_str()) || out.insert(pair[0].clone(), pair[1].clone()).is_some() {
            return Err(format!("unknown or duplicate flag {}", pair[0]));
        }
    }
    Ok(out)
}
fn required<'a>(args: &'a BTreeMap<String,String>, flag: &str) -> Result<&'a str,String> {
    args.get(flag).map(String::as_str).filter(|v| !v.is_empty()).ok_or_else(|| format!("missing {flag}"))
}
fn unavailable(engine: &str) -> &'static str {
    match engine {
        "steam" => "Steam deterministic offline barrier unavailable; paced realtime requires experimental opt-in and BSP",
        "eax" | "echofield" | "vercidium" => "experimental strict final-mixer probe available with explicit -base; installed SDK and runtime validation pending",
        _ => "unknown engine",
    }
}
/// `open_game` treats `game` as a mod-folder *name* beside `base`'s root. The
/// benchmark passes staged asset folders (e.g. the compiled lab package) by
/// path, so an existing directory is searched directly ahead of `base`.
pub(crate) fn open_bench_vfs(base:&Path,game:Option<&Path>)->Result<jka_assets::pk3::AssetSearchPath,String> {
    use jka_assets::pk3::AssetSearchPath;
    match game.filter(|dir| dir.is_dir()) {
        Some(dir) => AssetSearchPath::open_search_dirs([dir, base]),
        None => AssetSearchPath::open_game(base,game),
    }.map_err(|e|e.to_string())
}
fn map_asset(map:&str,base:&Path,game:Option<&Path>)->Result<(jka_assets::pk3::AssetSearchPath,jka_assets::pk3::Asset),String> {
    if map.is_empty() || map.split('/').any(|p|p.is_empty()||p=="."||p=="..") || !map.bytes().all(|b|b.is_ascii_alphanumeric() || b"/_-".contains(&b)) {return Err("unsafe map name".into());}
    let mut vfs=open_bench_vfs(base,game)?;
    vfs.set_allow_asset_overrides(false);
    let bsp_path=format!("maps/{map}.bsp");
    let asset=vfs.read(&bsp_path,512*1024*1024).map_err(|e|e.to_string())?.ok_or("BSP missing")?;
    Ok((vfs,asset))
}
fn load_map(scene:&Path,base:&Path,game:Option<&Path>,hashes:&mut Value)->Result<(String,jka_assets::pk3::AssetSearchPath,jka_assets::pk3::Asset),String>{
    let raw:Value=serde_json::from_slice(&fs::read(scene).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let map=raw["map"].as_str().ok_or("map scene required")?;
    let (vfs,asset)=map_asset(map,base,game)?;
    hashes["bsp"]=json!(format!("{:x}",Sha256::digest(&asset.bytes)));
    if let Some(expected)=raw.pointer("/extensions/map_probe/bsp_sha256").and_then(Value::as_str) {if hashes["bsp"].as_str()!=Some(expected){return Err("scene was authored against a different BSP".into());}}
    // The authored lab is an optional compiled asset, not a synthetic assumption.
    if let Some(blocked)=raw.pointer("/extensions/wp12_lab/expected_blocked").and_then(Value::as_bool) {
        use jka_movement::{CollisionWorld,TraceWorld,TraceQuery};
        let point=|i:usize|->Result<[f32;3],String>{serde_json::from_value(raw["tracks"][i]["keys"][0]["pos"].clone()).map_err(|e|e.to_string())};
        let a=point(0)?;let b=point(1)?;
        let mut clip=CollisionWorld::from_bsp(&asset.bytes)?;
        for pos in [a,b] {
            let t=clip.trace(TraceQuery{start:pos,end:pos,mins:[-4.;3],maxs:[4.;3],pass_entity:-1,mask:1});
            if t.start_solid!=0 || t.all_solid!=0 {return Err("lab endpoint intersects BSP solid".into());}
        }
        for (start,end) in [(a,b),(b,a)] {
            let t=clip.trace(TraceQuery{start,end,mins:[0.;3],maxs:[0.;3],pass_entity:-1,mask:1});
            if t.start_solid!=0 || t.all_solid!=0 || (t.fraction<0.9999)!=blocked {return Err("compiled lab BSP does not match expected static line trace".into());}
        }
        let bsp=jka_assets::bsp::Bsp::parse(&asset.bytes).map_err(|e|e.to_string())?;
        let mesh=bsp.world_acoustic_mesh(4).map_err(|e|e.to_string())?;
        let solid=crate::scene::vercidium_solid_mesh(&clip).and_then(|r|r.ok());
        eprintln!("WP12_LAB_GEOMETRY {}",json!({"scene":raw["scene_id"],"bsp":hashes["bsp"],"expected_blocked":blocked,"surface_mesh":mesh_probe(&mesh,a,b,false),"clip_mesh":solid.as_ref().map(|m|mesh_probe(m,a,b,true))}));
    }
    Ok((map.to_owned(),vfs,asset))
}
fn native_adapter(scene: &Path, base: &Path, game: Option<&Path>, engine: &str, data: &str, hashes: &mut Value) -> Result<NativeAdapter,String> {
    use jka_assets::bsp::Bsp;
    use jka_audio::eal_worker::benchmark::Engine;
    let (map,mut vfs,asset)=load_map(scene,base,game,hashes)?;
    let bsp=Bsp::parse(&asset.bytes).map_err(|e|e.to_string())?;
    let collision=bsp.acoustic_collision().map_err(|e|e.to_string())?;
    let mesh=bsp.world_acoustic_mesh(4).map_err(|e|e.to_string())?;
    let solids=if engine=="vercidium" {
        let clip=jka_movement::CollisionWorld::from_bsp(&asset.bytes)?;
        let mesh=crate::scene::vercidium_solid_mesh(&clip).ok_or("native clip solid export unavailable")??;
        Some(jka_audio::VercidiumSolids::Prepared(Arc::new(mesh)))
    }else{None};
    let geometry=jka_audio::EchoGeometryInput::Prepared(Arc::new(collision),Arc::new(mesh),solids);
    let eal=if data=="bsp_eal" {
        let (_,map)=jka_audio::audio::read_eal_map(&mut vfs,&map)?.ok_or("requested EAL missing")?;
        hashes["eal"]=json!(format!("{:x}",Sha256::digest(map.raw_data())));Some(map)
    }else{None};
    let engine=match engine {"eax"=>Engine::Eax,"echofield"=>Engine::EchoField,"vercidium"=>Engine::Vercidium,_=>return Err("not a native engine".into())};
    Ok(NativeAdapter::new(engine,map,geometry,eal))
}
fn refused(out:&Path,scene:&Path,engine:&str,mode:&str,data:&str,seed:u64,run_id:&str,hashes:&Value,status:&str,reason:&str)->Result<u8,String>{
    fs::create_dir(out).map_err(|e|e.to_string())?;
    let raw:Value=serde_json::from_slice(&fs::read(scene).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    new_json(&out.join("manifest.json"),&json!({"schema_version":1,"run_id":run_id,"baseline":BASELINE,"scene_id":raw["scene_id"],"engine":engine,"mode":mode,"seed":seed,"data_requested":data,"data_effective":"unknown","capabilities":[],"hashes":hashes,"status":status,"reason":reason,"sample_rate":48000,"block_frames":480,"units_per_meter":raw["units_per_meter"],"capture_point":"not_applicable","output_channel_order":["L","R"],"requested_cvars":{},"effective_cvars":"unknown"}))?;
    new_json(&out.join("status.json"),&json!({"schema_version":1,"status":status,"reason":reason}))?;
    Ok(if status=="unsupported"{3}else{2})
}
fn result_code(result:jka_audio::audio::audiobench::Result<()>)->u8 {match result{Ok(())=>0,Err(e)=>{eprintln!("{e}");if e.status=="unsupported"{3}else{2}}}}
fn dispatch(args: &[String]) -> Result<u8,String> {
    match args.first().map(String::as_str) {
        Some("capabilities") => {
            let a=options(&args[1..], &["-out","-experimental"])?;
            let mut engines=json!({"vanilla":{"supported":true,"modes":["offline"],"data_modes":["bsp"],"capabilities":["direct_pcm","offline_deterministic","synthetic_presence"],"options":{},"validation":"implemented; runtime validation pending","geometry_free_only":true}});
            for name in ["eax","steam","echofield","vercidium"] { engines[name]=json!({"supported":false,"reason":unavailable(name)}); }
            if a.get("-experimental").map(String::as_str)==Some("true") {
                engines["vanilla"]["modes"]=json!(["offline","realtime"]);
                engines["vanilla"]["geometry_free_only"]=json!(false);
                engines["vanilla"]["options"]=json!({"attenuation":["legacy","physical"],"hrtf":[false],"procedural_audio":[false],"effects":[false]});
                for name in ["eax","echofield","vercidium","steam"] {
                    let platform=name=="steam" || cfg!(all(windows,target_arch="x86_64"));
                    let mut caps=vec!["direct_pcm","realtime_paced"];
                    if name!="steam"{caps.push("offline_pull");caps.push("eal");}
                    engines[name]=json!({"supported":platform,"experimental":true,"validation":"attemptable; runtime readiness and route evidence required","map_required":true,"comparative_only":true,"modes":if name=="steam"{vec!["realtime"]}else{vec!["offline","realtime"]},"default_data":if name=="eax"{"bsp_eal"}else{"bsp"},"data_modes":if name=="eax"{vec!["bsp_eal"]}else if name=="steam"{vec!["bsp"]}else{vec!["bsp","bsp_eal"]},"capabilities":caps,"options":{"attenuation":["legacy","physical"],"hrtf":[false,true]}});
                    if name!="steam" { engines[name]["strict_wet_oneshot_limit"]=json!(jka_audio::audio::audiobench::NATIVE_ONESHOT_LIMIT); }
                    if name=="echofield"{engines[name]["options"]["ray_budget"]=json!([32,64]);}
                }
            }
            new_json(Path::new(required(&a,"-out")?),&json!({"schema_version":1,"baseline":BASELINE,"engines":engines}))?; Ok(0)
        }
        Some("preset") => {
            // Print a quality preset as cfg lines (run_video.ps1 seeds its cfg).
            let name = args.get(1).ok_or("preset needs a name")?;
            let lines = crate::app::preset_cfg_lines(name).ok_or_else(|| format!("unknown preset {name}"))?;
            println!("{}", lines.join("
"));
            Ok(0)
        }
        Some("demo") => {
            // -scene is one scene file, or a folder whose replayable *.json
            // scenes on the first one's map are stitched in name order.
            let a = options(&args[1..], &["-scene", "-game", "-out", "-name", "-floor-z"])?;
            let floor = a.get("-floor-z").map(|z| z.parse::<f32>().map_err(|_| "-floor-z needs a number")).transpose()?;
            let scene_path = Path::new(required(&a, "-scene")?);
            let read = |path: &Path| jka_audio::audio::audiobench::Scene::read_replay(path).map_err(|e| e.to_string());
            let scenes = if scene_path.is_dir() {
                let mut files: Vec<_> = fs::read_dir(scene_path).map_err(|e| e.to_string())?
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json")))
                    .collect();
                files.sort();
                let mut scenes: Vec<jka_audio::audio::audiobench::Scene> = Vec::new();
                for file in files {
                    let map = scenes.first().and_then(|s| s.raw["map"].as_str());
                    match read(&file).and_then(|scene| crate::audiobench_replay::check(&scene, map).map(|()| scene)) {
                        Ok(scene) => { println!("scene {}", scene.id); scenes.push(scene); }
                        Err(reason) => eprintln!("skipped {}: {reason}", file.display()),
                    }
                }
                scenes
            } else {
                vec![read(scene_path)?]
            };
            let name = match a.get("-name") {
                Some(name) => name.clone(),
                None if scenes.len() == 1 => scenes[0].id.clone(),
                None => "audiobench".into(),
            };
            let game = required(&a, "-game")?;
            let out = Path::new(required(&a, "-out")?);
            if scenes.is_empty() { return Err("no replayable scenes".into()); }
            fs::create_dir(out).map_err(|e| format!("create fresh output directory: {e}"))?;
            crate::audiobench_replay::bake(&scenes, &name, game, out, floor).map_err(|e| e.to_string())?;
            println!("wrote {} with {} scene(s)", out.join(format!("{name}.dm_26")).display(), scenes.len());
            Ok(0)
        }
        Some("prepare") => {
            let a=options(&args[1..], &["-map","-base","-game","-out"])?;
            prepare_map_scenes(required(&a,"-map")?,Path::new(required(&a,"-base")?),a.get("-game").map(|p|Path::new(p)),Path::new(required(&a,"-out")?))?;Ok(0)
        }
        Some("inspect") => {
            let a=options(&args[1..], &["-request","-base","-game","-allow-overrides","-out"])?;
            let request:Value=serde_json::from_slice(&fs::read(required(&a,"-request")?).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let map=request["map"].as_str().ok_or("request missing map")?;
            let points=serde_json::from_value(request["points"].clone()).map_err(|e|e.to_string())?;
            let assets=serde_json::from_value(request["assets"].clone()).map_err(|e|e.to_string())?;
            let overrides=match a.get("-allow-overrides").map(String::as_str) {None|Some("false")=>false,Some("true")=>true,_=>return Err("-allow-overrides expects true or false".into())};
            let result=crate::audiobench_gameplay::inspect_install(Path::new(required(&a,"-base")?),a.get("-game").map(|p|Path::new(p)),overrides,map,&points,&assets)?;
            new_json(Path::new(required(&a,"-out")?),&result)?; Ok(0)
        }
        Some("run") => {
            let a=options(&args[1..], &["-scene","-engine","-data","-mode","-out","-seed","-base","-game","-native-probe","-settings"])?;
            let scene=Path::new(required(&a,"-scene")?); let out=Path::new(required(&a,"-out")?);
            let engine=required(&a,"-engine")?; let mode=required(&a,"-mode")?; let data=required(&a,"-data")?;
            let seed=required(&a,"-seed")?.parse::<u64>().map_err(|e|e.to_string())?;
            if !["vanilla","eax","steam","echofield","vercidium"].contains(&engine) || !["offline","realtime"].contains(&mode) || !["bsp","bsp_eal"].contains(&data) { return Err("invalid engine, mode or data".into()); }
            let mut hashes=json!({"scene":digest(scene)?,"binary":digest(&std::env::current_exe().map_err(|e|e.to_string())?)?});
            let run_id=out.parent().and_then(Path::file_name).or_else(||out.file_name()).and_then(|s|s.to_str()).unwrap_or("audiobench").to_owned();
            let experimental=a.get("-native-probe").map(String::as_str)==Some("true");
            let requested_cvars=match a.get("-settings") {Some(path)=>serde_json::from_slice::<Value>(&fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?,None=>json!({})};
            let raw:Value=serde_json::from_slice(&fs::read(scene).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let mapped=!raw["map"].is_null();
            let mut config=RunConfig {run_id:run_id.clone(),baseline:BASELINE.into(),engine:engine.into(),data:data.into(),seed:Some(seed),realtime:mode=="realtime",requested_cvars,hashes:hashes.clone(),..Default::default()};
            if engine=="vanilla" && !mapped {
                if !experimental && mode=="realtime"{return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"unsupported","paced realtime requires explicit experimental opt-in");}
                return Ok(result_code(run_offline(scene,out,&config,&mut VanillaAdapter::default())));
            }
            if !experimental || !mapped || (engine=="steam" && (mode!="realtime" || data!="bsp")) {
                return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"unsupported",if engine=="vanilla"{"map direct reference requires opt-in and installed BSP"}else{unavailable(engine)});
            }
            let base=Path::new(required(&a,"-base")?);let game=a.get("-game").map(|p|Path::new(p));
            if engine=="vanilla" || engine=="steam" {
                let (map,_,asset)=match load_map(scene,base,game,&mut hashes){Ok(v)=>v,Err(reason)=>return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"blocked",&reason)};
                config.hashes=hashes.clone();
                if engine=="vanilla" {return Ok(result_code(run_offline(scene,out,&config,&mut VanillaAdapter::mapped_reference())));}
                let bsp=match jka_assets::bsp::Bsp::parse(&asset.bytes){Ok(v)=>v,Err(e)=>return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"blocked",&e.to_string())};
                let mesh=match bsp.world_acoustic_mesh(4){Ok(v)=>Arc::new(v),Err(e)=>return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"blocked",&e.to_string())};
                return Ok(result_code(run_offline(scene,out,&config,&mut SteamAdapter::new(map,mesh))));
            }
            if !cfg!(all(windows,target_arch="x86_64")) {return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"unsupported","native probe requires Windows x64");}
            let mut adapter=match native_adapter(scene,base,game,engine,data,&mut hashes) {Ok(a)=>a,Err(reason)=>return refused(out,scene,engine,mode,data,seed,&run_id,&hashes,"blocked",&reason)};
            config.hashes=hashes;
            Ok(result_code(run_offline(scene,out,&config,&mut adapter)))
        }
        _ => Err("usage: -audiobench capabilities|inspect|prepare|demo|run (see tools/audiobench/README.md)".into()),
    }
}
pub(crate) fn entry() -> Option<u8> {
    if std::env::args_os().nth(1).as_deref()!=Some(std::ffi::OsStr::new("-audiobench")){return None;}
    // Same delay-loaded phonon.dll preload as normal startup, which this path returns before.
    #[cfg(windows)]
    if let Err(e) = crate::dependency_dll::preload("phonon.dll") {
        eprintln!("AUDIOBENCH: Steam Audio dependency: {e}");
        return Some(2);
    }
    let args:Vec<String>=std::env::args().skip(1).collect();
    Some(match dispatch(&args[1..]) {Ok(code)=>code,Err(e)=>{eprintln!("AUDIOBENCH: {e}");2}})
}

/// Two-sided segment/triangle diagnostic on the exact prepared acoustic input.
/// This is not a query into the SDK's acceleration structure. Keep hit records
/// bounded and preserve brush/material IDs (edge hits can be duplicated).
fn mesh_probe(mesh:&jka_assets::bsp::AcousticMesh,a:[f32;3],b:[f32;3],solid:bool)->Value {
    let sub=|x:[f64;3],y:[f64;3]|std::array::from_fn::<_,3,_>(|i|x[i]-y[i]);
    let dot=|x:[f64;3],y:[f64;3]|(0..3).map(|i|x[i]*y[i]).sum::<f64>();
    let cross=|x:[f64;3],y:[f64;3]|[x[1]*y[2]-x[2]*y[1],x[2]*y[0]-x[0]*y[2],x[0]*y[1]-x[1]*y[0]];
    let a=a.map(f64::from);let d=sub(b.map(f64::from),a);
    let sky_brushes:std::collections::BTreeSet<i32>=mesh.brushes.iter().enumerate().filter_map(|(i,&brush)|
        (brush>=0 && mesh.acoustic_flags.get(i).is_some_and(|f|f & jka_assets::bsp::ACOUSTIC_SKY!=0)).then_some(brush)).collect();
    let mut hits=Vec::new();let mut count=0usize;let mut kept=0usize;
    for (i,tri) in mesh.triangles.iter().take(mesh.world_triangles()).enumerate() {
        let brush=mesh.brushes.get(i).copied().unwrap_or(-1);
        let sky=mesh.acoustic_flags.get(i).is_some_and(|f|f & jka_assets::bsp::ACOUSTIC_SKY!=0);
        // Match Vercidium's sky-shell omission when reporting clip input.
        let excluded=solid && (sky || sky_brushes.contains(&brush));
        let [x,y,z]=tri.map(|v|mesh.vertices[v as usize].map(f64::from));
        let e1=sub(y,x);let e2=sub(z,x);let p=cross(d,e2);let det=dot(e1,p);
        if det.abs()<1e-9 {continue;}
        let t=sub(a,x);let u=dot(t,p)/det;let q=cross(t,e1);let v=dot(d,q)/det;let frac=dot(e2,q)/det;
        if u< -1e-7 || v< -1e-7 || u+v>1.0000001 || !(0.0..=1.0).contains(&frac) {continue;}
        count+=1;if !excluded {kept+=1;}
        if hits.len()<64 {hits.push(json!({"fraction":frac,"triangle":i,"brush":brush,"material":mesh.materials.get(i),"sky":sky,"excluded_by_vercidium_sky_policy":excluded}));}
    }
    hits.sort_by(|a,b|a["fraction"].as_f64().unwrap_or(0.).total_cmp(&b["fraction"].as_f64().unwrap_or(0.)));
    json!({"world_triangles":mesh.world_triangles(),"vertices":mesh.vertices.len(),"sky_brushes":sky_brushes.len(),"segment_triangle_hits":count,"hits_after_sky_policy":kept,"hits_truncated":count>hits.len(),"hits":hits,"scope":"prepared mesh input; not SDK hit results or deduplicated wall thickness"})
}

fn authored_probe(eal:&jka_audio::eal::EalMap,a:[f32;3],b:[f32;3])->Value {
    let zone=|p|eal.environment_at_jka(p).map(|z|json!({"cell":z.zone_index,"environment_index":z.environment,"preset_id":z.id}));
    let obstacle=eal.source_acoustics_jka(a,b).map(|r|json!({"index":r.index,"level_mb":r.obstruction.level_mb,"lf_ratio":r.obstruction.lf_ratio,"room_ratio":r.obstruction.room_ratio,"obstructs":r.obstruction.obstructs}));
    json!({"listener":zone(a),"source":zone(b),"obstacle_no_diffraction":obstacle,"dataset_sha256":format!("{:x}",Sha256::digest(eal.raw_data())),"scope":"read-only Rust EAL table query; compare with raw native EalMan and original Creative separately"})
}

/// Select a matched-distance A/B at one authored listener spawn. Source points
/// may be sampled in free BSP space; they need not be player spawn entities.
/// Static solid traces only: no claim about server PVS, doors or acoustic LOS.
fn prepare_map_scenes(map:&str,base:&Path,game:Option<&Path>,out:&Path)->Result<(),String>{
    use jka_movement::{CollisionWorld,TraceWorld,TraceQuery};
    let (mut vfs,asset)=map_asset(map,base,game)?;
    let bsp=jka_assets::bsp::Bsp::parse(&asset.bytes).map_err(|e|e.to_string())?;
    let mut clip=CollisionWorld::from_bsp(&asset.bytes)?;
    let trace=|clip:&mut CollisionWorld,a:[f32;3],b:[f32;3]|clip.trace(TraceQuery{start:a,end:b,mins:[0.;3],maxs:[0.;3],pass_entity:-1,mask:1});
    let valid=|clip:&mut CollisionWorld,p:[f32;3]| {
        if !p.iter().all(|v|v.is_finite()) || bsp.visibility.as_ref().is_some_and(|vis|vis.cluster_at(p).is_none()){return false;}
        // Small clearance volume avoids sources sitting on a solid boundary.
        let t=clip.trace(TraceQuery{start:p,end:p,mins:[-4.;3],maxs:[4.;3],pass_entity:-1,mask:1});
        t.start_solid==0 && t.all_solid==0
    };
    let points:Vec<_>=bsp.deathmatch_spawns().iter().map(|s|{let mut p=s.origin;p[2]+=24.;p}).filter(|&p|valid(&mut clip,p)).take(128).collect();
    type Pair=([f32;3],[f32;3],f32,f32);
    let classify=|clip:&mut CollisionWorld,a:[f32;3],b:[f32;3]|->Option<(bool,Pair)> {
        if !valid(clip,b){return None;}
        let distance=(0..3).map(|n|(b[n]-a[n]).powi(2)).sum::<f32>().sqrt();
        // JKA CHAN_AUTO: full volume 256 GU, legacy attenuation 0.0008.
        // Keep both sources well inside its 1506 GU silence threshold.
        if !(128.0..=513.0).contains(&distance){return None;}
        let t=trace(clip,a,b);let r=trace(clip,b,a);
        if t.start_solid!=0 || t.all_solid!=0 || r.start_solid!=0 || r.all_solid!=0{return None;}
        let pair=(a,b,distance,t.fraction);
        if t.fraction>=0.9999 && r.fraction>=0.9999{Some((true,pair))}
        else if (0.05..0.95).contains(&t.fraction) && (0.05..0.95).contains(&r.fraction){Some((false,pair))}
        else{None}
    };
    // Prefer an actual obstructed spawn-to-spawn path near 340 GU. Rotate
    // its displacement about the same listener, retaining height and range.
    let mut blocked_spawns=Vec::new();
    for &a in &points {for &b in &points {
        if let Some((false,pair))=classify(&mut clip,a,b){blocked_spawns.push(pair);}
    }}
    blocked_spawns.sort_by(|a,b|(a.2-340.).abs().total_cmp(&(b.2-340.).abs()));
    let mut matched=None;
    'authored: for blocked in blocked_spawns {
        let (a,b,_,_)=blocked;
        let dx=b[0]-a[0];let dy=b[1]-a[1];
        if dx.hypot(dy)<1.{continue;}
        for step in 1..72 {
            let angle=(step as f32)*std::f32::consts::TAU/72.;
            let (sin,cos)=angle.sin_cos();
            let p=[a[0]+dx*cos-dy*sin,a[1]+dx*sin+dy*cos,b[2]];
            if let Some((true,clear))=classify(&mut clip,a,p){matched=Some((clear,blocked));break 'authored;}
        }
    }
    // Sparse spawn layouts need not have a usable blocked spawn pair.
    // Sample a deterministic ring at equal height, looking for two valid
    // endpoints at one radius and one listener. Never compare two radii.
    if matched.is_none(){
        'rings: for radius in [340.,320.,384.,256.,448.,192.,512.,128.] {
            for &a in &points {
                let mut clear=None;let mut blocked=None;
                for step in 0..72 {
                    let angle=(step as f32)*std::f32::consts::TAU/72.;
                    let (sin,cos)=angle.sin_cos();
                    let p=[a[0]+radius*cos,a[1]+radius*sin,a[2]];
                    if let Some((is_clear,pair))=classify(&mut clip,a,p){
                        if is_clear{clear.get_or_insert(pair);}else{blocked.get_or_insert(pair);}
                    }
                    if let (Some(c),Some(b))=(clear,blocked){matched=Some((c,b));break 'rings;}
                }
            }
        }
    }
    let (direct,blocked)=matched.ok_or("no matched clear/obstructed pair at 128â€“512 GU; choose another map or author verified equal-distance probes")?;
    if (direct.2-blocked.2).abs()>0.05{return Err("matched probe range mismatch".into());}
    let mesh=bsp.world_acoustic_mesh(4).map_err(|e|e.to_string())?;
    let solid=crate::scene::vercidium_solid_mesh(&clip);
    let (solid,solid_error)=match solid {Some(Ok(m))=>(Some(m),None),Some(Err(e))=>(None,Some(e)),None=>(None,Some("solid export unsupported".to_owned()))};
    let (eal,eal_error)=match jka_audio::audio::read_eal_map(&mut vfs,map) {Ok(Some((_,m)))=>(Some(m),None),Ok(None)=>(None,Some("no authored EAL".to_owned())),Err(e)=>(None,Some(e))};
    fs::create_dir(out).map_err(|e|e.to_string())?;
    for (label,pair) in [("clear",direct),("occluded",blocked)] {
        let (a,b,distance,fraction)=pair;
        let id=format!("map_{}_{}",map.replace('/',"_"),label);
        let forward: [f32;3]=[(b[0]-a[0]),(b[1]-a[1]),0.];let len=(forward[0]*forward[0]+forward[1]*forward[1]).sqrt();let forward=if len>0.01{forward.map(|v|v/len)}else{[1.,0.,0.]};
        let mut scene=json!({"schema_version":1,"scene_id":id,"map":map,"units_per_meter":32.0,"sample_rate":48000,"block_frames":480,"seed":42,"duration_samples":491520,
            "cases":[{"id":"steady","start_sample":192000,"end_sample":384000,"settle_samples":96000}],
            "tracks":[{"id":"listener","kind":"listener","keys":[{"sample":0,"pos":a,"forward":forward,"up":[0,0,1]}]},{"id":"speaker","kind":"source","keys":[{"sample":0,"pos":b}]}],
            "signals":[{"id":"tone","kind":"sine","duration_samples":48000,"peak_amplitude":0.25,"frequency_hz":1000}],
            "events":[{"sample":192000,"type":"start_sound","source_id":"speaker","signal_id":"tone","gain_linear":0.2,"loop":true,"bus":"world"},{"sample":384000,"type":"stop_sound","source_id":"speaker"}],
            "expectations":[{"id":"level","case_id":"steady","metric":"rms_dbfs","reference":"comparative","required_capabilities":["direct_pcm"],"params":{"review":true}},
                {"id":"mixer_p95","case_id":"steady","metric":"mixer_wall_us_p95","reference":"comparative","required_capabilities":["direct_pcm"],"params":{"review":true}},
                {"id":"worker_p95","case_id":"steady","metric":"worker_wall_us_p95","reference":"comparative","required_capabilities":["native_worker_timing"],"params":{"review":true}}],
            "extensions":{"map_probe":{"bsp_sha256":format!("{:x}",Sha256::digest(&asset.bytes)),"point_policy":"same deathmatch listener spawn + 24 GU; matched source range and height; free BSP endpoints; bidirectional static OpenJK solid point trace, not server PVS","distance_gu":distance,"matched_distance_delta_gu":(direct.2-blocked.2).abs(),"trace_fraction":fraction,"purpose":"comparative route and transport evidence; not analytic target"}}});
        scene["extensions"]["map_probe"]["wp12_geometry"]=json!({"surface_mesh":mesh_probe(&mesh,a,b,false),"clip_mesh":solid.as_ref().map(|m|mesh_probe(m,a,b,true)),"clip_export_error":solid_error,"authored_eal":eal.as_ref().map(|m|authored_probe(m,a,b)),"eal_error":eal_error});
        new_json(&out.join(format!("{label}.json")),&scene)?;
    }
    Ok(())
}
