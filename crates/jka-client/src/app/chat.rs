//! Chat.
use crate::app::{App, ChatMode, ChatPlayerCompletionCycle, Instant, OverlayMode};

pub(super) const CHAT_INPUT_LIMIT: usize = 160;

/// TaystJK `Message_Key` wire sanitization. JKA reliable commands are tokenized
/// text, so a literal double quote cannot safely be embedded inside the quoted
/// `say` argument. TaystJK replaces it with two apostrophes and replaces `%`
/// with the exact three legacy bytes it uses before queueing the command.
fn taystjk_chat_wire_text(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    for ch in message.chars() {
        match ch {
            '"' => out.push_str("''"),
            '%' => {
                // TaystJK writes raw byte 0xB0 followed by `/.`. DinurdoJK's
                // U+00xx strings are lossless byte containers, so U+00B0 maps
                // back to protocol byte 0xB0 in `text_to_jka_bytes`.
                out.push(char::from(0xB0));
                out.push('/');
                out.push('.');
            }
            _ => out.push(ch),
        }
    }
    out
}

/// TaystJK `Message_Key`: the intended recipient is a stable client slot, not
/// a player name, and `tell` is sent as a reliable client command.
#[cfg(test)]
fn taystjk_chat_command(mode: ChatMode, message: &str) -> String {
    let message = taystjk_chat_wire_text(message);
    match mode {
        ChatMode::Global => format!("say \"{message}\""),
        ChatMode::Team => format!("say_team \"{message}\""),
        ChatMode::Direct(client) => format!("tell {client} \"{message}\""),
    }
}

/// Chat is special: the protocol is a byte stream, not UTF-8 by definition.
/// Keep legacy <=255 as one wire byte, encode genuinely Unicode codepoints as
/// UTF-8, and truncate at a *character* boundary within Raven's 149-byte
/// message buffer. Ordinary commands/cvars continue using JKA byte encoding.
fn chat_command_bytes(mode: ChatMode, message: &str) -> Vec<u8> {
    let sanitized = taystjk_chat_wire_text(message);
    let mut bytes = match mode {
        ChatMode::Global => b"say \"".to_vec(),
        ChatMode::Team => b"say_team \"".to_vec(),
        ChatMode::Direct(client) => format!("tell {client} \"").into_bytes(),
    };
    append_chat_body(&mut bytes, &sanitized);
    bytes.push(b'"');
    bytes
}

const MAX_SAY_BYTES: usize = 149;

/// Reject an oversized translated draft instead of silently truncating it
/// when Enter later applies the existing TaystJK wire substitutions.
pub(super) fn chat_draft_fits_wire(message: &str) -> bool {
    crate::cgame::unicode_input_wire_len(&taystjk_chat_wire_text(message)) <= MAX_SAY_BYTES
}

fn append_chat_body(bytes: &mut Vec<u8>, message: &str) {
    let mut used = 0;
    let mut end = 0;
    for (index, ch) in message.char_indices() {
        let len = if ch as u32 <= 0xff { 1 } else { ch.len_utf8() };
        if used + len > MAX_SAY_BYTES { break; }
        used += len;
        end = index + ch.len_utf8();
    }
    bytes.extend(crate::cgame::unicode_chat_wire_bytes(&message[..end]));
}

/// jaPRO `CG_Say_f` chat tokens, resolved from the local player's state when
/// the message is sent. Each whole whitespace-separated word that equals a
/// token (case-insensitive) is replaced; anything else is sent untouched.
/// This must run before the TaystJK `%` wire substitution above.
#[derive(Default)]
pub(in crate::app) struct ChatMacros {
    pub health: i32,
    pub armor: i32,
    pub force: i32,
    pub weapon: i32,
    pub ammo: i32,
    pub ping: i32,
    pub jump_speeds: String,
}

/// jaPRO `%W%`: weapon_t names, anything unlisted (incl. 3) is the saber.
fn chat_weapon_name(weapon: i32) -> &'static str {
    match weapon {
        1 => "Stun baton",
        2 => "Melee",
        4 => "Pistol",
        5 => "E11",
        6 => "Sniper",
        7 => "Bowcaster",
        8 => "Repeater",
        9 => "Demp2",
        10 => "Flechette",
        11 => "Rocket",
        12 => "Thermal",
        13 => "Tripmine",
        14 => "Detpack",
        15 => "Concussion rifle",
        16 => "Bryar",
        _ => "Saber",
    }
}

impl ChatMacros {
    fn expand_word(&self, word: &str) -> Option<String> {
        if !(word.len() >= 3 && word.starts_with('%') && word.ends_with('%')) {
            return None;
        }
        let token = word[1..word.len() - 1].to_ascii_uppercase();
        Some(match token.as_str() {
            "H" => self.health.to_string(),
            "S" => self.armor.to_string(),
            "F" => self.force.to_string(),
            "W" => chat_weapon_name(self.weapon).to_owned(),
            "A" => self.ammo.to_string(),
            "P" => self.ping.to_string(),
            "T" => chrono::Local::now().format("%-I:%M %p").to_string(),
            "T2" => chrono::Local::now().format("%H:%M").to_string(),
            "J" => self.jump_speeds.clone(),
            _ => return None,
        })
    }

    pub(in crate::app) fn expand_words<'a>(&self, words: impl Iterator<Item = &'a str>) -> Vec<String> {
        words.map(|word| self.expand_word(word).unwrap_or_else(|| word.to_owned())).collect()
    }

    pub(in crate::app) fn expand(&self, message: &str) -> String {
        if !message.contains('%') {
            return message.to_owned();
        }
        self.expand_words(message.split(' ')).join(" ")
    }
}

/// Match the server's ConcatArgs interpretation, then cap the message before
/// encoding so server-side byte truncation cannot split a Unicode character.
/// Recipient names stay in the legacy encoding, like other name lookups.
/// `macros` is the jaPRO `CG_Say_f` token source for console `say`/`tell`.
pub(in crate::app) fn forwarded_chat_command_bytes(
    line: &str,
    macros: Option<&ChatMacros>,
) -> Option<Vec<u8>> {
    let args = jka_protocol::commands::tokenize(line.as_bytes());
    let verb = std::str::from_utf8(args.first()?).ok()?;
    let first_body = match verb.to_ascii_lowercase().as_str() {
        "say" | "say_team" => 1,
        "tell" => 2,
        _ => return None,
    };
    if args.len() <= first_body { return None; }
    let mut bytes = verb.as_bytes().to_vec();
    if first_body == 2 {
        bytes.extend_from_slice(b" \"");
        bytes.extend(crate::cgame::text_to_jka_bytes(std::str::from_utf8(&args[1]).ok()?));
        bytes.push(b'"');
    }
    bytes.extend_from_slice(b" \"");
    let words = args[first_body..].iter()
        .map(|arg| std::str::from_utf8(arg)).collect::<Result<Vec<_>, _>>().ok()?;
    let message = match macros {
        Some(macros) => macros.expand_words(words.iter().copied()).join(" "),
        None => words.join(" "),
    };
    append_chat_body(&mut bytes, &message);
    bytes.push(b'"');
    Some(bytes)
}

/// CG_LastAttacker/Con_MessageMode4_f. The attacker index comes from the
/// server, not an inferred hit direction or entity event.
fn taystjk_last_attacker_slot(had_damage_feedback: bool, attacker: i32) -> Option<u8> {
    if !had_damage_feedback {
        return None;
    }
    u8::try_from(attacker).ok().filter(|&slot| slot < 32)
}

impl App {
    /// Snapshot of the values behind the jaPRO chat tokens. jaPRO reads the
    /// predicted playerState; `live_player_state` is that presented state.
    pub(in crate::app) fn chat_macros(&self) -> ChatMacros {
        let Some(ps) = self.live_player_state() else {
            return ChatMacros::default();
        };
        let hud = self.hud_state_from_player_state(ps);
        ChatMacros {
            health: hud.health,
            armor: hud.armor,
            force: hud.force_power.unwrap_or(0),
            // Presented player states carry JKA weapon_t, also under JK2.
            weapon: ps.field_i32("weapon").unwrap_or(0),
            ammo: hud.ammo.unwrap_or(0),
            ping: self
                .game_session
                .as_ref()
                .and_then(|session| session.client_game.current_snapshot())
                .map_or(0, |snapshot| snapshot.ping),
            jump_speeds: self
                .speedometer
                .ground_speeds_text(self.japro_cg.speedometer.jumps),
        }
    }

    pub(in crate::app) fn paste_into(
        target: &mut String,
        max_len: usize,
        reject_console_toggle: bool,
    ) -> Result<bool, String> {
        let value = crate::clipboard::get_text()?;
        let before = target.len();
        for ch in value.chars() {
            if ch.is_control() || (reject_console_toggle && matches!(ch, '`' | '~')) {
                continue;
            }
            if target.len() >= max_len {
                break;
            }
            target.push(ch);
        }
        Ok(target.len() != before)
    }

    /// Only a connected multiplayer server can receive chat. Demo playback,
    /// in-process solo games, and the menus must never manufacture local chat.
    pub(in crate::app) fn chat_unavailable(&self) -> bool {
        !self.live_connected()
    }

    pub(in crate::app) fn begin_chat(&mut self, mode: ChatMode) {
        if self.chat_unavailable() {
            return;
        }
        self.chat_mode = mode;
        self.reset_chat_tab(mode);
        self.clear_chat_input();
        self.chat_emoji_picker.open = false;
        self.set_overlay(OverlayMode::Chat);
    }

    pub(super) fn clear_chat_input(&mut self) {
        self.cancel_outgoing_chat_translation();
        self.chat_input.clear();
        self.chat_cursor = 0;
        self.chat_input_selected = false;
        self.chat_player_completion = None;
    }

    pub(super) fn chat_input_len_for_insert(&self) -> usize {
        if self.chat_input_selected {
            0
        } else {
            crate::cgame::unicode_input_wire_len(&self.chat_input)
        }
    }

    /// Insert text already checked against the input limit and control keys.
    pub(super) fn insert_chat_at_cursor(&mut self, text: &str) {
        self.cancel_outgoing_chat_translation();
        if self.chat_input_selected {
            self.clear_chat_input();
        }
        self.chat_input.insert_str(self.chat_cursor, text);
        self.chat_cursor += text.len();
        self.chat_player_completion = None;
    }

    /// TaystJK Con_MessageMode3_f / CG_CrosshairPlayer: capture the recipient
    /// when the key is pressed, not on Enter. Return None for an invalid slot.
    pub(in crate::app) fn message_mode_target(&mut self) -> Option<u8> {
        const PMF_FOLLOW: i32 = 4096;
        const MAX_CLIENTS: i32 = 32;
        if !self.live_connected() {
            return None;
        }
        let snapshot = self.game_session.as_ref()?.client_game.current_snapshot()?;
        let ps = &snapshot.player_state;
        if ps.field_i32("pm_flags").unwrap_or(0) & PMF_FOLLOW != 0 {
            return u8::try_from(ps.field_i32("clientNum")?)
                .ok()
                .filter(|&client| i32::from(client) < MAX_CLIENTS);
        }

        let now = Instant::now();
        self.update_crosshair_target_for_chat(now);
        let seen = self.crosshair_seen?;
        // CG_CrosshairPlayer accepts a last-seen client for one second.
        if now.saturating_duration_since(seen.at).as_millis() > 1000 {
            return None;
        }
        u8::try_from(seen.entity)
            .ok()
            .filter(|&client| i32::from(client) < MAX_CLIENTS)
    }

    /// TaystJK `CG_LastAttacker` reads the server-authored
    /// `playerState.persistant[PERS_ATTACKER]` (index 6). Like `cg.attackerTime`,
    /// the session flag must first be set by a real damage-event transition.
    /// This also avoids accidentally sending to slot zero before any damage.
    pub(in crate::app) fn message_mode_attacker(&self) -> Option<u8> {
        const PERS_ATTACKER: usize = 6;
        if !self.live_connected() {
            return None;
        }
        let session = self.game_session.as_ref()?;
        let snapshot = session.client_game.current_snapshot()?;
        taystjk_last_attacker_slot(
            session.attacker_damage_seen,
            snapshot.player_state.persistant[PERS_ATTACKER],
        )
    }

    /// TaystJK CG_TellTarget_f / CG_TellAttacker_f: route one console
    /// message to a resolved client slot, without opening the Chat overlay.
    pub(in crate::app) fn tell_selected_player(&mut self, command: &str, attacker: bool) {
        let client = if attacker { self.message_mode_attacker() } else { self.message_mode_target() };
        let Some(client) = client else { return; };
        let message = command.split_once(char::is_whitespace)
            .map(|(_, rest)| rest.trim()).unwrap_or("");
        // The CGame original passes Cmd_Args without quote delimiters.
        // Filter control characters before putting text on the reliable wire.
        let message = message.chars().filter(|ch| !ch.is_control()).collect::<String>();
        let safe = crate::cgame::unicode_input_to_jka_text(&message);
        if let Err(error) = self.queue_server_command(&format!("tell {client} {safe}")) {
            self.push_console_line(format!("^1tell:^7 {error}"));
        }
    }

    /// Names of every connected client except the local player, colour codes intact.
    pub(in crate::app) fn connected_player_names(&self) -> Vec<String> {
        const MAX_CLIENTS: usize = 32;
        let Some(session) = self.game_session.as_ref() else {
            return Vec::new();
        };
        // Online it is the connection's slot; in a local game the snapshot's
        // player state is the local player (nothing to follow).
        let own = self.net.as_ref().map_or_else(
            || {
                session
                    .client_game
                    .current_snapshot()
                    .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
                    .unwrap_or(-1)
            },
            |net| net.session().client_num(),
        );
        (0..MAX_CLIENTS)
            .filter(|&client| i32::try_from(client).ok() != Some(own))
            .filter_map(|client| session.client_game.client_name(client))
            .filter(|name| !name.is_empty())
            .collect()
    }

    /// JAPP `CG_ChatboxTabComplete`, with deterministic cycling for ambiguous
    /// player names. The first Tab ranks candidates from the original word;
    /// repeated Tabs keep cycling that captured set instead of matching the
    /// already-completed replacement text.
    pub(in crate::app) fn complete_chat_player_name(&mut self) {
        use crate::console::PlayerNameCompletion;

        if let Some(cycle) = self.chat_player_completion.as_mut() {
            if !cycle.candidates.is_empty() {
                cycle.index = (cycle.index + 1) % cycle.candidates.len();
                let word_start = cycle.word_start;
                let replacement = &cycle.candidates[cycle.index];
                self.chat_input.replace_range(word_start..self.chat_cursor, replacement);
                self.chat_cursor = word_start + replacement.len();
                self.cancel_outgoing_chat_translation();
                self.publish_ui();
                return;
            }
        }

        let input = &self.chat_input;
        let word_start = input[..self.chat_cursor]
            .rfind(char::is_whitespace)
            .map_or(0, |index| Self::console_next_boundary(input, index));
        let query = &input[word_start..self.chat_cursor];
        let mut candidates =
            match crate::console::complete_player_name(query, &self.connected_player_names()) {
                PlayerNameCompletion::None => return,
                PlayerNameCompletion::One(name) => vec![name],
                PlayerNameCompletion::Many(names) => names,
            };

        let word_end = self.chat_cursor + input[self.chat_cursor..]
            .find(char::is_whitespace)
            .unwrap_or(input.len() - self.chat_cursor);
        let retained = crate::cgame::unicode_input_wire_len(&input[..word_start])
            + crate::cgame::unicode_input_wire_len(&input[word_end..]);
        let append_space = word_end == input.len();
        candidates.retain(|name| {
            retained + crate::cgame::unicode_input_wire_len(name) + usize::from(append_space)
                <= CHAT_INPUT_LIMIT
        });
        if append_space {
            for name in &mut candidates {
                name.push(' ');
            }
        }
        let Some(replacement) = candidates.first() else {
            return;
        };

        self.chat_input.replace_range(word_start..word_end, replacement);
        self.chat_cursor = word_start + replacement.len();
        self.chat_input_selected = false;
        self.cancel_outgoing_chat_translation();
        self.chat_player_completion = Some(ChatPlayerCompletionCycle {
            word_start,
            candidates,
            index: 0,
        });
        self.publish_ui();
    }

    pub(in crate::app) fn submit_chat(&mut self) {
        // An input opened while connected cannot be submitted after a
        // disconnect or transition to a demo or in-process solo game.
        if self.chat_unavailable() {
            self.clear_chat_input();
            self.set_overlay(OverlayMode::None);
            return;
        }
        // Do not accidentally send the original while translation is pending.
        if self.chat_translation.outgoing_target().is_some() { return; }
        if self.chat_translation.outgoing_menu {
            self.chat_translation.outgoing_menu = false;
            self.egui_repaint_requested = true;
            return;
        }
        if !self.chat_input.trim().is_empty() {
            if let Some(target) = self.chat_translation.outgoing_locked_target {
                let already_translated = self.chat_translation.outgoing_prepared.as_ref()
                    .is_some_and(|(text, code)| text == &self.chat_input && *code == target);
                if !already_translated {
                    self.request_outgoing_chat_translation(target, true);
                    return;
                }
            }
        }
        self.send_chat_draft();
    }

    /// Send an already prepared draft. Called by the translation completion
    /// path as well as normal Enter, without recursively translating it.
    pub(in crate::app) fn send_chat_draft(&mut self) {
        if self.overlay != OverlayMode::Chat || self.chat_unavailable() { return; }
        self.chat_player_completion = None;
        self.chat_input_selected = false;
        self.chat_cursor = 0;
        let message = std::mem::take(&mut self.chat_input);
        // jaPRO CG_Say_f: %H% %S% %F% %W% %A% %P% %T% %T2% %J% tokens.
        let message = if message.contains('%') {
            self.chat_macros().expand(&message)
        } else {
            message
        };
        if !message.is_empty() {
            // Port TaystJK Message_Key rather than feeding chat through the
            // generic unquoted command path. Do not trim the field: the stock
            // edit field preserves leading/trailing spaces inside the quoted
            // say argument.
            // The server is the sole source of authoritative chat echoes.
            // Only chat takes this Unicode-capable wire path. No global change
            // to command, cvar, player-name or userinfo serialization.
            let command = chat_command_bytes(self.chat_mode, &message);
            if let Some(net) = self.net.as_mut() {
                if let Err(error) = net.session_mut().add_reliable_command(&command, false) {
                    self.push_console_line(format!("^1{error}"));
                } else if let ChatMode::Direct(client) = self.chat_mode {
                    self.note_private_sent(client);
                }
            }
        }
        // Closing the chat overlay publishes the cleared input once.
        self.set_overlay(OverlayMode::None);
    }

    /// Whether the console is connected to a server; also tells the command
    /// registry whether jaPRO's server commands are available to complete.
    pub(in crate::app) fn console_scope(&self) -> bool {
        let connected = self.live_connected();
        crate::console::set_japro_server(
            connected && self.connected_server_mod() == crate::net::mod_support::ServerMod::Japro,
        );
        connected
    }
}

#[cfg(test)]
mod tests {
    use super::{taystjk_chat_command, chat_command_bytes, taystjk_chat_wire_text, taystjk_last_attacker_slot};
    use crate::ui::ChatMode;

    #[test]
    fn translated_draft_fits_after_wire_substitution() {
        use super::chat_draft_fits_wire;
        assert!(chat_draft_fits_wire(&"a".repeat(149)));
        assert!(!chat_draft_fits_wire(&"a".repeat(150)));
        assert!(chat_draft_fits_wire(&format!("{}Ж", "a".repeat(147))));
        assert!(!chat_draft_fits_wire(&format!("{}Ж", "a".repeat(148))));
        assert!(!chat_draft_fits_wire(&format!("{}%", "a".repeat(147))));
        assert!(!chat_draft_fits_wire(&format!("{}\"", "a".repeat(148))));
    }

    #[test]
    fn unicode_chat_forwarding_caps_console_and_explicit_commands() {
        use super::forwarded_chat_command_bytes;
        let body = format!("{}Ж", "a".repeat(148));
        assert_eq!(forwarded_chat_command_bytes(&format!("say \"{body}\""), None),
            Some(format!("say \"{}\"", "a".repeat(148)).into_bytes()));
        assert_eq!(forwarded_chat_command_bytes("tell \"a b\" Привет", None),
            Some("tell \"a b\" \"Привет\"".as_bytes().to_vec()));
        assert_eq!(forwarded_chat_command_bytes("say_team \"你好\"", None),
            Some("say_team \"你好\"".as_bytes().to_vec()));
        assert!(forwarded_chat_command_bytes("name Жук", None).is_none());
        assert!(forwarded_chat_command_bytes("tell 5", None).is_none());
    }

    #[test]
    fn japro_chat_tokens_expand_whole_words_only() {
        use super::{forwarded_chat_command_bytes, ChatMacros};
        let macros = ChatMacros {
            health: 75, armor: 30, force: 60, weapon: 5, ammo: 120, ping: 42,
            jump_speeds: "700 750".to_owned(),
        };
        assert_eq!(macros.expand("hp %h% sh %S% fp %F% %W% %a% %P%ms %J% 100%"),
            "hp 75 sh 30 fp 60 E11 120 %P%ms 700 750 100%");
        assert_eq!(forwarded_chat_command_bytes("say \"%H%/%S% %W%\"", Some(&macros)),
            Some(b"say \"%H%/%S% E11\"".to_vec()));
        assert_eq!(forwarded_chat_command_bytes("say %H% %W%", Some(&macros)),
            Some(b"say \"75 E11\"".to_vec()));
    }

    #[test]
    fn unicode_chat_bytes_preserve_jka_and_utf8_without_splitting() {
        use crate::app::ChatMode;
        assert_eq!(chat_command_bytes(ChatMode::Global, "hello"), b"say \"hello\"");
        assert_eq!(chat_command_bytes(ChatMode::Global, "Привет"),
            [b"say \"".as_slice(), "Привет".as_bytes(), b"\""].concat());
        assert_eq!(chat_command_bytes(ChatMode::Global, "°"),
            [b"say \"".as_slice(), &[0xB0], b"\""].concat());
        let bytes = chat_command_bytes(ChatMode::Global, &"Ж".repeat(90));
        assert_eq!(bytes.len(), b"say \"".len() + 148 + 1);
        assert!(std::str::from_utf8(&bytes).is_ok());
    }

    #[test]
    fn legacy_alt_code_glyph_survives_chat_wire_path() {
        // This is the TaystJK result of U+2310 (Windows CP437 Alt+169):
        // a font byte, not UTF-8 U+2310 and not CP437 byte 0xA9.
        assert_eq!(chat_command_bytes(ChatMode::Global, &char::from(0x10).to_string()),
            b"say \"\x10\"");
        assert_eq!(chat_command_bytes(ChatMode::Global, &char::from(0xA9).to_string()),
            [b"say \"".as_slice(), &[0xA9], b"\""].concat());
    }

    #[test]
    fn unicode_chat_keeps_greek_and_middle_dot_distinct_from_cp437() {
        // The chat editor must retain semantic Unicode; CP437 conversion is
        // reserved for legacy name/byte paths, not pasted or typed chat text.
        let message = "Γεια σου · Привет 你好";
        let command = chat_command_bytes(ChatMode::Global, message);
        let body = &command[b"say \"".len()..command.len() - 1];
        let expected = crate::cgame::unicode_chat_wire_bytes(message);
        assert_eq!(body, expected.as_slice());
        // U+00B7 is a single Latin-1 protocol byte, not CP437's 0xFA ('ú').
        assert_eq!(body.iter().filter(|&&byte| byte == 0xB7).count(), 1);
        assert!(!body.contains(&0xFA));
        let received = crate::cgame::bytes_to_lossless_ascii(body);
        assert_eq!(crate::cgame::received_chat_for_display(&received, None), message);
    }

    #[test]
    fn messagemode3_sends_tell_to_captured_slot() {
        assert_eq!(taystjk_chat_command(ChatMode::Global, "hello"), "say \"hello\"");
        assert_eq!(taystjk_chat_command(ChatMode::Team, "hello"), "say_team \"hello\"");
        assert_eq!(taystjk_chat_command(ChatMode::Direct(5), "hello"), "tell 5 \"hello\"");
        assert_eq!(taystjk_chat_command(ChatMode::Direct(31), "hi \"X\""), "tell 31 \"hi ''X''\"");
    }

    #[test]
    fn last_attacker_is_unset_until_damage_and_validates_server_slot() {
        assert_eq!(taystjk_last_attacker_slot(false, 0), None);
        assert_eq!(taystjk_last_attacker_slot(true, 0), Some(0));
        assert_eq!(taystjk_last_attacker_slot(true, 31), Some(31));
        assert_eq!(taystjk_last_attacker_slot(true, -1), None);
        assert_eq!(taystjk_last_attacker_slot(true, 32), None);
    }

    #[test]
    fn taystjk_chat_wire_substitutions_match_message_key() {
        assert_eq!(taystjk_chat_wire_text("plain text"), "plain text");
        assert_eq!(taystjk_chat_wire_text("\""), "''");
        assert_eq!(
            taystjk_chat_wire_text("100%"),
            format!("100{}/.", char::from(0xB0))
        );
        assert_eq!(
            crate::cgame::text_to_jka_bytes(&taystjk_chat_wire_text("%\"")),
            vec![0xB0, b'/', b'.', b'\'', b'\'']
        );
    }
}
