//! Studio HUD allowlist shared by project data and the CFG sandbox.

/// Explicit Studio-only HUD allowlist. No gameplay cvar is written or applied.
pub const HUD_ELEMENTS: &[(&str, &str)] = &[
    ("core", "Health / armor / ammo / force"),
    ("crosshair", "Crosshair"),
    ("race_timer", "Race timer"),
    ("game_timer", "Game timer"),
    ("speedometer", "Speedometer"),
    ("strafe_helper", "Strafe helper"),
    ("movement_keys", "Movement keys"),
    ("follow", "Followed player"),
    ("score", "Player score"),
    ("mini_scores", "Team / duel scores (cg_drawScores)"),
    ("enemy_info", "Enemy / duel info"),
    ("crosshair_name", "Crosshair name"),
    ("player_names", "Player names"),
    ("player_names_cinematic", "Cinematic player names"),
    ("chat", "Chat"),
    // Filters within "chat" (public chat always shows when it is on).
    ("chat_team", "Chat: team chat"),
    ("chat_clan", "Chat: jaPRO clan chat"),
    ("chat_admin", "Chat: jaPRO admin chat"),
    // World effect, not 2D HUD: the green EF_INVULNERABLE player bubble.
    ("spawn_shield", "Spawn protection bubbles"),
];

/// Elements shown when a profile or project has no value for them.
pub fn studio_hud_default(key: &str) -> bool {
    matches!(key, "chat_team" | "spawn_shield")
}

/// False for entries that do not draw 2D HUD by themselves (chat filters,
/// world effects), so they never force a Studio HUD snapshot.
pub fn studio_hud_draws(key: &str) -> bool {
    !key.starts_with("chat_") && key != "spawn_shield"
}

pub fn studio_hud_key(key: &str) -> bool {
    HUD_ELEMENTS.iter().any(|(id,_)| *id == key)
}

