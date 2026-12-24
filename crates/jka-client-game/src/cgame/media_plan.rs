//! What a map load registers beyond the server's weapons and force powers:
//! the fixed tables of TaystJK `CG_RegisterSounds`, `CG_RegisterEffects` and
//! `CG_RegisterGraphics` (cg_main.c), limited to names this client plays.
//! Weapon, saber and force media stay in `WeaponFx::preload_combat`.
//!
//! JK2 differs in most of these paths, so it only gets the shared ones.

use super::{
    footsteps::{jk2_step_sound, Jk2StepKind, StepSound},
    ClientGameState,
};

/// `EV_PLAY_EFFECT` parms that name a fixed effect (effectTypes_t).
pub(super) const PLAY_EFFECT_TYPES: std::ops::RangeInclusive<i32> = 1..=19;

/// Fixed effects outside `EV_PLAY_EFFECT` and the weapon tables.
pub(super) fn fixed_effects(jk2: bool) -> &'static [&'static str] {
    if jk2 {
        &["mp/spawn", "mp/jedispawn", "mp/itemcone"]
    } else {
        &[
            "mp/spawn", "mp/jedispawn", "mp/itemcone",
            // cgs.effects.footstep*
            "materials/mud", "materials/sand", "materials/snow", "materials/gravel",
            "misc/breath", "misc/waterbreath",
            // CG_PlayerDisintegration smoke
            "disruptor/death_smoke",
        ]
    }
}

pub(super) fn fixed_shaders(jk2: bool) -> &'static [&'static str] {
    if jk2 {
        &["gfx/misc/test_crackle"]
    } else {
        &[
            // CG_DoGlass shards
            "gfx/misc/test_crackle",
            // Item pads and power-up/holocron shells
            "powerups/placeholder", "powerups/rezout", "powerups/boonshell",
            "powerups/endarkenmentshell", "powerups/enlightenmentshell",
            "powerups/invulnerabilityshell", "powerups/ysaliblueshell",
            "powerups/ysaliredshell", "powerups/ysalimarishell",
            "powerups/forceshell", "powerups/sightshell",
            "gfx/misc/electric", "gfx/effects/burn", "halfShieldShell",
            "gfx/misc/red_portashield", "gfx/misc/blue_portashield",
        ]
    }
}

/// `cgs.media.footsteps` and the fixed world, item and player sounds.
pub(super) fn fixed_sounds(jk2: bool) -> Vec<String> {
    let mut sounds = Vec::new();
    if jk2 {
        for kind in [Jk2StepKind::Boot, Jk2StepKind::Metal, Jk2StepKind::Splash] {
            sounds.extend((0..4).map(|variant| jk2_step_sound(kind, variant)));
        }
        return sounds;
    }
    for step in [
        StepSound::Stone, StepSound::Metal, StepSound::Pipe, StepSound::Snow, StepSound::Sand,
        StepSound::Grass, StepSound::Dirt, StepSound::Mud, StepSound::Gravel, StepSound::Rug,
        StepSound::Wood,
    ] {
        for heavy in [false, true] {
            sounds.extend((0..4).map(|variant| step.path(heavy, variant)));
        }
    }
    sounds.extend((1..=4).map(|variant| format!("sound/player/footsteps/water_run{variant}.wav")));
    sounds.extend([
        "sound/player/watr_in.wav", "sound/player/watr_out.wav", "sound/player/watr_un.wav",
        "sound/player/land1.wav", "sound/player/fallsplat.wav", "sound/player/roll1.wav",
        "sound/player/telein.wav", "sound/player/teleout.wav", "sound/player/holocron.wav",
        "sound/items/respawn1.wav", "sound/items/use_bacta.wav",
        "sound/interface/zoomstart.wav", "sound/interface/zoomend.wav",
        "sound/movers/objects/objectHit.wav", "sound/chars/seeker/misc/hiss",
        "sound/effects/glassbreak1.wav", "sound/weapons/change.wav",
        "sound/weapons/force/noforce", "sound/weapons/force/drained.mp3",
        "sound/weapons/force/jump.mp3",
    ].map(str::to_owned));
    // cgs.media.count*/protocol announcements this client speaks.
    sounds.extend((1..=5).chain([32]).chain(38..=50)
        .map(|line| format!("sound/chars/protocol/misc/40MOM{line:03}")));
    sounds
}

/// Models and sounds of breaking brushes (`CG_Chunks`).
///
/// TaystJK registers all eight families. Breakables also register their
/// effects by material (`CacheChunkEffects`, g_mover.c), which reaches live
/// games and demos alike, so only the families of those materials load here. An
/// unknown `chunks/` effect means a mod material: load everything.
pub(super) fn break_media(game: &ClientGameState) -> (Vec<String>, Vec<String>) {
    let effects = (1..64).filter_map(|index| game.effect_qpath(index));
    chunk_media(effects)
}

fn chunk_media(effects: impl Iterator<Item = String>) -> (Vec<String>, Vec<String>) {
    const METAL: &[&str] = &["metal/metal1", "metal/metal2", "crate/crate1", "crate/crate2"];
    const STONE: &[&str] = &["rock/rock1", "rock/rock2", "rock/rock3", "metal/wmetal1"];
    let mut families = std::collections::BTreeSet::new();
    let mut sounds = std::collections::BTreeSet::new();
    let (mut metal, mut stone, mut glass, mut spark, mut grate) = (false, false, false, false, false);
    for effect in effects {
        let name = effect.replace('\\', "/").to_ascii_lowercase();
        let name = name.strip_prefix("effects/").unwrap_or(&name);
        let name = name.strip_suffix(".efx").unwrap_or(name);
        match name.strip_prefix("chunks/") {
            Some("metalexplode") => metal = true,
            Some("rockbreaklg" | "rockbreakmed") => stone = true,
            Some("glassbreak") => glass = true,
            Some("sparkexplode") => spark = true,
            Some("grateexplode") => grate = true,
            Some("ropebreak") | None => {}
            Some(_) => (metal, stone, glass, spark, grate) = (true, true, true, true, true),
        }
    }
    if metal {
        families.extend(METAL);
        sounds.extend(["sound/weapons/explosions/glasslcar", "sound/weapons/explosions/crateBust1",
            "sound/weapons/explosions/crateBust2"].map(str::to_owned));
    }
    if stone {
        families.extend(STONE);
        sounds.insert("sound/effects/wall_smash".to_owned());
    }
    if glass { sounds.insert("sound/weapons/explosions/glassbreak1".to_owned()); }
    if spark {
        // MAT_ELECTRICAL only sparks; MAT_ELEC_METAL also throws metal2.
        families.insert("metal/metal2");
        sounds.insert("sound/weapons/explosions/glasslcar".to_owned());
        sounds.extend((1..=6).map(|variant| format!("sound/ambience/spark{variant}.wav")));
    }
    if grate { sounds.insert("sound/effects/grate_destroy".to_owned()); }
    let models = families.into_iter()
        .flat_map(|family| (1..=4).map(move |variant| format!("models/chunks/{family}_{variant}.md3")))
        .collect();
    (models, sounds.into_iter().collect())
}

/// `CG_GibPlayer` parts for `cg_blood` 1 and 2. Mode 3 cuts the player's own
/// model and needs none.
pub(super) fn gib_models(blood_mode: u8) -> Vec<String> {
    let parts: &[&str] = match blood_mode {
        1 => &["skull", "brain"],
        2 => &["skull", "brain", "abdomen", "arm", "chest", "fist", "foot", "forearm", "intestine", "leg"],
        _ => &[],
    };
    parts.iter().map(|part| format!("models/gibs/{part}.md3")).collect()
}

/// How one `CS_MODELS` entry is registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerModel {
    /// `$name`: a vehicle, with its optional `*skin` still attached.
    Vehicle(String),
    /// `@name`: an NPC's saber definition.
    Saber(String),
    /// A character GLM, drawn through the NPC path.
    Character(String),
    /// Any other MD3/GLM.
    Static(String),
}

impl ServerModel {
    /// `None` for empty slots and inline `*N` brush models.
    pub fn parse(qpath: &str) -> Option<Self> {
        if let Some(name) = qpath.strip_prefix('@') {
            return (!name.is_empty()).then(|| Self::Saber(name.to_owned()));
        }
        if qpath.len() > 1 && qpath.starts_with('$') { return Some(Self::Vehicle(qpath.to_owned())); }
        let lower = qpath.replace('\\', "/").to_ascii_lowercase();
        if lower.ends_with(".md3") { return Some(Self::Static(qpath.to_owned())); }
        let (path, skinned) = lower.split_once('*').map_or((lower.as_str(), false), |(path, _)| (path, true));
        if !path.ends_with(".glm") { return None; }
        Some(if skinned || path.starts_with("models/players/") {
            Self::Character(qpath.to_owned())
        } else {
            Self::Static(qpath.to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_media_follows_registered_materials() {
        let run = |names: &[&str]| chunk_media(names.iter().map(|name| (*name).to_owned()));
        assert_eq!(run(&["env/fire", "chunks/ropebreak"]), (Vec::new(), Vec::new()));
        let (models, sounds) = run(&["effects/chunks/rockbreaklg.efx"]);
        assert_eq!(models.len(), 16);
        assert!(models.iter().all(|model| !model.contains("crate")));
        assert_eq!(sounds, ["sound/effects/wall_smash"]);
        assert_eq!(run(&["chunks/mod_material"]).0.len(), 32);
    }

    #[test]
    fn server_models_are_sorted_by_registration_path() {
        assert_eq!(ServerModel::parse("*12"), None);
        assert_eq!(ServerModel::parse(""), None);
        assert_eq!(ServerModel::parse("$swoop"), Some(ServerModel::Vehicle("$swoop".into())));
        assert_eq!(ServerModel::parse("@reborn"), Some(ServerModel::Saber("reborn".into())));
        assert!(matches!(ServerModel::parse("models/players/wampa/model.glm*default"), Some(ServerModel::Character(_))));
        assert!(matches!(ServerModel::parse("models/map_objects/imp_mine/turret_canon.glm"), Some(ServerModel::Static(_))));
        assert!(matches!(ServerModel::parse("models/map_objects/crate.md3"), Some(ServerModel::Static(_))));
    }
}
