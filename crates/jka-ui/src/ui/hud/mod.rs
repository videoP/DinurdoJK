//! hud implementation modules.
pub mod crosshair;
pub mod weapons;
pub mod inventory;
pub mod draw;
pub mod font;
pub mod retail;
pub mod jk2_retail;
pub mod layout;
pub mod movement;
pub mod notices;
pub mod powerups;
pub mod scores;
pub mod team;
pub mod siege;
pub mod vehicle;

pub mod extensions;

/// Keep existing atlas slots stable: append only the first occurrence of each name.
fn append_unique_hud_images<'a>(images: &mut Vec<String>, names: impl IntoIterator<Item = &'a str>) {
    for name in names {
        if !images.iter().any(|present| present == name) {
            images.push(name.to_owned());
        }
    }
}
