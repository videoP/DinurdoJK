//! hud implementation modules.
pub(in crate::ui) mod crosshair;
pub(in crate::ui) mod weapons;
pub(in crate::ui) mod inventory;
pub(in crate::ui) mod draw;
pub(in crate::ui) mod font;
pub(in crate::ui) mod retail;
pub(in crate::ui) mod jk2_retail;
pub(in crate::ui) mod layout;
pub(in crate::ui) mod movement;
pub(in crate::ui) mod notices;
pub(in crate::ui) mod scores;
pub(in crate::ui) mod team;
pub(in crate::ui) mod siege;
pub(in crate::ui) mod vehicle;

pub(in crate::ui) mod extensions;

/// Keep existing atlas slots stable: append only the first occurrence of each name.
fn append_unique_hud_images<'a>(images: &mut Vec<String>, names: impl IntoIterator<Item = &'a str>) {
    for name in names {
        if !images.iter().any(|present| present == name) {
            images.push(name.to_owned());
        }
    }
}
