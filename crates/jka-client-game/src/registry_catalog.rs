//! Cvar and command metadata the lower layers read: config load/save, console
//! completion, userinfo/JaPRO cvars. The tables themselves live with the app
//! (their handlers are typed on `App`); the app installs this plain-data view
//! once at startup, so nothing below it has to name the app.
use crate::{
    config::cvars::CvarBinding,
    console::{
        cvars::{CvarFlags, CvarRegistry},
        Entry, EntryKind, LatchScope,
    },
    japro_cg::JaproCgame,
    net::NetworkSettings,
    ui::VideoSettings,
};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandScope {
    Always,
    Connected,
    Japro,
}

#[derive(Debug, Clone, Copy)]
pub enum GameCommand {
    Generic(u8),
    WeaponNext,
    WeaponPrev,
    WeaponLast,
    WeaponClean,
    ToggleFireMode,
    ForceNext,
    ForcePrev,
    InventoryNext,
    InventoryPrev,
    InventoryFree,
    Weapon,
    Flipkick,
    AmRun,
}

/// Console entries for one command and its aliases.
pub fn command_entries(
    name: &'static str,
    aliases: &'static [&'static str],
    scope: CommandScope,
    description: &'static str,
    usage: &'static str,
) -> impl Iterator<Item = Entry> {
    std::iter::once(name).chain(aliases.iter().copied()).map(move |name| Entry {
        name,
        kind: if scope == CommandScope::Connected { EntryKind::ServerCommand } else { EntryKind::Command },
        default: "",
        range: "",
        description,
        latch: LatchScope::None,
        usage,
    })
}

/// The runtime-facing half of a cvar declaration, with its default as declared.
pub struct RuntimeMeta {
    pub entry: Entry,
    pub aliases: &'static [&'static str],
    pub flags: CvarFlags,
}

/// A cvar declaration's config binding (what `.cfg` load and save need).
pub struct DefinitionMeta {
    pub runtime: RuntimeMeta,
    pub config: CvarBinding,
}
impl DefinitionMeta {
    pub fn load_video(
        &self, video: &mut VideoSettings, text: &str, context: &mut crate::config::cvars::VideoLoadState,
    ) -> bool {
        self.config.load_video_named(self.runtime.entry.name, video, text, context)
    }
    pub fn load_audio(&self, audio: &mut crate::config::AudioSettings, text: &str) -> bool {
        self.config.load_audio_named(self.runtime.entry.name, audio, text)
    }
    pub fn load_presentation(&self, presentation: &mut crate::config::ClientPresentationSettings, text: &str) -> bool {
        self.config.load_presentation_named(self.runtime.entry.name, presentation, text)
    }
}

/// A registered cvar with its computed default.
pub struct CvarMeta {
    pub entry: Entry,
    pub aliases: &'static [&'static str],
    pub flags: CvarFlags,
    /// Whether `seta` may add the archive flag to this built-in.
    pub seta_adds_archive: bool,
}

pub struct CommandMeta {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    pub usage: &'static str,
    pub scope: CommandScope,
    /// Only read by the net tests today.
    #[cfg_attr(not(test), allow(dead_code))]
    pub game_command: Option<GameCommand>,
}
impl CommandMeta {
    pub fn entries(&self) -> impl Iterator<Item = Entry> {
        command_entries(self.name, self.aliases, self.scope, self.description, self.usage)
    }
}

pub struct Catalog {
    definitions: Vec<DefinitionMeta>,
    definition_index: HashMap<String, usize>,
    cvars: Vec<CvarMeta>,
    cvar_index: HashMap<String, usize>,
    commands: Vec<CommandMeta>,
    command_index: HashMap<String, usize>,
    /// Video-only cvar registry (HUD cvars usable without a running app).
    pub video: &'static CvarRegistry<VideoSettings>,
    pub network: &'static CvarRegistry<NetworkSettings>,
    pub japro: &'static CvarRegistry<JaproCgame>,
}

fn index<'a>(names: impl Iterator<Item = (usize, &'a str)>, what: &str) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (position, name) in names {
        assert!(map.insert(name.to_ascii_lowercase(), position).is_none(), "duplicate {what}: {name}");
    }
    map
}

impl Catalog {
    pub fn new(
        definitions: Vec<DefinitionMeta>,
        cvars: Vec<CvarMeta>,
        commands: Vec<CommandMeta>,
        video: &'static CvarRegistry<VideoSettings>,
        network: &'static CvarRegistry<NetworkSettings>,
        japro: &'static CvarRegistry<JaproCgame>,
    ) -> Self {
        let definition_index = index(
            definitions.iter().enumerate().flat_map(|(i, def)| {
                std::iter::once(def.runtime.entry.name).chain(def.runtime.aliases.iter().copied()).map(move |n| (i, n))
            }),
            "cvar config binding",
        );
        let cvar_index = index(
            cvars.iter().enumerate().flat_map(|(i, def)| {
                std::iter::once(def.entry.name).chain(def.aliases.iter().copied()).map(move |n| (i, n))
            }),
            "cvar or alias",
        );
        let command_index = index(
            commands.iter().enumerate().flat_map(|(i, def)| {
                std::iter::once(def.name).chain(def.aliases.iter().copied()).map(move |n| (i, n))
            }),
            "command/alias",
        );
        Self { definitions, definition_index, cvars, cvar_index, commands, command_index, video, network, japro }
    }

    pub fn definitions(&self) -> &[DefinitionMeta] {
        &self.definitions
    }
    pub fn definition(&self, name: &str) -> Option<&DefinitionMeta> {
        self.definition_index.get(&name.to_ascii_lowercase()).map(|&i| &self.definitions[i])
    }
    pub fn cvars(&self) -> &[CvarMeta] {
        &self.cvars
    }
    pub fn cvar(&self, name: &str) -> Option<&CvarMeta> {
        self.cvar_index.get(&name.to_ascii_lowercase()).map(|&i| &self.cvars[i])
    }
    pub fn commands(&self) -> &[CommandMeta] {
        &self.commands
    }
    pub fn command(&self, name: &str) -> Option<&CommandMeta> {
        self.command_index.get(&name.to_ascii_lowercase()).map(|&i| &self.commands[i])
    }
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();

/// Called once by the app before anything reads cvars or commands.
pub fn install(catalog: Catalog) {
    assert!(CATALOG.set(catalog).is_ok(), "registry catalog installed twice");
    // Hooks the lower layer calls into: it cannot name this crate.
    let _ = crate::ui::settings::video::VIDEO_DEFAULTS_HOOK.set(|settings| {
        self::catalog().video.apply_defaults(settings).expect("registered video defaults must apply");
    });
    crate::cgame_shared::install_fx_material_resolver(crate::cgame::entity_presenter::new_fx_material_resolver);
}

pub fn catalog() -> &'static Catalog {
    CATALOG.get().expect("registry catalog not installed: the app must call registry_catalog::install first")
}

/// Registry-backed helpers for `JaproCgame`. They live here because the cvar
/// registry is built in this layer; the struct itself is in `jka-client-core`.
pub trait JaproCgameCvars {
    fn set_cvar(&mut self, name: &str, value: &str) -> Option<Result<(), String>>;
    #[cfg(test)]
    fn cvar_value(&self, name: &str) -> Option<String>;
    #[cfg(test)]
    fn write_cfg(&self, out: &mut String);
}
impl JaproCgameCvars for JaproCgame {
    #[cfg(test)]
    fn cvar_value(&self, name: &str) -> Option<String> {
        crate::registry_catalog::catalog().japro.get(self, name).map(|value| value.to_string())
    }
    fn set_cvar(&mut self, name: &str, value: &str) -> Option<Result<(), String>> {
        let registry = crate::registry_catalog::catalog().japro;
        registry.find(name)?;
        Some(registry.set(self, name, value))
    }

    #[cfg(test)]
    fn write_cfg(&self, out: &mut String) {
        use std::fmt::Write;
        let mut definitions: Vec<_> = crate::registry_catalog::catalog().definitions().iter().filter(|def| def.config.archive.is_some() && crate::registry_catalog::catalog().japro.find(def.runtime.entry.name).is_some()).collect();
        definitions.sort_by_key(|def| def.config.archive.unwrap().0);
        let mut presentation = crate::config::ClientPresentationSettings::default();
        presentation.japro = self.clone();
        let video = crate::ui::VideoSettings::default();
        let audio = crate::config::AudioSettings::default();
        let state = crate::config::cvars::ArchiveState { video: &video, presentation: &presentation, audio: &audio };
        for def in definitions { let _ = writeln!(out, "seta {} \"{}\"", def.runtime.entry.name, (def.config.archive.unwrap().1)(&state)); }
    }
}

#[cfg(test)]
mod japro_cvar_tests {
    use super::*;
    use crate::japro_cg::*;

    #[test]
    fn cvars_round_trip() {
        let mut settings = JaproCgame::default();
        settings.set_cvar("cg_leadIndicator", "1").unwrap().unwrap();
        assert_eq!(settings.lead_indicator, 1.0);
        settings.set_cvar("cg_leadIndicator", "105").unwrap().unwrap();
        assert_eq!(settings.cvar_value("CG_LEADINDICATOR").as_deref(), Some("105"));
        assert!(settings.set_cvar("cg_leadIndicator", "-1").unwrap().is_err());
        assert!(settings.set_cvar("cg_leadIndicator", "5.5").unwrap().is_err());
        assert!(settings.set_cvar("cg_leadIndicator", "2100").unwrap().is_err());
        settings.set_cvar("cg_stylePlayer", "260").unwrap().unwrap();
        settings.set_cvar("cg_raceTimer", "9").unwrap().unwrap();
        settings.set_cvar("cg_raceTimerY", "300.5").unwrap().unwrap();
        assert!(settings.style_bit(style::VFX_DUELERS) && settings.style_bit(style::HIDE_DUELERS));
        assert_eq!(settings.race_timer, 3);
        assert_eq!(settings.cvar_value("CG_RACETIMERY").as_deref(), Some("300.5"));
        assert!(settings.set_cvar("cg_stylePlayer", "abc").unwrap().is_err());
        assert!(settings.set_cvar("nope", "1").is_none());
        settings.set_cvar("cg_lagometer", "2").unwrap().unwrap();
        settings.set_cvar("cg_lagometerX", "60").unwrap().unwrap();
        assert_eq!(settings.lagometer.mode, 2);
        assert_eq!(settings.cvar_value("cg_lagometerX").as_deref(), Some("60"));
        assert_eq!(settings.cvar_value("cg_lagometerY").as_deref(), Some("144"));
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("auto"));
        settings.set_cvar("cl_commandsize", "128").unwrap().unwrap();
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("128"));
        settings.set_cvar("cl_commandsize", "100").unwrap().unwrap();
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("128"));
        settings.set_cvar("cl_commandsize", "300").unwrap().unwrap();
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("512"));
        settings.set_cvar("cl_commandsize", "12").unwrap().unwrap();
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("64"));
        settings.set_cvar("cl_commandsize", "AUTO").unwrap().unwrap();
        assert_eq!(settings.cvar_value("cl_commandsize").as_deref(), Some("auto"));
        settings.set_cvar("cg_lagometer", "4").unwrap().unwrap();
        assert_eq!(settings.lagometer.mode, 4);
        assert_eq!(settings.drain_fx, 2, "jaPRO's default is the JaPRO drain effect, not stock");
        settings.set_cvar("cg_drainFX", "1").unwrap().unwrap();
        assert_eq!(settings.drain_fx, 1);
        assert_eq!(settings.cvar_value("cg_drainfx").as_deref(), Some("1"));
        settings.set_cvar("cg_drainFX", "9").unwrap().unwrap();
        assert_eq!(settings.drain_fx, 2, "clamps to the documented 0..2 range");
        let mut text = String::new();
        settings.write_cfg(&mut text);
        assert!(text.contains("seta cg_leadIndicator \"105\""));
        assert!(text.contains("seta cg_stylePlayer \"260\""));
        assert!(text.contains("seta cg_lagometer \"4\"") && text.contains("seta cg_lagometerX \"60\""));
        assert!(text.contains("seta cg_drainFX \"2\""));
    }

    #[test]
    fn cinematic_force_push_is_independent_of_cloak_modes_and_archived() {
        let mut settings = JaproCgame::default();
        assert_eq!(settings.force_push_distortion, 1);
        settings.set_cvar("cg_forcePushDistortion", "0").unwrap().unwrap();
        settings.set_cvar("cg_renderToTextureFX", "5").unwrap().unwrap();
        assert_eq!(settings.force_push_distortion, 0);
        assert_eq!(settings.render_to_texture_fx, 5);
        assert!(settings.set_cvar("cg_forcePushDistortion", "2").unwrap().is_err());
        assert_eq!(settings.force_push_distortion, 0);
        let mut cfg = String::new();
        settings.write_cfg(&mut cfg);
        assert!(cfg.contains("seta cg_forcePushDistortion \"0\""));
    }

    #[test]
    fn render_to_texture_fx_preserves_taystjk_modes_and_new_predator_mode() {
        let mut settings = JaproCgame::default();
        assert_eq!(settings.render_to_texture_fx, 1);
        settings.set_cvar("cg_renderToTextureFX", "0").unwrap().unwrap();
        assert_eq!(settings.render_to_texture_fx, 0);
        assert_eq!(settings.cvar_value("CG_RENDERTOTEXTUREFX").as_deref(), Some("0"));
        let mut text = String::new();
        settings.write_cfg(&mut text);
        assert!(text.contains("seta cg_renderToTextureFX \"0\""));
        settings.set_cvar("cg_renderToTextureFX", "2").unwrap().unwrap();
        assert_eq!(settings.render_to_texture_fx, 2);
        assert_eq!(settings.cvar_value("cg_renderToTextureFX").as_deref(), Some("2"));
        settings.set_cvar("cg_renderToTextureFX", "-1").unwrap().unwrap();
        assert_eq!(settings.render_to_texture_fx, 1);
        for (value, expected) in [("3", 3u8), ("4", 4), ("5", 5)] {
            settings.set_cvar("cg_renderToTextureFX", value).unwrap().unwrap();
            assert_eq!(settings.render_to_texture_fx, expected);
            assert_eq!(settings.cvar_value("cg_renderToTextureFX").as_deref(), Some(value));
        }
        assert!(settings.set_cvar("cg_renderToTextureFX", "6").unwrap().is_err());
        assert!(settings.set_cvar("cg_renderToTextureFX", "oops").unwrap().is_err());
        assert_eq!(settings.render_to_texture_fx, 5);
    }
}
