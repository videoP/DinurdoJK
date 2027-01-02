//! Connection live.
use crate::app::{
    scene, App, Arc, Duration, FrontendPage, GameSession, HashSet, Instant, LiveJoinTiming,
    OverlayMode, PhysicsMapMesh, RenderCommand, SessionPhase,
};

impl App {
    pub(in crate::app) fn reset_remote_emotes(&mut self) {
        self.emote_net_rx.reset();
        self.remote_fishing.clear_casts();
        crate::emotes::network::reset();
        crate::emotes::stop_world();
    }

    pub(in crate::app) fn connect_to_server(&mut self, target: &str) {
        if let Some(rest) = target.strip_prefix("jk2://") {
            if let Some((version, address)) = rest.split_once('/') {
                self.connect_to_jk2_server(version, address);
                return;
            }
        }
        self.connect_to_server_with_hint(target, None);
    }

    pub(in crate::app) fn connect_to_jk2_server(&mut self, version: &str, target: &str) {
        self.connect_to_jk2_server_inner(version, target, true);
    }

    fn connect_to_jk2_server_inner(&mut self, version: &str, target: &str, allow_saved: bool) {
        let version = match version {
            "1.02" => jka_protocol::jk2::Version::V102,
            "1.04" => jka_protocol::jk2::Version::V104,
            _ => { self.push_console_line("^1JK2 version must be 1.02 or 1.04; 1.03 is unsupported"); return; }
        };
        let minor = if version == jka_protocol::jk2::Version::V102 { 2 } else { 4 };
        if let Some(missing) = jka_assets::pk3::missing_jk2_stock_archive(&self.base, &self.fs_roots, minor) {
            self.push_console_line(format!("^1JK2 {} requires {missing} in fs_jk2basepath/base or fs_jk2cdpath/base", version.name())); return;
        }
        self.connect_to_server_game(target, None, Some(version), allow_saved);
    }

    /// A browser refresh is an early map/mod *hint*, not a verified gamestate.
    /// Start BSP preparation as soon as the socket is open. The next getinfo or
    /// gamestate can supersede it via the normal map request generation IDs.
    pub(in crate::app) fn connect_to_server_with_hint(
        &mut self,
        target: &str,
        browser_hint: Option<(&str, &str)>,
    ) {
        self.connect_to_server_game(target, browser_hint, None, true);
    }

    /// A password-dialog retry explicitly overrides any saved Server password
    /// (which may be stale). This applies equally to direct and browser joins.
    pub(in crate::app) fn connect_to_server_with_manual_password(
        &mut self,
        target: &str,
        browser_hint: Option<(&str, &str)>,
    ) {
        if let Some(rest) = target.strip_prefix("jk2://") {
            if let Some((version, address)) = rest.split_once('/') {
                self.connect_to_jk2_server_inner(version, address, false);
                return;
            }
        }
        self.connect_to_server_game(target, browser_hint, None, false);
    }

    fn connect_to_server_game(
        &mut self,
        target: &str,
        browser_hint: Option<(&str, &str)>,
        jk2: Option<jka_protocol::jk2::Version>,
        allow_saved: bool,
    ) {
        self.leave_render_studio_for_launch();
        self.cancel_vote_map_prewarm();
        self.vote_map_candidate = None;
        if self.net.is_some() || self.game_session.is_some() {
            self.disconnect_to_main_menu();
        }
        self.clear_session_chatbox();
        self.clear_demo_console_history();
        self.select_demo_asset_game(jk2.map(|v| if v == jka_protocol::jk2::Version::V102 { 2 } else { 4 }));
        self.disconnect_notice = None;
        self.server_password_prompt = None;
        // Start before DNS/socket setup so the join metric really measures from
        // the user's connect action to the first frame that shows the map.
        self.live_join_timing = Some(LiveJoinTiming::new());
        self.missing_map_prompt = None;
        self.live_missing_map_authorized = false;
        self.live_auto_download_requested = false;
        self.live_http_base = None;
        self.live_download = None;
        self.live_join_ui = None;
        // Cvars are the source of truth, including at first connect.
        // Preserve explicitly entered/archived packed cvars; only generate
        // them when this profile has not yet authored a packed value.
        if self.network.color1_packed.is_none() {
            if let Err(error) = self.sync_packed_cosmetics_cvar() { self.push_console_error(error); }
        }
        if self.network.color2_packed.is_none() {
            if let Err(error) = self.sync_packed_body_cvar() { self.push_console_error(error); }
        }
        self.refresh_setu_cvars();
        // Resolve exactly once. A hostname can change IP between DNS lookups;
        // credential selection and the eventual UDP destination MUST agree.
        let default_port = if jk2.is_some() {
            jka_protocol::jk2::DEFAULT_PORT
        } else {
            jka_protocol::DEFAULT_PORT
        };
        let resolved = crate::net::resolve_server_with_default_port(target, default_port);
        let connection = resolved.and_then(|server| {
            let saved = if allow_saved && crate::credential_store::supported() {
                match crate::credential_store::server_password(server) {
                    Ok(password) => password,
                    Err(error) => {
                        self.push_console_line(format!("^3Saved server credential unavailable:^7 {error}"));
                        None
                    }
                }
            } else {
                None
            };
            // Select the saved credential for this exact endpoint before
            // ClientSession snapshots userinfo. Never mutate the global cvar.
            let mut settings = self.network.clone();
            if let Some(password) = saved.as_ref() {
                settings.password.clone_from(password);
            }
            let model = self.solo_client_info.model_cvar();
            let userinfo = if let Some(version) = jk2 {
                settings.jk2_userinfo_for_version(&model, version)
            } else {
                settings.userinfo(&model)
            };
            let destination = server.to_string();
            let mut net = if let Some(version) = jk2 {
                crate::net::NetClient::connect_jk2_preflight(&destination, userinfo, self.network.net_port, version)
            } else {
                crate::net::NetClient::connect_preflight(&destination, userinfo, self.network.net_port)
            }?;
            // Keep the user's hostname for UI/history even though UDP uses
            // the already-resolved numeric endpoint (the vault identity).
            net.server_name = if jk2.is_some()
                && !target.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok())
            {
                format!("{target}:{default_port}")
            } else {
                target.to_owned()
            };
            Ok((net, saved))
        });
        match connection {
            Ok((net, saved)) => {
                // NET_OpenIP parity: if the requested port was occupied and we
                // scanned upward, expose the actual bound port through net_port.
                self.network.net_port = net.local_port();
                let resolved_server = net.session().server();
                if saved.is_some() {
                    self.push_console_line(format!("^2Saved server password applied:^7 {resolved_server}"));
                }
                self.connection_saved_password = saved;
                self.push_console_line(format!("^7{target} resolved to {}", resolved_server));
                self.console_status = format!("CONNECTING TO {}...", target.to_ascii_uppercase());
                self.reconnect_target = Some(jk2.map_or_else(|| target.to_owned(), |v| format!("jk2://{}/{target}", v.name())));
                if jk2.is_some() {
                    self.push_console_line("^3JK2: joining as spectator; use /team free (or a team) to play. Native MVSDK prediction; server owns combat results.");
                }
                self.live_input = crate::net::LiveInput::default();
                self.live_input.set_jk2(jk2.is_some());
                self.jk2_forcepowers = None;
                self.reset_remote_emotes();
                self.predictor.reset();
                self.pending_frontend_map_launch = false;
                self.pending_live_server_commands.clear();

                // Select the expected VFS before either the CGame worker or
                // BSP worker starts. The browser's own entry wins for a browser
                // join (its map hint came from the same getinfo); otherwise use
                // what this server reported earlier this run. A later
                // authoritative fs_game change invalidates both speculative
                // requests and their prepared-asset caches.
                let hinted_map = match browser_hint {
                    Some((map, game)) => match self.set_session_fs_game(game.as_bytes(), "browser cache") {
                        Ok(_) => Some(map.to_owned()),
                        Err(error) => {
                            devprintln!(1, "[JOIN] ignoring invalid browser fs_game hint: {error}");
                            None
                        }
                    },
                    None if jk2.is_none() => {
                        self.apply_fs_game_hint(resolved_server);
                        None
                    }
                    None => None,
                };
                self.net = Some(net);
                crate::renderer::set_world_visibility_debug_allowed(self.world_visibility_debug_allowed());
                self.publish_snapshot();
                self.start_live_cgame_prep();
                if let Some(map_name) = hinted_map {
                    let source = scene::MapSource::Bsp(map_name.clone());
                    match scene::verify_map_source_exists(
                        &self.base,
                        self.game.as_deref(),
                        &source,
                    ) {
                        Ok(()) => {
                            if let Some(timing) = self.live_join_timing.as_mut() {
                                timing.prefetched_map = Some(map_name.clone());
                            }
                            devprintln!(1, "[JOIN] browser hint: immediately prefetching {map_name}");
                            self.prefetch_live_map(source);
                        }
                        Err(error) => {
                            // An old/incorrect browser entry must not show the
                            // missing-map prompt. Wait for fresh server info.
                            devprintln!(1, "[JOIN] browser map hint unavailable: {error}");
                        }
                    }
                }
                self.begin_chat_log_for_current_connection();
                self.publish_ui();
            }
            Err(error) => {
                self.connection_saved_password = None;
                self.select_demo_asset_game(None);
                self.live_join_timing = None;
                self.console_status = error.clone();
                self.push_console_line(format!("^1{error}"));
            }
        }
    }

    /// OpenJK CL_ServerStatus_f. Reuse the browser's getstatus worker/decoder,
    /// but print its result only to the console (never to the browser or clipboard).
    pub(in crate::app) fn query_console_server_status(&mut self, address: Option<&str>) {
        let target = match address {
            Some(text) => match crate::net::resolve_server(text) {
                Ok(address) => address,
                Err(error) => {
                    self.push_console_error(format!("^1{error}"));
                    return;
                }
            },
            None => {
                let Some(net) = self.net.as_ref().filter(|net| {
                    net.state() == jka_protocol::session::ConnectionState::Active
                }) else {
                    self.push_console_line("Not connected to a server.");
                    self.push_console_line("Usage: serverstatus [server]");
                    return;
                };
                net.session().server()
            }
        };
        // The response has the same OOB format for JKA and JK2. Preserve
        // the current game's protocol tag without changing the selected tab.
        let protocol = match self.net.as_ref().and_then(|net| net.session().jk2_version()) {
            Some(jka_protocol::jk2::Version::V102) => crate::server_browser::BrowserProtocol::Jk2_102,
            Some(jka_protocol::jk2::Version::V104) => crate::server_browser::BrowserProtocol::Jk2_104,
            None if self.net.is_some() => crate::server_browser::BrowserProtocol::Jka,
            None => self.server_browser.protocol,
        };
        if self.server_browser_tx.send(crate::server_browser::BrowserRequest {
            protocol,
            command: crate::server_browser::BrowserCommand::ConsoleServerStatus(target),
        }).is_err() {
            self.push_console_error("^1Server status worker is unavailable");
        }
    }

    /// CL_Rcon_f: send the rest of the console line to the connected server, or
    /// to `rconAddress` while not connected.
    pub(in crate::app) fn send_rcon(&mut self, command: &str) {
        if self.network.rcon_password.is_empty() {
            self.push_console_line("You must set 'rconpassword' before issuing an rcon command.");
            return;
        }
        let target = if self.live_connected() {
            self.net.as_ref().map(|net| net.session().server())
        } else if self.network.rcon_address.is_empty() {
            self.push_console_line(
                "You must either be connected,\nor set the 'rconAddress' cvar\nto issue rcon commands",
            );
            return;
        } else {
            match crate::net::resolve_server(&self.network.rcon_address) {
                Ok(address) => Some(address),
                Err(error) => {
                    self.push_console_line(format!("^1{error}"));
                    return;
                }
            }
        };
        let Some(target) = target else { return };
        if self
            .rcon
            .as_ref()
            .is_none_or(|channel| channel.target() != target)
        {
            match crate::net::RconChannel::open(target) {
                Ok(channel) => self.rcon = Some(channel),
                Err(error) => {
                    self.push_console_line(format!("^1{error}"));
                    return;
                }
            }
        }
        if let Some(Err(error)) = self
            .rcon
            .as_ref()
            .map(|channel| channel.send(&self.network.rcon_password, command))
        {
            self.push_console_line(format!("^1{error}"));
        }
    }

    /// Prints the `print` replies to an earlier `rcon`.
    pub(in crate::app) fn poll_rcon(&mut self) {
        let Some(replies) = self.rcon.as_ref().map(crate::net::RconChannel::poll) else {
            return;
        };
        for reply in replies {
            let text = self.translate_server_text(&reply);
            for line in text.lines().filter(|line| !line.is_empty()) {
                self.push_console_line(line.to_owned());
            }
        }
    }

    /// Per-frame network work: CL_PacketEvent for every queued datagram,
    /// CL_SetCGameTime, CL_CreateNewCommands and CL_SendCmd.
    pub(in crate::app) fn tick_network(&mut self, _frame: Duration) {
        use jka_protocol::session::ConnectionState;

        self.poll_rcon();
        self.poll_live_download();
        let events = {
            let Some(net) = self.net.as_mut() else { return };
            net.pump()
        };
        self.poll_live_cgame_prep();
        self.observe_live_map_vote();
        let mut sub_bsps_changed = false;
        for event in events {
            if let jka_protocol::session::SessionEvent::ServerCommand(command) = &event {
                sub_bsps_changed |= scene::sub_bsp_configstring_command(&command.text);
            }
            self.handle_session_event(event);
            if self.net.is_none() {
                return;
            }
        }
        if sub_bsps_changed {
            self.refresh_live_sub_bsps();
        }
        self.poll_live_cgame_prep();
        if self.pending_live_gamestate && self.live_cgame_prep_rx.is_none() {
            self.pending_live_gamestate = false;
            self.start_live_gamestate();
            if self.net.is_none() {
                return;
            }
        }
        if self.game_session.as_ref().is_some_and(|session| {
            session.live && session.phase == SessionPhase::WaitingForSnapshot
        }) {
            self.begin_live_session();
        }
        // Do not passively issue `score` while dead, at intermission, or with
        // the companion open. The server shares reliable-command flood limits
        // between `score` and `say` on many setups; TaystJK only requests
        // scores on an explicit +scores press. The server also pushes scores
        // for intermission, so no periodic poll is required here.
        let Some(net) = self.net.as_mut() else { return };
        let realtime = net.realtime();
        // Negative cl_timeNudge pushes cgame time ahead of the server to hide
        // latency for prediction; a spectator/follower has nothing to predict, so
        // only positive (delay) nudges apply there.
        let mut time_nudge = self.network.time_nudge;
        if time_nudge < 0 {
            const PMF_FOLLOW: i32 = 4096;
            const PERS_TEAM: usize = 3;
            const TEAM_SPECTATOR: i32 = 3;
            let spectating = self.current_player_state().is_some_and(|ps| {
                ps.persistant[PERS_TEAM] == TEAM_SPECTATOR || ps.field_i32("pm_flags").unwrap_or(0) & PMF_FOLLOW != 0
            });
            if spectating {
                time_nudge = 0;
            }
        }
        let Some(net) = self.net.as_mut() else { return };
        net.session_mut().set_cgame_time(realtime, time_nudge);
        let state = net.state();
        if state >= ConnectionState::Primed {
            // Subframe CL_MouseMove already advanced cl.viewangles on each raw
            // mouse event. Client-frame work only packages the current angles.
            let playing = matches!(self.overlay, OverlayMode::None | OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial)
                && (self.captured || crate::app::lifecycle::headless()); // scripted runs have no mouse
            if let Some(ps) = self
                .game_session
                .as_ref()
                .filter(|s| s.live)
                .and_then(|s| s.current_snapshot.as_ref())
            {
                let ps = ps.player_state.clone();
                let japro = self.active_server_mod() == crate::net::mod_support::ServerMod::Japro;
                self.live_input.sync_selection(&ps, japro);
            }
            if let Some(frame) = self.jk2_selection_frame() {
                self.live_input.sync_jk2(&frame);
            }
            self.handle_jk2_force_rank();
            self.apply_out_of_ammo_changes();
            let empty = HashSet::new();
            let any_key = playing && (!self.keys.is_empty() || !self.mouse_buttons_down.is_empty());
            // jaPRO CL_CmdButtons: `Key_GetCatcher() || (unfocused &&
            // cl_chatBubbleUnfocused)`, then `cl_chatBubbleSelf`.
            let talking = (!matches!(self.overlay, OverlayMode::None | OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial)
                || (!self.window_focused && self.network.chat_bubble_unfocused))
                && self.network.chat_bubble_self;
            // CL_CreateNewCommands runs once per client frame; our tick rate
            // follows input events, so pace commands explicitly. Mouse keeps
            // accumulating in cl.viewangles between commands.
            let now = Instant::now();
            let rate = f64::from(self.network.command_rate.max(15));
            let session_time = self
                .net
                .as_ref()
                .expect("checked above")
                .session()
                .server_time();
            let emote_anims = self.predictor.committed()
                .or_else(|| self.game_session.as_ref()?.current_snapshot.as_ref().map(|s| &s.player_state))
                .map(|ps| (ps.field_i32("torsoAnim").unwrap_or(-1), ps.field_i32("legsAnim").unwrap_or(-1)))
                .unwrap_or((-1, -1));
            // The client's server-time clock starts at the first active snapshot.
            // While primed, use wall-clock pacing to keep sending usercmds.
            if self.network.command_pacing && state == ConnectionState::Active {
                // Race physics steps by the gap between usercmds, so stamp them on an exact
                // cl.serverTime cadence (a stock client at com_maxfps 125 sends 8 ms gaps).
                // Pacing on the wall clock but stamping cl.serverTime, which advances in
                // 0/1/2 ms lumps per tick, gave gaps of 5-10 ms around the same mean.
                let interval = 1000.0 / rate;
                let now_ms = f64::from(session_time);
                // More than one command per tick only to catch up after a 2+ ms tick gap
                // at 1-2 ms intervals.
                for _ in 0..3 {
                    self.resume_console_after_usercmd();
                    // A script can disconnect, restart video or change maps.
                    // Do not author more commands against an invalid session.
                    if self.renderer_restart_suspended || self.quit_requested
                        || self.net.as_ref().is_none_or(|net|
                            net.state() < ConnectionState::Primed)
                    {
                        return;
                    }
                    let slot = match self.next_command_time {
                        // First command, time went backwards (map restart), or we fell behind:
                        // restart the cadence from now instead of bursting to catch up.
                        None => Some((session_time, now_ms + interval)),
                        Some(next)
                            if now_ms < next - interval * 4.0 || now_ms - next > interval * 3.0 =>
                        {
                            Some((session_time, now_ms + interval))
                        }
                        Some(next) if now_ms >= next => {
                            Some((next.floor() as i32, next + interval))
                        }
                        Some(_) => None,
                    };
                    let Some((stamp, next)) = slot else { break };
                    let net = self.net.as_ref().expect("checked above");
                    let previous = net
                        .session()
                        .command(net.session().cmd_number())
                        .map(|cmd| cmd.server_time);
                    // Stay strictly after the previous command and never in the future.
                    let stamp = previous.map_or(stamp, |previous| stamp.max(previous + 1));
                    if stamp > session_time {
                        break;
                    }
                    self.next_command_time = Some(next);
                    // TaystJK alternates +moveup/-moveup once per CGame frame.
                    // At high render FPS those transitions would be lost between
                    // paced usercmds; advance once for each *authored* command.
                    self.tick_japro_flipkick();
                    let buttons = crate::net::CommandButtons {
                        active: if playing { &self.live_buttons } else { &empty },
                        forced_moveup: playing && self.japro_flipkick_moveup,
                        idrive: self.network.idrive,
                        any_key,
                        talking,
                    };
                    let mut cmd = self.live_input.create_cmd(&buttons);
                    // cg_specHud 4 walks the follow cycle with +attack edges (and keeps a
                    // virtual free camera's server-side spectator motionless).
                    self.shape_spectator_broadcast_cmd(&mut cmd);
                    if crate::emotes::cancel_world_taunt(emote_anims.0, emote_anims.1, cmd.buttons, cmd.up_move) {
                        self.live_input.queue_emote_stop();
                    }
                    self.net.as_mut().expect("checked above").session_mut().create_command_at(cmd, stamp);
                    self.console_usercmd_authored();
                }
            } else {
                let interval = Duration::from_secs_f64(1.0 / rate);
                let due = self
                    .last_command_at
                    .is_none_or(|last| now.saturating_duration_since(last) >= interval);
                if due {
                    self.last_command_at = Some(match self.last_command_at {
                        // Keep a steady cadence without accumulating backlog.
                        Some(last) if now.saturating_duration_since(last) < interval * 2 => {
                            last + interval
                        }
                        _ => now,
                    });
                    self.tick_japro_flipkick();
                    let buttons = crate::net::CommandButtons {
                        active: if playing { &self.live_buttons } else { &empty },
                        forced_moveup: playing && self.japro_flipkick_moveup,
                        idrive: self.network.idrive,
                        any_key,
                        talking,
                    };
                    let mut cmd = self.live_input.create_cmd(&buttons);
                    // cg_specHud 4 walks the follow cycle with +attack edges (and keeps a
                    // virtual free camera's server-side spectator motionless).
                    self.shape_spectator_broadcast_cmd(&mut cmd);
                    if crate::emotes::cancel_world_taunt(emote_anims.0, emote_anims.1, cmd.buttons, cmd.up_move) {
                        self.live_input.queue_emote_stop();
                    }
                    let net = self.net.as_mut().expect("checked above");
                    net.session_mut().create_command(cmd);
                    self.console_usercmd_authored();
                }
            }
            let server_time = self
                .net
                .as_ref()
                .expect("checked above")
                .session()
                .server_time();
            // A provisional prediction sample must not consume a flipkick tap.
            let preview_buttons = crate::net::CommandButtons {
                active: if playing { &self.live_buttons } else { &empty },
                forced_moveup: playing && self.japro_flipkick_moveup,
                idrive: self.network.idrive,
                any_key,
                talking,
            };
            let mut provisional = self.live_input.preview_cmd(&preview_buttons);
            provisional.server_time = server_time;
            self.live_provisional = Some(provisional);
        } else {
            self.live_provisional = None;
        }
        // TaystJK cl_commandsize is shared by CL_GetUserCmd / packet selection
        // and CG_DrawDisconnect. Apply the same effective value to this session
        // before writing packets; no server cvar or protocol extension is sent.
        let effective_window = self.japro_cg.lagometer.effective_command_backup(
            self.network.command_rate,
            self.net.as_ref().map(|net| net.session().ping()),
        );
        let net = self.net.as_mut().expect("checked above");
        net.session_mut().set_command_window(effective_window as usize);
        net.session_mut()
            .set_packet_dup(self.network.packet_dup as i32);
        net.session_mut()
            .send_commands(realtime, self.network.max_packets as i32);
        net.flush();
    }

    pub(in crate::app) fn handle_session_event(
        &mut self,
        event: jka_protocol::session::SessionEvent,
    ) {
        use jka_protocol::session::{ConnectionState, SessionEvent};
        match event {
            SessionEvent::StateChanged(state) => {
                let text = match state {
                    ConnectionState::Connecting => "Awaiting challenge...",
                    ConnectionState::Challenging => "Awaiting connection...",
                    ConnectionState::Connected => "Awaiting gamestate...",
                    ConnectionState::Primed => "Awaiting snapshot...",
                    ConnectionState::Active => "Connected.",
                    ConnectionState::Disconnected => "Disconnected.",
                };
                self.console_status = text.to_ascii_uppercase();
                match self.live_join_timing.as_ref().filter(|timing| timing.active_ms.is_none()) {
                    Some(timing) => println!("NET: {state:?} - {text} (+{:.1} ms)", timing.elapsed_ms()),
                    None => println!("NET: {state:?} - {text}"),
                }
                self.push_console_line(format!("^5{text}"));
                // History means a server we actually made it into, not merely a
                // socket that accepted connectResponse. Stamp it once the first
                // active snapshot is reached so "Last visited" is meaningful.
                if state == ConnectionState::Active {
                    if let Some((address, protocol)) = self.net.as_ref().map(|net| {
                        let session = net.session();
                        let protocol = match session.jk2_version() {
                            Some(jka_protocol::jk2::Version::V102) => crate::server_browser::BrowserProtocol::Jk2_102,
                            Some(jka_protocol::jk2::Version::V104) => crate::server_browser::BrowserProtocol::Jk2_104,
                            None => crate::server_browser::BrowserProtocol::Jka,
                        };
                        (session.server(), protocol)
                    }) {
                        if let Err(error) = self.server_browser_for_mut(protocol).remember_history(address) {
                            eprintln!("SERVER BROWSER: could not save history: {error}");
                        }
                    }
                }
                self.publish_ui();
            }
            SessionEvent::ServerInfo(info) => self.handle_live_server_info(info),
            SessionEvent::Print(text) => {
                if self.vote_map_preload_mode == 3
                    && String::from_utf8_lossy(&text).to_ascii_lowercase().contains("vote")
                {
                    self.push_console_line(format!(
                        "[VOTE PREWARM DBG] SessionEvent::Print (not reliable ServerCommand) raw={:?}",
                        String::from_utf8_lossy(&text),
                    ));
                    self.trace_vote_map_network_state("SessionEvent::Print");
                }
                let text = self.translate_server_text(&text);
                for line in text.lines().filter(|line| !line.is_empty()) {
                    self.push_console_line(line.to_owned());
                }
                // Pre-gamestate connectionless prints are refusal events in
                // ClientSession; only informational post-gamestate prints land here.
            }
            SessionEvent::Gamestate => {
                // The protocol resets its clock and usercmd ring on gamestate.
                self.last_command_at = None;
                self.next_command_time = None;
                // The packet's DemoMessage arrives after Gamestate; use those
                // original bytes to start the next standalone recording.
                self.archive_match();
                self.auto_demo_new_map();
                self.mark_demo_recording_map_change();
                self.reset_remote_emotes();
                let elapsed = self
                    .live_join_timing
                    .as_ref()
                    .map(LiveJoinTiming::elapsed_ms);
                if let (Some(timing), Some(elapsed)) = (self.live_join_timing.as_mut(), elapsed) {
                    if timing.gamestate_ms.is_none() {
                        timing.gamestate_ms = Some(elapsed);
                        println!("[JOIN] gamestate received at +{elapsed:.1} ms");
                    }
                }
                self.start_live_gamestate();
                self.publish_ui();
            }
            SessionEvent::ServerCommand(command) => {
                // NWH's JK2 game module issues clVerifyChallenge through the
                // reliable server-command stream. Answer at the engine/network
                // layer (CL_GetServerCommand), even if the native CGame or the
                // gamestate preparation worker has not started yet. Live JK2
                // 1.02 connections only; never reply during demo playback
                // or send NWH-specific commands to JK2 1.04/JKA servers.
                if self.net.as_ref().is_some_and(|net| net.session().jk2_version() == Some(jka_protocol::jk2::Version::V102)) {
                    if let Some(reply) = crate::net::nwh_verify_reply(&command.text) {
                        if let Some(net) = self.net.as_mut() {
                            // A parsed challenge is the server-side NWH signal.
                            // Do not infer NWH from our default userinfo cvar.
                            net.note_nwh_challenge();
                            if let Err(error) = net.session_mut().add_reliable_command(reply.as_bytes(), false) {
                                self.push_console_line(format!("^1NWH verification reply could not be queued: {error}"));
                            }
                        }
                    }
                }
                if command.text.starts_with(b"cs 1 ") && self.game_session.as_ref().is_some_and(|s| s.live)
                    && self.net.as_ref().is_some_and(|net| net.session().jk2_version().is_some()
                        && net.state() == ConnectionState::Active)
                    && !self.jk2_pure_systeminfo_matches()
                {
                    self.disconnect_to_main_menu();
                    self.disconnect_notice = Some("JK2 pure package requirements changed during the map; reconnect to reload them.".into());
                    return;
                }
                self.observe_live_map_vote_command(&command.text);
                if self.vote_map_preload_mode == 3 {
                    let raw = String::from_utf8_lossy(&command.text);
                    let tokens: Vec<&str> = raw.split_ascii_whitespace().take(3).collect();
                    let vote_cs = tokens.first().is_some_and(|v| v.eq_ignore_ascii_case("cs"))
                        && tokens.get(1).is_some_and(|v| matches!(*v, "8" | "9" | "10" | "11"));
                    let vote_bcs = tokens.first().is_some_and(|v| v.starts_with("bcs"))
                        && tokens.get(1).is_some_and(|v| matches!(*v, "8" | "9"));
                    let vote_print = raw.to_ascii_lowercase().contains("vote passed")
                        || raw.to_ascii_lowercase().contains("vote succeeded");
                    // Localized `print` payloads won't necessarily contain
                    // English "Vote passed" on the wire. Trace them while a
                    // direct vote is active so the first failing boundary is
                    // visible without dumping unrelated gameplay traffic.
                    let print_during_map_vote = self.vote_map_candidate.is_some()
                        && tokens.first().is_some_and(|v| v.eq_ignore_ascii_case("print"));
                    if vote_cs || vote_bcs || vote_print || print_during_map_vote {
                        self.push_console_line(format!(
                            "[VOTE PREWARM DBG] reliable seq={} raw={raw:?} pass_recognized={} print_map={:?}",
                            command.sequence, crate::vote::is_passed_vote_print(&command.text),
                            crate::vote::passed_vote_map(&command.text),
                        ));
                        self.trace_vote_map_network_state("reliable vote command");
                    }
                }
                self.observe_live_map_vote();
                if crate::vote::is_passed_vote_print(&command.text) {
                    self.on_live_map_vote_passed(&command.text);
                } else if self.vote_map_preload_mode != 0
                    && String::from_utf8_lossy(&command.text).to_ascii_lowercase().contains("vote passed")
                {
                    self.push_console_line(format!(
                        "[VOTE PREWARM DBG] vote-pass-looking text was NOT accepted as authoritative print: {:?}",
                        String::from_utf8_lossy(&command.text),
                    ));
                }
                if command.text.split(|byte| byte.is_ascii_whitespace()).next() == Some(b"map_restart".as_slice()) {
                    self.reset_remote_emotes();
                }
                // JKA CGame consumes cs at snapshot transition; transport state is separate.
                if command.text.starts_with(b"cs 0 ") || command.text.starts_with(b"bcs2 0 ") {
                    self.send_userinfo();
                }
                if let Some(session) = self.game_session.as_mut().filter(|session| session.live) {
                    session.client_game.queue_server_command(command);
                } else if self.net.is_some() {
                    // A gamestate can beat the CPU prep worker. Keep reliable
                    // commands received in that overlap window instead of
                    // dropping them just because GameSession is not built yet.
                    if self.pending_live_server_commands.len() >= 128 {
                        self.pending_live_server_commands.pop_front();
                    }
                    self.pending_live_server_commands.push_back(command);
                }
            }
            SessionEvent::Snapshot(snapshot) => {
                crate::audio::latency::note_snapshot(snapshot.server_time);
                // cg_specHud 4: while a telemetry sweep has the server following
                // someone else, present the original view instead. Only this
                // presentation copy changes; decoder delta baselines do not.
                let snapshot = if self.game_session.as_ref().is_some_and(|session| session.live) {
                    self.filter_spectator_broadcast_snapshot(snapshot)
                } else {
                    snapshot
                };
                if self.game_session.as_ref().is_some_and(|session| session.live) {
                    if self.emote_net_rx.needs_reset(&snapshot) {
                        crate::emotes::network::reset();
                        self.remote_fishing.clear_casts();
                    }
                    let own_client = self.net.as_ref().map(|net| net.session().client_num()).unwrap_or(-1);
                    let starts = self.emote_net_rx.on_snapshot(&snapshot, own_client);
                    if self.fishing_network_allowed(){self.remote_fishing.on_snapshot(&snapshot, &starts, own_client);}
                    else{self.remote_fishing.clear_casts();}
                    let catalog = crate::emotes::catalog(&self.base, self.game.as_deref()).unwrap_or_default();
                    crate::emotes::network::on_snapshot(&snapshot, own_client, &starts, &catalog);
                }
                if let Some(session) = self.game_session.as_mut().filter(|session| session.live) {
                    if session.live_snapshots.len() >= 128 {
                        session.live_snapshots.pop_front();
                    }
                    // Record *arrival* time for the experimental remote visual
                    // buffer, not the later CGame transition time. Mode 0 does no
                    // snapshot copies, timing updates, or allocator work here.
                    if matches!(crate::cgame::remote_smoothing::mode(), 2..=5) {
                        session.remote_smoothing.receive(&snapshot, Instant::now());
                    }
                    session.live_snapshots.push_back(snapshot);
                }
            }
            SessionEvent::DemoMessage {
                sequence,
                payload,
                full_snapshot,
                prelude,
            } => {
                self.record_demo_message(sequence, payload, full_snapshot, prelude);
            }
            SessionEvent::Download(block) => self.handle_live_download_block(block),
            SessionEvent::MapChange => {
                self.reset_remote_emotes();
                // CG_MapChange: sticks until the next gamestate builds a fresh session.
                if let Some(session) = self.game_session.as_mut().filter(|session| session.live) {
                    session.map_change = true;
                }
            }
            SessionEvent::Disconnected(reason) => {
                let awaiting_admission = self.net.as_ref().is_some_and(|net| !net.session().has_gamestate());
                let target = self.reconnect_target.clone().or_else(|| {
                    self.net.as_ref().map(|net| net.session().server().to_string())
                });
                let reason = self.translate_server_text(reason.as_bytes());
                println!("NET: disconnected: {reason}");
                self.push_console_line(format!("^1{reason}"));
                if self.chat_log_enabled {
                    self.chat_log.end(format!(
                        "Disconnected: {}",
                        crate::logging::strip_jka_colors(&reason)
                    ));
                }
                self.net = None;
                self.disconnect_to_main_menu();
                self.console_status = reason.to_ascii_uppercase();
                self.push_console_line(format!("^3Use ^7reconnect^3 to rejoin."));
                // Mirrors jaPRO/stock JKA's com_errorMessage -> error_popmenu: an
                // involuntary drop (kick/ban/server message) gets a popup the
                // player actually sees, not just a line buried in the console.
                let readable = crate::logging::strip_jka_colors(&reason);
                if awaiting_admission && Self::is_server_password_rejection(&readable) {
                    if let Some(target) = target {
                        self.network.password.clear();
                        self.show_server_password_prompt(target, Some(readable));
                        return;
                    }
                }
                self.disconnect_notice = Some(readable);
            }
        }
    }

    /// Clear any locally loaded BSP state while preserving the active live/demo session.
    pub(in crate::app) fn prepare_worldless_session(&mut self, map_name: &str) {
        // Invalidate any previous/front-end map job so a late worker result cannot
        // repopulate a stale world behind the active session.
        self.latest_request_id = self.latest_request_id.wrapping_add(1);
        self.pending_frontend_map_launch = false;
        self.frontend_background_request_id = None;
        self.frontend_cinematic = None;
        self.preserve_game_state_on_next_map_upload = false;
        self.loading = None;
        self.static_ao_progress = None;
        self.world_gi_progress = None;
        self.sun_bake_progress = None;
        self.baked_sun_auto_status = crate::renderer::BakedSunAutoStatus::Calibrating;
        self.baked_sun_direction_status = crate::renderer::BakedSunDirectionStatus::Idle;
        self.prepared_map_cache = None;
        self.live_join_ui = None;

        self.local_server = None;
        self.map_collision = None;
        self.map_mark_surfaces = None;
        self.map_static_models = Arc::default();
        self.map_inline_model_bounds = Arc::default();
        self.map_inline_model_glass_faces = Arc::default();
        self.map_inline_model_midpoints = Arc::default();
        self.map_visibility = None;
        self.map_physics_collision = PhysicsMapMesh::default();
        self.map_movement = None;
        self.third_person_camera.reset();
        self.solo_dynamic_models = Arc::new(Vec::new());
        self.spawns.clear();
        self.spawn_index = 0;
        self.map_name = format!("{map_name} (WORLD MISSING)");
        self.triangles = 0;
        self.map_distance_cull = crate::camera::DEFAULT_DISTANCE_CULL;
        self.map_authored_sun = None;
        self.map_authored_sky_light = None;
        self.map_authored_oceans.clear();
        self.map_water_bodies = Default::default();
        self.authored_oceans.clear();
        jka_movement::sailing_reset();
        self.tornado = Default::default();
        self.map_vortices.clear();
        self.local_vortices.clear();
        self.send_ocean_vortices();
        self.sailing_ocean_states = Default::default();
        self.sailing_weather_states = Default::default();
        self.render_command(RenderCommand::SetAuthoredOceans(Vec::new()));
        self.forget_trace();
        self.front_end = false;
        self.frontend_page = FrontendPage::Main;
        self.menu_selected = 0;
        self.render_command(RenderCommand::UnloadMap);
        self.sync_render_fps_cap();
        self.set_overlay(OverlayMode::None);
    }

    /// Live equivalent of finishing downloads with no BSP: CGame/entities keep
    /// running, while prediction falls back to snapshot interpolation because
    /// map collision is absent.
    pub(in crate::app) fn prime_live_session_without_world(
        &mut self,
        map_name: &str,
        reason: &str,
    ) {
        self.prepare_worldless_session(map_name);
        self.live_without_world = true;
        self.demo_without_world = false;

        self.console_status = format!("CONNECTED WITHOUT MAP: {map_name}");
        self.push_console_line(format!(
            "^3Map unavailable locally; continuing without world geometry:^7 {reason}"
        ));
        self.push_console_line(
            "^3Prediction is disabled until a local BSP is loaded; player/entity presentation remains active."
                .to_owned(),
        );
        self.prime_live_session(map_name);
        self.publish_snapshot();
        self.publish_ui();
    }

    /// CL_ParseGamestate -> CL_InitCGame: a new CGame for the new gamestate.
    pub(in crate::app) fn start_live_gamestate(&mut self) {
        // Fresh cg_t state in TaystJK starts with a zero debounce deadline.
        // Preserve any already-pending input change across the gamestate.
        self.japro_userinfo_update_debounce = 0;
        self.send_userinfo();
        // CL_SystemInfoChanged: the gamestate systeminfo is authoritative for
        // fs_game. Inspect it before accepting any overlapped presenter/map prep
        // that may have been built speculatively from infoResponse.
        let (
            map_name,
            configstrings,
            command_sequence,
            client_num,
            pure,
            server_name,
            fs_game,
            checksum_feed,
        ) = {
            let Some(net) = self.net.as_ref() else { return };
            let decoder = net.session().decoder();
            let Some(map_name) = decoder.map_name() else {
                self.push_console_line("^1Gamestate has no mapname.");
                return;
            };
            let fs_game = decoder
                .configstrings
                .get(&jka_protocol::session::CS_SYSTEMINFO)
                .and_then(|info| jka_protocol::commands::info_value(info, b"fs_game"))
                .unwrap_or_default()
                .to_vec();
            (
                map_name,
                decoder.configstrings.clone(),
                if net.session().jk2_version().is_some() { decoder.server_command_sequence }
                else { net.session().gamestate_command_sequence() },
                decoder.client_number,
                net.session().sv_pure(),
                net.server_name.clone(),
                fs_game,
                decoder.checksum_feed,
            )
        };
        if let Some(server) = self.net.as_ref().map(|net| net.session().server()) {
            self.live_fs_game_hints.insert(server, fs_game.clone());
        }
        let jk2 = self.net.as_ref().is_some_and(|net| net.session().jk2_version().is_some());
        let game_changed = match self.set_session_fs_game(&fs_game, "gamestate systeminfo") {
            Ok(changed) => changed,
            Err(error) => {
                self.push_console_line(format!("^1Rejected server fs_game: {error}"));
                self.disconnect_to_main_menu();
                return;
            }
        };
        // FS_PureServerSetReferencedPaks applies to *both* games and to
        // non-pure servers. Do this before checking the BSP or accepting any
        // speculative CGame/map assets prepared without server references.
        let refs = crate::download::server_referenced_checksums(
            configstrings.get(&jka_protocol::session::CS_SYSTEMINFO)
                .map(Vec::as_slice).unwrap_or_default(),
        );
        let references_changed = jka_assets::pk3::set_server_referenced_paks(&refs);
        if references_changed {
            self.stringed = None;
            self.pk3_manager_loaded = false;
            self.reset_asset_catalogs_for_game_change();
            self.invalidate_studio_sources();
        }
        let pure_changed = if jk2 {
            match self.apply_jk2_pure_assets(&configstrings, checksum_feed, &map_name) {
                Ok(changed) => changed,
                Err(error) => {
                    self.disconnect_to_main_menu();
                    self.disconnect_notice = Some(format!("JK2 pure assets: {error}"));
                    return;
                }
            }
        } else { false };
        if references_changed && !game_changed && !pure_changed {
            // The mod and JK2 pure mode can stay identical across a map change,
            // while the referenced downloads change. Old BSP/CGame caches must
            // not retain providers from the last server gamestate.
            self.cancel_vote_map_prewarm();
            self.cancel_live_cgame_prep();
            self.game_session = None;
            self.prepare_worldless_session(&map_name);
            self.map_loader_latest_requested.store(
                self.latest_request_id, std::sync::atomic::Ordering::Release,
            );
            self.local_player_presenter = None;
        }
        if game_changed || pure_changed || references_changed { self.start_live_cgame_prep(); }
        if let Err(error) = scene::server_bsp_names(&configstrings) {
            self.push_console_line(format!("^1Rejected server BSP instances: {error}"));
            self.disconnect_to_main_menu();
            return;
        }
        self.update_chat_log_live_metadata(&map_name);

        // TaystJK CL_InitDownloads compares PK3s on every gamestate, but
        // refuses to prompt if the server disabled downloads. Referenced PK3s
        // are not necessarily necessary for the currently loaded BSP.
        let systeminfo = configstrings.get(&jka_protocol::session::CS_SYSTEMINFO)
            .map(Vec::as_slice).unwrap_or_default();
        let missing_paks = match crate::download::referenced_downloads(
            &self.base, self.game.as_deref(), systeminfo,
        ) {
            Ok(missing) => missing,
            Err(error) => {
                self.push_console_line(format!("^1Could not compare server PK3s: {error}"));
                self.disconnect_to_main_menu();
                return;
            }
        };
        let serverinfo = configstrings.get(&0).map(Vec::as_slice).unwrap_or_default();
        let (http_available, udp_available) = crate::download::available_download_transports(
            serverinfo, jk2, self.live_http_base.is_some(),
            self.network.allow_http_downloads, self.network.allow_legacy_downloads,
        );
        let can_download = http_available || udp_available;
        if self.live_auto_download_requested && !missing_paks.is_empty() && can_download {
            self.begin_live_autodownload(&map_name, &configstrings);
            return;
        }
        if !missing_paks.is_empty() && !self.live_missing_map_authorized {
            let names = missing_paks.iter().take(6)
                .map(|spec| spec.remote_name.as_str())
                .collect::<Vec<_>>().join(", ");
            let tail = if missing_paks.len() > 6 { " ..." } else { "" };
            if can_download {
                self.show_missing_map_prompt(&map_name, format!(
                    "Missing server-referenced PK3{} ({}): {names}{tail}",
                    if missing_paks.len() == 1 { "" } else { "s" }, missing_paks.len(),
                ));
                return;
            }
            // TaystJK skips the downloads and carries on with the gamestate;
            // a missing PK3 reference alone must not block an installed map.
            if !self.pending_live_gamestate {
                if !self.network.allow_legacy_downloads {
                    self.push_console_line("^3Autodownload is disabled (cl_allowDownload 0); joining without downloads.");
                } else if crate::download::server_disallows_downloads(serverinfo) {
                    self.push_console_line("^3Skipping downloads, because the server does not allow downloads.");
                } else {
                    self.push_console_line("^3Skipping downloads, because no enabled download transport is available.");
                }
                self.push_console_line(format!(
                    "^3Missing server-referenced PK3{} ({}): {names}{tail}",
                    if missing_paks.len() == 1 { "" } else { "s" }, missing_paks.len(),
                ));
            }
        }
        if self.live_auto_download_requested && !can_download {
            // Preflight can offer autodownload before the authoritative
            // CS_SERVERINFO arrives. Do not leave its checking UI active.
            self.live_auto_download_requested = false;
            self.live_join_ui = None;
        }

        let source = scene::MapSource::Bsp(map_name.clone());
        let map_available = match scene::verify_map_source_exists(&self.base, self.game.as_deref(), &source) {
            Ok(()) => {
                self.live_auto_download_requested = false;
                true
            }
            Err(error) => {
                if self.live_auto_download_requested {
                    self.begin_live_autodownload(&map_name, &configstrings);
                    return;
                }
                if !self.live_missing_map_authorized {
                    self.show_missing_map_prompt(&map_name, error);
                    return;
                }
                false
            }
        };

        self.poll_live_cgame_prep();
        if self.live_cgame_prepared.is_none() && self.live_cgame_prep_rx.is_some() {
            // The verified gamestate now supplies the actual mod, referenced
            // packages and sub-BSPs. Reuse the existing speculative request /
            // adoption path instead of sitting idle until CGame assets finish.
            // Restrict this to initial joins; active map-change sessions keep
            // their existing sequencing and state preservation.
            if map_available && self.game_session.is_none()
                && self.live_join_timing.as_ref().is_some_and(|timing| timing.active_ms.is_none())
                && !self.loaded_map_matches(&map_name) && !self.loading_map_matches(&map_name)
                && !self.pending_live_gamestate
            {
                if let Some(timing) = self.live_join_timing.as_mut() {
                    timing.prefetched_map = Some(map_name.clone());
                }
                println!("[JOIN] {map_name}: verified BSP; overlapping map and CGame preparation");
                self.prefetch_live_map(source.clone());
            }
            if !self.pending_live_gamestate {
                devprintln!(
                    1,
                    "[JOIN] gamestate arrived before CGame prep; waiting for worker"
                );
                if crate::logging::developer_enabled(1) {
                    self.push_console_line(
                        "^5[JOIN]^7 gamestate received; finishing overlapped CGame prep".to_owned(),
                    );
                }
            }
            self.pending_live_gamestate = true;
            return;
        }
        self.pending_live_gamestate = false;

        if pure {
            // TaystJK CL_SendPureChecksums: sent on every pure server, whatever the
            // fs_game or gamename. Without a `cp` the server silently ignores all
            // usercmds and the client hangs awaiting a snapshot.
            let response = if jk2 {
                self.fs_roots.jk2_pure.as_ref().ok_or_else(|| "Missing JK2 pure policy".to_owned())
                    .and_then(|policy| {
                        let assets = jka_assets::pk3::AssetSearchPath::open_game(&self.base, self.game.as_deref()).map_err(|e| e.to_string())?;
                        policy.reply(&assets, &map_name).map(|reply| crate::pure::PureReply {
                            command: reply.command, reported_paks: reply.reported_paks, detail: reply.detail })
                    })
            } else { crate::pure::build_pure_command(&self.base, self.game.as_deref(), checksum_feed, &map_name) };
            match response {
                Ok(response) => {
                    let send_result = self
                        .net
                        .as_mut()
                        .ok_or_else(|| "network session disappeared".to_owned())
                        .and_then(|net| net.send_reliable_now(&response.command));
                    match send_result {
                        Ok(()) => self.push_console_line(format!(
                            "^2sv_pure:^7 {} pure reply sent ({} general PK3s; {}).",
                            if jk2 { "JK2MV" } else { "OpenJK" }, response.reported_paks, response.detail
                        )),
                        Err(error) => {
                            if jk2 {
                                self.disconnect_to_main_menu();
                                self.disconnect_notice = Some(format!("JK2 pure reply could not be sent: {error}"));
                                return;
                            }
                            self.push_console_line(format!("^1sv_pure: failed to send pure checksum response: {error}"));
                        }
                    }
                }
                Err(error) => {
                    if jk2 {
                        self.disconnect_to_main_menu();
                        self.disconnect_notice = Some(format!("JK2 pure reply unavailable: {error}"));
                        return;
                    }
                    self.push_console_line(format!("^1sv_pure: stock PK3 reply unavailable: {error}"));
                }
            }
        }

        let mut session = if let Some(prepared) = self.live_cgame_prepared.take() {
            let mut session = GameSession::new(
                format!("live:{server_name}"),
                server_name.clone(),
                Vec::new(),
                prepared.siege_catalog,
                prepared.siege_classes,
                prepared.player_presenter,
                prepared.entity_presenter,
                crate::cgame::weapon_fx::WeaponFx::new(prepared.fx_assets),
                self.forced_player_models.clone(),
            );
            session.set_fx_light_promotion_catalog(Arc::clone(&self.fx_light_promotion_catalog));
            session
                .weapon_fx
                .set_modern_sabers(self.video.modern_sabers);
            session.weapon_fx.set_saber_core_mode(self.video.saber_core_mode);
            session
                .weapon_fx
                .set_saber_impact_fx(self.video.saber_impact_fx);
            session.weapon_fx.set_saber_marks(self.video.saber_marks);
            session
                .weapon_fx
                .set_collision_world(self.map_collision.clone());
            session
                .weapon_fx
                .set_mark_surfaces(self.map_mark_surfaces.clone());
            session.weapon_fx.set_inline_model_bounds(Arc::clone(&self.map_inline_model_bounds));
            session.weapon_fx.set_inline_model_glass_faces(Arc::clone(&self.map_inline_model_glass_faces));
            session
                .entity_presenter
                .set_static_models(Arc::clone(&self.map_static_models));
            session
                .player_presenter
                .set_collision_world(self.map_collision.clone());
            self.apply_session_motion_fx_settings(&mut session);
            session.weapon_fx.set_mark_count(self.video.mark_count as usize);
            self.apply_session_fx_lod_and_client_options(&mut session);
            session
                .client_game
                .set_predicted_event_correction(self.network.correct_predicted_events);
            self.attach_live_sound_presenter(&mut session);
            session
        } else {
            match self.build_game_session(
                format!("live:{server_name}"),
                server_name.clone(),
                Vec::new(),
            ) {
                Ok(session) => session,
                Err(error) => {
                    self.push_console_line(format!("^1{error}"));
                    self.disconnect_to_main_menu();
                    return;
                }
            }
        };
        session.live = true;
        session.local = false;
        session.map_name = Some(map_name.clone());
        if let Err(error) = session
            .player_presenter
            .set_physics_map_mesh(&self.map_physics_collision)
        {
            eprintln!("RAPIER MAP COLLISION ERROR: {error}");
        }
        session
            .client_game
            .reset_gamestate(&configstrings, command_sequence);
        // CL_GetDefaultState / CG_TransitionPermanent: the live session's
        // decoder lives in NetSession, not GameSession's demo decoder.
        session.permanent_entities = self.net.as_ref().map_or_else(Vec::new, |net| {
            crate::cgame::permanent_entities_from_baselines(
                &net.session().decoder().baselines,
            )
        });
        while let Some(command) = self.pending_live_server_commands.pop_front() {
            session.client_game.queue_server_command(command);
        }
        // Renderer shader redirects belong to one cgame registration. A new
        // gamestate must start from the authored shaders even when it reuses an
        // already-loaded BSP; otherwise an old server/reconnect can leak its
        // R_RemapShader state into this cgame. Keep a dirty bit if an in-flight
        // old remap upload still needs to be replaced after its first frame.
        let shader_remap_reset_needed = !self.shader_remaps.is_empty();
        self.shader_remaps.clear();
        self.shader_remap_dirty |= shader_remap_reset_needed;
        self.game_session = Some(session);
        self.sync_shader_remap_presenters();
        self.predictor.reset();
        // CG_Init selection state. Ask the connection, not live_input: a map
        // upload that finishes before this gamestate takes the local-game
        // entry path and resets live_input, and a JKA input layer would send
        // JKA weapon/genCmd IDs (saberAttackCycle 26 is dropped as > 20).
        if self.net.as_ref().is_some_and(|net| net.session().jk2_version().is_some()) {
            self.live_input.set_jk2(true);
        }
        self.local_server = None;
        println!(
            "NET: gamestate {map_name} clientNum={client_num} configstrings={}",
            configstrings.len()
        );
        self.push_console_line(format!("^2Gamestate: {map_name} (client {client_num})"));
        if self.loaded_map_matches(&map_name) {
            // A prefetched/same-map world can already be resident before the new
            // cgame exists. Apply its initial CS_SHADERSTATE now, or restore the
            // pristine cached materials when the previous cgame had remaps and
            // this one intentionally has none.
            let shader_remaps_changed = self.consume_server_shader_remaps();
            if shader_remap_reset_needed || shader_remaps_changed {
                if let Err(error) = self.rebuild_shader_remapped_world() {
                    self.push_console_line(format!("^1shader remap: {error}"));
                }
            }
            if self.front_end {
                self.pending_frontend_map_launch = false;
                self.front_end = false;
                self.frontend_page = FrontendPage::Main;
                self.menu_selected = 0;
                self.sync_render_fps_cap();
            }
            devprintln!(
                1,
                "[JOIN] adopting already-rendered prefetched map {map_name}"
            );
            // Map upload is not server admission. Keep the joining overlay
            // until the first accepted active snapshot starts CGame.
            self.egui_repaint_requested = true;
            self.prime_live_session(&map_name);
            self.publish_snapshot();
            self.publish_ui();
            return;
        }

        if self.loading_map_matches(&map_name) {
            self.live_without_world = false;
            // If MapPrepared has not fired yet this follows the normal launch
            // path. If it already fired, WorldUploaded below performs the same
            // front-end transition before priming.
            if self.front_end {
                self.pending_frontend_map_launch = true;
            }
            devprintln!(1, "[JOIN] reusing in-flight map prefetch for {map_name}");
            if crate::logging::developer_enabled(1) {
                self.push_console_line(format!("^5[JOIN]^7 reusing in-flight {map_name} prefetch"));
            }
            return;
        }

        let source = scene::MapSource::Bsp(map_name.clone());
        match scene::verify_map_source_exists(&self.base, self.game.as_deref(), &source) {
            Ok(()) => {
                self.live_without_world = false;
                self.request_map(source);
            }
            Err(error) if self.live_missing_map_authorized => {
                self.prime_live_session_without_world(&map_name, &error);
            }
            Err(error) => {
                self.show_missing_map_prompt(&map_name, error);
            }
        }
    }

    /// CL_DownloadsComplete after the map is up: CA_PRIMED, usercmds start.
    /// Local `/map`/`/devmap` uses the same state transition, but its snapshot
    /// source is the in-process authority rather than netchan.
    pub(in crate::app) fn prime_live_session(&mut self, loaded_map: &str) {
        let loaded_qpath = loaded_map
            .strip_suffix(".bsp")
            .or_else(|| loaded_map.strip_suffix(".map"))
            .unwrap_or(loaded_map);
        let is_local = {
            let Some(session) = self.game_session.as_mut().filter(|session| session.live) else {
                return;
            };
            if session.phase != SessionPhase::WaitingForMap
                || !session
                    .map_name
                    .as_deref()
                    .is_some_and(|map| map.eq_ignore_ascii_case(loaded_qpath))
            {
                return;
            }
            session.local
        };

        if !self.preload_session_combat() { return; }
        if let Some(session) = self.game_session.as_mut() {
            session.phase = SessionPhase::WaitingForSnapshot;
        }

        if is_local {
            // The local server already queued an active snapshot during map prep.
            // There is no network pump to trigger CL_FirstSnapshot, so enter it
            // directly once the render world is ready.
            self.begin_live_session();
            if self
                .game_session
                .as_ref()
                .is_some_and(|session| session.local && session.phase == SessionPhase::Playing)
            {
                self.set_overlay(OverlayMode::None);
            }
        } else {
            self.local_server = None;
            if let Some(net) = self.net.as_mut() {
                let realtime = net.realtime();
                net.session_mut().set_primed(realtime);
                net.flush();
            }
            self.set_overlay(OverlayMode::None);
        }
    }

    pub(in crate::app) fn begin_live_session(&mut self) {
        let is_local = self
            .game_session
            .as_ref()
            .is_some_and(|session| session.local);
        let result = match self.game_session.as_mut() {
            Some(session) => session.begin_live(),
            None => return,
        };
        match result {
            Ok(true) => {
                // The connection is actually usable now, not merely mapped.
                self.live_join_ui = None;
                self.egui_repaint_requested = true;
                self.previous_tick = Instant::now();
                if is_local {
                    devprintln!(
                        1,
                        "LOCAL SERVER: first active snapshot; shared CGame running"
                    );
                    self.push_console_line("^2Entered local game.");
                } else {
                    devprintln!(1, "NET: first active snapshot; CGame running");
                    self.push_console_line("^2Entered the game.");
                }
                let summary = if !is_local {
                    self.live_join_timing.as_mut().map(|timing| {
                        let active_ms = timing.elapsed_ms();
                        timing.active_ms.get_or_insert(active_ms);
                        format!(
                            "[JOIN] active +{active_ms:.1} ms | info {} | cgame {} | gamestate {} | world-ready {}",
                            timing.server_info_ms.map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                            timing.cgame_ready_ms.map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                            timing.gamestate_ms.map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                            timing.first_world_frame_ms.map_or_else(|| "n/a".into(), |v| format!("{v:.1}")),
                        )
                    })
                } else {
                    None
                };
                if let Some(summary) = summary {
                    println!("{summary}");
                    if crate::logging::developer_enabled(1) {
                        self.push_console_line(format!("^5{}", summary));
                    }
                }
            }
            Ok(false) => {}
            Err(error) => {
                self.push_console_line(format!("^1{error}"));
                self.disconnect_to_main_menu();
            }
        }
    }
}
