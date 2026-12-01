//! Optimizations: speed-ups and A/B switches that should not change the picture.
//!
//! Everything here is meant to stay on unless it breaks something, and is a
//! candidate for being hard-coded once it has been tested enough. Quality presets
//! deliberately own none of these cvars (see the
//! `quality_presets_do_not_touch_optimization_controls` test), so a preset click
//! never changes which optimizations are active.
use super::*;
use crate::app::quality::cvar_values_match;

/// Every cvar this page edits: `(cvar, default, reference)`. `reference` is the
/// slow, exact path that "Disable all" selects, so a visual bug can be bisected
/// in one click. Rows whose only alternative is the default (plain A/B draw
/// switches) list the default for both.
pub(in crate::app) const OPTIMIZATION_CVARS: &[(&str, &str, &str)] = &[
    ("r_pvsMode", "auto", "full"),
    ("r_gpuDriven", "0", "0"),
    ("r_hizOcclusion", "0", "0"),
    ("r_ghoul2Skinning", "gpu", "cpu"),
    ("r_inlineTransform", "gpu", "cpu"),
    ("r_ghoul2BatchDraws", "1", "0"),
    ("r_staticMd3Instances", "0", "0"),
    ("r_staticMd3Bvh", "0", "0"),
    ("r_fxOcclusion", "0", "0"),
    ("r_ghoul2EarlyCull", "1", "0"),
    ("r_fxGeometry", "gpu", "cpu"),
    ("r_fxZeroAlphaDiscard", "0", "0"),
    ("cg_eventWorkers", "1", "0"),
    ("r_cloudEmptySkip", "0", "0"),
    ("r_fragmentShaderMode", "5", "0"),
    ("r_colorClearMode", "1", "0"),
    ("r_additiveStageFusion", "1", "0"),
    ("r_facePlaneCull", "0", "0"),
    ("r_worldSortMode", "0", "0"),
    ("r_worldCompactMinDraws", "1", "1"),
    ("r_encoderFinishThreads", "2", "0"),
    ("r_stageCollapseExtra", "0", "0"),
    ("cm_collisionMerge", "0", "0"),
    ("r_md3GeometryCache", "1", "0"),
    ("r_modelIndexUploadCache", "1", "0"),
    ("r_modelRenderBundles", "0", "0"),
    ("r_modelStateCache", "0", "0"),
    ("r_modelPrepareThreads", "0", "0"),
    ("r_dynamicBatchDraws", "1", "0"),
    ("r_ghoul2BatchKeyCache", "1", "0"),
    ("r_fxParticleSimulation", "1", "0"),
    ("r_surfaceSpritesGpu", "1", "0"),
    ("r_grassFrontToBack", "1", "0"),
    ("r_grassMidLod", "1", "0"),
    ("r_grassPrecompute", "1", "0"),
    ("r_rainFastPost", "0", "0"),
    ("r_rainFastVertex", "0", "0"),
    ("r_rainLeanDepth", "0", "0"),
    ("r_rainLeanModels", "0", "0"),
    ("r_rainLeanPost", "0", "0"),
    ("r_rainOpaqueDepth", "0", "0"),
    ("r_rainStaticDepth", "0", "0"),
    ("r_rainWaterField", "0", "0"),
    ("r_oceanOpticsCull", "1", "0"),
    ("r_oceanSurfacePixels", "1", "1"),
    ("r_oceanDynamicUpdates", "0", "0"),
    ("r_oceanWindFoamSync", "1", "0"),
    ("r_blueWaterMeshSegments", "64", "128"),
    ("r_blueWaterMeshLevels", "6", "9"),
    ("r_oceanScreenLodPixels", "0", "0"),
    ("r_oceanPixelDetail", "0", "0"),
    ("r_blueWaterSSRSteps", "16", "16"),
    ("r_blueWaterBoundaryMode", "3", "0"),
    ("r_blueWaterPrepareGodotMesh", "0", "1"),
    ("r_blueWaterAdapter", "1", "1"),
];

/// Bool spellings differ between cvar getters ("1", "true", "on"); fold them so
/// the comparison is about the setting, not its spelling.
fn normalized(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" => "1".to_owned(),
        "false" | "off" | "no" => "0".to_owned(),
        other => other.to_owned(),
    }
}

fn same_setting(a: &str, b: &str) -> bool {
    cvar_values_match(&normalized(a), &normalized(b))
}

impl App {
    /// How many optimization cvars currently differ from their defaults.
    pub(in crate::app) fn optimizations_off_default(&self) -> usize {
        OPTIMIZATION_CVARS
            .iter()
            .filter(|(name, default, _)| {
                self.console_cvar_value(name)
                    .is_some_and(|current| !same_setting(&current, default))
            })
            .count()
    }

    pub(in crate::app) fn apply_optimization_values(&mut self, title: &str, reference: bool) {
        self.begin_settings_batch(title);
        for (name, default, safe) in OPTIMIZATION_CVARS {
            let value = if reference { safe } else { default };
            // Some of these rebuild GPU state when written, so skip no-ops.
            if self
                .console_cvar_value(name)
                .is_some_and(|current| same_setting(&current, value))
            {
                continue;
            }
            self.latched_console_cvars.remove(&name.to_ascii_lowercase());
            if let Err(error) = self.set_console_cvar(name, value) {
                eprintln!("[OPTIMIZATIONS] {title}: {error}");
            }
        }
        self.end_settings_batch();
        self.mark_config_dirty();
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_spellings_fold_to_the_same_setting() {
        assert!(same_setting("true", "1"));
        assert!(same_setting("ON", "1"));
        assert!(same_setting("0.000", "0"));
        assert!(same_setting("gpu", "GPU"));
        assert!(!same_setting("gpu", "cpu"));
    }

    #[test]
    fn optimization_table_has_no_duplicates() {
        let mut names = std::collections::BTreeSet::new();
        assert!(OPTIMIZATION_CVARS
            .iter()
            .all(|(name, _, _)| names.insert(name.to_ascii_lowercase())));
    }
}
