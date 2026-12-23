//! Items that live below cgame because the renderer, scene, UI and extensions need them.
//! `cgame` re-exports each one, so `crate::cgame::NAME` paths keep working.
use jka_protocol::{entity_event::EntityEvent, gamestate::EntityState};
use jka_protocol::server::PlayerState;
use rapier3d::{math::Vector, prelude::*};

pub const GT_TEAM: i32 = 6;
pub const GT_SIEGE: i32 = 7;
pub const TEAM_RED: i32 = 1;
pub const TEAM_BLUE: i32 = 2;
pub const MAX_GPU_JIGGLE_REGIONS: usize = 5;
const JKA_TO_RAPIER: f32 = 1.0 / 32.0;

/// Convert Dinurdo's lossless one-byte JKA text representation back to protocol/
/// font bytes. Rust strings are UTF-8, but JKA text and its 256-glyph fonts are
/// byte indexed; using `str::as_bytes()` turns e.g. byte 0xA4 into UTF-8 C2 A4
/// and renders/sends two bogus glyphs. Characters outside the legacy 0..255
/// range have no stock JKA glyph and are replaced rather than corrupting the
/// following text.
pub fn text_to_jka_bytes(value: &str) -> Vec<u8> {
    value
        .chars()
        .map(|ch| u8::try_from(ch as u32).unwrap_or(b'?'))
        .collect()
}

/// Port of TaystJK/OpenJK `BG_ValidateSkinForTeam`.
///
/// `file_exists` is the JKA virtual filesystem check used for custom `_red`/`_blue` skins.
/// The returned RGB value is `clientInfo_t::colorOverride` for `jedi_*` / RGB models.
pub fn validate_skin_for_team<F>(
    model_name: &str,
    skin_name: &mut String,
    team: i32,
    mut file_exists: F,
) -> Option<[u8; 3]>
where
    F: FnMut(&str) -> bool,
{
    let red_path = format!("models/players/{model_name}/model_red.skin");
    let blue_path = format!("models/players/{model_name}/model_blue.skin");
    let jedi_custom = model_name.len() > 5
        && model_name.as_bytes().get(..5).is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"jedi_"));
    let rgb_without_team_variants = skin_name.as_bytes()
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"rgb"))
        && (!file_exists(&red_path) || !file_exists(&blue_path));

    if jedi_custom || rgb_without_team_variants {
        return match team {
            TEAM_RED => Some([255, 0, 0]),
            TEAM_BLUE => Some([0, 0, 255]),
            _ => None,
        };
    }

    let (team_name, opponent_name, suffix) = match team {
        TEAM_RED => ("red", "blue", "_red"),
        TEAM_BLUE => ("blue", "red", "_blue"),
        _ => return None,
    };
    if skin_name.eq_ignore_ascii_case(team_name) {
        return None;
    }

    if skin_name.eq_ignore_ascii_case(opponent_name)
        || skin_name.eq_ignore_ascii_case("default")
        || skin_name.contains('|')
        || !is_valid_character_model(model_name, skin_name)
    {
        *skin_name = team_name.to_owned();
        return None;
    }

    let suffix_word = suffix.trim_start_matches('_');
    if !skin_name.ends_with(suffix_word) {
        if skin_name.len() + suffix.len() >= MAX_QPATH {
            *skin_name = team_name.to_owned();
            return None;
        }
        skin_name.push_str(suffix);
    }
    let candidate = format!("models/players/{model_name}/model_{skin_name}.skin");
    if !file_exists(&candidate) {
        *skin_name = team_name.to_owned();
    }
    None
}

/// Renderer/audio-independent equivalent of the event identity produced by
/// OpenJK `CG_CheckEvents`.  The semantic `event` has EV_EVENT_BITS removed;
/// `raw_event` is retained for diagnostics and exact transition verification.
#[derive(Debug, Clone)]
pub struct PresentationEvent {
    /// Monotonic client receive-queue sequence. Zero means the event has been
    /// constructed but has not yet crossed the receive queue boundary.
    pub receive_sequence: u64,
    /// Exact predicted usercmd time for locally generated weapon fire events.
    /// None for packet/snapshot events, which must not spawn a second shot.
    pub predicted_fire_command_time: Option<i32>,
    pub source_entity_num: u16,
    pub entity_num: u16,
    pub event: EntityEvent,
    pub raw_event: i32,
    pub parm: i32,
    pub position: [f32; 3],
    pub event_only_entity: bool,
    pub server_time: i32,
    pub state: EntityState,
}

/// The viewer's model animation, as fed to `CG_PlayerAnimation` and as played.
/// `*_input` are the raw `legsAnim`/`torsoAnim` (toggle bit included).
#[derive(Debug, Clone, Copy, Default)]
pub struct ViewerAnimDebug {
    pub legs_input: i32,
    pub torso_input: i32,
    pub legs_anim: i32,
    pub legs_frame: i32,
    pub legs_old_frame: i32,
    pub legs_backlerp: f32,
    pub torso_anim: i32,
    pub torso_frame: i32,
    pub torso_old_frame: i32,
    pub torso_backlerp: f32,
    /// `current_time` the pose was last evaluated at.
    pub pose_time: i32,
    /// Where and how the model was placed: `entity.origin` / `entity.angles`.
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    /// `*l_leg_foot` / `*r_leg_foot` in model space after posing; a pose pop shows here.
    pub feet: [[f32; 3]; 2],
    /// Low 32 bits of a hash of the model/skin key, and whether the real model was ready.
    pub model_hash: u32,
    pub model_settled: bool,
    /// Posed bolt positions in model space (right hand, left hand, head, chest),
    /// from the same `pose` that is skinned and drawn. Zero when a bolt is missing.
    pub bones: [[f32; 3]; 4],
    /// The transform the model is actually drawn with (`ghoul2_render_transform`):
    /// origin and the facing yaw of its forward axis, in degrees.
    pub render_origin: [f32; 3],
    pub render_yaw: f32,
    /// Set by `present_player_entity` after the call: its `current_time`, whether
    /// it was asked to submit geometry, and how many surfaces it returned.
    pub call_time: i32,
    pub submit_geometry: bool,
    pub surfaces: u32,
    /// World-space anchors from the same pose and transform used for drawing.
    pub head_world: Option<[f32; 3]>,
    pub hilt_world: [Option<[f32; 3]>; 2],
    pub hilt_submitted: [bool; 2],
    pub blade_world: [[Option<[f32; 3]>; 8]; 2],
    pub blade_core_world: [[Option<[f32; 3]>; 8]; 2],
    pub blade_length: [[f32; 8]; 2],
    pub blade_submitted: [[bool; 8]; 2],
}

#[derive(Clone, Default)]
pub struct PhysicsMapMesh {
    /// The expensive Parry/Rapier BVH is constructed on the map-prep worker.
    /// Installing this into a PlayerPresenter is therefore just an Arc clone.
    pub shape: Option<SharedShape>,
    pub vertex_count: usize,
    pub triangle_count: usize,
}

impl PhysicsMapMesh {
    #[cfg(test)]
    pub fn triangle_data(&self) -> Option<(Vec<[f32; 3]>, Vec<[u32; 3]>)> {
        let mesh = self.shape.as_ref()?.as_trimesh()?;
        Some((mesh.vertices().iter().map(|v| [v.x, v.y, v.z]).collect(), mesh.indices().to_vec()))
    }

    pub fn from_jka_mesh(
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
    ) -> Result<Self, String> {
        if vertices.is_empty() || triangles.is_empty() {
            return Ok(Self::default());
        }
        let vertex_count = vertices.len();
        let triangle_count = triangles.len();
        let vertices = vertices
            .into_iter()
            .map(|p| Vector::new(p[0], p[1], p[2]) * JKA_TO_RAPIER)
            .collect::<Vec<_>>();
        let shape = SharedShape::trimesh(vertices, triangles)
            .map_err(|error| format!("Rapier map trimesh: {error}"))?;
        Ok(Self {
            shape: Some(shape),
            vertex_count,
            triangle_count,
        })
    }
}

/// The renderer resolves HUD and enemy-icon shader stages through the cgame
/// entity presenter. The game layer installs its constructor once at startup.
pub trait FxMaterialResolver: Send {
    fn fx_material_stages_if_present(&mut self, shader_name: &str) -> Option<Vec<crate::fx::draw::FxMaterial>>;
}

pub type FxMaterialResolverFactory =
    fn(jka_assets::pk3::AssetSearchPath) -> Result<Box<dyn FxMaterialResolver>, String>;

static FX_MATERIAL_RESOLVER: std::sync::OnceLock<FxMaterialResolverFactory> = std::sync::OnceLock::new();

pub fn install_fx_material_resolver(factory: FxMaterialResolverFactory) {
    let _ = FX_MATERIAL_RESOLVER.set(factory);
}

pub fn new_fx_material_resolver(assets: jka_assets::pk3::AssetSearchPath) -> Result<Box<dyn FxMaterialResolver>, String> {
    match FX_MATERIAL_RESOLVER.get() {
        Some(factory) => factory(assets),
        None => Err("no FX material resolver installed".to_owned()),
    }
}

/// CG_WeaponSelectable against the predicted state.
pub fn weapon_selectable(ps: &PlayerState, weapon: i32) -> bool {
    if weapon <= 0 {
        return false;
    }
    let Some((ammo_index, energy, alt_energy)) = jka_movement::weapon_info(weapon) else { return false };
    let ammo = ps.ammo.get(ammo_index.max(0) as usize).copied().unwrap_or(0);
    if ammo < energy && ammo < alt_energy {
        return false;
    }
    const WP_DET_PACK: i32 = 14;
    if weapon == WP_DET_PACK && ammo < 1 && ps.field_i32("hasDetPackPlanted").unwrap_or(0) == 0 {
        return false;
    }
    ps.stats[4] & (1 << weapon) != 0
}

pub const MAX_QPATH: usize = 64;

/// OpenJK/TaystJK `BG_IsValidCharacterModel`: reject bundled non-MP skins.
pub fn is_valid_character_model(model_name: &str, skin_name: &str) -> bool {
    if skin_name.eq_ignore_ascii_case("menu") {
        return false;
    }
    if model_name.eq_ignore_ascii_case("kyle")
        && matches!(skin_name.to_ascii_lowercase().as_str(), "fpls" | "fpls2" | "fpls3")
    {
        return false;
    }
    true
}
