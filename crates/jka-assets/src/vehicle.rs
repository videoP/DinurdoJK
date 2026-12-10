//! Vehicle presentation metadata from JKA `ext_data/vehicles/*.veh` files.
//!
//! Multiplayer does not send a vehicle's Ghoul2 qpath directly. The server can
//! put the vehicle definition name in `CS_MODELS`/`modelindex`; OpenJK then
//! resolves that definition's `model` (and optional `skin`) before registering
//! `models/players/<model>/model.glm`.

use std::collections::BTreeMap;

use crate::{pk3::AssetSearchPath, com_parser::{ComFileKind, ComParser}};

const VEHICLE_DIRECTORY: &str = "ext_data/vehicles/";
const VEHICLE_EXTENSION: &str = ".veh";
const WEAPON_DIRECTORY: &str = "ext_data/vehicles/weapons/";
const WEAPON_EXTENSION: &str = ".vwp";
const MAX_VEHICLE_FILE_SIZE: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VehicleCameraDefinition {
    pub override_enabled: bool,
    pub range: f32,
    pub vert_offset: f32,
    pub horz_offset: f32,
    pub pitch_offset: f32,
    pub fov: f32,
    pub alpha: f32,
    pub pitch_dependent_vert_offset: bool,
}

impl Default for VehicleCameraDefinition {
    fn default() -> Self {
        // BG_VehicleSetDefaults initializes these to zero and the authored
        // .veh values replace them when cameraOverride is enabled.
        Self {
            override_enabled: false,
            range: 0.0,
            vert_offset: 0.0,
            horz_offset: 0.0,
            pitch_offset: 0.0,
            fov: 0.0,
            alpha: 0.0,
            pitch_dependent_vert_offset: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDefinition {
    pub name: String,
    pub model: String,
    pub skin: Option<String>,
    pub vehicle_type: Option<String>,
    pub camera: VehicleCameraDefinition,
    pub pod: PodracerDefinition,
    /// `weapMuzzle1..12`: the vehicle weapon (a `.vwp` name) fired from each
    /// `*muzzleN` bolt. Turret-owned muzzles are not resolved.
    pub weap_muzzles: [Option<String>; MAX_VEHICLE_MUZZLES],
    /// TaystJK VEH_LoadVehicle resolves these before any weapMuzzleN entries.
    pub weapons: [Option<String>; 2],
    /// VF_WEAPON turret fields are resolved in file order, BEFORE the deferred
    /// weap1/weap2/weapMuzzle1..10 fields in TaystJK VEH_LoadVehicle.
    pub turret_weapon_registrations: Vec<String>,
    pub turret_weapons: [Option<String>; 2],
    pub g2_radius: f32,
}

/// Presentation-only view of the jaPRO .veh fields. The vendored C loader
/// remains responsible for prediction parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct PodracerDefinition {
    pub enabled: bool,
    pub scale: f32,
    pub speed_max: f32,
    pub turning_speed: f32,
    pub fin_count: i32,
    pub fin_count_left: i32,
    pub fin_count_right: i32,
    pub fin_bloom_deg: f32,
    pub binder_shader: Option<String>,
}
impl Default for PodracerDefinition {
    fn default() -> Self {
        Self { enabled: false, scale: 1.0, speed_max: 800.0, turning_speed: 0.0,
            fin_count: 3, fin_count_left: -1, fin_count_right: -1,
            fin_bloom_deg: 18.0, binder_shader: None }
    }
}
impl PodracerDefinition {
    // jaPRO uses the network model scale in preference to the authored scale.
    pub fn top_speed(&self, model_scale: i32) -> f32 {
        let scale = if (1..=1023).contains(&model_scale) { model_scale as f32 / 100.0 }
            else if self.scale > 0.0 { self.scale } else { 1.0 };
        (self.speed_max * 4.0 * scale).max(1.0)
    }
    pub fn max_turn_rate(&self) -> f32 {
        if self.turning_speed > 0.0 { self.turning_speed * 20.0 } else { 120.0 }
    }
    pub fn fins(&self, left: bool) -> usize {
        let count = if left { self.fin_count_left } else { self.fin_count_right };
        (if count < 0 { self.fin_count } else { count }).clamp(0, 12) as usize
    }
}
impl VehicleDefinition {
    pub fn podracer(&self) -> Option<&PodracerDefinition> {
        (self.pod.enabled && self.vehicle_type.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("VH_SPEEDER"))).then_some(&self.pod)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VehicleWeaponDefinition {
    pub name: Option<String>,
    /// `.vwp` muzzleFX, shotFX, impactFX, model and loopSound (not CS_EFFECTS).
    pub muzzle_fx: Option<String>,
    pub shot_fx: Option<String>,
    pub impact_fx: Option<String>,
    pub model: Option<String>,
    pub loop_sound: Option<String>,
    pub projectile: bool,
    pub has_gravity: bool,
    pub ion_weapon: bool,
    pub saber_blockable: bool,
    pub g2_mark_shader: Option<String>,
    pub g2_mark_size: f32,
    pub speed: f32,
    pub homing: f32,
    pub homing_fov: f32,
    pub lock_on_time: i32,
    pub damage: i32,
    pub splash_damage: i32,
    pub splash_radius: f32,
    pub ammo_per_shot: i32,
    pub health: i32,
    pub width: f32,
    pub height: f32,
    pub lifetime: i32,
    pub explode_on_expire: bool,
}

pub const MAX_VEHICLE_MUZZLES: usize = 12;

#[derive(Debug, Clone, Default)]
pub struct VehicleDefinitions {
    definitions: BTreeMap<String, VehicleDefinition>,
    /// Vehicle weapon name (lower case) -> `muzzleFX` effect from `.vwp` files.
    weapon_definitions: BTreeMap<String, VehicleWeaponDefinition>,
}

impl VehicleDefinitions {
    pub fn get(&self, name: &str) -> Option<&VehicleDefinition> {
        self.definitions.get(&name.to_ascii_lowercase())
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// `g_vehWeaponInfo[weapon].iMuzzleFX` as an effect name.
    pub fn weapon_muzzle_fx(&self, weapon: &str) -> Option<&str> {
        self.weapon_definition(weapon)?.muzzle_fx.as_deref()
    }

    pub fn weapon_definition(&self, weapon: &str) -> Option<&VehicleWeaponDefinition> {
        self.weapon_definitions.get(&weapon.to_ascii_lowercase())
    }

    /// TaystJK VEH_LoadVehicle/VehWeaponIndexForName; 0 is reserved and
    /// MAX_VEH_WEAPONS is 16. The internal .vwp name is the dedup key.
    pub fn register_weapons_for_vehicle(&self, vehicle: &str, registered: &mut Vec<String>) {
        let Some(definition) = self.get(vehicle) else { return };
        for name in definition.turret_weapon_registrations.iter().map(String::as_str)
            .chain(definition.weapons.iter().chain(definition.weap_muzzles.iter().take(10)).filter_map(Option::as_deref))
        {
            if registered.iter().any(|key| self.weapon_definition(key)
                .and_then(|weapon| weapon.name.as_deref()).is_some_and(|n| n.eq_ignore_ascii_case(name))) {
                continue;
            }
            if registered.len() >= 15 { break; }
            if self.weapon_definition(name).is_some() { registered.push(name.to_ascii_lowercase()); }
        }
    }
}

/// A native Rust mirror of the registration table for one cgame. Rebuild only
/// when the ordered vehicle registration history changes (including demo seeks).
#[derive(Debug, Default)]
pub struct VehicleWeaponTable {
    sources: Vec<String>,
    pub names: Vec<String>,
}
impl VehicleWeaponTable {
    pub fn sync(&mut self, definitions: &VehicleDefinitions, sources: &[String]) {
        if self.sources.as_slice() == sources { return; }
        self.names.clear();
        for name in sources { definitions.register_weapons_for_vehicle(name, &mut self.names); }
        self.sources = sources.to_vec();
    }
    pub fn get<'a>(&self, definitions: &'a VehicleDefinitions, id: i32) -> Option<&'a VehicleWeaponDefinition> {
        definitions.weapon_definition(self.names.get(usize::try_from(id.checked_sub(1)?).ok()?)?)
    }

}

pub fn load_vehicle_definitions(assets: &mut AssetSearchPath) -> Result<VehicleDefinitions, String> {
    let names = assets
        .names()
        .filter(|name| name.starts_with(VEHICLE_DIRECTORY) && name.ends_with(VEHICLE_EXTENSION))
        .map(str::to_owned)
        .collect::<Vec<_>>();

    let mut definitions = BTreeMap::new();
    for name in names {
        let Some(asset) = assets
            .read(&name, MAX_VEHICLE_FILE_SIZE)
            .map_err(|error| format!("{name}: {error}"))?
        else {
            continue;
        };
        parse_vehicle_file(&asset.bytes, &mut definitions)
            .map_err(|error| format!("{name}: {error}"))?;
    }
    let mut weapon_definitions = BTreeMap::new();
    let weapons = assets
        .names()
        .filter(|name| name.starts_with(WEAPON_DIRECTORY) && name.ends_with(WEAPON_EXTENSION))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for name in weapons {
        let Some(asset) = assets
            .read(&name, MAX_VEHICLE_FILE_SIZE)
            .map_err(|error| format!("{name}: {error}"))?
        else {
            continue;
        };
        // A malformed weapon file only loses its muzzle effects.
        let _ = parse_weapon_file(&asset.bytes, &mut weapon_definitions);
    }
    Ok(VehicleDefinitions { definitions, weapon_definitions })
}

/// `BG_ParseVehWeaponParm`: use the authored shotFX, muzzleFX, impactFX
/// and optional model, instead of treating a vehicle index as CS_EFFECTS.
fn parse_weapon_file(
    bytes: &[u8],
    out: &mut BTreeMap<String, VehicleWeaponDefinition>,
) -> Result<(), String> {
    let mut parser = ComParser::new(bytes, ComFileKind::Vehicle);
    while let Some(name) = parser.token(true)? {
        if parser.token(true)?.as_deref() != Some("{") {
            return Err(format!("vehicle weapon {name:?} missing opening '{{'"));
        }
        let mut weapon = VehicleWeaponDefinition::default();
        loop {
            let Some(key) = parser.token(true)? else {
                return Err("unexpected EOF in vehicle weapon".into());
            };
            if key == "}" { break; }
            match key.to_ascii_lowercase().as_str() {
                "muzzlefx" => weapon.muzzle_fx = parser.token(false)?.filter(|v| !v.is_empty()),
                "shotfx" => weapon.shot_fx = parser.token(false)?.filter(|v| !v.is_empty()),
                "impactfx" => weapon.impact_fx = parser.token(false)?.filter(|v| !v.is_empty()),
                "model" => weapon.model = parser.token(false)?.filter(|v| !v.is_empty()),
                "loopsound" => weapon.loop_sound = parser.token(false)?.filter(|v| !v.is_empty()),
                "name" => { let value = parser.token(false)?; if weapon.name.is_none() { weapon.name = value; } }
                "g2markshader" => weapon.g2_mark_shader = parser.token(false)?.filter(|v| !v.is_empty()),
                "projectile" => weapon.projectile = parser.token(false)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) != 0.0,
                "hasgravity" => weapon.has_gravity = parser.token(false)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) != 0.0,
                "ionweapon" => weapon.ion_weapon = parser.token(false)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) != 0.0,
                "saberblockable" => weapon.saber_blockable = parser.token(false)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) != 0.0,
                "explodeonexpire" => weapon.explode_on_expire = parser.token(false)?.and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) != 0.0,
                "g2marksize" => weapon.g2_mark_size = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "speed" => weapon.speed = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "homing" => weapon.homing = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "homingfov" => weapon.homing_fov = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "splashradius" => weapon.splash_radius = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "width" => weapon.width = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "height" => weapon.height = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "lockontime" => weapon.lock_on_time = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                "damage" => weapon.damage = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                "splashdamage" => weapon.splash_damage = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                "ammopershot" => weapon.ammo_per_shot = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                "health" => weapon.health = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                "lifetime" => weapon.lifetime = parser.token(false)?.and_then(|v| v.parse().ok()).unwrap_or(0),
                _ => parser.skip_rest_of_line(),
            }
        }
        out.entry(name.to_ascii_lowercase()).or_insert(weapon);
    }
    Ok(())
}

fn parse_vehicle_file(
    bytes: &[u8],
    definitions: &mut BTreeMap<String, VehicleDefinition>,
) -> Result<(), String> {
    let mut parser = ComParser::new(bytes, ComFileKind::Vehicle);
    while let Some(name) = parser.token(true)? {
        if name == "{" || name == "}" {
            return Err(format!("unexpected vehicle token {name:?}"));
        }
        let Some(open) = parser.token(true)? else {
            return Err(format!("unexpected EOF after vehicle {name:?}"));
        };
        if open != "{" {
            return Err(format!("vehicle {name:?} missing opening '{{'"));
        }

        let mut model = None;
        let mut skin = None;
        let mut vehicle_type = None;
        let mut camera = VehicleCameraDefinition::default();
        let mut pod = PodracerDefinition::default();
        let mut weap_muzzles: [Option<String>; MAX_VEHICLE_MUZZLES] = Default::default();
        let mut weapons: [Option<String>; 2] = Default::default();
        let mut turret_weapon_registrations = Vec::new();
        let mut turret_weapons: [Option<String>; 2] = Default::default();
        let mut g2_radius = 0.0;
        loop {
            let Some(key) = parser.token(true)? else {
                return Err(format!("unexpected EOF while parsing vehicle {name:?}"));
            };
            if key == "}" {
                break;
            }
            if key == "{" {
                // A nested block (turret1 { ... }): skip to its matching brace.
                let mut depth = 1;
                while depth > 0 {
                    match parser.token(true)?.as_deref() {
                        Some("{") => depth += 1,
                        Some("}") => depth -= 1,
                        Some(_) => {}
                        None => return Err(format!("unexpected EOF in nested block of vehicle {name:?}")),
                    }
                }
                continue;
            }
            let lower = key.to_ascii_lowercase();
            if let Some(slot) = lower
                .strip_prefix("weapmuzzle")
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|n| (1..=MAX_VEHICLE_MUZZLES).contains(n))
            {
                weap_muzzles[slot - 1] = parser.token(false)?.filter(|weapon| !weapon.is_empty() && weapon != "0");
                continue;
            }
            match lower.as_str() {
                "turret1weap" | "turret2weap" => {
                    let slot = usize::from(lower == "turret2weap");
                    let value = parser.token(false)?.filter(|v| !v.is_empty() && v != "0");
                    if let Some(name) = &value { turret_weapon_registrations.push(name.clone()); }
                    turret_weapons[slot] = value;
                }
                "g2radius" => parse_camera_float(&mut parser, &mut g2_radius)?,
                "weap1" | "weap2" => {
                    let slot = usize::from(lower == "weap2");
                    weapons[slot] = parser.token(false)?
                        .filter(|weapon| !weapon.is_empty() && weapon != "0");
                }
                "model" => {
                    if let Some(value) = parser.token(false)? {
                        let value = value.replace('\\', "/");
                        if !value.is_empty() {
                            model = Some(value);
                        }
                    }
                }
                "skin" => {
                    if let Some(value) = parser.token(false)? {
                        let value = value.replace('\\', "/");
                        if !value.is_empty() && !value.eq_ignore_ascii_case("default") {
                            skin = Some(value);
                        }
                    }
                }
                "type" => {
                    vehicle_type = parser.token(false)?;
                }
                "podracerphysics" => {
                    if let Some(value) = parser.token(false)? { pod.enabled = parse_vehicle_bool(&value); }
                }
                "scale" => parse_camera_float(&mut parser, &mut pod.scale)?,
                "speedmax" => parse_camera_float(&mut parser, &mut pod.speed_max)?,
                "turningspeed" => parse_camera_float(&mut parser, &mut pod.turning_speed)?,
                "podfinbloomdeg" => parse_camera_float(&mut parser, &mut pod.fin_bloom_deg)?,
                "podfincount" | "podfincountleft" | "podfincountright" => {
                    if let Some(n) = parser.token(false)?.and_then(|v| v.parse::<i32>().ok()) {
                        match lower.as_str() {
                            "podfincount" => pod.fin_count = n,
                            "podfincountleft" => pod.fin_count_left = n,
                            _ => pod.fin_count_right = n,
                        }
                    }
                }
                "bindershader" => pod.binder_shader = parser.token(false)?.filter(|s| !s.is_empty() && s != "0"),
                "cameraoverride" => {
                    if let Some(value) = parser.token(false)? {
                        camera.override_enabled = parse_vehicle_bool(&value);
                    }
                }
                "camerarange" => parse_camera_float(&mut parser, &mut camera.range)?,
                "cameravertoffset" => parse_camera_float(&mut parser, &mut camera.vert_offset)?,
                "camerahorzoffset" => parse_camera_float(&mut parser, &mut camera.horz_offset)?,
                "camerapitchoffset" => parse_camera_float(&mut parser, &mut camera.pitch_offset)?,
                "camerafov" => parse_camera_float(&mut parser, &mut camera.fov)?,
                "cameraalpha" => parse_camera_float(&mut parser, &mut camera.alpha)?,
                "camerapitchdependantvertoffset" => {
                    if let Some(value) = parser.token(false)? {
                        camera.pitch_dependent_vert_offset = parse_vehicle_bool(&value);
                    }
                }
                _ => parser.skip_rest_of_line(),
            }
        }

        // A malformed or abstract block with no model is not renderable, so it
        // should not shadow a later usable definition of the same name.
        if let Some(model) = model {
            definitions
                .entry(name.to_ascii_lowercase())
                .or_insert_with(|| VehicleDefinition {
                    name,
                    model,
                    skin,
                    vehicle_type,
                    camera,
                    pod,
                    weap_muzzles,
                    weapons,
                    turret_weapon_registrations,
                    turret_weapons,
                    g2_radius,
                });
        }
    }
    Ok(())
}

fn parse_vehicle_bool(value: &str) -> bool {
    // OpenJK VF_BOOL is atof(value) != 0. Keep friendly textual forms too.
    value
        .parse::<f32>()
        .map_or_else(
            |_| matches!(value.to_ascii_lowercase().as_str(), "true" | "yes" | "on"),
            |number| number != 0.0,
        )
}

fn parse_camera_float(parser: &mut ComParser<'_>, target: &mut f32) -> Result<(), String> {
    let Some(value) = parser.token(false)? else {
        return Ok(());
    };
    if let Ok(parsed) = value.parse::<f32>() {
        if parsed.is_finite() {
            *target = parsed;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_muzzle_weapons_skipping_nested_turret_blocks() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(
            br#"
                atst {
                    model atst
                    turret1
                    {
                        weapon atst_laser
                        muzzle1 3
                    }
                    weapMuzzle2 atst_rocket
                    weapMuzzle3 0
                }
            "#,
            &mut defs,
        )
        .unwrap();
        let atst = &defs["atst"];
        assert_eq!(atst.weap_muzzles[1].as_deref(), Some("atst_rocket"));
        assert_eq!(atst.weap_muzzles[2], None);
        let mut fx = BTreeMap::new();
        parse_weapon_file(b"swoop_laser
{
name swoop_laser
muzzleFX \"ships/swoop_blastermuzzleflash\"
speed 2500
}
", &mut fx).unwrap();
        assert_eq!(fx["swoop_laser"].muzzle_fx.as_deref(), Some("ships/swoop_blastermuzzleflash"));
    }

    #[test]
    fn parses_model_and_skin_from_vehicle_blocks() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(
            br#"
                // Stock-style vehicle definition.
                x-wing {
                    name "X-Wing"
                    type VH_FIGHTER
                    model x-wing
                    skin red
                    speedMax 900
                }
                swoop {
                    model "swoop"
                    skin default
                }
            "#,
            &mut defs,
        )
        .unwrap();

        let xwing = &defs["x-wing"];
        assert_eq!(xwing.model, "x-wing");
        assert_eq!(xwing.skin.as_deref(), Some("red"));
        assert_eq!(xwing.vehicle_type.as_deref(), Some("VH_FIGHTER"));
        let swoop = &defs["swoop"];
        assert_eq!(swoop.model, "swoop");
        assert_eq!(swoop.skin, None);
    }

    #[test]
    fn parses_openjk_vehicle_camera_overrides() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(
            br#"tie-fighter {
                type VH_FIGHTER
                model tie_fighter
                cameraOverride 1
                cameraRange 240
                cameraVertOffset 48
                cameraHorzOffset -8
                cameraPitchOffset 3
                cameraFOV 90
                cameraAlpha 0.5
                cameraPitchDependantVertOffset 1
            }"#,
            &mut defs,
        )
        .unwrap();
        let tie = &defs["tie-fighter"];
        assert!(tie.camera.override_enabled);
        assert_eq!(tie.camera.range, 240.0);
        assert_eq!(tie.camera.vert_offset, 48.0);
        assert_eq!(tie.camera.horz_offset, -8.0);
        assert_eq!(tie.camera.pitch_offset, 3.0);
        assert_eq!(tie.camera.fov, 90.0);
        assert_eq!(tie.camera.alpha, 0.5);
        assert!(tie.camera.pitch_dependent_vert_offset);
    }

    #[test]
    fn first_definition_wins_like_jka_parameter_loading() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(b"X-Wing { model first }\nx-wing { model second }\n", &mut defs).unwrap();
        assert_eq!(defs["x-wing"].model, "first");
    }
    #[test]
    fn vehicle_weapon_indices_use_taystjk_registration_order_and_effect_names() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(br#"tie-fighter {
            type VH_FIGHTER
            model tie_fighter
            weapMuzzle1 tie_laser
            weapMuzzle2 tie_laser
            weap1 tie_laser
            weap2 tie_torpedo
        }"#, &mut defs).unwrap();
        let mut weapons = BTreeMap::new();
        parse_weapon_file(br#"tie_laser {
            name tie_laser
            projectile 1
            muzzleFX ships/tie_muzzle
            shotFX ships/tie_shot
            impactFX ships/tie_impact
        }
        tie_torpedo {
            name tie_torpedo
            model models/weapons2/tie/torpedo.md3
            shotFX ships/tie_torpedo
        }"#, &mut weapons).unwrap();
        let db = VehicleDefinitions { definitions: defs, weapon_definitions: weapons };
        let mut registered = Vec::new();
        db.register_weapons_for_vehicle("tie-fighter", &mut registered);
        assert_eq!(registered, vec!["tie_laser", "tie_torpedo"]);
        assert_eq!(db.weapon_definition(&registered[0]).unwrap().shot_fx.as_deref(), Some("ships/tie_shot"));
        assert_eq!(db.weapon_definition(&registered[1]).unwrap().model.as_deref(), Some("models/weapons2/tie/torpedo.md3"));
        db.register_weapons_for_vehicle("tie-fighter", &mut registered);
        assert_eq!(registered.len(), 2);
    }

    #[test]
    fn turret_fields_register_in_file_order_before_deferred_weapons() {
        let mut defs = BTreeMap::new();
        parse_vehicle_file(b"ship {\nmodel ship\nweap1 laser\nturret2Weap rear\nturret1Weap front\nweap2 bomb\nweapMuzzle1 laser\n}", &mut defs).unwrap();
        let mut weapons = BTreeMap::new();
        for name in ["laser", "rear", "front", "bomb"] {
            parse_weapon_file(format!("{name} {{\nname {name}\nprojectile 1\nspeed 1200\n}}\n").as_bytes(), &mut weapons).unwrap();
        }
        let db = VehicleDefinitions { definitions: defs, weapon_definitions: weapons };
        let mut table = VehicleWeaponTable::default();
        table.sync(&db, &["ship".to_owned()]);
        assert_eq!(table.names, ["rear", "front", "laser", "bomb"]);
        assert_eq!(table.get(&db, 4).unwrap().speed, 1200.0);
        assert!(table.get(&db, 0).is_none());
        table.sync(&db, &[]);
        assert!(table.names.is_empty());
    }

}
