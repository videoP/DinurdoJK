//! The ubershader's source: a world template whose settings are read while drawing.
//!
//! The templates declare every setting as `static const bool X = DJK_X;`. Here each of
//! them becomes a test of its bit in `camera.world_features`, so one program draws any
//! map with any settings. `UBERSHADER_CONSTANTS` stay compiled in.
use crate::renderer::world::variants::{UBERSHADER_CONSTANTS, WORLD_FEATURES};
use std::collections::HashMap;

const CAMERA: &str = "ConstantBuffer<Camera> camera : register(b0, space0);";
const FEATURE: &str = "
bool djk_feature(uint bit) { return (camera.world_features[bit >> 5u] & (1u << (bit & 31u))) != 0u; }";
const FOGGED: &str = "return legacy_fog_output(apply_jump_shade(shaded, input.world_position),";

fn identifier(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }

/// `text` with every whole identifier in `names` replaced.
fn replace_names(text: &str, names: &HashMap<String, String>) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut i) = (0, 0);
    while i < bytes.len() {
        if !identifier(bytes[i]) { i += 1; continue; }
        let start = i;
        while i < bytes.len() && identifier(bytes[i]) { i += 1; }
        if let Some(value) = names.get(&text[start..i]) {
            out.push_str(&text[copied..start]);
            out.push_str(value);
            copied = i;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// `surface` templates also hold the fogged entry, which here serves both fog states.
pub(super) fn compose(template: &str, surface: bool) -> Result<String, String> {
    let mut reads = HashMap::new();
    let mut derived = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in template.lines() {
        let declared = line.trim_end().strip_prefix("static const bool ")
            .and_then(|rest| rest.strip_suffix(';')?.split_once(" = "));
        match declared {
            Some((name, value)) if value.strip_prefix("DJK_") == Some(name) => {
                if UBERSHADER_CONSTANTS.contains(&name) { lines.push(line); continue; }
                let bit = WORLD_FEATURES.iter().position(|feature| *feature == name)
                    .ok_or_else(|| format!("{name} is missing from WORLD_FEATURES"))?;
                reads.insert(name.to_owned(), format!("djk_feature({bit}u)"));
                // Its `#ifndef DJK_X`, `#define DJK_X default`, `#endif`.
                if lines.len() >= 3 && lines[lines.len() - 3].trim_end().strip_prefix("#ifndef ") == Some(value) {
                    lines.truncate(lines.len() - 3);
                }
            }
            Some((name, value)) if value.contains("ENABLE_") => derived.push((name, value)),
            _ => lines.push(line),
        }
    }
    for (name, value) in derived {
        let value = replace_names(value, &reads);
        reads.insert(name.to_owned(), format!("({value})"));
    }
    let mut text = replace_names(&lines.join("\n"), &reads);
    text.push('\n');
    if text.matches(CAMERA).count() != 1 { return Err("ubershader: camera declaration not found".into()); }
    text = text.replacen(CAMERA, &format!("{CAMERA}{FEATURE}"), 1);
    let camera = text.find("struct Camera {").ok_or("ubershader: camera struct not found")?;
    let end = camera + text[camera..].find('}').ok_or("ubershader: camera struct not found")?;
    text.insert_str(end, "    uint4 world_features;\n");
    if surface {
        if text.matches(FOGGED).count() != 1 { return Err("ubershader: fogged fragment entry not found".into()); }
        let fog = &reads.get("ENABLE_LEGACY_FOG").ok_or("ubershader: no fog setting")?;
        text = text.replacen(FOGGED, &format!(
            "if (!{fog}) {{ return legacy_rgb_output(apply_jump_shade(shaded, input.world_position)); }}\n    {FOGGED}"), 1);
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = "struct Camera {\n    float4 a;\n};\n#ifndef DJK_ENABLE_PBR\n#define DJK_ENABLE_PBR false\n#endif\n\
        static const bool ENABLE_PBR = DJK_ENABLE_PBR;\n#ifndef DJK_ENABLE_ALPHA_TEST\n#define DJK_ENABLE_ALPHA_TEST true\n#endif\n\
        static const bool ENABLE_ALPHA_TEST = DJK_ENABLE_ALPHA_TEST;\nstatic const bool BOTH = ENABLE_PBR || ENABLE_ALPHA_TEST;\n\
        ConstantBuffer<Camera> camera : register(b0, space0);\nbool f() { return BOTH && !ENABLE_PBR; }\n";

    #[test]
    fn settings_become_reads_and_pipeline_choices_stay_constant() {
        let text = compose(TEMPLATE, false).unwrap();
        assert!(!text.contains("ENABLE_PBR"));
        assert!(text.contains("static const bool ENABLE_ALPHA_TEST = DJK_ENABLE_ALPHA_TEST;"));
        assert!(text.contains("return (djk_feature(0u) || ENABLE_ALPHA_TEST) && !djk_feature(0u);"));
        assert!(text.contains("uint4 world_features;"));
    }

    #[test]
    fn an_unlisted_setting_is_an_error() {
        assert!(compose(&TEMPLATE.replace("ENABLE_PBR", "ENABLE_UNLISTED"), false).is_err());
    }
}
