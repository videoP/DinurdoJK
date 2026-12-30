//! CPU measurements for locally supplied UE skins. Stream one rig and its
//! rebased poses as JSON lines, without serializing assets to disk.
#[allow(dead_code)]
#[path = "../../jka-ue-assets/src/character.rs"]
mod character;
#[allow(dead_code)]
#[path = "../../jka-ue-assets/src/transform.rs"]
mod transform;

use jka_assets::ghoul2::{model_bolt_matrix, parse_gla, parse_glm_native};
use jka_assets::skeleton::{HumanoidRig, PoseInput, PoseRetargeter, humanoid_reference};
use jka_assets::source1_rig::{
    SourceRigOptions, attach_humanoid_bolts_between_rigs, build_rig, rebase_source_ghoul2_pose,
};
use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use zip::ZipArchive;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read(z: &mut ZipArchive<File>, path: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    z.by_name(path)?
        .take(128 * 1024 * 1024)
        .read_to_end(&mut data)?;
    Ok(data)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut game = ZipArchive::new(File::open(args.next().ok_or("expected assets1.pk3")?)?)?;
    let path = args.next().ok_or("expected UE skin or --kyle")?;
    let anim = parse_gla(&read(&mut game, "models/players/_humanoid/_humanoid.gla")?)?;
    if path == "--kyle" {
        let glm = parse_glm_native(&read(&mut game, "models/players/kyle/model.glm")?)?;
        let names: Vec<_> = anim.skeleton.iter().map(|b| &b.name).collect();
        let pivots: Vec<_> = anim
            .skeleton
            .iter()
            .map(|b| b.base_pose.map(|r| r[3]))
            .collect();
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for s in &glm.lods[0].surfaces {
            if !matches!(
                glm.hierarchy[s.surface_index].name.as_str(),
                "r_hand" | "l_hand"
            ) {
                continue;
            }
            let start = vertices.len() as u32;
            for v in &s.vertices {
                let weights: Vec<_> = v
                    .weights
                    .iter()
                    .map(|w| (s.bone_references[w.local_bone_index], w.weight))
                    .collect();
                vertices.push((v.position, weights));
            }
            triangles.extend(s.triangles.iter().map(|t| t.map(|i| i + start)));
        }
        println!(
            "{}",
            json!({"names":names,"pivots":pivots,"vertices":vertices,"triangles":triangles})
        );
        for f in args {
            let frame = f.parse::<usize>()?;
            let skin = anim.compose_frame(frame)?;
            let right =
                model_bolt_matrix(&glm, &anim, &skin, "*r_hand")?.ok_or("missing right tag")?;
            let left =
                model_bolt_matrix(&glm, &anim, &skin, "*l_hand")?.ok_or("missing left tag")?;
            println!("{}", json!([frame, skin, right, left]));
        }
        return Ok(());
    }
    let mut z = ZipArchive::new(File::open(path)?)?;
    let name = z
        .file_names()
        .find(|n| n.ends_with("/source_model.json"))
        .ok_or("no descriptor")?
        .to_owned();
    let desc: Value = serde_json::from_slice(&read(&mut z, &name)?)?;
    if desc["format"] != "ue_skeletal" || !desc["scale"].is_null() || !desc["rebind"].is_null() {
        return Err("expected a default-fit UE character".into());
    }
    let mut data = Vec::new();
    for p in desc["parts"].as_array().ok_or("no parts")? {
        if !p["attach"].is_null() {
            return Err("socket accessory not supported".into());
        }
        let shaders: Vec<String> = serde_json::from_value(p["shaders"].clone())?;
        data.push((
            p["name"].as_str().ok_or("no name")?,
            read(&mut z, p["mesh"].as_str().ok_or("no mesh")?)?,
            shaders,
        ));
    }
    let parts: Vec<_> = data
        .iter()
        .map(|(name, mesh, shaders)| character::CharacterPart {
            name,
            mesh,
            shaders,
            attach: None,
        })
        .collect();
    let bone_map = if desc["bone_map"].is_null() {
        Default::default()
    } else {
        serde_json::from_value(desc["bone_map"].clone())?
    };
    let (s, g) = character::character_rig_input_mapped(&name, &parts, &bone_map)?;

    let target = humanoid_reference(HumanoidRig::Jk2_72);
    let plan = PoseRetargeter::new(&anim.skeleton, &target.skeleton)?;
    let mut rig = build_rig(&name, &s, &g, &target, &SourceRigOptions::default())?;
    let donor = parse_glm_native(&read(
        &mut game,
        desc["bolt_donor"]
            .as_str()
            .unwrap_or("models/players/kyle/model.glm"),
    )?)?;
    let reference = humanoid_reference(if donor.num_bones == 53 {
        HumanoidRig::Jka53
    } else {
        HumanoidRig::Jk2_72
    });
    attach_humanoid_bolts_between_rigs(&mut rig, &donor, &reference, &target)?;
    let pivots = rig.native_pivots.as_ref().ok_or("no native pivots")?;
    let bones: Vec<_> = target.skeleton.iter().map(|b| &b.name).collect();
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for surface in &rig.glm.lods[0].surfaces {
        let h = &rig.glm.hierarchy[surface.surface_index];
        if h.name.starts_with('*') {
            continue;
        }
        let start = vertices.len() as u32;
        for v in &surface.vertices {
            let weights: Vec<_> = v
                .weights
                .iter()
                .map(|w| {
                    let i = surface.bone_references[w.local_bone_index];
                    let bone = if i < bones.len() {
                        i
                    } else {
                        rig.source_jiggles[i - bones.len()].parent_gla
                    };
                    (bone, w.weight)
                })
                .collect();
            vertices.push((v.position, weights));
        }
        triangles.extend(surface.triangles.iter().map(|t| t.map(|i| i + start)));
    }
    println!(
        "{}",
        json!({"names":bones,"pivots":pivots,"vertices":vertices,"triangles":triangles,
                         "rms":rig.diagnostics.fit_rms,"truncated":rig.diagnostics.weight_truncations})
    );
    for f in args {
        let frame = f.parse::<usize>()?;
        let stock = anim.compose_frame(frame)?;
        let pose = plan.retarget(PoseInput::Ghoul2SkinMatrices(&stock))?;
        let skin = rebase_source_ghoul2_pose(&target, &pose, pivots)?;
        let right =
            model_bolt_matrix(&rig.glm, &target, &skin, "*r_hand")?.ok_or("missing right tag")?;
        let left =
            model_bolt_matrix(&rig.glm, &target, &skin, "*l_hand")?.ok_or("missing left tag")?;
        println!("{}", json!([frame, skin, right, left]));
    }
    Ok(())
}
