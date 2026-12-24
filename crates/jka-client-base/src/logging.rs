use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt,
    fs::{File, OpenOptions},
    io::{self, IsTerminal, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, Sender},
        Mutex, OnceLock, Condvar, Arc,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Error,
}

/// Semantic presentation class for one console row. This is deliberately
/// independent of JKA `^N` text colours: player-controlled/chat strings may
/// begin with any colour without becoming an engine error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleLineKind {
    #[default]
    Normal,
    CommandEcho,
    Error,
    NotifyMention,
    /// Chat received over tchat/ltchat, retained unfiltered in game logs.
    TeamChat,
    TeamChatMention,
    TeamChatCommandEcho,
    NotifyConnect,
    NotifyVote,
}

struct Logger {
    file: File,
    console_color: bool,
    ui_lines: VecDeque<LogRecord>,
    ui_sink: Option<Sender<LogRecord>>,
}

#[derive(Debug, Clone)]
pub struct LogPathLink {
    /// Exact text rendered in the console line for this trusted local path.
    pub label: String,
    /// Local filesystem target. This metadata is only attached by internal code;
    /// arbitrary console/server/chat text is never parsed into a link.
    pub target: PathBuf,
}

#[derive(Debug, Clone)]
pub struct LogRecord {
    pub text: String,
    pub local_time: [u16; 3],
    pub path_links: Vec<LogPathLink>,
    pub console_kind: ConsoleLineKind,
    /// Received chat message this line prints (console translation menu).
    pub chat_id: Option<u64>,
}

const MAX_UI_LOG_LINES: usize = 10_000;

static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();

// Terminal painting is performed by a single worker, never by the critical
// renderer/main/map threads while they hold the synchronous crash-log lock.
// A bounded queue prevents runaway RAM use with verbose diagnostics. All
// entries, including ones dropped from terminal output, remain in latest.log.
struct TerminalLine {
    level: Level,
    text: String,
    color: bool,
}
struct TerminalOutput {
    tx: mpsc::SyncSender<TerminalLine>,
    gate: Arc<(Mutex<bool>, Condvar)>,
}
static TERMINAL_OUTPUT: OnceLock<TerminalOutput> = OnceLock::new();

fn initialize_terminal_output() {
    if !io::stdout().is_terminal() && !io::stderr().is_terminal() {
        return; // Redirected output retains normal synchronous semantics.
    }
    let (tx, rx) = mpsc::sync_channel::<TerminalLine>(8192);
    let gate = Arc::new((Mutex::new(!crate::startup_console::deferred()), Condvar::new()));
    let worker_gate = Arc::clone(&gate);
    if std::thread::Builder::new()
        .name("console-output".into())
        .spawn(move || {
            for line in rx {
                let (lock, wake) = &*worker_gate;
                let Ok(mut ready) = lock.lock() else { break; };
                while !*ready {
                    match wake.wait(ready) {
                        Ok(next) => ready = next,
                        Err(_) => return,
                    }
                }
                drop(ready);
                write_console(line.level, &line.text, line.color);
            }
        })
        .is_ok()
    {
        let _ = TERMINAL_OUTPUT.set(TerminalOutput { tx, gate });
    }
}

/// Allow queued startup output to be rendered once the first game frame has
/// presented, or on a startup error/panic. Never waits for terminal painting.
pub fn activate_console_output() {
    if let Some(output) = TERMINAL_OUTPUT.get() {
        let (lock, wake) = &*output.gate;
        if let Ok(mut ready) = lock.lock() {
            *ready = true;
            wake.notify_one();
        }
    }
}

fn enqueue_console(level: Level, text: String, color: bool) {
    if let Some(output) = TERMINAL_OUTPUT.get() {
        let _ = output.tx.try_send(TerminalLine { level, text, color });
    } else {
        write_console(level, &text, color);
    }
}

/// Runtime diagnostic levels mirror the familiar id-tech cvars while avoiding
/// plumbing them through every worker/render/cgame object. They are process-wide
/// atomics because the logging sinks themselves are process-wide and can be hit
/// from any of those threads.
static DEVELOPER_LEVEL: AtomicU8 = AtomicU8::new(0);
static RENDERER_VERBOSE_LEVEL: AtomicU8 = AtomicU8::new(0);

pub fn set_developer_level(level: u8) {
    DEVELOPER_LEVEL.store(level.min(3), Ordering::Relaxed);
}

pub fn developer_level() -> u8 {
    DEVELOPER_LEVEL.load(Ordering::Relaxed)
}

pub fn developer_enabled(required: u8) -> bool {
    developer_level() >= required.max(1)
}

pub fn set_renderer_verbose_level(level: u8) {
    RENDERER_VERBOSE_LEVEL.store(level.min(3), Ordering::Relaxed);
}

pub fn renderer_verbose_level() -> u8 {
    RENDERER_VERBOSE_LEVEL.load(Ordering::Relaxed)
}

/// `developer` is the global superset; `r_verbose` exists so renderer spew can
/// be enabled independently, matching the old renderer-specific cvar's purpose.
pub fn renderer_verbose_enabled(required: u8) -> bool {
    let required = required.max(1);
    developer_level() >= required || renderer_verbose_level() >= required
}

/// `<install>/DinurdoJK/logs`: latest.log, previous.log and crash dumps.
/// Independent of both game roots and fs_homepath.
/// Falls back to the exe folder if the directory cannot be created.
fn log_directory() -> Result<PathBuf, String> {
    // An isolated shader benchmark (pipeline_cache::shader_test_root) keeps its
    // logs with its cache: the player may have the game open on the real ones.
    if let Some(root) = std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT") {
        let directory = PathBuf::from(root).join("logs");
        std::fs::create_dir_all(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        return Ok(directory);
    }
    let base = crate::filesystem_paths::default_base_directory()?;
    let mut roots = crate::filesystem_paths::load(&base);
    // Logging runs before main installs the VFS roots; name the executable
    // location explicitly instead of deriving it from a game folder.
    roots.client_install = Some(crate::filesystem_paths::installation_directory()?);
    let directory =jka_assets::pk3::dinurdojk_directory_for(&base, &roots).join("logs");
    if std::fs::create_dir_all(&directory).is_ok() {
        return Ok(directory);
    }
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    executable.parent().map(std::path::Path::to_path_buf).ok_or_else(|| "Cannot locate executable".to_owned())
}

static APP_VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// The game's own version, for log headers and the once-per-version shader
/// event keys. Call before anything logs.
pub fn set_app_version(version: &'static str) {
    let _ = APP_VERSION.set(version);
}

pub fn app_version() -> &'static str {
    APP_VERSION.get().copied().unwrap_or(env!("CARGO_PKG_VERSION"))
}

pub fn init() -> Result<PathBuf, String> {
    let directory = log_directory()?;
    let _ = LOG_DIRECTORY.set(directory.clone());
    let path = directory.join("latest.log");
    // Keep the previous run's log. A crash is usually reported after the game has
    // been started again, which used to truncate the only copy of the evidence.
    let previous = directory.join("previous.log");
    if path.exists() {
        let _ = std::fs::remove_file(&previous);
        let _ = std::fs::rename(&path, &previous);
    }
    // Truncate once, then keep an append handle: the crash reporter writes to
    // this file through its own handle, and appending keeps the two from
    // overwriting each other's lines.
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let file = OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;

    let console_color = enable_console_color();
    initialize_terminal_output();
    let _ = LOGGER.set(Mutex::new(Logger {
        file,
        console_color,
        ui_lines: VecDeque::with_capacity(1024),
        ui_sink: None,
    }));

    std::panic::set_hook(Box::new(|info| {
        crate::startup_console::reveal();
        activate_console_output();
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| "unknown location".to_owned());
        let payload = if let Some(message) = info.payload().downcast_ref::<&str>() {
            (*message).to_owned()
        } else if let Some(message) = info.payload().downcast_ref::<String>() {
            message.clone()
        } else {
            "non-string panic payload".to_owned()
        };
        write_line(
            Level::Error,
            format_args!("^1PANIC^7 at {location}: {payload}"),
        );
        let backtrace = std::backtrace::Backtrace::force_capture();
        write_line(Level::Error, format_args!("{backtrace}"));
    }));

    // wgpu and its HAL report driver warnings (DX12/Vulkan validation, device
    // loss reasons, surface problems) through the `log` facade; without a
    // logger they vanish.
    if log::set_logger(&FACADE_LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }

    Ok(path)
}

/// Distinct `log`-facade messages remembered for de-duplication.
const FACADE_MAX_DISTINCT: usize = 512;
/// Times one facade message is written before it is suppressed.
const FACADE_MAX_REPEATS: u32 = 5;

struct FacadeLogger;

static FACADE_LOGGER: FacadeLogger = FacadeLogger;
static FACADE_SEEN: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();

impl log::Log for FacadeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        // naga reports shader failures through returned errors; its warnings
        // are per-shader noise.
        if metadata.target().starts_with("naga") {
            metadata.level() <= log::Level::Error
        } else {
            metadata.level() <= log::Level::Warn
        }
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = format!("{}: {}", record.target(), record.args());
        let repeats = {
            let Ok(mut seen) = FACADE_SEEN.get_or_init(Default::default).lock() else {
                return;
            };
            if seen.len() >= FACADE_MAX_DISTINCT && !seen.contains_key(&message) {
                return;
            }
            let count = seen.entry(message.clone()).or_insert(0);
            *count += 1;
            *count
        };
        if repeats > FACADE_MAX_REPEATS {
            return;
        }
        let (level, label) = if record.level() == log::Level::Error {
            (Level::Error, "ERROR")
        } else {
            (Level::Info, "WARNING")
        };
        let suffix = if repeats == FACADE_MAX_REPEATS {
            " (repeats suppressed)"
        } else {
            ""
        };
        write_line(level, format_args!("[{label} {message}]{suffix}"));
    }

    fn flush(&self) {}
}

pub fn write_line(level: Level, args: fmt::Arguments<'_>) {
    let kind = match level {
        Level::Info => ConsoleLineKind::Normal,
        Level::Error => ConsoleLineKind::Error,
    };
    write_line_inner(level, kind, args, Vec::new(), None);
}

/// Write a console/log line with an explicit UI semantic class. The normal
/// logger level remains orthogonal: only real errors are routed to stderr.
pub fn write_console_line(kind: ConsoleLineKind, args: fmt::Arguments<'_>) {
    // Console presentation metadata is deliberately independent of logger
    // severity. Existing engine-authored console failures historically logged
    // as Info; tagging them as an Error row must not reroute them to stderr.
    write_line_inner(Level::Info, kind, args, Vec::new(), None);
}

/// A received chat line. The id is metadata for the console row, so the
/// message is never found again by parsing rendered text.
pub fn write_chat_console_line(kind: ConsoleLineKind, args: fmt::Arguments<'_>, chat_id: u64) {
    write_line_inner(Level::Info, kind, args, Vec::new(), Some(chat_id));
}

/// Write an engine-authored console/log line with an explicitly trusted local
/// filesystem path. The path is metadata, not something rediscovered by parsing
/// the rendered text, so external/server/chat strings cannot forge links.
pub fn write_line_with_path(level: Level, args: fmt::Arguments<'_>, path: impl Into<PathBuf>) {
    let target = path.into();
    let label = target.display().to_string();
    let kind = match level {
        Level::Info => ConsoleLineKind::Normal,
        Level::Error => ConsoleLineKind::Error,
    };
    write_line_inner(level, kind, args, vec![LogPathLink { label, target }], None);
}

fn write_line_inner(
    level: Level,
    console_kind: ConsoleLineKind,
    args: fmt::Arguments<'_>,
    path_links: Vec<LogPathLink>,
    chat_id: Option<u64>,
) {
    let message = args.to_string();
    let plain = strip_jka_colors(&message);

    if let Some(logger) = LOGGER.get() {
        if let Ok(mut logger) = logger.lock() {
            let _ = writeln!(logger.file, "{plain}");
            // Flush every line deliberately: latest.log is primarily a crash diagnostic.
            let _ = logger.file.flush();
            let console_color = logger.console_color;
            if logger.ui_lines.len() >= MAX_UI_LOG_LINES {
                logger.ui_lines.pop_front();
            }
            let record = LogRecord {
                text: message.clone(),
                local_time: local_hms(),
                path_links,
                console_kind,
                chat_id,
            };
            logger.ui_lines.push_back(record.clone());
            if let Some(sink) = &logger.ui_sink {
                if sink.send(record).is_err() {
                    logger.ui_sink = None;
                }
            }
            // Do not hold the logger lock during expensive Windows terminal
            // drawing (especially per-color writes/console host repaints).
            drop(logger);
            enqueue_console(level, message, console_color);
            return;
        }
    }

    // Logging may be called before init() if startup fails very early.
    let mut stream: Box<dyn Write> = match level {
        Level::Info => Box::new(io::stdout()),
        Level::Error => Box::new(io::stderr()),
    };
    let _ = writeln!(stream, "{plain}");
}


/// A shader-path event worth reviewing after days of play. Recorded in the
/// persistent `logs/shader_fallbacks.log`, which startup never truncates.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderEvent {
    /// Slang (or optimized SPIR-V) was attempted and rejected; the pipeline
    /// fell back to Naga/WGSL. Also shown as a red console line.
    Failed,
    /// This pass, entry or backend has no Slang route, so it uses Naga.
    Unported,
    /// A Slang SPIR-V cache miss: a real compile ran (expected once per
    /// genuinely new shader, not after every release).
    CacheMiss,
    /// Successful DX12 PSO stage from Slang SPIR-V, lowered by Naga, not native DXIL.
    Bridge,
}

static LOG_DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
static SHADER_EVENT_MAP: Mutex<String> = Mutex::new(String::new());
const SHADER_EVENT_LOG: &str = "shader_fallbacks.log";
const SHADER_EVENT_LOG_MAX_BYTES: u64 = 4 << 20;

/// The map being prepared, attached to later shader events.
pub fn set_shader_event_map(map: &str) {
    *SHADER_EVENT_MAP.lock().unwrap_or_else(|p| p.into_inner()) = map.to_owned();
}

/// Append one line per distinct event per client version:
/// `<TAG> v<version> | <detail> | <first seen time> map=<map>`.
pub fn shader_event(kind: ShaderEvent, detail: &str) {
    static RECORDED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    static BRIDGE_RECORDED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    static ALERTED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let tag = match kind {
        ShaderEvent::Failed => "FAILED",
        ShaderEvent::Unported => "UNPORTED",
        ShaderEvent::CacheMiss => "MISS",
        ShaderEvent::Bridge => "BRIDGE",
    };
    if kind == ShaderEvent::Failed
        && ALERTED.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner()).insert(detail.to_owned())
    {
        write_console_line(
            ConsoleLineKind::Error,
            format_args!("^1SHADER FALLBACK^7 {detail} ^3(see DinurdoJK/logs/{SHADER_EVENT_LOG})"),
        );
    }
    let Some(directory) = LOG_DIRECTORY.get() else { return };
    // Successes must never consume the fallback log's distinct-event budget.
    let (log_name, old_name, recorded_set) = if kind == ShaderEvent::Bridge {
        ("shader_bridge.log", "shader_bridge.old.log", &BRIDGE_RECORDED)
    } else {
        (SHADER_EVENT_LOG, "shader_fallbacks.old.log", &RECORDED)
    };
    let path = directory.join(log_name);
    let key = format!("{tag} v{} | {detail}", app_version());
    let mut recorded = recorded_set
        .get_or_init(|| {
            // Seed from earlier runs so a recurring issue is one line per version.
            let earlier = std::fs::read_to_string(&path).unwrap_or_default();
            Mutex::new(earlier.lines().filter_map(|line| line.rsplit_once(" | ")).map(|(key, _)| key.to_owned()).collect())
        })
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    if recorded.len() >= 4096 || !recorded.insert(key.clone()) {
        return;
    }
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > SHADER_EVENT_LOG_MAX_BYTES) {
        let _ = std::fs::rename(&path, directory.join(old_name));
    }
    let map = SHADER_EVENT_MAP.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let line = format!(
        "{key} | {} map={}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        if map.is_empty() { "-" } else { &map },
    );
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(windows)]
pub fn local_hms() -> [u16; 3] {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "Kernel32")]
    extern "system" {
        fn GetLocalTime(system_time: *mut SystemTime);
    }

    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut time) };
    [time.hour, time.minute, time.second]
}

#[cfg(not(windows))]
pub fn local_hms() -> [u16; 3] {
    // std has no cross-platform local-time conversion. Keep timestamps useful
    // on non-Windows builds with UTC rather than adding a runtime dependency.
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 86_400;
    [
        (seconds / 3_600) as u16,
        ((seconds / 60) % 60) as u16,
        (seconds % 60) as u16,
    ]
}

pub fn subscribe() -> Receiver<LogRecord> {
    let (tx, rx) = mpsc::channel();
    if let Some(logger) = LOGGER.get() {
        if let Ok(mut logger) = logger.lock() {
            for line in &logger.ui_lines {
                let _ = tx.send(line.clone());
            }
            logger.ui_sink = Some(tx);
        }
    }
    rx
}

pub fn strip_jka_colors(text: &str) -> String {
    strip_jka_colors_with_hex(text, true)
}

/// Console display and selection use the same session-scoped syntax as its renderer.
pub fn strip_jka_colors_with_hex(text: &str, allow_hex: bool) -> String {
    // Plain-text identity matching (translation, muting, scoreboard search,
    // logging) must not leave RGB digits inside a player's name. Recognize
    // complete NWH escapes here even when not rendering; actual *display*
    // remains gated on the verified live JK2 1.02 NWH session.
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        let skip = if ch == '^' {
            allow_hex.then(|| crate::nwh_colors::parse_hex_escape(text.as_bytes(), at, 1.0))
                .flatten().filter(|(skip, _)| text.is_char_boundary(at + *skip))
                .map(|(skip, _)| skip)
                .or_else(|| text.as_bytes().get(at + 1)
                    .filter(|c| c.is_ascii_digit()).map(|_| 2))
        } else {
            None
        };
        if let Some(skip) = skip {
            while chars.peek().is_some_and(|(index, _)| *index < at + skip) {
                chars.next();
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Display a piece of JKA-colored text as a scoped span and restore the
/// caller's intended color immediately afterwards. Player names and other
/// server-controlled strings may end in any `^0`..`^9` color; interpolating
/// them directly into a larger console sentence would otherwise leak that
/// color into the static suffix.
#[derive(Debug, Clone, Copy)]
pub struct JkaColorScope<'a> {
    text: &'a str,
    restore: char,
}

impl fmt::Display for JkaColorScope<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}^{}", self.text, self.restore)
    }
}

pub fn jka_color_scope(text: &str, restore: char) -> JkaColorScope<'_> {
    debug_assert!(restore.is_ascii_digit(), "JKA restore color must be ^0..^9");
    JkaColorScope { text, restore }
}

fn write_console(level: Level, text: &str, color_enabled: bool) {
    let use_stderr = level == Level::Error;
    let is_terminal = if use_stderr {
        io::stderr().is_terminal()
    } else {
        io::stdout().is_terminal()
    };

    #[cfg(windows)]
    let _input_line = crate::terminal_console::before_log_output(is_terminal);

    if !color_enabled || !is_terminal {
        let plain = strip_jka_colors(text);
        if use_stderr {
            let mut stream = io::stderr().lock();
            let _ = writeln!(stream, "{plain}");
        } else {
            let mut stream = io::stdout().lock();
            let _ = writeln!(stream, "{plain}");
        }
        return;
    }

    let base = default_ansi(level, text);
    if use_stderr {
        let mut stream = io::stderr().lock();
        let _ = write_colored(&mut stream, text, base);
    } else {
        let mut stream = io::stdout().lock();
        let _ = write_colored(&mut stream, text, base);
    }
}

fn default_ansi(level: Level, text: &str) -> &'static str {
    if level == Level::Error || text.contains("ERROR") || text.contains("PANIC") {
        "\x1b[91m"
    } else if text.starts_with("Warning:") || text.contains("WARNING") {
        "\x1b[93m"
    } else if text.starts_with("[JKA PERF") || text.starts_with("[PLANAR DEBUG]") {
        "\x1b[96m"
    } else {
        "\x1b[97m"
    }
}

fn write_colored(mut out: impl Write, text: &str, base: &str) -> io::Result<()> {
    // Console hosts are expensive when fed one character per WriteFile.
    // Compose the same ANSI color sequence in memory, then issue one write.
    let mut buffer = String::with_capacity(base.len() + text.len() + 80);
    buffer.push_str(base);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '^' {
            if let Some(next) = chars.peek().copied() {
                if let Some(color) = jka_ansi(next) {
                    chars.next();
                    buffer.push_str(color);
                    continue;
                }
            }
        }
        buffer.push(ch);
    }
    buffer.push_str("\x1b[0m\n");
    out.write_all(buffer.as_bytes())?;
    out.flush()
}

fn jka_ansi(code: char) -> Option<&'static str> {
    Some(match code {
        '0' => "\x1b[90m", // black is made visible as dark gray in a terminal
        '1' => "\x1b[91m",
        '2' => "\x1b[92m",
        '3' => "\x1b[93m",
        '4' => "\x1b[94m",
        '5' => "\x1b[96m",
        '6' => "\x1b[95m",
        '7' => "\x1b[97m",
        '8' => "\x1b[38;5;208m",
        '9' => "\x1b[37m",
        _ => return None,
    })
}

#[cfg(windows)]
fn enable_console_color() -> bool {
    type Handle = *mut core::ffi::c_void;
    const STD_OUTPUT_HANDLE: u32 = (-11_i32) as u32;
    const STD_ERROR_HANDLE: u32 = (-12_i32) as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

    #[link(name = "Kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> Handle;
        fn GetConsoleMode(console_handle: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(console_handle: Handle, mode: u32) -> i32;
    }

    unsafe fn enable(handle: Handle) -> bool {
        if handle.is_null() || handle as isize == -1 {
            return false;
        }
        let mut mode = 0_u32;
        if unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
            return false;
        }
        (unsafe { SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) }) != 0
    }

    unsafe { enable(GetStdHandle(STD_OUTPUT_HANDLE)) | enable(GetStdHandle(STD_ERROR_HANDLE)) }
}

#[cfg(not(windows))]
fn enable_console_color() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::strip_jka_colors;

    #[test]
    fn strips_jka_color_codes_from_log_file_text() {
        assert_eq!(strip_jka_colors("^1error ^7normal ^2ok"), "error normal ok");
        assert_eq!(strip_jka_colors("^xF80Red^X1199FFBlue"), "RedBlue");
        assert_eq!(strip_jka_colors("^yF80FOrange^Y11223344Blue"), "OrangeBlue");
        assert_eq!(strip_jka_colors("^xF8"), "^xF8");
        assert_eq!(super::strip_jka_colors_with_hex("^xF80Name", false), "^xF80Name");
    }

    #[test]
    fn jka_color_scope_restores_requested_color() {
        assert_eq!(
            format!("name={} model=lando", super::jka_color_scope("^1Red^3Name", '7')),
            "name=^1Red^3Name^7 model=lando"
        );
        assert_eq!(
            format!("^5prefix {} suffix", super::jka_color_scope("^2Player", '5')),
            "^5prefix ^2Player^5 suffix"
        );
    }
}
