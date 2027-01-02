//! GPU cost and "needs map reload" labels of the Settings rows.
//!
//! A cost is what the setting adds per frame when on, or at its top step, on a
//! mid-range card at 1440p: Low under 0.25 ms, Medium up to 1 ms, High above.
//! `MEASURED` rows were timed on an RTX 3060; `ESTIMATED` rows were judged from
//! the passes they add and the page says so. Rows that change CPU work, memory
//! or only a picked colour or strength are left out. Move a row to `MEASURED`
//! only with a GPU timing.
use crate::console::LatchScope;
use crate::ui::settings_page::{Cost, CostLevel, Reload};
use CostLevel::{High, Low, Medium};

/// Keyed by cvar, or by label for rows without one.
const MEASURED: &[(&str, CostLevel)] = &[
    ("r_ocean", High),
    ("r_tidewaterShoreBreak", High),
    ("r_dynamicGI", High),
    ("r_grassBurning", High),
    ("r_lavaSteam", High),
    ("cg_shadows", Medium),
    ("r_clouds", Medium),
    ("r_glassPromotion", Medium),
    ("r_grass", Medium),
    ("r_grassQuality", Medium),
    ("r_we", Medium),
    ("r_drawfog", Low),
    ("r_relightMap", Low),
    ("r_worldGI", Low),
];

const ESTIMATED: &[(&str, CostLevel)] = &[
    ("r_mode", High),
    ("r_dynamicLights", High),
    ("r_rtSamples", High),
    ("r_reflectionQuality", High),
    ("r_relief", High),
    ("r_reef", High),
    ("r_seabed", Medium),
    ("r_lavaBloom", Medium),
    ("r_ninjaFirePromote", High),
    ("r_ninjaSmokePromote", High),
    ("Anti-aliasing", Medium),
    ("r_dlssModel", Medium),
    ("r_pbr", Medium),
    ("r_ambientOcclusion", Medium),
    ("r_localLightShadows", Medium),
    ("r_playerShadowMaxLights", Medium),
    ("r_playerShadowMapSize", Medium),
    ("r_contactShadows", Medium),
    ("r_depthOfField", Medium),
    ("r_dofQuality", Medium),
    ("r_lavaPromotion", Medium),
    ("r_slimePromotion", Medium),
    ("r_waterReflections", Medium),
    ("r_underwaterReflections", Medium),
    ("r_waterFrozen", Medium),
    ("r_snowGround", Medium),
    ("r_deepSnow", Medium),
    ("r_sandGround", Medium),
    ("r_autoDetailTextures", Low),
    ("r_textureMode", Low),
    ("r_genNormalMaps", Low),
    ("r_cubeMapping", Low),
    ("r_deluxeMapping", Low),
    ("r_shadowMapSize", Low),
    ("r_playerShadowBlurQuality", Low),
    ("r_motionBlur", Low),
    ("r_glow", Low),
    ("r_crt", Low),
    ("r_stylize", Low),
    ("r_halation", Low),
    ("r_chromaticAberration", Low),
    ("r_vignette", Low),
    ("r_filmGrain", Low),
    ("r_colorLut", Low),
    ("r_tonemap", Low),
    ("r_tonemapCurve", Low),
    ("r_waterReflectedLight", Low),
    ("r_waterGlow", Low),
    ("r_marineFish", Low),
    ("r_foliageWind", Low),
    ("r_windVisuals", Low),
];

pub(super) fn gpu_cost(label: &str, cvar: &str) -> Option<Cost> {
    let find = |table: &[(&str, CostLevel)], measured| {
        table.iter().find(|(name, _)| *name == label || (!cvar.is_empty() && *name == cvar)).map(|&(_, level)| Cost { level, measured })
    };
    find(MEASURED, true).or_else(|| find(ESTIMATED, false))
}

/// What the cvar's latch says about applying it.
pub(super) fn latch_reload(latch: LatchScope) -> Reload {
    match latch {
        LatchScope::None => Reload::None,
        LatchScope::MapLoadOrVidRestart => Reload::Map,
        LatchScope::VidRestart => Reload::Renderer,
    }
}

/// `PendingVideoChange::key` rows: map data prepared at load, map data that is
/// only missing when the feature was off, or the renderer itself.
pub(super) fn pending_reload(key: &str) -> Reload {
    match key {
        "picmip" | "texture_compression" | "patch_subdivisions" | "hmm" | "gen_normal_maps" | "float_lightmap"
        | "glass_promotion" | "pbr" | "asset_overrides" | "cvar:r_deepsnow" | "cvar:r_deepsnowdrifts" => Reload::Map,
        "grass" | "md3_auto_lod" | "gpu_driven" | "world_gi" | "dynamic_gi" => Reload::MapToEnable,
        "reflections" => Reload::MapToRaise,
        "render_backend" | "gpu_adapter" | "display_mode" | "resolution" | "hdr_output" => Reload::Renderer,
        _ => Reload::None,
    }
}

#[cfg(test)]
mod tests {
    use super::{gpu_cost, ESTIMATED, MEASURED};

    #[test]
    fn every_cost_row_is_listed_once_and_names_a_real_cvar() {
        let mut seen = std::collections::HashSet::new();
        for (name, _) in MEASURED.iter().chain(ESTIMATED) {
            assert!(seen.insert(*name), "{name} is listed twice");
            let is_cvar = name.starts_with("r_") || name.starts_with("cg_");
            assert!(!is_cvar || crate::console::find(name).is_some(), "{name} is not a cvar");
        }
        assert!(gpu_cost("Ocean", "r_ocean").unwrap().measured);
        assert_eq!(gpu_cost("Crosshair", "cg_drawCrosshair"), None);
    }
}
