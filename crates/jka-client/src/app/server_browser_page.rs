//! Native Servers page (main menu and in-game menu): browser worker plumbing,
//! filtering and sorting, the view model for `ui::servers`, and winit
//! input on the same Taffy rectangles. No egui.
use super::*;
use crate::server_browser::{BrowserEvent, BrowserSort, ServerEntry};
use crate::ui::kit::{EditResult, FieldEdit, FieldView, ScrollDrag, Scrollbar};
use crate::ui::servers::{
    self as page, DetailView, Hit, Part, PingTone, PopupItem, PopupView, ServerBrowserView, ServerRowView,
};
use std::net::SocketAddr;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Header order of the table columns.
const SORTS: [BrowserSort; page::COLUMNS] = [
    BrowserSort::Name, BrowserSort::Map, BrowserSort::Mod, BrowserSort::Gametype,
    BrowserSort::Players, BrowserSort::Ping, BrowserSort::LastVisited,
];
const SOURCES: [ServerSource; 3] = [ServerSource::Internet, ServerSource::Lan, ServerSource::Favorites];
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const WORKER_GONE: &str = "Server browser worker is unavailable";

/// The text field with keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Direct,
    Password,
    Name,
    Map,
    Mod,
    Players,
    MaxPing,
    Master(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Popup {
    /// Filter of a table column (header order).
    Filter(usize),
    Masters,
    Context(SocketAddr),
}

/// What a server action button does (inspector buttons and context menu).
#[derive(Clone, Copy, Debug, PartialEq)]
enum ServerAction {
    Connect,
    Autojoin,
    Favorite,
    Refresh,
    Info,
    CopyIp,
    CopyAddress,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flag {
    HideBots,
    HideConnecting,
    HideEmpty,
    HideFull,
    ExactPlayer,
}

/// What a popup item does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PopupAction {
    None,
    Field(Focus),
    Clear(Focus),
    Toggle(Flag),
    AllGametypes,
    Gametype(u16),
    Visit(u8),
    ModDefault,
    PlayerDefaults,
    Master(usize),
    MasterDefaults,
    Server(SocketAddr, ServerAction),
}

/// Page state that is not part of the shared `BrowserUiState`.
#[derive(Default)]
pub(in crate::app) struct ServerBrowserPage {
    list_scroll: usize,
    player_scroll: usize,
    scroll_drag: Option<(ServerScroll, ScrollDrag)>,
    popup: Option<(Popup, [f32; 2])>,
    focus: Option<(Focus, FieldEdit)>,
    ping_text: String,
    last_click: Option<(SocketAddr, Instant)>,
}

#[derive(Clone, Copy)]
enum ServerScroll {
    Servers,
    Players,
}

fn mod_preview(filter: &str) -> String {
    filter.split(',').map(str::trim).filter(|t| !t.is_empty())
        .map(|t| if t.starts_with('-') { format!("^1{t}") } else { format!("^2{t}") })
        .collect::<Vec<_>>().join("^7, ")
}

impl App {
    // --------------------------------------------------------------- worker --

    pub(in crate::app) fn server_browser_for(&self, protocol: BrowserProtocol) -> &server_browser::BrowserUiState {
        if self.server_browser.protocol == protocol {
            &self.server_browser
        } else {
            self.other_server_browsers.iter().find(|tab| tab.protocol == protocol)
                .expect("inactive browser protocol")
        }
    }

    pub(in crate::app) fn server_browser_for_mut(&mut self, protocol: BrowserProtocol) -> &mut server_browser::BrowserUiState {
        if self.server_browser.protocol == protocol {
            &mut self.server_browser
        } else {
            self.other_server_browsers.iter_mut().find(|tab| tab.protocol == protocol)
                .expect("inactive browser protocol")
        }
    }

    fn send_browser_command(&self, command: BrowserCommand) -> Result<(), String> {
        self.server_browser_tx.send(BrowserRequest { protocol: self.server_browser.protocol, command })
            .map_err(|_| WORKER_GONE.to_owned())
    }

    /// Changing game tabs never moves JKA settings into JK2 (or vice versa).
    fn select_server_browser_protocol(&mut self, protocol: BrowserProtocol) {
        if self.server_browser.protocol == protocol {
            return;
        }
        let target = self.other_server_browsers.iter().position(|tab| tab.protocol == protocol)
            .expect("inactive browser protocol");
        std::mem::swap(&mut self.server_browser, &mut self.other_server_browsers[target]);
        self.server_page.list_scroll = 0;
        self.server_page.player_scroll = 0;
        if !self.server_browser.internet_requested_once {
            self.request_server_refresh(ServerSource::Internet);
        }
    }

    pub(in crate::app) fn poll_server_browser_events(&mut self) {
        let mut changed = false;
        loop {
            match self.server_browser_rx.try_recv() {
                Ok(tagged) => {
                    let protocol = tagged.protocol;
                    // /serverstatus is an independent console query. Consume it
                    // without touching browser selection, details or clipboard.
                    let event = match tagged.event {
                        BrowserEvent::ConsoleServerStatus { address, result } => {
                            match result {
                                Ok(status) => {
                                    let output = server_browser::format_openjk_server_status(&status);
                                    for line in output.lines() {
                                        crate::logging::write_line(crate::logging::Level::Info, format_args!("{line}"));
                                    }
                                    self.sync_console_log();
                                    if self.overlay == OverlayMode::Console {
                                        self.publish_ui();
                                    }
                                }
                                Err(error) => self.push_console_error(format!("^1serverstatus {address}: {error}")),
                            }
                            changed = true;
                            continue;
                        }
                        event => event,
                    };
                    let completed_server_info = match &event {
                        BrowserEvent::ServerInfo(status) => {
                            Some((status.address, server_browser::format_server_status(status)))
                        }
                        _ => None,
                    };
                    self.server_browser_for_mut(protocol).handle_event(event);
                    if let Some((address, dump)) = completed_server_info {
                        // `Get server info` is an explicit fresh getstatus request.
                        // Copy the complete result and mirror the same text into
                        // the console log without routing dozens of status rows
                        // through the transient Con_DrawNotify-style overlay.
                        let _ = crate::clipboard::set_text(&dump);
                        for line in dump.lines() {
                            crate::logging::write_line(crate::logging::Level::Info, format_args!("{line}"));
                        }
                        self.sync_console_log();
                        let text = format!("Full getstatus for {address} copied to clipboard and console");
                        let browser = self.server_browser_for_mut(protocol);
                        browser.status_text = text.clone();
                        browser.source_status.insert(browser.source, text);
                    }
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.server_browser.status_text = "Server browser worker stopped".to_owned();
                    changed = true;
                    break;
                }
            }
        }

        // Keep autojoin polling active even when a different protocol tab is
        // visible. Network results are tagged, so no off-tab getinfo can
        // overwrite the currently selected game's server list.
        for protocol in BrowserProtocol::ALL {
            let Some((source, address)) = self.server_browser_for(protocol).autojoin else { continue };
            let browser = self.server_browser_for(protocol);
            let slot_open = browser.servers.get(&address).is_some_and(|server| {
                server.protocol == protocol.protocol() && server.max_clients > 0 && server.clients < server.max_clients
            });
            if slot_open {
                let browser = self.server_browser_for_mut(protocol);
                browser.autojoin = None;
                browser.autojoin_last_query = None;
                let text = format!("Slot opened on {address}; connecting\u{2026}");
                browser.source_status.insert(source, text.clone());
                browser.status_text = text;
                self.connect_browser_server_for_protocol(protocol, address);
                changed = true;
            } else {
                let due = self.server_browser_for(protocol).autojoin_last_query
                    .is_none_or(|last| last.elapsed() >= Duration::from_millis(1500));
                if due {
                    let sent = self.server_browser_tx.send(BrowserRequest {
                        protocol,
                        command: BrowserCommand::RefreshServer { source, address, quiet: true },
                    }).is_ok();
                    let browser = self.server_browser_for_mut(protocol);
                    if sent {
                        browser.autojoin_last_query = Some(Instant::now());
                        let text = format!("Autojoin: waiting for a slot on {address}\u{2026}");
                        browser.source_status.insert(source, text.clone());
                        browser.status_text = text;
                    } else {
                        browser.autojoin = None;
                        browser.autojoin_last_query = None;
                        browser.status_text = WORKER_GONE.to_owned();
                    }
                    changed = true;
                }
            }
        }
        if changed && self.native_server_browser_visible() {
            self.publish_ui();
        }
    }

    pub(in crate::app) fn request_server_refresh(&mut self, source: ServerSource) {
        let command = match source {
            ServerSource::Internet => {
                self.server_browser.internet_requested_once = true;
                BrowserCommand::RefreshInternet {
                    masters: self.server_browser.master_servers.to_vec(),
                    cache_path: self.server_browser.internet_cache_path().map(std::path::Path::to_path_buf),
                }
            }
            ServerSource::Lan => BrowserCommand::RefreshLan,
            ServerSource::Favorites | ServerSource::History => BrowserCommand::RefreshAddresses {
                source,
                addresses: self.server_browser.addresses_for_source(source),
            },
        };
        let text = if self.send_browser_command(command).is_err() {
            WORKER_GONE.to_owned()
        } else {
            self.server_browser.refreshing.insert(source);
            format!("Refreshing {}\u{2026}", source.label())
        };
        self.server_browser.source_status.insert(source, text.clone());
        self.server_browser.status_text = text;
    }

    fn ensure_server_browser_started(&mut self) {
        if !self.server_browser.internet_requested_once {
            self.request_server_refresh(ServerSource::Internet);
        }
    }

    fn select_browser_server(&mut self, address: SocketAddr) {
        if self.server_browser.selected == Some(address) {
            return;
        }
        self.server_browser.selected = Some(address);
        self.server_browser.details = self.server_browser.status_cache.get(&address).cloned();
        self.server_page.player_scroll = 0;
        let _ = self.send_browser_command(BrowserCommand::QueryStatus(address));
    }

    // Avoid trusting a placeholder or a non-JKA server result as a map hint.
    // A cached entry can be stale, so the caller must still verify it with the
    // actual server's infoResponse and gamestate.
    pub(in crate::app) fn browser_map_hint(&self, address: SocketAddr) -> Option<(String, String)> {
        self.server_browser_for(BrowserProtocol::Jka)
            .servers
            .get(&address)
            .filter(|server| server.protocol == 26 && !server.map.trim().is_empty())
            .map(|server| (server.map.clone(), server.game.clone()))
    }

    fn connect_browser_server(&mut self, address: SocketAddr) {
        if self.server_browser.autojoin.is_some_and(|(_, target)| target == address) {
            self.server_browser.autojoin = None;
            self.server_browser.autojoin_last_query = None;
        }
        self.connect_browser_server_for_protocol(self.server_browser.protocol, address);
    }

    fn connect_browser_server_for_protocol(&mut self, protocol: BrowserProtocol, address: SocketAddr) {
        let target = match protocol {
            BrowserProtocol::Jka => address.to_string(),
            BrowserProtocol::Jk2_102 => format!("jk2://1.02/{address}"),
            BrowserProtocol::Jk2_104 => format!("jk2://1.04/{address}"),
        };
        if self.server_browser_for(protocol).servers.get(&address).is_some_and(|server| server.need_password)
            && self.network.password.is_empty()
            && !crate::credential_store::server_password(address).is_ok_and(|password| password.is_some())
        {
            // Retain the JK2 version in the pending password dialog.
            self.show_server_password_prompt(target, Some("This server requires a password.".to_owned()));
            return;
        }
        match protocol {
            BrowserProtocol::Jka => {
                let hint = self.browser_map_hint(address);
                self.connect_to_server_with_hint(&target, hint.as_ref().map(|(map, game)| (map.as_str(), game.as_str())));
            }
            BrowserProtocol::Jk2_102 => self.connect_to_jk2_server("1.02", &address.to_string()),
            BrowserProtocol::Jk2_104 => self.connect_to_jk2_server("1.04", &address.to_string()),
        }
    }

    fn connect_direct(&mut self) {
        let target = self.server_browser.direct_connect.trim().to_owned();
        if target.is_empty() {
            return;
        }
        self.server_page.focus = None;
        match self.server_browser.protocol {
            BrowserProtocol::Jka => self.connect_to_server(&target),
            BrowserProtocol::Jk2_102 => self.connect_to_jk2_server("1.02", &target),
            BrowserProtocol::Jk2_104 => self.connect_to_jk2_server("1.04", &target),
        }
    }

    // ----------------------------------------------------- list and filters --

    /// Servers that pass every filter except the ones needing getstatus
    /// player rows (hide empty, find players).
    fn server_candidates(&self) -> Vec<ServerEntry> {
        let b = &self.server_browser;
        let search = b.search.trim().to_ascii_lowercase();
        let map = b.map_filter.trim().to_ascii_lowercase();
        let mods = server_browser::ModFilters::parse(&b.mod_filter);
        b.servers_for_current_source().into_iter().filter(|server| {
            // Apply Hide Empty only AFTER status queries have been scheduled.
            // Otherwise getinfo's unreliable bot count can hide a server
            // before we have ever checked its actual getstatus player pings.
            if b.hide_full && server.max_clients > 0 && server.clients >= server.max_clients {
                return false;
            }
            if b.max_ping > 0 && server.ping_ms > b.max_ping {
                return false;
            }
            if !mods.matches(&server.game) || !b.matches_gametype(server.gametype) {
                return false;
            }
            if !map.is_empty() && !server.map.to_ascii_lowercase().contains(&map) {
                return false;
            }
            let visited = b.history_last_visited(server.address).is_some();
            if (b.visit_filter == 1 && !visited) || (b.visit_filter == 2 && visited) {
                return false;
            }
            search.is_empty()
                || crate::logging::strip_jka_colors(&server.hostname).to_ascii_lowercase().contains(&search)
                || server.address.to_string().contains(&search)
        }).collect()
    }

    fn player_terms(&self) -> Vec<String> {
        self.server_browser.player_search.split(',').map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty()).collect()
    }

    /// The table, filtered and sorted.
    fn server_rows(&self) -> Vec<ServerEntry> {
        let b = &self.server_browser;
        let mut servers = self.server_candidates();
        // Final count-based filtering must use the getstatus breakdown when
        // available.
        if b.hide_empty {
            servers.retain(|server| b.visible_client_count(server) > 0);
        }
        let terms = self.player_terms();
        if !terms.is_empty() {
            servers.retain(|server| {
                // Keep rows until the first status batch has answered; the batch
                // caches an empty result for non-responders.
                let Some(status) = b.status_cache.get(&server.address) else { return true };
                status.players.iter().any(|player| {
                    if (b.hide_bots && player.ping == 0) || (b.hide_connecting && player.ping == 999) {
                        return false;
                    }
                    let name = crate::logging::strip_jka_colors(&player.name).to_ascii_lowercase();
                    terms.iter().any(|term| if b.player_exact_match { name == *term } else { name.contains(term) })
                })
            });
        }
        servers.sort_by(|a, c| {
            if b.sort == BrowserSort::LastVisited {
                // Unvisited entries stay after visited ones in both directions.
                return match (b.history_last_visited(a.address), b.history_last_visited(c.address)) {
                    (Some(x), Some(y)) => if b.sort_ascending { x.cmp(&y) } else { y.cmp(&x) },
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => a.address.cmp(&c.address),
                };
            }
            let order = match b.sort {
                BrowserSort::Ping => {
                    let ping = |s: &ServerEntry| if s.ping_ms == 0 { u32::MAX } else { s.ping_ms };
                    ping(a).cmp(&ping(c))
                }
                BrowserSort::Players => b.visible_client_count(a).cmp(&b.visible_client_count(c)),
                BrowserSort::Name => crate::logging::strip_jka_colors(&a.hostname).to_ascii_lowercase()
                    .cmp(&crate::logging::strip_jka_colors(&c.hostname).to_ascii_lowercase()),
                BrowserSort::Map => a.map.to_ascii_lowercase().cmp(&c.map.to_ascii_lowercase()),
                BrowserSort::Gametype => a.gametype.cmp(&c.gametype),
                BrowserSort::Mod => a.game.to_ascii_lowercase().cmp(&c.game.to_ascii_lowercase()),
                BrowserSort::LastVisited => unreachable!(),
            };
            if b.sort_ascending { order } else { order.reverse() }
        });
        servers
    }

    fn column_filtered(&self, column: usize) -> bool {
        let b = &self.server_browser;
        match SORTS[column] {
            BrowserSort::Name => !b.search.trim().is_empty(),
            BrowserSort::Map => !b.map_filter.trim().is_empty(),
            BrowserSort::Mod => !b.mod_filter.trim().is_empty(),
            BrowserSort::Gametype => b.gametype_filter != 0,
            BrowserSort::Players => b.hide_empty || b.hide_full || b.hide_bots || b.hide_connecting
                || !b.player_search.trim().is_empty(),
            BrowserSort::Ping => b.max_ping != 0,
            BrowserSort::LastVisited => b.visit_filter != 0,
        }
    }

    /// Per frame while the page is up: start discovery and keep getstatus
    /// rows fresh for the player-based filters (EternalJK's 0 = bot,
    /// 999 = connecting), which need per-player pings.
    pub(in crate::app) fn tick_server_browser(&mut self) {
        if !self.native_server_browser_visible() {
            self.server_page.focus = None;
            self.server_page.popup = None;
            return;
        }
        self.ensure_server_browser_started();
        let terms = self.player_terms();
        let b = &self.server_browser;
        if terms.is_empty() && !b.hide_bots && !b.hide_connecting {
            return;
        }
        let candidates: Vec<SocketAddr> = self.server_candidates().iter()
            .filter(|server| server.clients > 0).map(|server| server.address).collect();
        let b = &self.server_browser;
        let missing = candidates.iter().any(|address| !b.status_cache.contains_key(address));
        // Player-name search is more time-sensitive than the optional bot or
        // connecting count refresh; avoid needless UDP traffic for big lists.
        let interval = if terms.is_empty() { 20 } else { 4 };
        let due = (missing || b.player_search_last_query.is_none_or(|last| last.elapsed() >= Duration::from_secs(interval)))
            && b.status_pending.is_empty();
        if !due || candidates.is_empty() || b.refreshing.contains(&b.source) {
            return;
        }
        if self.send_browser_command(BrowserCommand::QueryStatusBatch(candidates.clone())).is_ok() {
            self.server_browser.status_pending.extend(candidates);
            self.server_browser.player_search_last_query = Some(Instant::now());
        } else {
            self.server_browser.status_text = WORKER_GONE.to_owned();
        }
    }

    // ------------------------------------------------------------ view model --

    /// The Servers page is up (main menu or in-game menu).
    pub(in crate::app) fn native_server_browser_visible(&self) -> bool {
        self.egui_display_overlay() == OverlayMode::Game
            && if self.front_end {
                self.frontend_page == FrontendPage::ServerBrowser
            } else {
                self.menu_selected == super::egui_menu::TOP_SERVERS && self.native_menu_bar_visible()
            }
            && self.video_confirmation.is_none()
            && self.loading.is_none()
            && !self.video.skip_ui
            && self.window.is_some()
    }

    fn server_field(&self, focus: Focus, text: &str) -> FieldView {
        match self.server_page.focus {
            Some((f, edit)) if f == focus => edit.view(text),
            _ => FieldView { text: text.to_owned(), ..Default::default() },
        }
    }

    /// Buttons of the inspector for `server`.
    fn server_detail_actions(&self, server: &ServerEntry) -> Vec<(&'static str, bool, ServerAction)> {
        let b = &self.server_browser;
        let mut actions = vec![("Connect", true, ServerAction::Connect)];
        if server.max_clients > 0 && server.clients >= server.max_clients {
            let waiting = b.autojoin.is_some_and(|(_, address)| address == server.address);
            actions.push((if waiting { "Cancel autojoin" } else { "Autojoin" }, false, ServerAction::Autojoin));
        }
        let favorite = b.is_favorite(server.address);
        actions.push((if favorite { "Remove favorite" } else { "Add favorite" }, false, ServerAction::Favorite));
        actions
    }

    fn selected_server_entry(&self) -> Option<ServerEntry> {
        let address = self.server_browser.selected?;
        Some(self.server_browser.servers.get(&address).cloned().unwrap_or_else(|| {
            let mut entry = ServerEntry::placeholder(address);
            entry.protocol = self.server_browser.protocol.protocol();
            entry
        }))
    }

    fn server_detail_view(&self) -> Option<DetailView> {
        let server = self.selected_server_entry()?;
        let b = &self.server_browser;
        let address = server.address;
        let hostname = if server.hostname.is_empty() { address.to_string() } else { server.hostname.clone() };
        let (_, humans, bots, connecting) = b.player_breakdown(&server);
        let mut composition = Vec::new();
        if b.hide_bots && bots > 0 {
            composition.push(format!("{bots} bots hidden"));
        } else if bots > 0 {
            composition.push(format!("{humans} humans + {bots} bots"));
        }
        if b.hide_connecting && connecting > 0 {
            composition.push(format!("{connecting} connecting hidden"));
        }
        let composition: String = composition.iter().map(|part| format!("  \u{b7}  {part}")).collect();
        let mut lines = vec![
            format!("Map: {}", if server.map.is_empty() { "-" } else { &server.map }),
            format!("Mode: {}", server.gametype_label()),
            format!("Players: {}/{}{composition}  \u{b7}  Ping: {} ms", b.visible_client_count(&server),
                server.max_clients, server.ping_ms),
            format!("Game: {}  \u{b7}  Protocol: {}", if server.game.is_empty() { "base" } else { &server.game },
                server.protocol),
        ];
        if let Some(visited) = b.history_last_visited(address) {
            lines.push(format!("Last visited: {}", crate::chat_log::format_local_datetime_minute(visited)));
        }
        let status = b.details.as_ref().filter(|status| status.address == address);
        let version = status.and_then(|status| status.fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("version")))
            .map(|(_, version)| format!("Server: {version}"));
        let players: Vec<[String; 3]> = status.map(|status| status.players.iter()
            .filter(|player| (!b.hide_bots || player.ping != 0) && (!b.hide_connecting || player.ping != 999))
            .map(|player| [format!("{} ms", player.ping), player.score.to_string(), player.name.clone()])
            .collect()).unwrap_or_default();
        let player_note = match status {
            None => "Querying status\u{2026}",
            Some(status) if !status.players.is_empty() && (b.hide_bots || b.hide_connecting) => {
                "No player rows remain after the active player filters."
            }
            Some(_) => "No player rows returned.",
        }.to_owned();
        Some(DetailView {
            hostname,
            address: address.to_string(),
            lines,
            password: server.need_password.then(|| self.server_field(Focus::Password, &self.network.password)),
            buttons: self.server_detail_actions(&server).into_iter().map(|(label, primary, _)| (label.to_owned(), primary))
                .collect(),
            version,
            players,
            player_note,
            player_scroll: self.server_page.player_scroll,
        })
    }

    /// Items of the open popup and what each one does.
    fn server_popup(&self) -> Option<(PopupView, Vec<PopupAction>)> {
        let (popup, anchor) = self.server_page.popup?;
        let b = &self.server_browser;
        let mut items = Vec::new();
        let mut actions = Vec::new();
        let mut push = |item: PopupItem, action: PopupAction| {
            items.push(item);
            actions.push(action);
        };
        let heading = |text: &str| PopupItem::Heading(text.to_owned());
        let field = |focus: Focus, text: &str, hint: &str| PopupItem::Field {
            field: self.server_field(focus, text), hint: hint.to_owned(),
        };
        let check = |label: &str, on: bool| PopupItem::Check { label: label.to_owned(), on };
        let choice = |label: &str, selected: bool| PopupItem::Choice { label: label.to_owned(), selected };
        let button = |label: &str| PopupItem::Button(label.to_owned());
        let width = match popup {
            Popup::Filter(column) => {
                push(heading(&format!("{} FILTER", SORTS[column].label())), PopupAction::None);
                match SORTS[column] {
                    BrowserSort::Name => {
                        push(field(Focus::Name, &b.search, "Server name or address"), PopupAction::Field(Focus::Name));
                        push(button("Clear name filter"), PopupAction::Clear(Focus::Name));
                    }
                    BrowserSort::Map => {
                        push(field(Focus::Map, &b.map_filter, "Map name contains\u{2026}"), PopupAction::Field(Focus::Map));
                        push(button("Clear map filter"), PopupAction::Clear(Focus::Map));
                    }
                    BrowserSort::Mod => {
                        push(PopupItem::Note("Comma-separated mod directories; prefix - to exclude.".to_owned()),
                            PopupAction::None);
                        push(field(Focus::Mod, &b.mod_filter, server_browser::DEFAULT_MOD_FILTER),
                            PopupAction::Field(Focus::Mod));
                        if !b.mod_filter.trim().is_empty() {
                            push(PopupItem::Note(mod_preview(&b.mod_filter)), PopupAction::None);
                        }
                        push(button("Reset default"), PopupAction::ModDefault);
                        push(button("Clear"), PopupAction::Clear(Focus::Mod));
                    }
                    BrowserSort::Gametype => {
                        push(choice("All gametypes", b.gametype_filter == 0), PopupAction::AllGametypes);
                        for &(gametype, label) in b.gametype_options() {
                            let bit = server_browser::gametype_filter_bit(gametype);
                            push(check(label, b.gametype_filter & bit != 0), PopupAction::Gametype(bit));
                        }
                    }
                    BrowserSort::Players => {
                        push(check("Hide bots (0 ping)", b.hide_bots), PopupAction::Toggle(Flag::HideBots));
                        push(check("Hide connecting (999 ping)", b.hide_connecting), PopupAction::Toggle(Flag::HideConnecting));
                        push(check("Hide empty servers", b.hide_empty), PopupAction::Toggle(Flag::HideEmpty));
                        push(check("Hide full servers", b.hide_full), PopupAction::Toggle(Flag::HideFull));
                        push(heading("FIND PLAYERS"), PopupAction::None);
                        push(field(Focus::Players, &b.player_search, "Player names, comma-separated"),
                            PopupAction::Field(Focus::Players));
                        push(check("Exact player name", b.player_exact_match), PopupAction::Toggle(Flag::ExactPlayer));
                        push(button("Reset player defaults"), PopupAction::PlayerDefaults);
                    }
                    BrowserSort::Ping => {
                        let text = match self.server_page.focus {
                            Some((Focus::MaxPing, _)) => self.server_page.ping_text.clone(),
                            _ => b.max_ping.to_string(),
                        };
                        push(field(Focus::MaxPing, &text, "0"), PopupAction::Field(Focus::MaxPing));
                        push(PopupItem::Note("Maximum ping in ms. 0 = no ping limit.".to_owned()), PopupAction::None);
                    }
                    BrowserSort::LastVisited => {
                        for (value, label) in [(0, "All servers"), (1, "Visited only"), (2, "Never visited")] {
                            push(choice(label, b.visit_filter == value), PopupAction::Visit(value));
                        }
                    }
                }
                match SORTS[column] {
                    BrowserSort::Mod => 380.0,
                    BrowserSort::Players => 330.0,
                    _ => 260.0,
                }
            }
            Popup::Masters => {
                push(heading("MASTER SERVERS"), PopupAction::None);
                push(button("Restore defaults"), PopupAction::MasterDefaults);
                let jka = b.protocol == BrowserProtocol::Jka;
                let tags = if jka { ["RAVEN", "JKHUB", "OUNED", "CUSTOM", "CUSTOM"] }
                    else { ["JKHUB", "JK2MV", "OUNED", "CUSTOM", "CUSTOM"] };
                for slot in 0..server_browser::MAX_MASTER_SLOTS {
                    let hint = if slot < 3 { b.protocol.default_masters()[slot] } else { "master.example.org[:port]" };
                    push(PopupItem::Master {
                        on: !b.master_servers[slot].trim().is_empty(),
                        label: format!("{}{}", if jka { "sv_master" } else { "jk2_master" }, slot + 1),
                        field: self.server_field(Focus::Master(slot), &b.master_drafts[slot]),
                        hint: hint.to_owned(),
                        tag: tags[slot].to_owned(),
                    }, PopupAction::Master(slot));
                }
                push(PopupItem::Note("Enter or click away applies an edited address.".to_owned()), PopupAction::None);
                580.0
            }
            Popup::Context(address) => {
                let server = b.servers.get(&address);
                let name = server.map_or_else(|| address.to_string(), |s| crate::logging::strip_jka_colors(&s.hostname).to_string());
                push(heading(&name), PopupAction::None);
                let full = server.is_some_and(|s| s.max_clients > 0 && s.clients >= s.max_clients);
                let mut buttons = vec![("Connect", ServerAction::Connect)];
                if full {
                    let waiting = b.autojoin.is_some_and(|(_, target)| target == address);
                    buttons.push((if waiting { "Cancel autojoin" } else { "Autojoin when a slot opens" }, ServerAction::Autojoin));
                }
                buttons.push((if b.is_favorite(address) { "Remove favorite" } else { "Add favorite" }, ServerAction::Favorite));
                buttons.extend([("Refresh this server", ServerAction::Refresh), ("Get server info", ServerAction::Info),
                    ("Copy IP", ServerAction::CopyIp), ("Copy address", ServerAction::CopyAddress)]);
                for (label, action) in buttons {
                    push(button(label), PopupAction::Server(address, action));
                }
                240.0
            }
        };
        Some((PopupView { anchor, width, items }, actions))
    }

    pub(in crate::app) fn server_browser_snapshot(&self) -> Option<ServerBrowserView> {
        if !self.native_server_browser_visible() {
            return None;
        }
        let (top, bottom) = self.menu_chrome_insets()?;
        let size = self.window.as_ref()?.inner_size();
        let b = &self.server_browser;
        let servers = self.server_rows();
        let skeleton = ServerBrowserView { top, bottom, frontend: self.front_end, ..Default::default() };
        let visible = page::layout(&skeleton, size.width, size.height).visible;
        let first = self.server_page.list_scroll.min(servers.len().saturating_sub(visible));
        let rows = servers.iter().skip(first).take(visible).map(|server| {
            let name = if server.hostname.is_empty() { server.address.to_string() } else { server.hostname.clone() };
            let visited = b.history_last_visited(server.address)
                .map_or_else(|| "-".to_owned(), crate::chat_log::format_local_date);
            ServerRowView {
                name,
                locked: server.need_password,
                favorite: b.is_favorite(server.address),
                map: if server.map.is_empty() { "-".to_owned() } else { server.map.clone() },
                mod_name: if server.game.trim().is_empty() { "base".to_owned() } else { server.game.clone() },
                mode: server.gametype_label().to_owned(),
                players: format!("{}/{}", b.visible_client_count(server), server.max_clients),
                full: server.max_clients > 0 && server.clients >= server.max_clients,
                ping: if server.ping_ms == 0 { "-".to_owned() } else { server.ping_ms.to_string() },
                ping_tone: match server.ping_ms {
                    0 => PingTone::None,
                    1..=79 => PingTone::Good,
                    80..=149 => PingTone::Fair,
                    150..=249 => PingTone::Slow,
                    _ => PingTone::Bad,
                },
                visited,
                selected: b.selected == Some(server.address),
                autojoin: b.autojoin.is_some_and(|(_, address)| address == server.address),
            }
        }).collect();
        let enabled = b.master_servers.iter().filter(|master| !master.trim().is_empty()).count();
        Some(ServerBrowserView {
            top,
            bottom,
            frontend: self.front_end,
            pointer: [self.cursor_position.0 as f32, self.cursor_position.1 as f32],
            protocol: BrowserProtocol::ALL.iter().position(|p| *p == b.protocol).unwrap_or(0),
            source: SOURCES.iter().position(|s| *s == b.source).unwrap_or(0),
            masters: format!("Master servers ({enabled}/{})", server_browser::MAX_MASTER_SLOTS),
            refreshing: b.refreshing.contains(&b.source),
            heading: b.source.label().to_owned(),
            status: format!("{} visible  \u{b7}  {}", servers.len(), b.status_text),
            sort: SORTS.iter().position(|s| *s == b.sort).unwrap_or(0),
            ascending: b.sort_ascending,
            filtered: std::array::from_fn(|k| self.column_filtered(k)),
            rows,
            first,
            total: servers.len(),
            direct: self.server_field(Focus::Direct, &b.direct_connect),
            detail: self.server_detail_view(),
            popup: self.server_popup().map(|(view, _)| view),
            footer: "Double-click a server to connect  \u{b7}  Right-click for more  \u{b7}  ESC returns to the game."
                .to_owned(),
        })
    }

    // --------------------------------------------------------------- actions --

    /// Remember the filters (`cl_serverFilters`) when they changed.
    fn server_filters_changed(&mut self, before: &str) {
        if self.server_browser.filters_string() != before {
            self.server_page.list_scroll = 0;
            self.mark_config_dirty();
        }
    }

    fn apply_master_changes(&mut self, changes: Vec<(usize, String)>) {
        if self.server_browser.protocol == BrowserProtocol::Jka {
            for (slot, value) in changes {
                if let Err(error) = self.set_console_cvar(&format!("sv_master{}", slot + 1), &value) {
                    self.server_browser.status_text = error;
                }
            }
        } else if !changes.is_empty() {
            if let Err(error) = self.server_browser.set_jk2_masters(&changes) {
                self.server_browser.status_text = error;
            }
        }
    }

    /// Leave the focused field; an edited enabled master address applies.
    fn server_blur(&mut self) {
        if let Some((Focus::Master(slot), _)) = self.server_page.focus.take() {
            let b = &self.server_browser;
            let draft = b.master_drafts[slot].trim().to_owned();
            if !b.master_servers[slot].trim().is_empty() && b.master_servers[slot] != draft {
                self.apply_master_changes(vec![(slot, draft)]);
            }
        }
    }

    fn server_focus(&mut self, focus: Focus) {
        if self.server_page.focus.is_some_and(|(f, _)| f == focus) {
            return;
        }
        self.server_blur();
        if focus == Focus::MaxPing {
            self.server_page.ping_text = self.server_browser.max_ping.to_string();
        }
        let text = self.server_field_text(focus);
        self.server_page.focus = Some((focus, FieldEdit::at_end(&text)));
    }

    fn server_field_text(&self, focus: Focus) -> String {
        let b = &self.server_browser;
        match focus {
            Focus::Direct => b.direct_connect.clone(),
            Focus::Password => self.network.password.clone(),
            Focus::Name => b.search.clone(),
            Focus::Map => b.map_filter.clone(),
            Focus::Mod => b.mod_filter.clone(),
            Focus::Players => b.player_search.clone(),
            Focus::MaxPing => self.server_page.ping_text.clone(),
            Focus::Master(slot) => b.master_drafts[slot].clone(),
        }
    }

    fn server_field_mut(&mut self, focus: Focus) -> &mut String {
        match focus {
            Focus::Direct => &mut self.server_browser.direct_connect,
            Focus::Password => &mut self.network.password,
            Focus::Name => &mut self.server_browser.search,
            Focus::Map => &mut self.server_browser.map_filter,
            Focus::Mod => &mut self.server_browser.mod_filter,
            Focus::Players => &mut self.server_browser.player_search,
            Focus::MaxPing => &mut self.server_page.ping_text,
            Focus::Master(slot) => &mut self.server_browser.master_drafts[slot],
        }
    }

    /// A field's text changed through typing or clearing.
    fn server_field_edited(&mut self, focus: Focus) {
        match focus {
            Focus::Players => self.server_browser.player_search_last_query = None,
            Focus::MaxPing => {
                let digits: String = self.server_page.ping_text.chars().filter(char::is_ascii_digit).take(3).collect();
                self.server_page.ping_text = digits;
                self.server_browser.max_ping = self.server_page.ping_text.parse::<u32>().unwrap_or(0).min(999);
            }
            _ => {}
        }
    }

    fn server_action(&mut self, address: SocketAddr, action: ServerAction) {
        self.server_page.popup = None;
        let b = &mut self.server_browser;
        match action {
            ServerAction::Connect => self.connect_browser_server(address),
            ServerAction::Autojoin => {
                if b.autojoin.is_some_and(|(_, target)| target == address) {
                    b.autojoin = None;
                    b.status_text = "Autojoin cancelled".to_owned();
                } else {
                    b.autojoin = Some((b.source, address));
                    b.status_text = format!("Autojoin: waiting for a slot on {address}\u{2026}");
                }
                b.autojoin_last_query = None;
                b.source_status.insert(b.source, b.status_text.clone());
            }
            ServerAction::Favorite => {
                b.status_text = match b.toggle_favorite(address) {
                    Ok(true) => "Added favorite".to_owned(),
                    Ok(false) => "Removed favorite".to_owned(),
                    Err(error) => error,
                };
            }
            ServerAction::Refresh => {
                let source = b.source;
                self.server_browser.status_text = match self.send_browser_command(
                    BrowserCommand::RefreshServer { source, address, quiet: false })
                {
                    Ok(()) => {
                        let text = format!("Refreshing {address}\u{2026}");
                        self.server_browser.source_status.insert(source, text.clone());
                        text
                    }
                    Err(error) => error,
                };
            }
            ServerAction::Info => {
                self.server_browser.status_text = match self.send_browser_command(BrowserCommand::GetServerInfo(address)) {
                    Ok(()) => format!("Querying full getstatus from {address}\u{2026}"),
                    Err(error) => error,
                };
            }
            ServerAction::CopyIp => {
                let _ = crate::clipboard::set_text(&address.ip().to_string());
            }
            ServerAction::CopyAddress => {
                let _ = crate::clipboard::set_text(&address.to_string());
            }
        }
    }

    fn server_popup_action(&mut self, action: PopupAction, part: Part) {
        let before = self.server_browser.filters_string();
        let b = &mut self.server_browser;
        match action {
            PopupAction::None => {}
            PopupAction::Field(focus) if part == Part::Clear => {
                self.server_field_mut(focus).clear();
                self.server_field_edited(focus);
                self.server_focus(focus);
                if let Some((_, edit)) = self.server_page.focus.as_mut() {
                    *edit = FieldEdit::default();
                }
            }
            PopupAction::Field(focus) => self.server_focus(focus),
            PopupAction::Clear(focus) => {
                self.server_focus(focus);
                self.server_field_mut(focus).clear();
                self.server_field_edited(focus);
                self.server_page.focus = Some((focus, FieldEdit::default()));
            }
            PopupAction::Toggle(flag) => {
                let value = match flag {
                    Flag::HideBots => &mut b.hide_bots,
                    Flag::HideConnecting => &mut b.hide_connecting,
                    Flag::HideEmpty => &mut b.hide_empty,
                    Flag::HideFull => &mut b.hide_full,
                    Flag::ExactPlayer => &mut b.player_exact_match,
                };
                *value = !*value;
            }
            PopupAction::AllGametypes => b.gametype_filter = 0,
            PopupAction::Gametype(bit) => b.gametype_filter ^= bit,
            PopupAction::Visit(value) => b.visit_filter = value,
            PopupAction::ModDefault => {
                b.mod_filter = if b.protocol == BrowserProtocol::Jka { server_browser::DEFAULT_MOD_FILTER } else { "" }
                    .to_owned();
                self.server_page.focus = None;
            }
            PopupAction::PlayerDefaults => {
                b.hide_empty = false;
                b.hide_full = false;
                b.hide_bots = true;
                b.hide_connecting = true;
                b.player_search.clear();
                b.player_exact_match = false;
                self.server_page.focus = None;
            }
            PopupAction::Master(slot) => match part {
                Part::Check => {
                    self.server_blur();
                    let b = &mut self.server_browser;
                    let change = if b.master_servers[slot].trim().is_empty() {
                        let draft = b.master_drafts[slot].trim();
                        let restore = if draft.is_empty() { b.protocol.default_masters()[slot] } else { draft }.to_owned();
                        b.master_drafts[slot] = restore.clone();
                        restore
                    } else {
                        String::new()
                    };
                    if !(change.is_empty() && b.master_servers[slot].trim().is_empty()) {
                        self.apply_master_changes(vec![(slot, change)]);
                    }
                }
                Part::Clear => {
                    self.server_focus(Focus::Master(slot));
                    self.server_browser.master_drafts[slot].clear();
                    self.server_page.focus = Some((Focus::Master(slot), FieldEdit::default()));
                }
                Part::Main => self.server_focus(Focus::Master(slot)),
            },
            PopupAction::MasterDefaults => {
                self.server_page.focus = None;
                let defaults = b.protocol.default_masters();
                let changes = (0..server_browser::MAX_MASTER_SLOTS).map(|slot| {
                    b.master_drafts[slot] = defaults[slot].to_owned();
                    (slot, defaults[slot].to_owned())
                }).collect();
                self.apply_master_changes(changes);
            }
            PopupAction::Server(address, action) => self.server_action(address, action),
        }
        self.server_filters_changed(&before);
    }

    fn server_select_index(&mut self, index: usize) {
        let servers = self.server_rows();
        if let Some(server) = servers.get(index) {
            self.select_browser_server(server.address);
        }
    }

    fn server_hit(&mut self, hit: Hit, layout: &page::Layout) {
        let keep_focus = matches!(hit, Hit::Direct | Hit::DirectClear | Hit::Password | Hit::PasswordClear
            | Hit::Popup(..) | Hit::PopupBody);
        if !keep_focus {
            self.server_blur();
        }
        if !matches!(hit, Hit::Popup(..) | Hit::PopupBody) {
            self.server_page.popup = None;
        }
        match hit {
            Hit::Protocol(k) => self.select_server_browser_protocol(BrowserProtocol::ALL[k]),
            Hit::Source(k) => {
                let source = SOURCES[k];
                let b = &mut self.server_browser;
                b.source = source;
                b.selected = None;
                b.details = None;
                b.player_search_last_query = None;
                b.status_text = b.source_status.get(&source).cloned().unwrap_or_else(|| "Ready".to_owned());
                self.server_page.list_scroll = 0;
                if source == ServerSource::Favorites
                    || (source == ServerSource::Lan && self.server_browser.addresses_for_source(source).is_empty())
                {
                    self.request_server_refresh(source);
                }
            }
            Hit::Masters => {
                let anchor = [layout.masters[0], layout.masters[1] + layout.masters[3] + 4.0];
                self.server_page.popup = Some((Popup::Masters, anchor));
            }
            Hit::RestoreFilters => {
                let before = self.server_browser.filters_string();
                self.server_browser.apply_filters_string(server_browser::DEFAULT_SERVER_FILTERS);
                if self.server_browser.protocol != BrowserProtocol::Jka {
                    self.server_browser.mod_filter.clear();
                }
                self.server_filters_changed(&before);
            }
            Hit::Refresh => {
                if !self.server_browser.refreshing.contains(&self.server_browser.source) {
                    self.request_server_refresh(self.server_browser.source);
                }
            }
            Hit::Sort(k) => {
                let sort = SORTS[k];
                let b = &mut self.server_browser;
                if b.sort == sort {
                    b.sort_ascending = !b.sort_ascending;
                } else {
                    b.sort = sort;
                    b.sort_ascending = matches!(sort,
                        BrowserSort::Ping | BrowserSort::Name | BrowserSort::Map | BrowserSort::Gametype | BrowserSort::Mod);
                }
            }
            Hit::Filter(k) => {
                let (x, w) = layout.columns[k];
                let anchor = [layout.header[0] + x + w - 24.0, layout.header[1] + layout.header[3] + 2.0];
                self.server_page.popup = Some((Popup::Filter(k), anchor));
            }
            Hit::Row(index) => {
                let Some(address) = self.server_rows().get(index).map(|server| server.address) else { return };
                let now = Instant::now();
                let double = self.server_page.last_click
                    .is_some_and(|(last, at)| last == address && now.duration_since(at) < DOUBLE_CLICK);
                self.select_browser_server(address);
                if double {
                    self.server_page.last_click = None;
                    self.connect_browser_server(address);
                } else {
                    self.server_page.last_click = Some((address, now));
                }
            }
            Hit::Direct => self.server_focus(Focus::Direct),
            Hit::DirectClear => {
                self.server_browser.direct_connect.clear();
                self.server_page.focus = Some((Focus::Direct, FieldEdit::default()));
            }
            Hit::DirectConnect => self.connect_direct(),
            Hit::Password => self.server_focus(Focus::Password),
            Hit::PasswordClear => {
                self.network.password.clear();
                self.server_page.focus = Some((Focus::Password, FieldEdit::default()));
            }
            Hit::DetailButton(k) => {
                if let Some(server) = self.selected_server_entry() {
                    if let Some(&(_, _, action)) = self.server_detail_actions(&server).get(k) {
                        self.server_action(server.address, action);
                    }
                }
            }
            Hit::Popup(k, part) => {
                if let Some(action) = self.server_popup().and_then(|(_, actions)| actions.get(k).copied()) {
                    if !matches!(action, PopupAction::Field(_) | PopupAction::Master(_)) {
                        self.server_blur();
                    }
                    self.server_popup_action(action, part);
                }
            }
            Hit::PopupBody | Hit::List | Hit::Detail | Hit::Page => {}
        }
    }

    fn server_scroll_to(&mut self, index: usize, visible: usize) {
        let page = &mut self.server_page;
        if index < page.list_scroll {
            page.list_scroll = index;
        } else if index >= page.list_scroll + visible {
            page.list_scroll = index + 1 - visible;
        }
    }

    fn server_key(&mut self, key: &KeyEvent, visible: usize) -> bool {
        let PhysicalKey::Code(code) = key.physical_key else { return true };
        if key.state != ElementState::Pressed {
            return !matches!(code, KeyCode::Escape | KeyCode::Backquote | KeyCode::PrintScreen);
        }
        if code == KeyCode::Backquote {
            return false;
        }
        let control = self.modifiers.control_key();
        if let Some((focus, mut edit)) = self.server_page.focus {
            match code {
                KeyCode::Escape => self.server_blur(),
                KeyCode::Enter | KeyCode::NumpadEnter => match focus {
                    Focus::Direct => self.connect_direct(),
                    Focus::Password => {
                        self.server_page.focus = None;
                        if let Some(address) = self.server_browser.selected {
                            self.connect_browser_server(address);
                        }
                    }
                    _ => self.server_blur(),
                },
                KeyCode::Tab => {}
                _ => {
                    let before = self.server_browser.filters_string();
                    let text = self.server_field_mut(focus);
                    let mut result = edit.key(text, code, control);
                    if result == EditResult::Ignored && !control && !self.modifiers.alt_key() {
                        if let Some(typed) = key.text.as_ref() {
                            let text = self.server_field_mut(focus);
                            edit.insert(text, typed);
                            result = EditResult::Changed;
                        }
                    }
                    if result == EditResult::Changed {
                        self.server_field_edited(focus);
                        if focus == Focus::MaxPing {
                            edit.caret = edit.caret.min(self.server_page.ping_text.len());
                        }
                    }
                    if self.server_page.focus.is_some_and(|(f, _)| f == focus) {
                        self.server_page.focus = Some((focus, edit));
                    }
                    self.server_filters_changed(&before);
                }
            }
            return true;
        }
        match code {
            KeyCode::Escape if self.server_page.popup.is_some() => self.server_page.popup = None,
            KeyCode::Escape | KeyCode::PrintScreen => return false,
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if let Some(address) = self.server_browser.selected {
                    self.connect_browser_server(address);
                }
            }
            KeyCode::ArrowDown | KeyCode::ArrowUp | KeyCode::PageDown | KeyCode::PageUp => {
                let servers = self.server_rows();
                if servers.is_empty() {
                    return true;
                }
                let current = self.server_browser.selected
                    .and_then(|address| servers.iter().position(|server| server.address == address));
                let step = visible.max(1);
                let next = match (code, current) {
                    (_, None) => 0,
                    (KeyCode::ArrowDown, Some(k)) => k + 1,
                    (KeyCode::ArrowUp, Some(k)) => k.saturating_sub(1),
                    (KeyCode::PageDown, Some(k)) => k + step,
                    (_, Some(k)) => k.saturating_sub(step),
                }.min(servers.len() - 1);
                self.select_browser_server(servers[next].address);
                self.server_scroll_to(next, visible);
            }
            _ => {}
        }
        true
    }

    fn server_scroll_drag_to(&mut self, target: ServerScroll, drag: ScrollDrag, y: f32) {
        match target {
            ServerScroll::Servers => self.server_page.list_scroll = drag.first(y),
            ServerScroll::Players => self.server_page.player_scroll = drag.first(y),
        }
    }

    /// Native input for the Servers page. Runs after the in-game menu bar,
    /// so the bar keeps its own clicks.
    pub(in crate::app) fn native_server_browser_event(&mut self, event: &WindowEvent) -> bool {
        // The browser stays visible behind the console, but must not own input.
        if self.overlay == OverlayMode::Console
            || !self.native_server_browser_visible() || self.connection_modal_active()
        {
            self.server_page.scroll_drag = None;
            return false;
        }
        let Some(view) = self.server_browser_snapshot() else { return false };
        let size = match self.window.as_ref() {
            Some(window) => window.inner_size(),
            None => return false,
        };
        let layout = page::layout(&view, size.width, size.height);
        let point = [self.cursor_position.0 as f32, self.cursor_position.1 as f32];
        let handled = match event {
            WindowEvent::CursorMoved { position, .. } => {
                let next = (position.x, position.y);
                if let Some((target, drag)) = self.server_page.scroll_drag {
                    self.cursor_position = next;
                    self.server_scroll_drag_to(target, drag, next.1 as f32);
                    self.publish_ui();
                    return true;
                }
                if self.cursor_position != next {
                    self.cursor_position = next;
                    self.publish_ui();
                }
                return false;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if view.popup.is_some() {
                    return true;
                }
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(d) => (d.y / 40.0) as f32,
                };
                let step = (notches.abs().ceil() as usize).max(1) * 3;
                if crate::ui::flex::contains(layout.list, point) {
                    let max = view.total.saturating_sub(layout.visible);
                    let page = &mut self.server_page;
                    page.list_scroll = if notches < 0.0 { (page.list_scroll + step).min(max) }
                        else { page.list_scroll.saturating_sub(step) };
                } else if let Some(detail) = view.detail.as_ref().filter(|_| crate::ui::flex::contains(layout.detail, point)) {
                    let max = detail.players.len().saturating_sub(layout.inspector.player_visible);
                    let page = &mut self.server_page;
                    page.player_scroll = if notches < 0.0 { (page.player_scroll + step).min(max) }
                        else { page.player_scroll.saturating_sub(step) };
                } else {
                    return false;
                }
                true
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                if view.popup.is_none() {
                    let s = layout.scale;
                    let servers = Scrollbar::list(layout.rows, s, view.first, view.total, layout.visible);
                    let players = view.detail.as_ref().and_then(|detail| {
                        let i = &layout.inspector;
                        Scrollbar::list(i.players, s, detail.player_scroll, detail.players.len(), i.player_visible)
                    });
                    let grabbed = [(ServerScroll::Servers, servers), (ServerScroll::Players, players)]
                        .into_iter().find_map(|(target, bar)| bar?.grab(point, 4.0 * s).map(|drag| (target, drag)));
                    if let Some((target, drag)) = grabbed {
                        self.server_blur();
                        self.server_page.scroll_drag = Some((target, drag));
                        self.server_scroll_drag_to(target, drag, point[1]);
                        self.publish_ui();
                        return true;
                    }
                }
                match page::hit(&layout, &view, point) {
                    Some(hit) => self.server_hit(hit, &layout),
                    None if view.popup.is_some() => {
                        // A click outside an open popup only closes it.
                        self.server_blur();
                        self.server_page.popup = None;
                    }
                    None => {
                        self.server_blur();
                        return false;
                    }
                }
                true
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Right, .. } => {
                self.server_blur();
                self.server_page.popup = None;
                if let Some(Hit::Row(index)) = page::hit(&layout, &view, point) {
                    self.server_select_index(index);
                    if let Some(address) = self.server_browser.selected {
                        self.server_page.popup = Some((Popup::Context(address), point));
                    }
                }
                true
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. }
                if self.server_page.scroll_drag.take().is_some() => true,
            WindowEvent::Focused(false) | WindowEvent::Resized(_) => {
                self.server_page.scroll_drag = None;
                false
            }
            WindowEvent::MouseInput { .. } => crate::ui::flex::contains(layout.frame, point),
            WindowEvent::KeyboardInput { event: key, .. } => self.server_key(key, layout.visible),
            WindowEvent::Ime(_) => self.server_page.focus.is_some(),
            _ => return false,
        };
        if handled {
            self.publish_ui();
        }
        handled
    }
}
