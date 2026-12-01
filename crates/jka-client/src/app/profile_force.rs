//! Profile -> Force model: the stock JKA allocation rules
//! (`ProfileForceConfig`, a port of TaystJK ui_force.c / bg_misc.c
//! BG_LegalizedForcePowers), the server's limits, and TaystJK force presets
//! (`forcecfg/light|dark/<name>.fcf`, written by UI_SaveForceTemplate and read
//! by UI_ForceConfigHandle). No UI here.
use super::App;

// OpenJK bg_misc.c / TaystJK ui_force.c. Keep Profile force editing on the
// protocol-26 rank-side-18digits representation rather than inventing a new
// loadout format.
pub(in crate::app) const FORCE_MASTERY_POINTS: [i32; 8] = [0, 5, 10, 20, 30, 50, 75, 100];
pub(in crate::app) const FORCE_MASTERY_NAMES: [&str; 8] = [
    "Uninitiated",
    "Initiate",
    "Padawan",
    "Jedi",
    "Jedi Adept",
    "Jedi Guardian",
    "Jedi Knight",
    "Jedi Master",
];
pub(in crate::app) const FORCE_COSTS: [[i32; 4]; 18] = [
    [0, 2, 4, 6],
    [0, 0, 2, 6],
    [0, 2, 4, 6],
    [0, 1, 3, 6],
    [0, 1, 3, 6],
    [0, 4, 6, 8],
    [0, 1, 3, 6],
    [0, 2, 5, 8],
    [0, 4, 6, 8],
    [0, 2, 5, 8],
    [0, 1, 3, 6],
    [0, 1, 3, 6],
    [0, 1, 3, 6],
    [0, 2, 4, 6],
    [0, 2, 5, 8],
    [0, 1, 5, 8],
    [0, 1, 5, 8],
    [0, 4, 6, 8],
];
pub(in crate::app) const FORCE_SIDES: [i32; 18] = [1, 0, 0, 0, 0, 1, 2, 2, 2, 1, 1, 1, 2, 2, 0, 0, 0, 0];
pub(in crate::app) const FORCE_NAMES: [&str; 18] = [
    "Heal",
    "Jump",
    "Speed",
    "Push",
    "Pull",
    "Mind Trick",
    "Grip",
    "Lightning",
    "Rage",
    "Protect",
    "Absorb",
    "Team Heal",
    "Team Force",
    "Drain",
    "Seeing",
    "Saber Attack",
    "Saber Defense",
    "Saber Throw",
];
// Keep neutral powers visually stable at the top, then append only the chosen
// alignment. This mirrors the stock allocation rules while making the modern
// editor much easier to scan.
pub(in crate::app) const FORCE_NEUTRAL_ORDER: [usize; 8] = [1, 2, 3, 4, 14, 15, 16, 17];
pub(in crate::app) const FORCE_LIGHT_ORDER: [usize; 5] = [0, 5, 9, 10, 11];
pub(in crate::app) const FORCE_DARK_ORDER: [usize; 5] = [6, 7, 8, 13, 12];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ProfileForceConfig {
    pub rank: u8,
    pub side: u8,
    pub powers: [u8; 18],
}

impl ProfileForceConfig {
    pub(in crate::app) fn parse(value: &str) -> Self {
        let mut out = Self {
            rank: 7,
            side: 1,
            powers: [0; 18],
        };
        let mut parts = value.trim().splitn(3, '-');
        out.rank = parts
            .next()
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(7)
            .min(7);
        out.side = match parts.next().and_then(|v| v.parse::<u8>().ok()).unwrap_or(1) {
            2 => 2,
            _ => 1,
        };
        if let Some(powers) = parts.next() {
            for (index, byte) in powers.bytes().take(18).enumerate() {
                if byte.is_ascii_digit() {
                    out.powers[index] = (byte - b'0').min(3);
                }
            }
        }
        // ui_force.c always gives the player the free first Jump level.
        out.powers[1] = out.powers[1].max(1);
        out
    }

    pub(in crate::app) fn serialize(self) -> String {
        let powers = self
            .powers
            .iter()
            .map(|level| char::from(b'0' + (*level).min(3)))
            .collect::<String>();
        format!("{}-{}-{powers}", self.rank, self.side)
    }

    pub(in crate::app) fn budget(self) -> i32 {
        FORCE_MASTERY_POINTS[self.rank.min(7) as usize]
    }

    pub(in crate::app) fn used(self, free_saber: bool) -> i32 {
        let mut total = 0;
        for (power, &level) in self.powers.iter().enumerate() {
            for rank in 1..=level.min(3) as usize {
                if (power == 1 && rank == 1)
                    || (free_saber && (power == 15 || power == 16) && rank == 1)
                {
                    continue;
                }
                total += FORCE_COSTS[power][rank];
            }
        }
        total
    }

    pub(in crate::app) fn normalize(&mut self, max_rank: u8, disabled: u32, gametype: i32, free_saber: bool) {
        self.rank = self.rank.min(max_rank.min(7));
        if self.side != 1 && self.side != 2 {
            self.side = 2;
        }

        for power in 0..18 {
            self.powers[power] = self.powers[power].min(3);
            if self.powers[power] != 0
                && FORCE_SIDES[power] != 0
                && FORCE_SIDES[power] != self.side as i32
            {
                self.powers[power] = 0;
            }
            if self.powers[power] != 0 && disabled & (1u32 << power) != 0 {
                self.powers[power] = 0;
            }
        }
        if gametype < 6 {
            self.powers[11] = 0;
            self.powers[12] = 0;
        }

        // Port BG_LegalizedForcePowers' over-budget reduction order. It drains
        // lower-ranked powers first, preserving higher investments, with the
        // saber attack/defense/throw dependency handled exactly like OpenJK.
        let allowed = self.budget();
        let mut used = self.used(free_saber);
        if used > allowed {
            let min_saber = u8::from(free_saber);
            let mut attempted_cycles = 0;
            let mut power_cycle = 2u8;
            while used > allowed {
                for power in 0..18 {
                    if used <= allowed {
                        break;
                    }
                    if self.powers[power] != 0 && self.powers[power] < power_cycle {
                        if power == 15 && (self.powers[16] > min_saber || self.powers[17] > 0) {
                            let which = if self.powers[17] != 0 { 17 } else { 16 };
                            while self.powers[which] > 0 && used > allowed {
                                let level = self.powers[which] as usize;
                                if self.powers[which] > 1
                                    || ((which != 15 || !free_saber)
                                        && (which != 16 || !free_saber))
                                {
                                    used -= FORCE_COSTS[which][level];
                                    self.powers[which] -= 1;
                                } else {
                                    break;
                                }
                            }
                        } else {
                            while self.powers[power] > 0 && used > allowed {
                                let level = self.powers[power] as usize;
                                if self.powers[power] > 1
                                    || (power != 1
                                        && (power != 15 || !free_saber)
                                        && (power != 16 || !free_saber))
                                {
                                    used -= FORCE_COSTS[power][level];
                                    self.powers[power] -= 1;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                }
                power_cycle = power_cycle.saturating_add(1);
                attempted_cycles += 1;
                if attempted_cycles > 18 {
                    break;
                }
            }
            if used > allowed {
                self.powers = [0; 18];
            }
        }

        if free_saber {
            self.powers[15] = self.powers[15].max(1);
            self.powers[16] = self.powers[16].max(1);
        }
        self.powers[1] = self.powers[1].max(1);

        // BG_LegalizedForcePowers has deliberate special handling for these
        // three disabled powers (all-force-disabled servers depend on it).
        if disabled & (1u32 << 1) != 0 {
            self.powers[1] = 1;
        }
        if disabled & (1u32 << 15) != 0 {
            self.powers[15] = 3;
        }
        if disabled & (1u32 << 16) != 0 {
            self.powers[16] = 3;
        }
        if self.powers[15] == 0 {
            self.powers[16] = 0;
            self.powers[17] = 0;
        }
    }
}

/// UI_AllForceDisabled: every one of the 18 powers is in g_forcePowerDisable.
pub(in crate::app) fn all_force_disabled(disabled: u32) -> bool {
    const ALL: u32 = (1 << 18) - 1;
    disabled & ALL == ALL
}

/// Why a power cannot be changed, if it cannot.
pub(in crate::app) fn lock_reason(power: usize, disabled: u32, gametype: i32, force: &ProfileForceConfig) -> Option<&'static str> {
    // normalize() zeroes every disabled power, Jump and Saber included, so an
    // unlocked row could never keep a click.
    if disabled & (1u32 << power) != 0 {
        Some("Disabled by this server (g_forcePowerDisable).")
    } else if gametype < 6 && matches!(power, 11 | 12) {
        Some("Team powers only work in team game types.")
    } else if matches!(power, 16 | 17) && force.powers[15] == 0 {
        Some("Needs Saber Attack first.")
    } else {
        None
    }
}

/// The server's Force rules for the Profile editor.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct ForceLimits {
    pub max_rank: u8,
    pub disabled: u32,
    pub gametype: i32,
    pub free_saber: bool,
    /// g_forceBasedTeams pins the side for the current team.
    pub forced_side: Option<u8>,
}

// ------------------------------------------------------------- presets --

/// One `forcecfg/<side>/<name>.fcf` template listed for the current side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ForcePreset {
    pub name: String,
    /// Loose file in the write directory: it can be overwritten or deleted.
    pub user: bool,
}

pub(in crate::app) fn preset_folder(side: u8) -> &'static str {
    if side == 2 { "forcecfg/dark" } else { "forcecfg/light" }
}

/// UI_SaveForceTemplate uses ui_SaveFCF as the file name. Keep what a file
/// name can hold; an empty result means the name is unusable.
pub(in crate::app) fn preset_file_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '.') && !c.is_control())
        .take(64)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// UI_LoadForceConfig_List for one side: every `.fcf` in the VFS (archives
/// and loose files) plus the write directory, sorted by name.
pub(in crate::app) fn list_presets(base: &std::path::Path, game: Option<&std::path::Path>, side: u8) -> Vec<ForcePreset> {
    let folder = preset_folder(side);
    let prefix = format!("{folder}/");
    let mut out: Vec<ForcePreset> = Vec::new();
    let write_dir = jka_assets::pk3::game_write_directory(base, game).join(folder);
    if let Ok(entries) = std::fs::read_dir(&write_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("fcf")) {
                if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                    out.push(ForcePreset { name: stem.to_owned(), user: true });
                }
            }
        }
    }
    if let Ok(assets) = jka_assets::pk3::AssetSearchPath::open_game(base, game) {
        for name in assets.names() {
            let lower = name.to_ascii_lowercase();
            let Some(leaf) = lower.strip_prefix(&prefix) else { continue };
            let Some(stem) = leaf.strip_suffix(".fcf") else { continue };
            if stem.is_empty() || stem.contains('/') || out.iter().any(|p| p.name.eq_ignore_ascii_case(stem)) {
                continue;
            }
            // Keep the authored case of the file name.
            let start = prefix.len();
            out.push(ForcePreset { name: name[start..start + stem.len()].to_owned(), user: false });
        }
    }
    out.sort_by_key(|p| p.name.to_ascii_lowercase());
    out
}

/// A template's `rank-side-powers` text: the write directory first, then the
/// VFS (stock and mod archives).
pub(in crate::app) fn read_preset(base: &std::path::Path, game: Option<&std::path::Path>, side: u8, name: &str) -> Option<String> {
    let qpath = format!("{}/{name}.fcf", preset_folder(side));
    let loose = jka_assets::pk3::game_write_directory(base, game).join(&qpath);
    let bytes = match std::fs::read(&loose) {
        Ok(bytes) => bytes,
        Err(_) => jka_assets::pk3::AssetSearchPath::open_game(base, game).ok()?
            .read(&qpath, 8192).ok()??.bytes,
    };
    // UI_ForceConfigHandle rejects files of 8 KB or more.
    (bytes.len() < 8192).then(|| String::from_utf8_lossy(&bytes).trim().to_owned())
}

/// UI_ForceConfigHandle: BG_LegalizedForcePowers pins the rank to the
/// server's maximum and the side to the force-based team, then the stored
/// levels are legalized against the budget. A side other than light or dark
/// leaves the current loadout untouched.
pub(in crate::app) fn load_preset(text: &str, limits: &ForceLimits) -> Option<ProfileForceConfig> {
    let side = text.split('-').nth(1)?.trim().parse::<u8>().ok()?;
    if side != 1 && side != 2 {
        return None;
    }
    let mut force = ProfileForceConfig::parse(text);
    force.rank = limits.max_rank;
    if let Some(forced) = limits.forced_side {
        force.side = forced;
    }
    force.normalize(limits.max_rank, limits.disabled, limits.gametype, limits.free_saber);
    Some(force)
}

/// UI_SaveForceTemplate: `rank-side-` and one digit per power, newline
/// terminated, in the write directory's folder for the loadout's side.
pub(in crate::app) fn save_preset(base: &std::path::Path, game: Option<&std::path::Path>, name: &str,
    force: &ProfileForceConfig) -> Result<(), String> {
    let path = jka_assets::pk3::game_write_directory(base, game).join(preset_folder(force.side)).join(format!("{name}.fcf"));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
    }
    std::fs::write(&path, format!("{}\n", force.serialize()))
        .map_err(|error| format!("There was an error writing the template file: {error}"))
}

pub(in crate::app) fn delete_preset(base: &std::path::Path, game: Option<&std::path::Path>, side: u8, name: &str) -> Result<(), String> {
    let path = jka_assets::pk3::game_write_directory(base, game).join(preset_folder(side)).join(format!("{name}.fcf"));
    std::fs::remove_file(&path).map_err(|error| format!("Could not delete {}: {error}", path.display()))
}

impl App {
    pub(in crate::app) fn profile_server_force_limits(&self) -> ForceLimits {
        let info = if let Some(net) = self.net.as_ref() {
            crate::net::mod_support::server_info(&net.session().decoder().configstrings)
        } else if let Some(server) = self.local_server.as_ref() {
            server
                .configstrings()
                .get(&crate::cgame::CS_SERVERINFO)
                .map(Vec::as_slice)
                .unwrap_or_default()
        } else {
            &[]
        };
        let value = |key: &[u8], fallback: i32| {
            jka_protocol::commands::info_value(info, key)
                .map(jka_protocol::commands::atoi)
                .unwrap_or(fallback)
        };
        let max_rank = value(b"g_maxForceRank", 7).clamp(0, 7) as u8;
        let disabled = value(b"g_forcePowerDisable", 0) as u32;
        let gametype = value(b"g_gametype", 0);
        // UI_DrawForceSide: force-based teams pin Red to Dark and Blue to Light.
        let forced_side = if value(b"g_forceBasedTeams", 0) != 0 {
            self.game_session.as_ref().and_then(|session| {
                let client_num = session
                    .current_snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
                    .and_then(|client| usize::try_from(client).ok())?;
                let team = session
                    .client_game
                    .client_info(client_num, &session.siege_classes)?
                    .team;
                match team {
                    1 => Some(2), // TEAM_RED -> FORCE_DARKSIDE
                    2 => Some(1), // TEAM_BLUE -> FORCE_LIGHTSIDE
                    _ => None,
                }
            })
        } else {
            None
        };
        if self.live_input.is_jk2() {
            // JK2 gametype_t lacks GT_POWERDUEL, so GT_SINGLE_PLAYER onward is
            // one lower than JKA's; report the JKA value the checks below use.
            let gametype = if gametype >= 4 { gametype + 1 } else { gametype };
            // MVSDK HasSetSaberOnly: JK2 weapon_t (WP_SABER=2, 16 weapons);
            // only GT_TOURNAMENT reads g_duelWeaponDisable.
            let free_saber = gametype != 2 && {
                let weapon_disable =
                    value(if gametype == 3 { b"g_duelWeaponDisable".as_slice() } else { b"g_weaponDisable" }, 0) as u32;
                (1..16).filter(|&weapon| weapon != 2).all(|weapon| weapon_disable & (1u32 << weapon) != 0)
            };
            return ForceLimits { max_rank, disabled, gametype, free_saber, forced_side };
        }

        // TaystJK UI_HasSetSaberOnly, ported verbatim in behavior. Jedi Master
        // never grants the free saber; duel modes use g_duelWeaponDisable and
        // other modes use g_weaponDisable. WP_NONE=0, WP_SABER=3, WP_NUM=19.
        let free_saber = if gametype == 2 {
            false
        } else {
            let weapon_disable = if matches!(gametype, 3 | 4) {
                value(b"g_duelWeaponDisable", 0)
            } else {
                value(b"g_weaponDisable", 0)
            } as u32;
            (0..19).all(|weapon| weapon == 0 || weapon == 3 || (weapon_disable & (1u32 << weapon)) != 0)
        };
        ForceLimits { max_rank, disabled, gametype, free_saber, forced_side }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saber_powers_need_saber_attack_and_team_powers_need_teams() {
        let mut force = ProfileForceConfig { rank: 7, side: 1, powers: [0; 18] };
        assert!(lock_reason(16, 0, 0, &force).is_some());
        force.powers[15] = 1;
        assert!(lock_reason(16, 0, 0, &force).is_none());
        assert!(lock_reason(11, 0, 0, &force).is_some());
        assert!(lock_reason(11, 0, 6, &force).is_none());
        assert!(lock_reason(3, 1 << 3, 6, &force).is_some());
    }

    #[test]
    fn force_disabled_needs_every_power() {
        assert!(all_force_disabled(262_143));
        assert!(all_force_disabled(u32::MAX));
        assert!(!all_force_disabled(163_837));
        assert!(!all_force_disabled(0));
    }

    #[test]
    fn preset_load_pins_rank_and_rejects_bad_side() {
        let limits = ForceLimits { max_rank: 7, disabled: 0, gametype: 0, free_saber: false, forced_side: None };
        let force = load_preset("5-2-033330003300030330", &limits).expect("dark preset");
        assert_eq!(force.side, 2);
        assert_eq!(force.rank, 7);
        assert!(load_preset("7-3-000000000000000000", &limits).is_none());
        assert_eq!(preset_file_name(" my/pre.set? "), "mypreset");
    }
}
