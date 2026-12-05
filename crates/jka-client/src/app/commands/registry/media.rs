//! Declarative command handlers.
use crate::app::{App, Instant};

use super::{CommandDef, CommandResult, CommandScope};
commands! {
    cmd_jk2_demo ["jk2_demo"] ("jk2_demo <demoname or absolute path>", "Play a JK2 1.02/1.04 recording using fs_jk2basepath/fs_jk2cdpath assets and the existing demo controls.", CommandScope::Always) |self, command| {
        let args = jka_protocol::commands::tokenize(command.as_bytes());
        if args.len() != 2 {
            self.push_console_line("usage: jk2_demo <demoname or absolute path>");
            return CommandResult::Handled;
        }
        let result = std::str::from_utf8(&args[1]).map_err(|_| "Invalid JK2 demo path".to_owned())
            .and_then(|name| crate::jk2_diagnostics::resolve_demo(&self.base, &self.fs_roots, name));
        match result {
            Ok(path) => { self.play_demo_file(&path); }
            Err(error) => self.push_console_line(format!("^1{error}")),
        }
        CommandResult::Handled
    }

    cmd_cameraedit ["cameraedit", ] ("cameraedit", "Adjust the third-person camera with the mouse: scroll to zoom, drag to move, hold right mouse to aim.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.start_camera_edit();
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_record ["record", ] ("record [demoname]", "Record the current JKA (.dm_26) or JK2 1.02/1.04 (.dm_15/.dm_16) live session in its native demo format.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, demo_name] => {
                self.start_demo_recording(Some(demo_name));
                CommandResult::Handled
            }
            [_verb] => {
                self.start_demo_recording(None);
                CommandResult::Handled
            }
            [_verb, ..] => {
                self.push_console_line("^3record [demoname]".to_owned());
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_stoprecord ["stoprecord", ] ("stoprecord", "Stop the current demo recording and write its end marker.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.stop_demo_recording();
                CommandResult::Handled
            }
            [_verb, ..] => {
                self.push_console_line("^3stoprecord".to_owned());
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_demo ["demo", ] ("demo <demoname>", "Play demos/<demoname>.dm_26 using the same playback path as the GUI.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, demo_name] => {
                self.play_demo_named(demo_name);
                CommandResult::Handled
            }
            [_verb] => {
                self.push_console_line("^3demo <demoname>".to_owned());
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_rghost ["rGhost", ] ("rGhost <demoname|clear>", "Load a demos/<demoname>.dm_26 race run as a visual-only ghost synchronized to your duelTime. Use rGhost clear to remove it.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, action] if action.eq_ignore_ascii_case("clear") => {
                self.clear_race_ghosts();
                CommandResult::Handled
            }
            [_verb, demo_name] => {
                self.load_race_ghost_named(demo_name);
                CommandResult::Handled
            }
            [_verb] => {
                self.push_console_line("^3rGhost <demoname>^7 | ^3rGhost clear".to_owned());
                CommandResult::Handled
            }
            [_verb, ..] => {
                self.push_console_line("^3rGhost <demoname>^7 | ^3rGhost clear".to_owned());
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_screenshot ["screenshot", ] ("screenshot", "Save the next completed frame under the active fs_game/screenshots directory (base/screenshots when no mod is active).", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.request_screenshot();
                self.console_status = "SCREENSHOT QUEUED".into();
                CommandResult::Status
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_screenshot_360 ["screenshot_360"] ("screenshot_360 [projection width png|jpg]", "Capture a full spherical screenshot. Without arguments, use Screenshot menu preferences.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        let mut options = self.video.photo;
        options.panorama = true;
        if let [_verb, projection, width, format] = words.as_slice() {
            let parsed = crate::renderer::PhotoProjection::parse(projection)
                .and_then(|p| width.parse::<u32>().ok().filter(|&v| crate::renderer::PhotoOptions::valid_panorama_width(p, v)).map(|v| (p,v)))
                .zip(crate::renderer::PhotoOptions::parse_format(format));
            let Some(((projection, width), format)) = parsed else {
                self.push_console_line("^1Invalid panorama projection, width or format");
                return CommandResult::Handled;
            };
            options.projection = projection;
            options.panorama_width = width;
            options.format = format;
        } else if words.len() != 1 {
            self.push_console_line("usage: screenshot_360 [projection width png|jpg]");
            return CommandResult::Handled;
        }
        self.request_photo_capture(options);
        CommandResult::Status
    }

    cmd_screenshot_cancel ["screenshot_cancel"] ("screenshot_cancel", "Cancel an in-progress Screenshot menu capture.", CommandScope::Always) |self, _command| {
        self.cancel_photo_capture();
        CommandResult::Status
    }

    cmd_screenshot_clean ["screenshot_clean"] ("screenshot_clean", "Save a standard screenshot without menus or 2D UI.", CommandScope::Always) |self, _command| {
        let mut options = self.video.photo;
        options.panorama = false;
        options.hide_ui = true;
        self.request_photo_capture(options);
        CommandResult::Status
    }

    cmd_screenshot_png ["screenshot_png", ] ("screenshot_png", "Save a PNG screenshot with embedded DinurdoJK metadata.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.request_screenshot_png();
                self.console_status = "PNG SCREENSHOT QUEUED".into();
                CommandResult::Status
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_demo_pause ["demo_pause", ] ("demo_pause", "Pause or resume demo playback.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb] => {
                self.console_status = match self.game_session.as_mut() {
                    Some(playback) => match playback.toggle_pause(Instant::now()) {
                        Ok(0.0) => "DEMO PAUSED".into(),
                        Ok(rate) => format!("DEMO PLAYING AT {rate}X"),
                        Err(error) => error,
                    },
                    None => "NO DEMO IS PLAYING".into(),
                };
                CommandResult::Status
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_demo_seek ["demo_seek", ] ("demo_seek <seconds>", "Seek demo playback to <seconds> after the demo's first active snapshot.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, seconds] => {
                let Some(target_ms) = seconds.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0)
                    .map(|s| (s * 1000.0).round() as i32) else {
                    self.console_status = "USAGE: demo_seek <seconds>".into();
                    return CommandResult::Status;
                };
                let current = self.game_session.as_ref().filter(|session| !session.live)
                    .and_then(|session| session.demo_elapsed_ms(Instant::now()));
                match current {
                    Some(current) => {
                        self.seek_demo_relative(target_ms.saturating_sub(current.round() as i32));
                        self.push_console_line(format!("DEMO SEEK: {:.3}s", f64::from(target_ms) / 1000.0));
                    }
                    None => self.push_console_line("demo_seek: no demo is playing".to_owned()),
                }
                CommandResult::Handled
            }
            _ => return CommandResult::Unhandled,
        }
    }

    cmd_demo_export ["demo_export", ] ("demo_export <in seconds> <out seconds|end> [quit] [output file]", "Export that range of the playing demo to video with the current export preset and FPS. Can be given before the demo loads (e.g. on the command line): it starts once the demo, map and Steam Audio scene are ready. quit exits afterwards. The output file's extension follows the preset; default is videos/<demo>_<time>.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        let seconds = |word: &str| word.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0).map(|s| (s * 1000.0).round() as i32);
        let (Some(in_ms), Some(out)) = (words.get(1).and_then(|w| seconds(w)), words.get(2)) else {
            self.console_status = "USAGE: demo_export <in seconds> <out seconds|end> [quit] [output file]".into();
            return CommandResult::Status;
        };
        let out_ms = if out.eq_ignore_ascii_case("end") { None } else {
            match seconds(out) {
                Some(out_ms) if out_ms > in_ms => Some(out_ms),
                _ => {
                    self.console_status = "demo_export: out must be a time after in, or end".into();
                    return CommandResult::Status;
                }
            }
        };
        let quit = words.get(3).is_some_and(|w| w.eq_ignore_ascii_case("quit"));
        let rest = words.iter().skip(if quit { 4 } else { 3 }).copied().collect::<Vec<_>>().join(" ");
        let output = Some(rest.trim().trim_matches('"')).filter(|p| !p.is_empty()).map(std::path::PathBuf::from);
        self.arm_demo_auto_export(in_ms, out_ms, output, quit);
        self.push_console_line(format!("DEMO EXPORT ARMED: {:.3}s to {}", f64::from(in_ms) / 1000.0, out));
        CommandResult::Handled
    }

    cmd_demo_speed ["demo_speed", ]("demo_speed <0..100>", "Set demo playback speed.", CommandScope::Always) |self, command| {
        let words: Vec<_> = command.split_whitespace().collect();
        match words.as_slice() {
            [_verb, rate] => {
                self.console_status = match rate.parse::<f64>() {
                    Ok(rate) => match self.game_session.as_mut() {
                        Some(playback) => match playback.set_playback_rate(Instant::now(), rate) {
                            Ok(()) if rate == 0.0 => "DEMO PAUSED".into(),
                            Ok(()) => format!("DEMO SPEED: {rate}X"),
                            Err(error) => error,
                        },
                        None => "NO DEMO IS PLAYING".into(),
                    },
                    Err(_) => "USAGE: demo_speed <0..100>".into(),
                };
                CommandResult::Status
            }
            _ => return CommandResult::Unhandled,
        }
    }

}
