//! Windows console input. Read key records rather than cooked stdin so Up/Down
//! can use the same history as the game, without modifying the host's input mode.
use crate::{command_history::CommandHistory, runtime::UserEvent};
use std::{io::{self, IsTerminal, Write}, sync::{Mutex, MutexGuard, mpsc}};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle, ReadConsoleInputW,
    CONSOLE_SCREEN_BUFFER_INFO, ENABLE_VIRTUAL_TERMINAL_PROCESSING, INPUT_RECORD,
    KEY_EVENT, KEY_EVENT_RECORD, LEFT_CTRL_PRESSED, RIGHT_CTRL_PRESSED, SHIFT_PRESSED,
    STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use winit::event_loop::EventLoopProxy;

// Only the stdin and terminal-output workers use this lock. The game owns
// command execution and never waits for the editor or a terminal write.
static EDITOR: Mutex<Option<Editor>> = Mutex::new(None);

#[derive(Default)]
struct Editor {
    line: Vec<char>,
    cursor: usize,
    history_cursor: Option<u64>,
    draft: (Vec<char>, usize),
    high_surrogate: Option<u16>,
    painted: bool,
}

impl Editor {
    fn insert(&mut self, text: impl IntoIterator<Item = char>) {
        let start = self.cursor;
        let mut count = 0;
        self.line.splice(start..start, text.into_iter().filter(|ch| {
            let keep = !ch.is_control() || matches!(*ch, '\n' | '\r' | '\t');
            if keep { count += 1; }
            keep
        }));
        self.cursor += count;
        if count != 0 { self.history_cursor = None; }
    }

    fn browse(&mut self, history: &CommandHistory, direction: i32) {
        let was_browsing = self.history_cursor.is_some();
        let recalled = history.browse(&mut self.history_cursor, direction);
        if let Some(command) = recalled {
            if !was_browsing {
                self.draft = (std::mem::take(&mut self.line), self.cursor);
            }
            self.line = command.chars().collect();
            self.cursor = self.line.len();
        } else if was_browsing {
            (self.line, self.cursor) = std::mem::take(&mut self.draft);
        }
    }

    fn word_left(&self) -> usize {
        let mut i = self.cursor;
        while i > 0 && self.line[i - 1].is_whitespace() { i -= 1; }
        while i > 0 && !self.line[i - 1].is_whitespace() { i -= 1; }
        i
    }

    fn word_right(&self) -> usize {
        let mut i = self.cursor;
        while i < self.line.len() && !self.line[i].is_whitespace() { i += 1; }
        while i < self.line.len() && self.line[i].is_whitespace() { i += 1; }
        i
    }

    fn key(&mut self, key: KEY_EVENT_RECORD, history: &CommandHistory) -> Option<String> {
        let ctrl = key.dwControlKeyState & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED) != 0;
        let shift = key.dwControlKeyState & SHIFT_PRESSED != 0;
        let unit = unsafe { key.uChar.UnicodeChar };
        // Win32 virtual-key codes. Character input comes from UnicodeChar,
        // not a US-keyboard mapping (including pasted text and AltGr).
        let virtual_key = if key.wVirtualKeyCode == 0 && unit == 13 { 0x0D } else { key.wVirtualKeyCode };
        match virtual_key {
            0x0D => { // Enter
                let command: String = self.line.drain(..).collect();
                self.cursor = 0;
                self.history_cursor = None;
                self.draft = Default::default();
                self.high_surrogate = None;
                return Some(command.trim().to_owned());
            }
            0x26 => self.browse(history, -1), // Up
            0x28 => self.browse(history, 1), // Down
            0x25 => self.cursor = if ctrl { self.word_left() } else { self.cursor.saturating_sub(1) },
            0x27 => self.cursor = if ctrl { self.word_right() } else { (self.cursor + 1).min(self.line.len()) },
            0x24 => self.cursor = 0, // Home
            0x23 => self.cursor = self.line.len(), // End
            0x08 if self.cursor > 0 => { // Backspace
                let start = if ctrl { self.word_left() } else { self.cursor - 1 };
                self.line.drain(start..self.cursor);
                self.cursor = start;
                self.history_cursor = None;
            }
            0x2E if self.cursor < self.line.len() => { // Delete
                let end = if ctrl { self.word_right() } else { self.cursor + 1 };
                self.line.drain(self.cursor..end);
                self.history_cursor = None;
            }
            0x1B => { // Escape
                self.line.clear();
                self.cursor = 0;
                self.history_cursor = None;
                self.draft = Default::default();
            }
            0x56 if ctrl && (unit == 0 || unit == 0x16) => { // Ctrl+V, if not handled by the host
                if let Ok(text) = crate::clipboard::get_text() { self.insert(text.chars()); }
            }
            0x2D if shift => { // Shift+Insert
                if let Ok(text) = crate::clipboard::get_text() { self.insert(text.chars()); }
            }
            _ if unit != 0 => {
                if (0xD800..=0xDBFF).contains(&unit) {
                    self.high_surrogate = Some(unit);
                } else {
                    let high = self.high_surrogate.take();
                    let pair = [high.unwrap_or(unit), unit];
                    let units = if high.is_some() { &pair[..] } else { &pair[..1] };
                    self.insert(char::decode_utf16(units.iter().copied()).filter_map(Result::ok).filter(|ch| !ch.is_control()));
                }
            }
            _ => {}
        }
        None
    }

    fn erase(&mut self) {
        if self.painted {
            let mut out = io::stdout().lock();
            let _ = out.write_all(b"\r\x1b[2K");
            let _ = out.flush();
            self.painted = false;
        }
    }

    fn draw(&mut self) {
        if self.line.is_empty() { return; }
        // Horizontal viewport keeps the editor on one physical console row.
        // Non-ASCII code points conservatively reserve two columns; the
        // console host itself positions the cursor by rendering the prefix.
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = unsafe { std::mem::zeroed() };
        let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        if unsafe { GetConsoleScreenBufferInfo(output, &mut info) } == 0 { return; }
        let width = i32::from(info.dwSize.X).min(i32::from(info.srWindow.Right) - i32::from(info.srWindow.Left) + 1);
        if width < 6 { return; }
        let budget = (width - 3) as usize; // prompt and spare final cell
        fn cells(ch: char) -> usize { if ch.is_ascii() { 1 } else { 2 } }
        fn printable(ch: char) -> char { if ch.is_control() { ' ' } else { ch } }
        let mut start = self.cursor;
        let mut used = 0;
        while start > 0 && used + cells(self.line[start - 1]) <= budget {
            start -= 1;
            used += cells(self.line[start]);
        }
        let mut end = self.cursor;
        while end < self.line.len() && used + cells(self.line[end]) <= budget {
            used += cells(self.line[end]);
            end += 1;
        }
        let visible: String = self.line[start..end].iter().copied().map(printable).collect();
        let prefix: String = self.line[start..self.cursor].iter().copied().map(printable).collect();
        let mut out = io::stdout().lock();
        let _ = write!(out, "\r\x1b[2K] {visible}\r] {prefix}");
        let _ = out.flush();
        self.painted = true;
    }
}

/// Clear the editable line before asynchronous logger output, then redraw it
/// after the complete log record. No log queue or file logging changes.
pub(crate) struct LogOutputGuard(MutexGuard<'static, Option<Editor>>);
impl Drop for LogOutputGuard {
    fn drop(&mut self) {
        if let Some(editor) = self.0.as_mut() { editor.draw(); }
    }
}

pub(crate) fn before_log_output(is_terminal: bool) -> Option<LogOutputGuard> {
    if !is_terminal { return None; }
    let mut editor = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(editor) = editor.as_mut() { editor.erase(); }
    Some(LogOutputGuard(editor))
}

/// Returns false only if native input/VT output is unavailable, allowing the
/// previous cooked-stdin reader to remain the compatibility fallback.
pub(crate) fn run(proxy: &EventLoopProxy<UserEvent>, history: &CommandHistory) -> bool {
    if !io::stdout().is_terminal() { return false; }
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    let (mut input_mode, mut output_mode) = (0, 0);
    if unsafe { GetConsoleMode(input, &mut input_mode) } == 0
        || unsafe { GetConsoleMode(output, &mut output_mode) } == 0
        || output_mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING == 0
    { return false; }
    // ReadConsoleInputW bypasses cooked editing and echo; do not change shared
    // console modes (the parent shell must still work after fast process exit).
    *EDITOR.lock().unwrap_or_else(|e| e.into_inner()) = Some(Editor::default());
    'read: loop {
        let mut event: INPUT_RECORD = unsafe { std::mem::zeroed() };
        let mut read = 0;
        if unsafe { ReadConsoleInputW(input, &mut event, 1, &mut read) } == 0 {
            break;
        }
        if read == 0 || event.EventType != KEY_EVENT as u16 { continue; }
        let key = unsafe { event.Event.KeyEvent };
        if key.bKeyDown == 0 { continue; }
        for _ in 0..key.wRepeatCount.max(1) {
            let submitted = {
                let mut state = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
                let editor = state.as_mut().expect("terminal editor initialized");
                editor.erase();
                let submitted = editor.key(key, history);
                editor.draw();
                submitted
            };
            if let Some(command) = submitted.filter(|command| !command.is_empty()) {
                // Wait only on the input worker until the game has recorded the
                // canonical command. Immediate Enter/Up must not race history.
                let (accepted, done) = mpsc::channel();
                if proxy.send_event(UserEvent::ConsoleCommand(command, Some(accepted))).is_err()
                    || done.recv().is_err()
                { break 'read; }
            }
        }
    }
    let mut state = EDITOR.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(editor) = state.as_mut() { editor.erase(); }
    *state = None;
    true
}
